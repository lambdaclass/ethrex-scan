pub mod beacon;
mod state_diff;
pub use beacon::{BeaconError, ConsensusBlockInfo, EthlambdaClient};

use ethrex_scan_primitives::{Address, CallTrace, H256};
use parking_lot::Mutex;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Error)]
pub enum RpcError {
    #[error("HTTP transport error: {0}")]
    Http(#[source] reqwest::Error),
    #[error("IPC transport error: {0}")]
    Ipc(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("RPC error {code}: {message}")]
    Rpc {
        code: i64,
        message: String,
        /// Method-specific details, such as the return data of a reverted call.
        data: Option<Value>,
    },
    #[error("missing result field in RPC response")]
    MissingResult,
    #[error("the node does not offer its mempool. ethrex needs `txpool` in --http.api")]
    NoPendingData,
    #[error("the node answered a different request")]
    WrongId,
    #[error("the node returned an invalid quantity: {0}")]
    InvalidQuantity(String),
}

impl From<reqwest::Error> for RpcError {
    /// Leaves out the URL, which can have an API key in it.
    fn from(err: reqwest::Error) -> Self {
        Self::Http(err.without_url())
    }
}

#[derive(Debug, Clone)]
pub enum EthrexEndpoint {
    Http(String),
    Ipc(PathBuf),
}

#[derive(Debug)]
pub struct EthrexClient {
    endpoint: EthrexEndpoint,
    http: reqwest::Client,
    next_id: AtomicU64,
    /// Open IPC connections that no request is using.
    idle_ipc: Mutex<Vec<BufReader<UnixStream>>>,
}

#[derive(Debug, Serialize)]
struct JsonRpcRequest<'a> {
    jsonrpc: &'static str,
    id: u64,
    method: &'a str,
    params: Value,
}

#[derive(Debug, Deserialize)]
#[serde(bound = "T: DeserializeOwned")]
struct JsonRpcResponse<T> {
    #[serde(default)]
    id: Option<u64>,
    /// `None` when the field is missing, `Some(None)` when it is `null`.
    #[serde(default, deserialize_with = "present")]
    result: Option<Option<T>>,
    error: Option<JsonRpcErrorObj>,
}

fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

impl<T> JsonRpcResponse<T> {
    /// The result of the request with this `id`, `None` for `null`.
    fn into_result(self, id: u64) -> Result<Option<T>, RpcError> {
        // A node that could not read the request answers with an error and a null ID.
        let answers_this = self.id == Some(id) || (self.id.is_none() && self.error.is_some());
        if !answers_this {
            return Err(RpcError::WrongId);
        }
        if let Some(err) = self.error {
            return Err(RpcError::Rpc {
                code: err.code,
                message: err.message,
                data: err.data,
            });
        }
        self.result.ok_or(RpcError::MissingResult)
    }
}

/// Puts the answers of a batch in the order of its requests, whose IDs are `0..count`.
fn order_batch<T>(
    answers: Vec<JsonRpcResponse<T>>,
    count: usize,
) -> Result<Vec<Option<T>>, RpcError> {
    let mut ordered: Vec<Option<JsonRpcResponse<T>>> = (0..count).map(|_| None).collect();
    for answer in answers {
        let slot = answer
            .id
            .and_then(|id| ordered.get_mut(usize::try_from(id).ok()?))
            .ok_or(RpcError::WrongId)?;
        if slot.replace(answer).is_some() {
            return Err(RpcError::WrongId);
        }
    }
    ordered
        .into_iter()
        .enumerate()
        .map(|(id, answer)| answer.ok_or(RpcError::WrongId)?.into_result(id as u64))
        .collect()
}

/// Whether the node still has its end of an unused connection open.
fn is_open(stream: &BufReader<UnixStream>) -> bool {
    // Nothing is expected on an unused connection. Data or an end of file both disqualify it.
    stream.buffer().is_empty()
        && matches!(
            stream.get_ref().try_read(&mut [0u8; 1]),
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock
        )
}

async fn ipc_round_trip(
    stream: &mut BufReader<UnixStream>,
    payload: &[u8],
) -> std::io::Result<Vec<u8>> {
    stream.get_mut().write_all(payload).await?;
    let mut line = Vec::new();
    if stream.read_until(b'\n', &mut line).await? == 0 {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    Ok(line)
}

#[derive(Debug, Deserialize)]
struct JsonRpcErrorObj {
    code: i64,
    message: String,
    data: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcBlock {
    pub number: String,
    pub hash: H256,
    pub parent_hash: H256,
    pub state_root: H256,
    pub timestamp: String,
    pub miner: Address,
    pub gas_limit: String,
    pub gas_used: String,
    pub base_fee_per_gas: Option<String>,
    pub blob_gas_used: Option<String>,
    pub excess_blob_gas: Option<String>,
    pub size: Option<String>,
    pub extra_data: String,
    /// Required, because a block without the list must not pass for an empty one.
    pub transactions: Vec<RpcTransaction>,
    #[serde(default)]
    pub withdrawals: Option<Vec<Value>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcAuthorizationItem {
    pub chain_id: String,
    pub address: Address,
    pub nonce: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcTransaction {
    pub hash: H256,
    pub block_number: Option<String>,
    pub block_hash: Option<H256>,
    pub transaction_index: Option<String>,
    #[serde(rename = "type")]
    pub tx_type: Option<String>,
    pub from: Address,
    pub to: Option<Address>,
    pub value: String,
    pub gas: String,
    pub gas_price: Option<String>,
    pub max_fee_per_gas: Option<String>,
    pub max_priority_fee_per_gas: Option<String>,
    pub nonce: String,
    pub input: String,
    #[serde(default)]
    pub blob_versioned_hashes: Option<Vec<H256>>,
    #[serde(default)]
    pub authorization_list: Option<Vec<RpcAuthorizationItem>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcReceipt {
    pub transaction_hash: H256,
    pub transaction_index: String,
    pub block_number: String,
    pub block_hash: H256,
    pub gas_used: String,
    pub effective_gas_price: Option<String>,
    pub contract_address: Option<Address>,
    pub status: Option<String>,
    pub logs: Vec<RpcLog>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcLog {
    pub address: Address,
    pub topics: Vec<H256>,
    pub data: String,
    pub block_number: Option<String>,
    pub transaction_hash: Option<H256>,
    pub transaction_index: Option<String>,
    pub log_index: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCallTrace {
    #[serde(rename = "type")]
    call_type: String,
    from: Address,
    to: Option<Address>,
    value: Option<String>,
    gas: Option<String>,
    gas_used: Option<String>,
    input: Option<String>,
    output: Option<String>,
    error: Option<String>,
    #[serde(default)]
    calls: Vec<RawCallTrace>,
}

impl TryFrom<RawCallTrace> for CallTrace {
    type Error = RpcError;

    fn try_from(raw: RawCallTrace) -> Result<Self, RpcError> {
        // A field that a kind of call does not have, such as the value of a STATICCALL, is 0.
        let number = |field: Option<&str>| field.map_or(Ok(0), quantity_u64);
        Ok(Self {
            call_type: raw.call_type,
            from: raw.from,
            to: raw.to,
            value_wei: raw.value.as_deref().map_or(Ok(0), quantity)?,
            gas: number(raw.gas.as_deref())?,
            gas_used: number(raw.gas_used.as_deref())?,
            input: decode_hex_bytes(raw.input.as_deref().unwrap_or("")),
            output: decode_hex_bytes(raw.output.as_deref().unwrap_or("")),
            error: raw.error,
            calls: raw
                .calls
                .into_iter()
                .map(CallTrace::try_from)
                .collect::<Result<_, _>>()?,
        })
    }
}

/// A URL for logs: scheme, host and port. The rest can have a password or an API key in it.
pub fn redacted_url(url: &str) -> String {
    match reqwest::Url::parse(url) {
        Ok(url) => format!(
            "{}://{}{}",
            url.scheme(),
            url.host_str().unwrap_or("?"),
            url.port().map(|p| format!(":{p}")).unwrap_or_default()
        ),
        Err(_) => "(invalid URL)".to_string(),
    }
}

/// Parses a hex quantity. Values that decide what is indexed must not turn into 0 when they
/// are malformed.
pub fn quantity(hex: &str) -> Result<u128, RpcError> {
    hex.strip_prefix("0x")
        // `from_str_radix` also takes a sign.
        .filter(|digits| digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|digits| u128::from_str_radix(digits, 16).ok())
        .ok_or_else(|| RpcError::InvalidQuantity(hex.to_string()))
}

pub fn quantity_u64(hex: &str) -> Result<u64, RpcError> {
    u64::try_from(quantity(hex)?).map_err(|_| RpcError::InvalidQuantity(hex.to_string()))
}

pub fn decode_hex_bytes(s: &str) -> Vec<u8> {
    let stripped = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    hex::decode(stripped).unwrap_or_default()
}

impl EthrexClient {
    pub fn new(endpoint: EthrexEndpoint) -> Self {
        let http = reqwest::Client::builder()
            .pool_max_idle_per_host(32)
            .tcp_nodelay(true)
            .timeout(REQUEST_TIMEOUT)
            // Requests only go to the configured address.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("failed to build reqwest client");
        Self {
            endpoint,
            http,
            next_id: AtomicU64::new(1),
            idle_ipc: Mutex::new(Vec::new()),
        }
    }

    pub fn from_url_or_ipc(target: &str) -> Self {
        if target.starts_with("http://") || target.starts_with("https://") {
            Self::new(EthrexEndpoint::Http(target.to_string()))
        } else {
            Self::new(EthrexEndpoint::Ipc(PathBuf::from(target)))
        }
    }

    pub fn endpoint_label(&self) -> String {
        match &self.endpoint {
            EthrexEndpoint::Http(url) => redacted_url(url),
            EthrexEndpoint::Ipc(path) => format!("ipc://{}", path.display()),
        }
    }

    /// Sends one JSON document to the node and returns the raw answer.
    async fn exchange(&self, payload: Vec<u8>) -> Result<Vec<u8>, RpcError> {
        match &self.endpoint {
            EthrexEndpoint::Http(url) => {
                let resp = self
                    .http
                    .post(url)
                    .header(reqwest::header::CONTENT_TYPE, "application/json")
                    .body(payload)
                    .send()
                    .await?
                    .error_for_status()?;
                Ok(resp.bytes().await?.to_vec())
            }
            EthrexEndpoint::Ipc(path) => {
                tokio::time::timeout(REQUEST_TIMEOUT, self.exchange_ipc(path, payload))
                    .await
                    .map_err(|_| std::io::Error::from(std::io::ErrorKind::TimedOut))?
            }
        }
    }

    /// Never sends a request twice: after a failure it is not known whether the node has acted on
    /// it, and it may be a transaction.
    async fn exchange_ipc(&self, path: &Path, mut payload: Vec<u8>) -> Result<Vec<u8>, RpcError> {
        payload.push(b'\n');
        let idle = {
            let mut pool = self.idle_ipc.lock();
            std::iter::from_fn(|| pool.pop()).find(is_open)
        };
        let mut stream = match idle {
            Some(stream) => stream,
            None => BufReader::new(UnixStream::connect(path).await?),
        };
        let line = ipc_round_trip(&mut stream, &payload).await?;
        self.idle_ipc.lock().push(stream);
        Ok(line)
    }

    /// Calls a method whose `null` result means "not found".
    pub async fn call_nullable<T: DeserializeOwned>(
        &self,
        method: &str,
        params: Value,
    ) -> Result<Option<T>, RpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = JsonRpcRequest {
            jsonrpc: "2.0",
            id,
            method,
            params,
        };
        let raw = self.exchange(serde_json::to_vec(&req)?).await?;
        serde_json::from_slice::<JsonRpcResponse<T>>(&raw)?.into_result(id)
    }

    /// Calls a method that always has a result.
    pub async fn call<T: DeserializeOwned>(
        &self,
        method: &str,
        params: Value,
    ) -> Result<T, RpcError> {
        self.call_nullable(method, params)
            .await?
            .ok_or(RpcError::MissingResult)
    }

    /// Sends `calls` as one JSON-RPC batch. The answers are in the order of the calls, `None`
    /// where the node answered `null`. The first call that failed fails the batch.
    pub async fn batch<T: DeserializeOwned>(
        &self,
        calls: Vec<(&str, Value)>,
    ) -> Result<Vec<Option<T>>, RpcError> {
        if calls.is_empty() {
            return Ok(Vec::new());
        }
        let reqs: Vec<JsonRpcRequest> = calls
            .into_iter()
            .enumerate()
            .map(|(i, (method, params))| JsonRpcRequest {
                jsonrpc: "2.0",
                id: i as u64,
                method,
                params,
            })
            .collect();
        let raw = self.exchange(serde_json::to_vec(&reqs)?).await?;
        order_batch(serde_json::from_slice(&raw)?, reqs.len())
    }

    pub async fn call_raw(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        Ok(self
            .call_nullable(method, params)
            .await?
            .unwrap_or(Value::Null))
    }

    pub async fn client_version(&self) -> Result<String, RpcError> {
        self.call("web3_clientVersion", json!([])).await
    }

    pub async fn chain_id(&self) -> Result<u64, RpcError> {
        let hex: String = self.call("eth_chainId", json!([])).await?;
        quantity_u64(&hex)
    }

    pub async fn block_number(&self) -> Result<u64, RpcError> {
        let hex: String = self.call("eth_blockNumber", json!([])).await?;
        quantity_u64(&hex)
    }

    pub async fn gas_price(&self) -> Result<u128, RpcError> {
        let hex: String = self.call("eth_gasPrice", json!([])).await?;
        quantity(&hex)
    }

    pub async fn max_priority_fee_per_gas(&self) -> Result<u128, RpcError> {
        let hex: String = self.call("eth_maxPriorityFeePerGas", json!([])).await?;
        quantity(&hex)
    }

    pub async fn blob_base_fee(&self) -> Result<u128, RpcError> {
        let hex: String = self.call("eth_blobBaseFee", json!([])).await?;
        quantity(&hex)
    }

    /// The oldest block whose receipts the node still has, `None` if it does not say.
    pub async fn oldest_receipts(&self) -> Option<u64> {
        let capabilities = self.call_raw("eth_capabilities", json!([])).await.ok()?;
        let oldest = capabilities.pointer("/receipts/oldestBlock")?.as_str()?;
        quantity_u64(oldest).ok()
    }

    /// The hash of the canonical block at `number`.
    pub async fn block_hash(&self, number: u64) -> Result<Option<H256>, RpcError> {
        #[derive(Deserialize)]
        struct Header {
            hash: H256,
        }
        let header: Option<Header> = self
            .call_nullable(
                "eth_getBlockByNumber",
                json!([format!("0x{number:x}"), false]),
            )
            .await?;
        Ok(header.map(|h| h.hash))
    }

    pub async fn get_block_by_number(&self, number: u64) -> Result<Option<RpcBlock>, RpcError> {
        let tag = format!("0x{number:x}");
        self.call_nullable("eth_getBlockByNumber", json!([tag, true]))
            .await
    }

    pub async fn get_block_by_tag(&self, tag: &str) -> Result<Option<RpcBlock>, RpcError> {
        self.call_nullable("eth_getBlockByNumber", json!([tag, true]))
            .await
    }

    /// The number of the block a tag such as `finalized` points to, `None` before there is one.
    pub async fn block_number_by_tag(&self, tag: &str) -> Result<Option<u64>, RpcError> {
        #[derive(Deserialize)]
        struct Header {
            number: String,
        }
        let header: Option<Header> = self
            .call_nullable("eth_getBlockByNumber", json!([tag, false]))
            .await?;
        header.map(|h| quantity_u64(&h.number)).transpose()
    }

    pub async fn get_block_by_hash(&self, hash: H256) -> Result<Option<RpcBlock>, RpcError> {
        self.call_nullable("eth_getBlockByHash", json!([hash.to_hex(), true]))
            .await
    }

    pub async fn get_block_receipts(
        &self,
        number: u64,
    ) -> Result<Option<Vec<RpcReceipt>>, RpcError> {
        let tag = format!("0x{number:x}");
        self.call_nullable("eth_getBlockReceipts", json!([tag]))
            .await
    }

    pub async fn get_transaction_by_hash(
        &self,
        hash: H256,
    ) -> Result<Option<RpcTransaction>, RpcError> {
        self.call_nullable("eth_getTransactionByHash", json!([hash.to_hex()]))
            .await
    }

    pub async fn get_transaction_receipt(
        &self,
        hash: H256,
    ) -> Result<Option<RpcReceipt>, RpcError> {
        self.call_nullable("eth_getTransactionReceipt", json!([hash.to_hex()]))
            .await
    }

    pub async fn get_balance(&self, address: Address) -> Result<u128, RpcError> {
        let hex: String = self
            .call("eth_getBalance", json!([address.to_hex_lower(), "latest"]))
            .await?;
        // Development networks can have balances that do not fit.
        quantity(&hex)
    }

    pub async fn get_code(&self, address: Address) -> Result<Vec<u8>, RpcError> {
        let hex: String = self
            .call("eth_getCode", json!([address.to_hex_lower(), "latest"]))
            .await?;
        Ok(decode_hex_bytes(&hex))
    }

    pub async fn get_storage_at(&self, address: Address, slot: &str) -> Result<H256, RpcError> {
        let hex: String = self
            .call(
                "eth_getStorageAt",
                json!([address.to_hex_lower(), slot, "latest"]),
            )
            .await?;
        hex.parse::<H256>().map_err(|_| RpcError::MissingResult)
    }

    pub async fn get_logs(&self, filter: Value) -> Result<Vec<RpcLog>, RpcError> {
        self.call("eth_getLogs", json!([filter])).await
    }

    pub async fn send_raw_transaction(&self, raw_tx_hex: &str) -> Result<H256, RpcError> {
        let hex: String = self
            .call("eth_sendRawTransaction", json!([raw_tx_hex]))
            .await?;
        hex.parse::<H256>().map_err(|_| RpcError::MissingResult)
    }

    /// The gas that a call would take on the state of `block_tag`.
    pub async fn estimate_gas(&self, call_obj: Value, block_tag: &str) -> Result<u64, RpcError> {
        let hex: String = self
            .call("eth_estimateGas", json!([call_obj, block_tag]))
            .await?;
        quantity_u64(&hex)
    }

    pub async fn get_transaction_count(&self, address: Address) -> Result<u64, RpcError> {
        let hex: String = self
            .call(
                "eth_getTransactionCount",
                json!([address.to_hex_lower(), "latest"]),
            )
            .await?;
        quantity_u64(&hex)
    }

    pub async fn eth_call(&self, to: Address, data: &[u8]) -> Result<Vec<u8>, RpcError> {
        let hex: String = self
            .call(
                "eth_call",
                json!([
                    {
                        "to": to.to_hex_lower(),
                        "data": format!("0x{}", hex::encode(data)),
                    },
                    "latest"
                ]),
            )
            .await?;
        Ok(decode_hex_bytes(&hex))
    }

    pub async fn debug_trace_transaction(&self, hash: H256) -> Result<CallTrace, RpcError> {
        let raw: RawCallTrace = self
            .call(
                "debug_traceTransaction",
                json!([hash.to_hex(), { "tracer": "callTracer" }]),
            )
            .await?;
        raw.try_into()
    }

    pub async fn debug_trace_call(
        &self,
        call_obj: Value,
        block_tag: &str,
    ) -> Result<CallTrace, RpcError> {
        let raw: RawCallTrace = self
            .call(
                "debug_traceCall",
                json!([call_obj, block_tag, { "tracer": "callTracer" }]),
            )
            .await?;
        raw.try_into()
    }

    pub async fn eth_call_obj(
        &self,
        call_obj: Value,
        block_tag: &str,
    ) -> Result<Vec<u8>, RpcError> {
        let hex: String = self.call("eth_call", json!([call_obj, block_tag])).await?;
        Ok(decode_hex_bytes(&hex))
    }

    /// The ERC-20 `allowance(owner, spender)` of now as a hex number, `None` if the contract does
    /// not have one. An error if the node could not say.
    pub async fn erc20_allowance(
        &self,
        token: Address,
        owner: Address,
        spender: Address,
    ) -> Result<Option<String>, RpcError> {
        let mut calldata = [0u8; 68];
        calldata[..4].copy_from_slice(&[0xdd, 0x62, 0xed, 0x3e]); // allowance(address,address)
        calldata[16..36].copy_from_slice(&owner.0);
        calldata[48..68].copy_from_slice(&spender.0);
        match self.eth_call(token, &calldata).await {
            Ok(ret) if ret.len() >= 32 => Ok(Some(format!("0x{}", hex::encode(&ret[..32])))),
            Ok(_) => Ok(None),
            // Execution reverted.
            Err(RpcError::Rpc { code: 3, .. }) => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// Transactions of the mempool that can be included next. Without `txpool_content`, those of
    /// the pending block. An error if the node offers neither.
    pub async fn get_pending_transactions(
        &self,
        limit: usize,
    ) -> Result<Vec<RpcTransaction>, RpcError> {
        #[derive(Deserialize)]
        struct Pool {
            pending: BTreeMap<String, BTreeMap<String, RpcTransaction>>,
        }
        match self.call::<Pool>("txpool_content", json!([])).await {
            Ok(pool) => {
                let by_sender = pool.pending.into_values();
                let txs = by_sender.flat_map(|by_nonce| by_nonce.into_values());
                Ok(txs.take(limit).collect())
            }
            Err(RpcError::Rpc { .. }) => {
                #[derive(Deserialize)]
                struct PendingBlock {
                    number: String,
                    transactions: Vec<RpcTransaction>,
                }
                let block: PendingBlock = self
                    .call("eth_getBlockByNumber", json!(["pending", true]))
                    .await?;
                // Some nodes answer with the latest block, whose transactions are not pending.
                if quantity_u64(&block.number)? <= self.block_number().await? {
                    return Err(RpcError::NoPendingData);
                }
                Ok(block.transactions.into_iter().take(limit).collect())
            }
            Err(err) => Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Result<Option<String>, RpcError> {
        serde_json::from_str::<JsonRpcResponse<String>>(s)
            .unwrap()
            .into_result(1)
    }

    fn parse_batch(s: &str, count: usize) -> Result<Vec<Option<String>>, RpcError> {
        order_batch(serde_json::from_str(s).unwrap(), count)
    }

    #[test]
    fn null_missing_and_error_are_told_apart() {
        assert!(matches!(parse(r#"{"id":1,"result":null}"#), Ok(None)));
        assert!(matches!(parse(r#"{"id":1}"#), Err(RpcError::MissingResult)));
        assert!(matches!(
            parse(
                r#"{"id":1,"error":{"code":3,"message":"execution reverted","data":"0x08c379a0"}}"#
            ),
            Err(RpcError::Rpc {
                code: 3,
                data: Some(_),
                ..
            })
        ));
    }

    #[test]
    fn answers_to_other_requests_are_refused() {
        assert!(matches!(
            parse(r#"{"id":2,"result":"a"}"#),
            Err(RpcError::WrongId)
        ));
        assert!(matches!(
            parse(r#"{"id":2,"error":{"code":1,"message":"m"}}"#),
            Err(RpcError::WrongId)
        ));
        assert!(matches!(
            parse(r#"{"id":null,"error":{"code":-32700,"message":"parse error"}}"#),
            Err(RpcError::Rpc { code: -32700, .. })
        ));
        let swapped = r#"[{"id":1,"result":null},{"id":0,"result":"a"}]"#;
        assert_eq!(
            parse_batch(swapped, 2).unwrap(),
            vec![Some("a".to_string()), None]
        );
        for bad in [
            r#"[{"id":0,"result":"a"},{"id":0,"result":"b"}]"#,
            r#"[{"id":0,"result":"a"}]"#,
            r#"[{"id":0,"result":"a"},{"id":7,"result":"b"}]"#,
        ] {
            assert!(matches!(parse_batch(bad, 2), Err(RpcError::WrongId)));
        }
    }

    /// Serves one answer per connection entry, then closes that connection.
    async fn ipc_server(
        name: &str,
        connections: Vec<Vec<&'static str>>,
    ) -> (PathBuf, tokio::task::JoinHandle<Vec<String>>) {
        let path = std::env::temp_dir().join(format!("scan-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let listener = tokio::net::UnixListener::bind(&path).unwrap();
        let server = tokio::spawn(async move {
            let mut requests = Vec::new();
            for answers in connections {
                let (stream, _) = listener.accept().await.unwrap();
                let mut stream = BufReader::new(stream);
                for answer in answers {
                    let mut line = String::new();
                    stream.read_line(&mut line).await.unwrap();
                    requests.push(line);
                    if !answer.is_empty() {
                        let answer = format!("{answer}\n");
                        stream.get_mut().write_all(answer.as_bytes()).await.unwrap();
                    }
                }
            }
            requests
        });
        (path, server)
    }

    #[tokio::test]
    async fn ipc_reuses_a_connection_and_replaces_a_closed_one() {
        let (path, server) = ipc_server(
            "reuse",
            vec![
                vec![r#"{"id":1,"result":"0x10"}"#, r#"{"id":2,"result":"0x11"}"#],
                vec![r#"{"id":3,"result":"0x12"}"#],
            ],
        )
        .await;
        let client = EthrexClient::from_url_or_ipc(path.to_str().unwrap());
        assert_eq!(client.block_number().await.unwrap(), 16);
        assert_eq!(client.block_number().await.unwrap(), 17);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(client.block_number().await.unwrap(), 18);
        assert_eq!(server.await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn a_transaction_whose_answer_is_lost_is_not_sent_again() {
        let (path, server) =
            ipc_server("lost", vec![vec![r#"{"id":1,"result":"0x10"}"#, ""]]).await;
        let client = EthrexClient::from_url_or_ipc(path.to_str().unwrap());
        client.block_number().await.unwrap();
        assert!(client.send_raw_transaction("0x00").await.is_err());
        // The listener is gone with the server, so a second attempt would fail to connect. What
        // matters is that the node saw the transaction once.
        let requests = server.await.unwrap();
        let sent = requests.iter().filter(|r| r.contains("sendRaw")).count();
        assert_eq!(sent, 1);
    }

    #[test]
    fn logged_urls_have_no_secrets() {
        let url = "https://user:pass@node.example:8545/v3/key?token=x";
        assert_eq!(redacted_url(url), "https://node.example:8545");
        assert_eq!(redacted_url("nonsense"), "(invalid URL)");
    }

    #[test]
    fn a_malformed_quantity_is_not_zero() {
        assert_eq!(quantity_u64("0x10").unwrap(), 16);
        for bad in ["", "0x", "10", "0xzz", "0x+0", "0x10000000000000000"] {
            assert!(quantity_u64(bad).is_err(), "{bad}");
        }
    }
}
