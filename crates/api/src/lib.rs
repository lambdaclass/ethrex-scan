use axum::{
    Json, Router,
    extract::{Path, Query, State},
    response::sse::{Event, KeepAlive, Sse},
    routing::get,
};
use ethrex_scan_client::EthrexClient;
use ethrex_scan_indexer::{fetch_block_on_demand, fetch_tx_on_demand};
use ethrex_scan_primitives::{Address, H256, LiveEvent, WEI_PER_GWEI};
use ethrex_scan_storage::ExplorerStore;
use futures::stream::Stream;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

#[derive(Clone)]
pub struct ApiState {
    pub store: Arc<dyn ExplorerStore>,
    pub client: Arc<EthrexClient>,
    pub live_tx: broadcast::Sender<LiveEvent>,
}

pub fn router(state: ApiState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api", get(etherscan_compat))
        .route("/v2/api", get(etherscan_compat))
        .route("/api/v1/stats", get(api_stats))
        .route("/api/v1/blocks", get(api_blocks))
        .route("/api/v1/blocks/{number}", get(api_block_detail))
        .route("/api/v1/txs", get(api_txs))
        .route("/api/v1/txs/{hash}", get(api_tx_detail))
        .route("/api/v1/txs/{hash}/trace", get(api_tx_trace))
        .route("/api/v1/address/{address}", get(api_address_summary))
        .route("/events/live", get(live_sse))
        .with_state(state)
}

async fn healthz(State(state): State<ApiState>) -> Json<Value> {
    let stats = state.store.get_stats().await.ok();
    Json(json!({
        "status": "ok",
        "execution_client": stats.as_ref().map(|s| s.ethrex_client_version.as_str()).unwrap_or("ethrex"),
        "consensus_client": stats.as_ref().map(|s| s.ethlambda_client_version.as_str()).unwrap_or("ethlambda"),
        "head_block": stats.as_ref().map(|s| s.head_block).unwrap_or(0),
        "beacon_head_slot": stats.as_ref().map(|s| s.beacon_head_slot).unwrap_or(0),
        "beacon_finalized_epoch": stats.as_ref().map(|s| s.beacon_finalized_epoch).unwrap_or(0),
        "indexed_blocks": stats.as_ref().map(|s| s.indexed_blocks).unwrap_or(0),
    }))
}

#[derive(Deserialize)]
struct EtherscanQuery {
    module: Option<String>,
    action: Option<String>,
    address: Option<String>,
    contractaddress: Option<String>,
    txhash: Option<String>,
    blockno: Option<u64>,
    tag: Option<String>,
    page: Option<usize>,
    offset: Option<usize>,
}

#[derive(Serialize)]
struct EtherscanResp {
    status: &'static str,
    message: &'static str,
    result: Value,
}

fn ok_resp(result: Value) -> Json<EtherscanResp> {
    Json(EtherscanResp {
        status: "1",
        message: "OK",
        result,
    })
}

fn err_resp(msg: &str) -> Json<EtherscanResp> {
    Json(EtherscanResp {
        status: "0",
        message: "NOTOK",
        result: json!(msg),
    })
}

/// Drop-in Etherscan V1 / V2 compatible endpoint (`/api` and `/v2/api`).
async fn etherscan_compat(
    State(state): State<ApiState>,
    Query(q): Query<EtherscanQuery>,
) -> Json<EtherscanResp> {
    let module = q.module.as_deref().unwrap_or("").to_lowercase();
    let action = q.action.as_deref().unwrap_or("").to_lowercase();

    match (module.as_str(), action.as_str()) {
        ("account", "balance") => {
            let Some(addr_str) = q.address else {
                return err_resp("Missing address parameter");
            };
            let Ok(addr) = addr_str.parse::<Address>() else {
                return err_resp("Invalid address format");
            };
            match state.client.get_balance(addr).await {
                Ok(wei) => ok_resp(json!(wei.to_string())),
                Err(e) => err_resp(&format!("ethrex RPC error: {e}")),
            }
        }
        ("account", "txlist") => {
            let Some(addr_str) = q.address else {
                return err_resp("Missing address parameter");
            };
            let Ok(addr) = addr_str.parse::<Address>() else {
                return err_resp("Invalid address format");
            };
            let page = q.page.unwrap_or(1);
            let offset = q.offset.unwrap_or(25).min(100);
            match state.store.list_txs(None, Some(addr), page, offset).await {
                Ok(res) => {
                    let rows: Vec<Value> = res
                        .items
                        .into_iter()
                        .map(|t| {
                            json!({
                                "blockNumber": t.block_number.to_string(),
                                "timeStamp": t.timestamp.to_string(),
                                "hash": t.hash.to_hex(),
                                "nonce": t.nonce.to_string(),
                                "blockHash": t.block_hash.to_hex(),
                                "transactionIndex": t.tx_index.to_string(),
                                "from": t.from.to_hex_lower(),
                                "to": t.to.map(|a| a.to_hex_lower()).unwrap_or_default(),
                                "value": t.value_wei.to_string(),
                                "gas": t.gas_limit.to_string(),
                                "gasPrice": t.effective_gas_price.to_string(),
                                "isError": if t.status { "0" } else { "1" },
                                "txreceipt_status": if t.status { "1" } else { "0" },
                                "input": format!("0x{}", hex::encode(&t.input)),
                                "contractAddress": t.created_contract.map(|a| a.to_hex_lower()).unwrap_or_default(),
                                "gasUsed": t.gas_used.to_string(),
                                "methodId": t.method_selector.map(|s| format!("0x{}", hex::encode(s))).unwrap_or_default(),
                                "functionName": t.method_name,
                            })
                        })
                        .collect();
                    ok_resp(Value::Array(rows))
                }
                Err(e) => err_resp(&e.to_string()),
            }
        }
        ("account", "tokentx") => {
            let addr = q.address.as_deref().and_then(|s| s.parse::<Address>().ok());
            let token = q
                .contractaddress
                .as_deref()
                .and_then(|s| s.parse::<Address>().ok());
            let page = q.page.unwrap_or(1);
            let offset = q.offset.unwrap_or(25).min(100);
            match state
                .store
                .list_token_transfers(token, addr, page, offset)
                .await
            {
                Ok(res) => ok_resp(json!(res.items)),
                Err(e) => err_resp(&e.to_string()),
            }
        }
        ("block", "getblockreward") => {
            let Some(num) = q.blockno else {
                return err_resp("Missing blockno parameter");
            };
            match fetch_block_on_demand(&state.client, state.store.as_ref(), num).await {
                Ok(Some(b)) => ok_resp(json!({
                    "blockNumber": b.number.to_string(),
                    "timeStamp": b.timestamp.to_string(),
                    "blockMiner": b.miner.to_checksum(),
                    "blockReward": b.reward_wei().to_string(),
                })),
                Ok(None) => err_resp("Block not found"),
                Err(e) => err_resp(&e.to_string()),
            }
        }
        ("contract", "getabi") => {
            let Some(addr_str) = q.address else {
                return err_resp("Missing address parameter");
            };
            let Ok(addr) = addr_str.parse::<Address>() else {
                return err_resp("Invalid address");
            };
            match state.store.get_contract(addr).await {
                Ok(Some(c)) => ok_resp(json!(c.abi_json)),
                _ => err_resp("Contract source code not verified"),
            }
        }
        ("gastracker", "gasoracle") | ("stats", "gasoracle") => {
            let stats = state.store.get_stats().await.ok();
            let base = stats.as_ref().map(|s| s.base_fee_wei).unwrap_or(0) / WEI_PER_GWEI;
            let prio = stats.as_ref().map(|s| s.priority_fee_wei).unwrap_or(WEI_PER_GWEI) / WEI_PER_GWEI;
            ok_resp(json!({
                "LastBlock": stats.as_ref().map(|s| s.head_block.to_string()).unwrap_or_else(|| "0".to_string()),
                "SafeGasPrice": base.saturating_add(prio).to_string(),
                "ProposeGasPrice": base.saturating_add(prio.saturating_mul(2).max(1)).to_string(),
                "FastGasPrice": base.saturating_add(prio.saturating_mul(4).max(2)).to_string(),
                "suggestBaseFee": base.to_string(),
            }))
        }
        ("proxy", "eth_blocknumber") => match state.client.call_raw("eth_blockNumber", json!([])).await {
            Ok(v) => ok_resp(v),
            Err(e) => err_resp(&e.to_string()),
        },
        ("proxy", "eth_getblockbynumber") => {
            let tag = q.tag.unwrap_or_else(|| "latest".to_string());
            match state
                .client
                .call_raw("eth_getBlockByNumber", json!([tag, true]))
                .await
            {
                Ok(v) => ok_resp(v),
                Err(e) => err_resp(&e.to_string()),
            }
        }
        ("proxy", "eth_gettransactionbyhash") => {
            let Some(h) = q.txhash else {
                return err_resp("Missing txhash");
            };
            match state
                .client
                .call_raw("eth_getTransactionByHash", json!([h]))
                .await
            {
                Ok(v) => ok_resp(v),
                Err(e) => err_resp(&e.to_string()),
            }
        }
        _ => err_resp("Unsupported module/action; see /apis for supported Etherscan V2 endpoints"),
    }
}

#[derive(Deserialize)]
struct PageQuery {
    page: Option<usize>,
    limit: Option<usize>,
    block: Option<u64>,
    address: Option<String>,
}

async fn api_stats(State(state): State<ApiState>) -> Json<Value> {
    match state.store.get_stats().await {
        Ok(stats) => Json(json!(stats)),
        Err(e) => Json(json!({ "error": e.to_string() })),
    }
}

async fn api_blocks(State(state): State<ApiState>, Query(q): Query<PageQuery>) -> Json<Value> {
    let res = state
        .store
        .list_blocks(q.page.unwrap_or(1), q.limit.unwrap_or(25))
        .await;
    match res {
        Ok(p) => Json(json!({
            "page": p.page,
            "page_size": p.page_size,
            "total": p.total,
            "items": p.items,
        })),
        Err(e) => Json(json!({ "error": e.to_string() })),
    }
}

async fn api_block_detail(
    State(state): State<ApiState>,
    Path(number): Path<u64>,
) -> Json<Value> {
    match fetch_block_on_demand(&state.client, state.store.as_ref(), number).await {
        Ok(Some(b)) => Json(json!(b)),
        Ok(None) => Json(json!({ "error": "block not found" })),
        Err(e) => Json(json!({ "error": e.to_string() })),
    }
}

async fn api_txs(State(state): State<ApiState>, Query(q): Query<PageQuery>) -> Json<Value> {
    let addr = q.address.as_deref().and_then(|s| s.parse::<Address>().ok());
    match state
        .store
        .list_txs(q.block, addr, q.page.unwrap_or(1), q.limit.unwrap_or(25))
        .await
    {
        Ok(p) => Json(json!({
            "page": p.page,
            "page_size": p.page_size,
            "total": p.total,
            "items": p.items,
        })),
        Err(e) => Json(json!({ "error": e.to_string() })),
    }
}

async fn api_tx_detail(State(state): State<ApiState>, Path(hash): Path<String>) -> Json<Value> {
    let Ok(h) = hash.parse::<H256>() else {
        return Json(json!({ "error": "invalid tx hash" }));
    };
    match fetch_tx_on_demand(&state.client, state.store.as_ref(), h).await {
        Ok(Some(tx)) => Json(json!(tx)),
        Ok(None) => Json(json!({ "error": "transaction not found" })),
        Err(e) => Json(json!({ "error": e.to_string() })),
    }
}

async fn api_tx_trace(State(state): State<ApiState>, Path(hash): Path<String>) -> Json<Value> {
    let Ok(h) = hash.parse::<H256>() else {
        return Json(json!({ "error": "invalid tx hash" }));
    };
    match state.client.debug_trace_transaction(h).await {
        Ok(trace) => Json(json!(trace)),
        Err(e) => Json(json!({ "error": format!("ethrex trace unavailable: {e}") })),
    }
}

async fn api_address_summary(
    State(state): State<ApiState>,
    Path(address): Path<String>,
) -> Json<Value> {
    let Ok(addr) = address.parse::<Address>() else {
        return Json(json!({ "error": "invalid address" }));
    };
    let balance = state.client.get_balance(addr).await.unwrap_or(0);
    let nonce = state.client.get_transaction_count(addr).await.unwrap_or(0);
    let is_contract = state
        .client
        .get_code(addr)
        .await
        .map(|c| !c.is_empty())
        .unwrap_or(false);
    let txs = state.store.list_txs(None, Some(addr), 1, 25).await.ok();
    Json(json!({
        "address": addr.to_checksum(),
        "balance_wei": balance.to_string(),
        "nonce": nonce,
        "is_contract": is_contract,
        "indexed_tx_count": txs.as_ref().map(|t| t.total).unwrap_or(0),
    }))
}

async fn live_sse(
    State(state): State<ApiState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.live_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|item| match item {
        Ok(ev) => serde_json::to_string(&ev)
            .ok()
            .map(|data| Ok(Event::default().event("block").data(data))),
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}
