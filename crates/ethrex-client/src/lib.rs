pub mod beacon;
pub use beacon::{BeaconError, BeaconStatus, ConsensusBlockInfo, EthlambdaClient};

use ethrex_scan_primitives::{Address, CallTrace, H256, parse_hex_u64, parse_hex_u128};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

#[derive(Debug, Error)]
pub enum RpcError {
    #[error("HTTP transport error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("IPC transport error: {0}")]
    Ipc(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("RPC error {code}: {message}")]
    Rpc { code: i64, message: String },
    #[error("missing result field in RPC response")]
    MissingResult,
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
}

#[derive(Debug, Serialize)]
struct JsonRpcRequest<'a> {
    jsonrpc: &'static str,
    id: u64,
    method: &'a str,
    params: Value,
}

#[derive(Debug, Deserialize)]
struct JsonRpcResponse<T> {
    result: Option<T>,
    error: Option<JsonRpcErrorObj>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcErrorObj {
    code: i64,
    message: String,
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
    #[serde(default)]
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
    #[serde(default)]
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
    #[serde(rename = "type", default)]
    call_type: String,
    from: Option<Address>,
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

impl From<RawCallTrace> for CallTrace {
    fn from(raw: RawCallTrace) -> Self {
        Self {
            call_type: if raw.call_type.is_empty() {
                "CALL".to_string()
            } else {
                raw.call_type
            },
            from: raw.from.unwrap_or(Address::ZERO),
            to: raw.to,
            value_wei: raw.value.as_deref().map(parse_hex_u128).unwrap_or(0),
            gas: raw.gas.as_deref().map(parse_hex_u64).unwrap_or(0),
            gas_used: raw.gas_used.as_deref().map(parse_hex_u64).unwrap_or(0),
            input: decode_hex_bytes(raw.input.as_deref().unwrap_or("")),
            output: decode_hex_bytes(raw.output.as_deref().unwrap_or("")),
            error: raw.error,
            calls: raw.calls.into_iter().map(CallTrace::from).collect(),
        }
    }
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
            .timeout(Duration::from_secs(20))
            .build()
            .expect("failed to build reqwest client");
        Self {
            endpoint,
            http,
            next_id: AtomicU64::new(1),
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
            EthrexEndpoint::Http(u) => u.clone(),
            EthrexEndpoint::Ipc(p) => format!("ipc://{}", p.display()),
        }
    }

    pub async fn call<T: for<'de> Deserialize<'de>>(
        &self,
        method: &str,
        params: Value,
    ) -> Result<T, RpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = JsonRpcRequest {
            jsonrpc: "2.0",
            id,
            method,
            params,
        };
        let resp: JsonRpcResponse<T> = match &self.endpoint {
            EthrexEndpoint::Http(url) => {
                self.http.post(url).json(&req).send().await?.json().await?
            }
            EthrexEndpoint::Ipc(path) => {
                let mut stream = UnixStream::connect(path).await?;
                let mut payload = serde_json::to_vec(&req)?;
                payload.push(b'\n');
                stream.write_all(&payload).await?;
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                reader.read_line(&mut line).await?;
                serde_json::from_str(&line)?
            }
        };
        if let Some(err) = resp.error {
            return Err(RpcError::Rpc {
                code: err.code,
                message: err.message,
            });
        }
        resp.result.ok_or(RpcError::MissingResult)
    }

    pub async fn call_raw(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        self.call(method, params).await
    }

    pub async fn client_version(&self) -> Result<String, RpcError> {
        self.call("web3_clientVersion", json!([])).await
    }

    pub async fn chain_id(&self) -> Result<u64, RpcError> {
        let hex: String = self.call("eth_chainId", json!([])).await?;
        Ok(parse_hex_u64(&hex))
    }

    pub async fn block_number(&self) -> Result<u64, RpcError> {
        let hex: String = self.call("eth_blockNumber", json!([])).await?;
        Ok(parse_hex_u64(&hex))
    }

    pub async fn gas_price(&self) -> Result<u128, RpcError> {
        let hex: String = self.call("eth_gasPrice", json!([])).await?;
        Ok(parse_hex_u128(&hex))
    }

    pub async fn max_priority_fee_per_gas(&self) -> Result<u128, RpcError> {
        let hex: String = self.call("eth_maxPriorityFeePerGas", json!([])).await?;
        Ok(parse_hex_u128(&hex))
    }

    pub async fn blob_base_fee(&self) -> Result<u128, RpcError> {
        let hex: String = self.call("eth_blobBaseFee", json!([])).await?;
        Ok(parse_hex_u128(&hex))
    }

    pub async fn get_block_by_number(&self, number: u64) -> Result<Option<RpcBlock>, RpcError> {
        let tag = format!("0x{number:x}");
        self.call("eth_getBlockByNumber", json!([tag, true])).await
    }

    pub async fn get_block_by_tag(&self, tag: &str) -> Result<Option<RpcBlock>, RpcError> {
        self.call("eth_getBlockByNumber", json!([tag, true])).await
    }

    pub async fn get_block_by_hash(&self, hash: H256) -> Result<Option<RpcBlock>, RpcError> {
        self.call("eth_getBlockByHash", json!([hash.to_hex(), true]))
            .await
    }

    pub async fn get_block_receipts(
        &self,
        number: u64,
    ) -> Result<Option<Vec<RpcReceipt>>, RpcError> {
        let tag = format!("0x{number:x}");
        self.call("eth_getBlockReceipts", json!([tag])).await
    }

    pub async fn get_transaction_by_hash(
        &self,
        hash: H256,
    ) -> Result<Option<RpcTransaction>, RpcError> {
        self.call("eth_getTransactionByHash", json!([hash.to_hex()]))
            .await
    }

    pub async fn get_transaction_receipt(
        &self,
        hash: H256,
    ) -> Result<Option<RpcReceipt>, RpcError> {
        self.call("eth_getTransactionReceipt", json!([hash.to_hex()]))
            .await
    }

    pub async fn get_balance(&self, address: Address) -> Result<u128, RpcError> {
        let hex: String = self
            .call("eth_getBalance", json!([address.to_hex_lower(), "latest"]))
            .await?;
        Ok(parse_hex_u128(&hex))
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

    pub async fn estimate_gas(&self, call_obj: Value) -> Result<u64, RpcError> {
        let hex: String = self.call("eth_estimateGas", json!([call_obj])).await?;
        Ok(parse_hex_u64(&hex))
    }

    pub async fn get_transaction_count(&self, address: Address) -> Result<u64, RpcError> {
        let hex: String = self
            .call(
                "eth_getTransactionCount",
                json!([address.to_hex_lower(), "latest"]),
            )
            .await?;
        Ok(parse_hex_u64(&hex))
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
        Ok(CallTrace::from(raw))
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
        Ok(CallTrace::from(raw))
    }

    pub async fn eth_call_obj(
        &self,
        call_obj: Value,
        block_tag: &str,
    ) -> Result<Vec<u8>, RpcError> {
        let hex: String = self.call("eth_call", json!([call_obj, block_tag])).await?;
        Ok(decode_hex_bytes(&hex))
    }

    /// Queries live ERC-20 `allowance(address owner, address spender)` returning raw uint256 hex.
    pub async fn erc20_allowance(
        &self,
        token: Address,
        owner: Address,
        spender: Address,
    ) -> Option<String> {
        let mut calldata = [0u8; 68];
        calldata[..4].copy_from_slice(&[0xdd, 0x62, 0xed, 0x3e]); // allowance(address,address)
        calldata[16..36].copy_from_slice(&owner.0);
        calldata[48..68].copy_from_slice(&spender.0);
        let ret = self.eth_call(token, &calldata).await.ok()?;
        if ret.len() >= 32 {
            Some(format!("0x{}", hex::encode(&ret[..32])))
        } else {
            None
        }
    }

    /// Fetches live pending mempool transactions via `txpool_content`, falling back to `eth_getBlockByNumber("pending", true)`.
    pub async fn get_pending_transactions(&self, limit: usize) -> Vec<RpcTransaction> {
        if let Ok(val) = self.call_raw("txpool_content", json!([])).await
            && let Some(pending) = val.get("pending").and_then(|v| v.as_object())
        {
            let mut out = Vec::new();
            'outer: for nonces in pending.values() {
                if let Some(nmap) = nonces.as_object() {
                    for tx_val in nmap.values() {
                        if let Ok(tx) = serde_json::from_value::<RpcTransaction>(tx_val.clone()) {
                            out.push(tx);
                            if out.len() >= limit {
                                break 'outer;
                            }
                        }
                    }
                }
            }
            if !out.is_empty() {
                return out;
            }
        }
        if let Ok(Some(blk)) = self.get_block_by_tag("pending").await {
            return blk.transactions.into_iter().take(limit).collect();
        }
        Vec::new()
    }
}
