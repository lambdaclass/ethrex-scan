use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::sse::{Event, KeepAlive, Sse},
    routing::{get, post},
};
use ethrex_scan_client::{EthrexClient, RpcError, quantity_u64};
use ethrex_scan_debugger::{SimulationRequest, simulate_transaction};
use ethrex_scan_decoder::{
    TOPIC_APPROVAL, decode_abi_values, decode_revert_reason, disassemble_bytecode,
    encode_function_call, parse_abi_functions,
};
use ethrex_scan_indexer::{
    TxLookup, enrich_token_metadata, fetch_erc20_balance, find_block, find_tx,
};
use ethrex_scan_primitives::{
    Address, ContractInfo, H256, LiveEvent, TokenStandard, Transaction, format_units_exact,
    format_units_plain, lookup_label_record, parse_eip7702_delegation,
};
use ethrex_scan_storage::ExplorerStore;
use ethrex_scan_verifier::{
    SolcVerifyRequest, SourcifyClient, VerificationJob, VerificationStatus,
    compute_normalized_code_hash, detect_proxy, verify_with_solc,
};
use futures::stream::Stream;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

#[derive(Clone)]
pub struct ApiState {
    pub store: Arc<dyn ExplorerStore>,
    pub client: Arc<EthrexClient>,
    pub sourcify: Arc<SourcifyClient>,
    pub live_tx: broadcast::Sender<LiveEvent>,
}

pub fn router(state: ApiState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route(
            "/api",
            get(etherscan_compat_get).post(etherscan_compat_post),
        )
        .route(
            "/v2/api",
            get(etherscan_compat_get).post(etherscan_compat_post),
        )
        .route("/api/v1/stats", get(api_stats))
        .route("/api/v1/charts", get(api_charts))
        .route("/api/v1/blobs", get(api_blobs))
        .route("/api/v1/blocks", get(api_blocks))
        .route("/api/v1/blocks/forked", get(api_forked_blocks))
        .route("/api/v1/blocks/{number}", get(api_block_detail))
        .route("/api/v1/txs", get(api_txs))
        .route("/api/v1/txs/pending", get(api_pending_txs))
        .route("/api/v1/txs/{hash}", get(api_tx_detail))
        .route("/api/v1/txs/{hash}/trace", get(api_tx_trace))
        .route("/api/v1/txs/{hash}/state-diff", get(api_tx_state_diff))
        .route("/api/v1/tx/broadcast", post(api_broadcast_tx))
        .route("/api/v1/address/{address}", get(api_address_summary))
        .route("/api/v1/approvals/{address}", get(api_token_approvals))
        .route("/api/v1/allowance", get(api_allowance))
        .route("/api/v1/filter", get(api_advanced_filter))
        .route("/api/v1/disassemble", post(api_disassemble))
        .route("/api/v1/contract/{address}/read", post(api_contract_read))
        .route(
            "/api/v1/contract/{address}/encode",
            post(api_contract_encode),
        )
        .route("/api/v1/simulate", post(api_simulate))
        .route("/events/live", get(live_sse))
        .with_state(state)
}

/// Looks up a transaction that a block includes, or says why there is none.
async fn mined_tx(state: &ApiState, hash: H256) -> Result<Transaction, String> {
    match find_tx(&state.client, state.store.as_ref(), hash).await {
        Ok(TxLookup::Mined(tx)) => Ok(*tx),
        Ok(TxLookup::Pending) => Err("transaction is pending".to_string()),
        Ok(TxLookup::Unknown) => Err("transaction not found".to_string()),
        Err(err) => Err(format!("{err:#}")),
    }
}

/// Etherscan's `isError`, empty where the receipt does not say.
fn error_flag(status: Option<bool>) -> &'static str {
    match status {
        Some(true) => "0",
        Some(false) => "1",
        None => "",
    }
}

/// Etherscan's receipt status, empty for receipts from before Byzantium.
fn receipt_status(status: Option<bool>) -> &'static str {
    match status {
        Some(true) => "1",
        Some(false) => "0",
        None => "",
    }
}

/// Healthy means that the node answers and that the index follows its head.
async fn healthz(State(state): State<ApiState>) -> (StatusCode, Json<Value>) {
    let stats = state.store.get_stats().await;
    let store_error = stats.as_ref().err().map(|err| format!("{err:#}"));
    let stats = stats.ok();
    let node_head = state.client.block_number().await;
    let indexed_head = stats.as_ref().map(|s| s.head_block).unwrap_or(0);
    let lag = node_head
        .as_ref()
        .ok()
        .map(|h| h.saturating_sub(indexed_head));
    let index_error = stats.as_ref().and_then(|s| s.index_error.clone());
    let status = match lag {
        _ if store_error.is_some() => "store_error",
        None => "node_unreachable",
        Some(_) if index_error.is_some() => "index_error",
        Some(lag) if lag > 5 => "behind",
        Some(_) => "ok",
    };
    let code = match status {
        "ok" => StatusCode::OK,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    };
    let beacon = stats.as_ref().and_then(|s| s.beacon.as_ref());
    let body = json!({
        "status": status,
        "node_error": node_head.as_ref().err().map(|e| e.to_string()),
        "node_head": node_head.ok(),
        "store_error": store_error,
        "head_block": stats.as_ref().map(|s| s.head_block),
        "lag_blocks": lag.filter(|_| stats.is_some()),
        "index_error": index_error,
        "finalized_block": stats.as_ref().map(|s| s.finalized_block),
        "indexed_blocks": stats.as_ref().map(|s| s.indexed_blocks),
        "storage": state.store.backend_name(),
        "execution_client": stats.as_ref().map(|s| s.ethrex_client_version.as_str()),
        "consensus_client": beacon.map(|b| b.client_version.as_str()),
        "beacon_head_slot": beacon.map(|b| b.head_slot),
    });
    (code, Json(body))
}

#[derive(Deserialize, Default)]
struct EtherscanQuery {
    module: Option<String>,
    action: Option<String>,
    address: Option<String>,
    contractaddress: Option<String>,
    txhash: Option<String>,
    blockno: Option<u64>,
    tag: Option<String>,
    to: Option<String>,
    data: Option<String>,
    position: Option<String>,
    hex: Option<String>,
    guid: Option<String>,
    page: Option<usize>,
    offset: Option<usize>,
    #[serde(rename = "fromBlock")]
    from_block: Option<String>,
    #[serde(rename = "toBlock")]
    to_block: Option<String>,
    topic0: Option<String>,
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

async fn resolve_verified_contract(state: &ApiState, addr: Address) -> Option<ContractInfo> {
    if let Ok(Some(c)) = state.store.get_contract(addr).await {
        return Some(c);
    }
    let code = state.client.get_code(addr).await.unwrap_or_default();
    let code_hash = if !code.is_empty() {
        Some(compute_normalized_code_hash(&code))
    } else {
        None
    };

    let chain_id = state
        .store
        .get_stats()
        .await
        .map(|s| s.chain_id)
        .unwrap_or(1);

    if let Some(mut info) = state.sourcify.fetch_verified_contract(chain_id, addr).await {
        info.code_hash = code_hash;
        if let Some(proxy) = detect_proxy(&state.client, addr, &code).await {
            info.proxy_type = Some(proxy.proxy_type);
            info.proxy_implementation = Some(proxy.implementation);
        }
        let _ = state.store.upsert_contract(info.clone()).await;
        return Some(info);
    }

    // Similar Contracts matching via normalized bytecode hash
    if let Some(ch) = code_hash
        && let Ok(Some(mut similar)) = state.store.find_contract_by_code_hash(ch).await
    {
        similar.address = addr;
        similar.match_type = "similar_match".to_string();
        if let Some(proxy) = detect_proxy(&state.client, addr, &code).await {
            similar.proxy_type = Some(proxy.proxy_type);
            similar.proxy_implementation = Some(proxy.implementation);
        }
        return Some(similar);
    }

    None
}

async fn etherscan_compat_post(
    State(state): State<ApiState>,
    Query(q): Query<EtherscanQuery>,
    axum::Form(form): axum::Form<HashMap<String, String>>,
) -> Json<EtherscanResp> {
    let module = form
        .get("module")
        .or(q.module.as_ref())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    let action = form
        .get("action")
        .or(q.action.as_ref())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    if module == "contract" && action == "verifysourcecode" {
        let Some(addr_str) = form.get("contractaddress").or(q.contractaddress.as_ref()) else {
            return err_resp("Missing contractaddress");
        };
        let Ok(addr) = addr_str.parse::<Address>() else {
            return err_resp("Invalid contractaddress");
        };
        let source_code = form.get("sourceCode").cloned().unwrap_or_default();
        let contract_name = form
            .get("contractname")
            .cloned()
            .unwrap_or_else(|| "VerifiedContract".to_string());
        let code_format = form
            .get("codeformat")
            .cloned()
            .unwrap_or_else(|| "solidity-single-file".to_string());
        let compiler_version = form
            .get("compilerversion")
            .cloned()
            .unwrap_or_else(|| "solc".to_string());
        let optimizer_enabled = form
            .get("optimizationUsed")
            .map(|s| s == "1" || s.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let optimizer_runs = form.get("runs").and_then(|s| s.parse().ok()).unwrap_or(200);
        let evm_version = form
            .get("evmversion")
            .cloned()
            .filter(|s| !s.trim().is_empty());

        let guid = format!("ethrex-verify-{}", addr.to_hex_lower());
        let code = state.client.get_code(addr).await.unwrap_or_default();
        if code.is_empty() {
            state.sourcify.record_job(VerificationJob {
                guid: guid.clone(),
                address: addr,
                status: VerificationStatus::Fail("No contract bytecode deployed at address".into()),
            });
            return err_resp("Unable to locate ContractCode at address");
        }

        let chain_id = state
            .store
            .get_stats()
            .await
            .map(|s| s.chain_id)
            .unwrap_or(1);

        // 1. Run real local solc compilation & bytecode verification when sourceCode is supplied
        let mut contract_info = if !source_code.trim().is_empty() {
            let req = SolcVerifyRequest {
                address: addr,
                source_code: source_code.clone(),
                contract_name: contract_name.clone(),
                code_format,
                compiler_version: compiler_version.clone(),
                optimizer_enabled,
                optimizer_runs,
                evm_version: evm_version.clone(),
            };
            match verify_with_solc(&req, &code).await {
                Ok(verified) => Some(verified),
                Err(err) => {
                    let msg = err.to_string();
                    // If solc binary is missing on host, fall back to Sourcify v2 before failing
                    if msg.contains("local solc binary") {
                        if let Some(mut sf) =
                            state.sourcify.fetch_verified_contract(chain_id, addr).await
                        {
                            sf.code_hash = Some(compute_normalized_code_hash(&code));
                            Some(sf)
                        } else {
                            state.sourcify.record_job(VerificationJob {
                                guid: guid.clone(),
                                address: addr,
                                status: VerificationStatus::Fail(msg.clone()),
                            });
                            return err_resp(&msg);
                        }
                    } else {
                        state.sourcify.record_job(VerificationJob {
                            guid: guid.clone(),
                            address: addr,
                            status: VerificationStatus::Fail(msg.clone()),
                        });
                        return err_resp(&msg);
                    }
                }
            }
        } else {
            state
                .sourcify
                .fetch_verified_contract(chain_id, addr)
                .await
                .map(|mut sf| {
                    sf.code_hash = Some(compute_normalized_code_hash(&code));
                    sf
                })
        };

        let Some(mut info) = contract_info.take() else {
            let msg = "Missing sourceCode and contract not found in Sourcify v2";
            state.sourcify.record_job(VerificationJob {
                guid: guid.clone(),
                address: addr,
                status: VerificationStatus::Fail(msg.into()),
            });
            return err_resp(msg);
        };

        if let Some(proxy) = detect_proxy(&state.client, addr, &code).await {
            info.proxy_type = Some(proxy.proxy_type);
            info.proxy_implementation = Some(proxy.implementation);
        }
        let _ = state.store.upsert_contract(info).await;
        state.sourcify.record_job(VerificationJob {
            guid: guid.clone(),
            address: addr,
            status: VerificationStatus::Pass,
        });
        return ok_resp(json!(guid));
    }

    etherscan_compat_get(State(state), Query(q)).await
}

/// Drop-in Etherscan V1 / V2 compatible endpoint (`/api` and `/v2/api`).
async fn etherscan_compat_get(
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
        ("account", "balancemulti") => {
            let Some(addrs_str) = q.address else {
                return err_resp("Missing address parameter");
            };
            let mut out = Vec::new();
            for part in addrs_str.split(',').take(20) {
                if let Ok(addr) = part.trim().parse::<Address>() {
                    let bal = match state.client.get_balance(addr).await {
                        Ok(wei) => wei,
                        Err(e) => return err_resp(&format!("ethrex RPC error: {e}")),
                    };
                    out.push(json!({
                        "account": addr.to_checksum(),
                        "balance": bal.to_string(),
                    }));
                }
            }
            ok_resp(Value::Array(out))
        }
        ("account", "tokenbalance") => {
            let (Some(c_str), Some(a_str)) = (q.contractaddress, q.address) else {
                return err_resp("Missing contractaddress or address");
            };
            let (Ok(token), Ok(holder)) = (c_str.parse::<Address>(), a_str.parse::<Address>())
            else {
                return err_resp("Invalid address format");
            };
            match fetch_erc20_balance(&state.client, token, holder).await {
                Some(hex_bal) => ok_resp(json!(format_units_exact(&hex_bal, 0).replace(',', ""))),
                None => err_resp("Failed to fetch ERC-20 balance"),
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
                                "isError": error_flag(t.status),
                                "txreceipt_status": receipt_status(t.status),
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
        ("account", "txlistinternal") => {
            let addr = q.address.as_deref().and_then(|s| s.parse::<Address>().ok());
            let txh = q.txhash.as_deref().and_then(|s| s.parse::<H256>().ok());
            let page = q.page.unwrap_or(1);
            let offset = q.offset.unwrap_or(25).min(100);
            match state.store.list_internal_txs(txh, addr, page, offset).await {
                Ok(res) => ok_resp(json!(res.items)),
                Err(e) => err_resp(&e.to_string()),
            }
        }
        ("account", "tokentx") | ("account", "tokennfttx") | ("account", "token1155tx") => {
            let addr = q.address.as_deref().and_then(|s| s.parse::<Address>().ok());
            let token = q
                .contractaddress
                .as_deref()
                .and_then(|s| s.parse::<Address>().ok());
            let page = q.page.unwrap_or(1);
            let offset = q.offset.unwrap_or(25).min(100);
            let standard = match action.as_str() {
                "tokennfttx" => TokenStandard::Erc721,
                "token1155tx" => TokenStandard::Erc1155,
                _ => TokenStandard::Erc20,
            };
            match state
                .store
                .list_token_transfers(token, addr, Some(standard), page, offset)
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
            match find_block(&state.client, state.store.as_ref(), num).await {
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
        ("block", "getblockcountdown") => {
            let Some(target) = q.blockno else {
                return err_resp("Missing blockno parameter");
            };
            let current = match state.client.block_number().await {
                Ok(head) => head,
                Err(err) => return err_resp(&err.to_string()),
            };
            let remaining = target.saturating_sub(current);
            ok_resp(json!({
                "CurrentBlock": current.to_string(),
                "CountdownBlock": target.to_string(),
                "RemainingBlock": remaining.to_string(),
                "EstimateTimeInSec": format!("{:.1}", remaining as f64 * 12.0),
            }))
        }
        ("contract", "getabi") => {
            let Some(addr_str) = q.address else {
                return err_resp("Missing address parameter");
            };
            let Ok(addr) = addr_str.parse::<Address>() else {
                return err_resp("Invalid address");
            };
            match resolve_verified_contract(&state, addr).await {
                Some(c) => ok_resp(json!(c.abi_json)),
                None => err_resp("Contract source code not verified"),
            }
        }
        ("contract", "getsourcecode") => {
            let Some(addr_str) = q.address else {
                return err_resp("Missing address parameter");
            };
            let Ok(addr) = addr_str.parse::<Address>() else {
                return err_resp("Invalid address");
            };
            match resolve_verified_contract(&state, addr).await {
                Some(c) => ok_resp(json!([{
                    "SourceCode": c.source_code,
                    "ABI": c.abi_json,
                    "ContractName": c.name,
                    "CompilerVersion": c.compiler_version,
                    "OptimizationUsed": if c.optimizer_enabled { "1" } else { "0" },
                    "Runs": c.optimizer_runs.to_string(),
                    "EVMVersion": c.evm_version.unwrap_or_else(|| "Default".to_string()),
                    "Proxy": if c.proxy_implementation.is_some() { "1" } else { "0" },
                    "Implementation": c.proxy_implementation.map(|a| a.to_checksum()).unwrap_or_default(),
                    "MatchType": c.match_type,
                }])),
                None => ok_resp(json!([{
                    "SourceCode": "",
                    "ABI": "Contract source code not verified",
                    "ContractName": "",
                    "CompilerVersion": "",
                    "Proxy": "0",
                    "Implementation": "",
                }])),
            }
        }
        ("contract", "checkverifystatus") => {
            let Some(guid) = q.guid else {
                return err_resp("Missing guid");
            };
            match state.sourcify.get_job(&guid) {
                Some(job) => match job.status {
                    VerificationStatus::Pass => ok_resp(json!("Pass - Verified")),
                    VerificationStatus::Pending => ok_resp(json!("Pending in queue")),
                    VerificationStatus::Fail(msg) => err_resp(&msg),
                },
                None => err_resp("Unknown verification GUID"),
            }
        }
        ("transaction", "getstatus") => {
            let Some(h_str) = q.txhash else {
                return err_resp("Missing txhash");
            };
            let Ok(h) = h_str.parse::<H256>() else {
                return err_resp("Invalid txhash");
            };
            match mined_tx(&state, h).await {
                Ok(tx) => ok_resp(json!({
                    "isError": error_flag(tx.status),
                    "errDescription": if tx.failed() { "Reverted" } else { "" },
                })),
                Err(err) => err_resp(&err),
            }
        }
        ("transaction", "gettxreceiptstatus") => {
            let Some(h_str) = q.txhash else {
                return err_resp("Missing txhash");
            };
            let Ok(h) = h_str.parse::<H256>() else {
                return err_resp("Invalid txhash");
            };
            match mined_tx(&state, h).await {
                Ok(tx) => ok_resp(json!({ "status": receipt_status(tx.status) })),
                Err(err) => err_resp(&err),
            }
        }
        ("logs", "getlogs") => {
            let mut filter = serde_json::Map::new();
            if let Some(a) = q.address {
                filter.insert("address".into(), json!(a));
            }
            if let Some(fb) = q.from_block {
                let tag = fb.parse::<u64>().map(|n| format!("0x{n:x}")).unwrap_or(fb);
                filter.insert("fromBlock".into(), json!(tag));
            }
            if let Some(tb) = q.to_block {
                let tag = tb.parse::<u64>().map(|n| format!("0x{n:x}")).unwrap_or(tb);
                filter.insert("toBlock".into(), json!(tag));
            }
            if let Some(t0) = q.topic0 {
                filter.insert("topics".into(), json!([t0]));
            }
            match state
                .client
                .call_raw("eth_getLogs", json!([Value::Object(filter)]))
                .await
            {
                Ok(v) => ok_resp(v),
                Err(e) => err_resp(&e.to_string()),
            }
        }
        ("gastracker", "gasoracle") | ("stats", "gasoracle") => {
            let stats = match state.store.get_stats().await {
                Ok(stats) => stats,
                Err(err) => return err_resp(&format!("{err:#}")),
            };
            let gwei = |wei: u128| format_units_plain(wei, 9);
            let (base, tip) = (stats.base_fee_wei, stats.priority_fee_wei);
            ok_resp(json!({
                "LastBlock": stats.head_block.to_string(),
                "SafeGasPrice": gwei(base.saturating_add(tip)),
                "ProposeGasPrice": gwei(base.saturating_add(tip.saturating_mul(2))),
                "FastGasPrice": gwei(base.saturating_add(tip.saturating_mul(4))),
                "suggestBaseFee": gwei(base),
            }))
        }
        ("stats", "ethprice") => {
            let stats = state.store.get_stats().await.ok();
            match stats.and_then(|s| s.eth_price_usd) {
                Some(usd) => ok_resp(json!({ "ethusd": format!("{usd:.2}") })),
                None => err_resp("No ETH price source has answered"),
            }
        }
        ("proxy", "eth_blocknumber") => {
            match state.client.call_raw("eth_blockNumber", json!([])).await {
                Ok(v) => ok_resp(v),
                Err(e) => err_resp(&e.to_string()),
            }
        }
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
        ("proxy", "eth_gettransactionreceipt") => {
            let Some(h) = q.txhash else {
                return err_resp("Missing txhash");
            };
            match state
                .client
                .call_raw("eth_getTransactionReceipt", json!([h]))
                .await
            {
                Ok(v) => ok_resp(v),
                Err(e) => err_resp(&e.to_string()),
            }
        }
        ("proxy", "eth_call") => {
            let Some(to) = q.to else {
                return err_resp("Missing to parameter");
            };
            let data = q.data.unwrap_or_else(|| "0x".to_string());
            let tag = q.tag.unwrap_or_else(|| "latest".to_string());
            match state
                .client
                .call_raw("eth_call", json!([{ "to": to, "data": data }, tag]))
                .await
            {
                Ok(v) => ok_resp(v),
                Err(e) => err_resp(&e.to_string()),
            }
        }
        ("proxy", "eth_getcode") => {
            let Some(a) = q.address else {
                return err_resp("Missing address");
            };
            let tag = q.tag.unwrap_or_else(|| "latest".to_string());
            match state.client.call_raw("eth_getCode", json!([a, tag])).await {
                Ok(v) => ok_resp(v),
                Err(e) => err_resp(&e.to_string()),
            }
        }
        ("proxy", "eth_getstorageat") => {
            let (Some(a), Some(pos)) = (q.address, q.position) else {
                return err_resp("Missing address or position");
            };
            let tag = q.tag.unwrap_or_else(|| "latest".to_string());
            match state
                .client
                .call_raw("eth_getStorageAt", json!([a, pos, tag]))
                .await
            {
                Ok(v) => ok_resp(v),
                Err(e) => err_resp(&e.to_string()),
            }
        }
        ("proxy", "eth_sendrawtransaction") => {
            let Some(raw) = q.hex else {
                return err_resp("Missing hex parameter");
            };
            match state
                .client
                .call_raw("eth_sendRawTransaction", json!([raw]))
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
struct ContractCallBody {
    abi_address: Option<String>,
    signature: String,
    #[serde(default)]
    args: Vec<String>,
}

/// Interactive Read Contract backend: ABI-encodes inputs -> `eth_call` on ethrex -> ABI-decodes outputs.
async fn api_contract_read(
    State(state): State<ApiState>,
    Path(target_str): Path<String>,
    Json(body): Json<ContractCallBody>,
) -> Json<Value> {
    let Ok(target) = target_str.parse::<Address>() else {
        return Json(json!({ "ok": false, "error": "Invalid target contract address" }));
    };
    let abi_addr = body
        .abi_address
        .as_deref()
        .and_then(|s| s.parse::<Address>().ok())
        .unwrap_or(target);
    let Some(contract) = resolve_verified_contract(&state, abi_addr).await else {
        return Json(json!({ "ok": false, "error": "Verified ABI not found for contract" }));
    };
    let funcs = parse_abi_functions(&contract.abi_json);
    let Some(func) = funcs.into_iter().find(|f| f.signature == body.signature) else {
        return Json(
            json!({ "ok": false, "error": format!("Function '{}' not found in ABI", body.signature) }),
        );
    };
    let calldata = match encode_function_call(&func, &body.args) {
        Ok(d) => d,
        Err(e) => return Json(json!({ "ok": false, "error": e })),
    };
    match state.client.eth_call(target, &calldata).await {
        Ok(ret) => {
            let decoded = decode_abi_values(&ret, &func.outputs);
            Json(json!({
                "ok": true,
                "raw": format!("0x{}", hex::encode(&ret)),
                "outputs": decoded,
            }))
        }
        Err(e) => {
            let msg = e.to_string();
            Json(json!({
                "ok": false,
                "error": msg,
                "revert": decode_revert_reason(&calldata),
            }))
        }
    }
}

/// Encodes calldata for the interactive Write Contract (browser wallet EIP-6963) UI.
async fn api_contract_encode(
    State(state): State<ApiState>,
    Path(target_str): Path<String>,
    Json(body): Json<ContractCallBody>,
) -> Json<Value> {
    let Ok(target) = target_str.parse::<Address>() else {
        return Json(json!({ "ok": false, "error": "Invalid target address" }));
    };
    let abi_addr = body
        .abi_address
        .as_deref()
        .and_then(|s| s.parse::<Address>().ok())
        .unwrap_or(target);
    let Some(contract) = resolve_verified_contract(&state, abi_addr).await else {
        return Json(json!({ "ok": false, "error": "Verified ABI not found" }));
    };
    let funcs = parse_abi_functions(&contract.abi_json);
    let Some(func) = funcs.into_iter().find(|f| f.signature == body.signature) else {
        return Json(json!({ "ok": false, "error": "Function not found in ABI" }));
    };
    match encode_function_call(&func, &body.args) {
        Ok(d) => Json(json!({
            "ok": true,
            "to": target.to_checksum(),
            "data": format!("0x{}", hex::encode(&d)),
        })),
        Err(e) => Json(json!({ "ok": false, "error": e })),
    }
}

async fn api_simulate(
    State(state): State<ApiState>,
    Json(req): Json<SimulationRequest>,
) -> Json<Value> {
    let result = simulate_transaction(&state.client, &req).await;
    Json(json!(result))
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
            // `null` if there are more, but it is not known how many.
            "total": p.total,
            "has_more": p.has_more,
            "items": p.items,
        })),
        Err(e) => Json(json!({ "error": e.to_string() })),
    }
}

async fn api_block_detail(State(state): State<ApiState>, Path(number): Path<u64>) -> Json<Value> {
    match find_block(&state.client, state.store.as_ref(), number).await {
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
            // `null` if there are more, but it is not known how many.
            "total": p.total,
            "has_more": p.has_more,
            "items": p.items,
        })),
        Err(e) => Json(json!({ "error": e.to_string() })),
    }
}

async fn api_tx_detail(State(state): State<ApiState>, Path(hash): Path<String>) -> Json<Value> {
    let Ok(h) = hash.parse::<H256>() else {
        return Json(json!({ "error": "invalid tx hash" }));
    };
    match mined_tx(&state, h).await {
        Ok(tx) => Json(json!(tx)),
        Err(err) => Json(json!({ "error": err })),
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

async fn api_tx_state_diff(
    State(state): State<ApiState>,
    Path(hash): Path<String>,
) -> (StatusCode, Json<Value>) {
    let Ok(h) = hash.parse::<H256>() else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid tx hash" })),
        );
    };
    match state.client.debug_state_diff(h).await {
        Ok(diff) => (StatusCode::OK, Json(json!(diff))),
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": format!("the node could not trace it: {e}") })),
        ),
    }
}

async fn api_address_summary(
    State(state): State<ApiState>,
    Path(address): Path<String>,
) -> Json<Value> {
    let Ok(addr) = address.parse::<Address>() else {
        return Json(json!({ "error": "invalid address" }));
    };
    // `null` where the node did not answer.
    let balance = state.client.get_balance(addr).await.ok();
    let nonce = state.client.get_transaction_count(addr).await.ok();
    let code = state.client.get_code(addr).await.ok();
    // The code of a delegated account only points to a contract.
    let delegated_to = code.as_deref().and_then(parse_eip7702_delegation);
    let is_contract = code.map(|c| !c.is_empty() && delegated_to.is_none());
    let txs = state.store.list_txs(None, Some(addr), 1, 25).await.ok();
    Json(json!({
        "address": addr.to_checksum(),
        "balance_wei": balance.map(|b| b.to_string()),
        "nonce": nonce,
        "is_contract": is_contract,
        "delegated_to": delegated_to.map(|a| a.to_checksum()),
        "indexed_tx_count": txs.as_ref().and_then(|t| t.total),
    }))
}

async fn api_charts(State(state): State<ApiState>) -> Json<Value> {
    let stats = match state.store.get_stats().await {
        Ok(stats) => Some(stats),
        Err(err) => return Json(json!({ "error": format!("{err:#}") })),
    };
    Json(json!({
        "storage": state.store.backend_name(),
        "daily_tx_history": stats.as_ref().map(|s| &s.daily_tx_history),
        "head_block": stats.as_ref().map(|s| s.head_block).unwrap_or(0),
        "indexed_blocks": stats.as_ref().map(|s| s.indexed_blocks).unwrap_or(0),
        "indexed_txs": stats.as_ref().map(|s| s.indexed_txs).unwrap_or(0),
        "tps": stats.as_ref().map(|s| s.tps).unwrap_or(0.0),
    }))
}

async fn api_forked_blocks(State(state): State<ApiState>) -> Json<Value> {
    let blocks = match state.store.list_forked_blocks(50).await {
        Ok(blocks) => blocks,
        Err(err) => return Json(json!({ "error": format!("{err:#}") })),
    };
    Json(json!({
        "count": blocks.len(),
        "items": blocks,
    }))
}

async fn api_blobs(State(state): State<ApiState>) -> Json<Value> {
    let stats = match state.store.get_stats().await {
        Ok(stats) => Some(stats),
        Err(err) => return Json(json!({ "error": format!("{err:#}") })),
    };
    let txs = match state.store.list_txs(None, None, 1, 500).await {
        Ok(page) => page.items,
        Err(err) => return Json(json!({ "error": format!("{err:#}") })),
    };
    let blob_txs: Vec<_> = txs
        .into_iter()
        .filter(|t| t.tx_type == 3 || !t.blob_versioned_hashes.is_empty())
        .collect();

    let mut submitter_counts: HashMap<Address, (usize, usize)> = HashMap::new();
    for tx in &blob_txs {
        let entry = submitter_counts.entry(tx.from).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += tx.blob_versioned_hashes.len();
    }
    let mut leaderboard: Vec<Value> = submitter_counts
        .into_iter()
        .map(|(addr, (tx_count, blob_count))| {
            let label = lookup_label_record(&addr).map(|l| l.name_tag);
            json!({
                "address": addr.to_checksum(),
                "label": label,
                "tx_count": tx_count,
                "blob_count": blob_count,
            })
        })
        .collect();
    leaderboard.sort_by(|a, b| {
        b["blob_count"]
            .as_u64()
            .unwrap_or(0)
            .cmp(&a["blob_count"].as_u64().unwrap_or(0))
    });

    Json(json!({
        "blob_base_fee_wei": stats.as_ref().map(|s| s.blob_base_fee_wei.to_string()).unwrap_or_else(|| "0".to_string()),
        "total_blob_txs": blob_txs.len(),
        "total_blobs": blob_txs.iter().map(|t| t.blob_versioned_hashes.len()).sum::<usize>(),
        "leaderboard": leaderboard,
        "items": blob_txs.iter().take(50).map(|t| json!({
            "tx_hash": t.hash.to_hex(),
            "block_number": t.block_number,
            "timestamp": t.timestamp,
            "from": t.from.to_checksum(),
            "from_label": lookup_label_record(&t.from).map(|l| l.name_tag),
            "to": t.to.map(|a| a.to_checksum()),
            "blob_count": t.blob_versioned_hashes.len(),
            "blob_versioned_hashes": t.blob_versioned_hashes,
        })).collect::<Vec<_>>(),
    }))
}

async fn api_pending_txs(State(state): State<ApiState>) -> Json<Value> {
    let pending = match state.client.get_pending_transactions(50).await {
        Ok(pending) => pending,
        Err(err) => return Json(json!({ "error": err.to_string() })),
    };
    Json(json!({
        "count": pending.len(),
        "items": pending.iter().map(|t| json!({
            "hash": t.hash.to_hex(),
            "from": t.from.to_checksum(),
            "to": t.to.map(|a| a.to_checksum()),
            "value": t.value,
            "gas": t.gas,
            "gas_price": t.gas_price.as_deref().or(t.max_fee_per_gas.as_deref()).unwrap_or("0x0"),
            "nonce": t.nonce,
            "tx_type": t.tx_type.as_deref().unwrap_or("0x0"),
        })).collect::<Vec<_>>(),
    }))
}

#[derive(Deserialize)]
struct BroadcastTxReq {
    raw_tx: String,
}

async fn api_broadcast_tx(
    State(state): State<ApiState>,
    Json(req): Json<BroadcastTxReq>,
) -> Json<Value> {
    let trimmed = req.raw_tx.trim();
    if trimmed.is_empty() {
        return Json(json!({ "ok": false, "error": "Missing raw_tx hex payload" }));
    }
    let normalized = if trimmed.starts_with("0x") || trimmed.starts_with("0X") {
        trimmed.to_string()
    } else {
        format!("0x{trimmed}")
    };
    match state.client.send_raw_transaction(&normalized).await {
        Ok(hash) => Json(json!({
            "ok": true,
            "tx_hash": hash.to_hex(),
        })),
        Err(e) => Json(json!({
            "ok": false,
            "error": e.to_string(),
        })),
    }
}

#[derive(Deserialize)]
struct DisassembleReq {
    bytecode: Option<String>,
    address: Option<String>,
}

async fn api_disassemble(
    State(state): State<ApiState>,
    Json(req): Json<DisassembleReq>,
) -> Json<Value> {
    let bytes = if let Some(addr_str) = req.address.as_deref().filter(|s| !s.trim().is_empty()) {
        let Ok(addr) = addr_str.trim().parse::<Address>() else {
            return Json(json!({ "ok": false, "error": "Invalid contract address" }));
        };
        match state.client.get_code(addr).await {
            Ok(code) if !code.is_empty() => code,
            Ok(_) => {
                return Json(
                    json!({ "ok": false, "error": "No contract bytecode deployed at address" }),
                );
            }
            Err(e) => return Json(json!({ "ok": false, "error": e.to_string() })),
        }
    } else if let Some(hex_str) = req.bytecode.as_deref().filter(|s| !s.trim().is_empty()) {
        let stripped = hex_str
            .trim()
            .strip_prefix("0x")
            .or_else(|| hex_str.trim().strip_prefix("0X"))
            .unwrap_or(hex_str.trim());
        match hex::decode(stripped) {
            Ok(b) if !b.is_empty() => b,
            _ => return Json(json!({ "ok": false, "error": "Invalid hex bytecode" })),
        }
    } else {
        return Json(json!({ "ok": false, "error": "Provide bytecode hex or a contract address" }));
    };

    let ops = disassemble_bytecode(&bytes);
    Json(json!({
        "ok": true,
        "byte_len": bytes.len(),
        "op_count": ops.len(),
        "ops": ops,
    }))
}

#[derive(Deserialize)]
struct AllowanceQuery {
    token: String,
    owner: String,
    spender: String,
}

/// The allowance of now as a decimal string, `null` if it could not be read.
async fn api_allowance(
    State(state): State<ApiState>,
    Query(q): Query<AllowanceQuery>,
) -> Json<Value> {
    let (Ok(token), Ok(owner), Ok(spender)) = (q.token.parse(), q.owner.parse(), q.spender.parse())
    else {
        return Json(json!({ "error": "invalid address" }));
    };
    let allowance = state.client.erc20_allowance(token, owner, spender).await;
    let allowance = allowance.ok().flatten();
    Json(json!({
        "allowance": allowance.map(|hex| format_units_exact(&hex, 0).replace(',', "")),
    }))
}

/// Newest blocks in which the node searches for approvals of an account.
const APPROVAL_BLOCKS: u64 = 10_000;
/// Allowances that are read for one account.
const MAX_ALLOWANCES: usize = 100;

async fn api_token_approvals(
    State(state): State<ApiState>,
    Path(address): Path<String>,
) -> Json<Value> {
    let Ok(owner) = address.parse::<Address>() else {
        return Json(json!({ "ok": false, "error": "Invalid address" }));
    };
    let owner_topic = format!("0x000000000000000000000000{}", hex::encode(owner.0));
    let approval_t0: H256 = TOPIC_APPROVAL.parse().unwrap_or(H256::ZERO);

    // ERC-721 has an event with the same signature, but with three indexed fields.
    let is_erc20 = |topics: &[H256]| topics.len() == 3;
    let mut pairs: HashMap<(Address, Address), u64> = HashMap::new();
    // What the index has can be older than what the node is asked for below.
    match state.store.list_logs(None, Some(approval_t0), 500).await {
        Ok(logs) => {
            for log in logs {
                if is_erc20(&log.topics) && log.topics[1].as_address() == owner {
                    let pair = (log.address, log.topics[2].as_address());
                    let last = pairs.entry(pair).or_default();
                    *last = log.block_number.max(*last);
                }
            }
        }
        Err(err) => return Json(json!({ "ok": false, "error": format!("{err:#}") })),
    }
    let searched = async {
        let head = state.client.block_number().await?;
        let from = head.saturating_sub(APPROVAL_BLOCKS);
        let filter = json!({
            "fromBlock": format!("0x{from:x}"),
            "toBlock": format!("0x{head:x}"),
            "topics": [TOPIC_APPROVAL, owner_topic],
        });
        Ok::<_, RpcError>((from, head, state.client.get_logs(filter).await?))
    };
    let (from, head, logs) = match searched.await {
        Ok(found) => found,
        Err(err) => {
            let error = format!("the node could not search for approvals: {err}");
            return Json(json!({ "ok": false, "error": error }));
        }
    };
    for log in logs.iter().filter(|l| is_erc20(&l.topics)) {
        let number = log
            .block_number
            .as_deref()
            .and_then(|n| quantity_u64(n).ok());
        let pair = (log.address, log.topics[2].as_address());
        let last = pairs.entry(pair).or_default();
        *last = number.unwrap_or(head).max(*last);
    }

    // The newest first, so that a cut leaves out the oldest.
    let mut pairs: Vec<_> = pairs.into_iter().collect();
    pairs.sort_by_key(|(pair, number)| (std::cmp::Reverse(*number), *pair));
    let mut not_checked = pairs.len().saturating_sub(MAX_ALLOWANCES);
    let mut active = Vec::new();
    for ((token, spender), block_number) in pairs.into_iter().take(MAX_ALLOWANCES) {
        let allow_hex = match state.client.erc20_allowance(token, owner, spender).await {
            Ok(Some(allowance)) => allowance,
            // Only an answer of zero means that there is no allowance.
            Ok(None) | Err(_) => {
                not_checked += 1;
                continue;
            }
        };
        let is_unlimited = allow_hex
            .trim_start_matches("0x")
            .starts_with("ffffffffffffffffffffffff");
        if allow_hex
            .trim_start_matches("0x")
            .bytes()
            .all(|b| b == b'0')
        {
            continue;
        }
        let info = enrich_token_metadata(&state.client, state.store.as_ref(), token).await;
        let symbol = info
            .as_ref()
            .map(|i| i.symbol.clone())
            .unwrap_or_else(|| "TOKEN".to_string());
        let decimals = info.as_ref().and_then(|i| i.decimals);
        let formatted = if is_unlimited {
            "Unlimited".to_string()
        } else {
            match decimals {
                Some(decimals) => format_units_exact(&allow_hex, decimals),
                None => format!("{} (smallest units)", format_units_exact(&allow_hex, 0)),
            }
        };
        active.push(json!({
            "token": token.to_checksum(),
            "token_symbol": symbol,
            "spender": spender.to_checksum(),
            "spender_label": lookup_label_record(&spender).map(|l| l.name_tag),
            "allowance_hex": allow_hex,
            "allowance_formatted": formatted,
            "is_unlimited": is_unlimited,
            // Spending an allowance also changes it, often without an event.
            "last_approval_block": block_number,
        }));
    }

    Json(json!({
        "ok": true,
        "owner": owner.to_checksum(),
        "count": active.len(),
        "items": active,
        "from_block": from,
        "to_block": head,
        // Approvals that were found, but whose allowance is not known.
        "not_checked": not_checked,
    }))
}

#[derive(Deserialize, Default)]
struct FilterQuery {
    address: Option<String>,
    from: Option<String>,
    to: Option<String>,
    method: Option<String>,
    tx_type: Option<u8>,
    status: Option<String>,
    min_eth: Option<f64>,
    max_eth: Option<f64>,
    from_block: Option<u64>,
    to_block: Option<u64>,
    limit: Option<usize>,
}

async fn api_advanced_filter(
    State(state): State<ApiState>,
    Query(q): Query<FilterQuery>,
) -> Json<Value> {
    let addr_filter = q
        .address
        .as_deref()
        .and_then(|s| s.trim().parse::<Address>().ok());
    let from_filter = q
        .from
        .as_deref()
        .and_then(|s| s.trim().parse::<Address>().ok());
    let to_filter =
        q.to.as_deref()
            .and_then(|s| s.trim().parse::<Address>().ok());
    let method_lower = q
        .method
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let limit = q.limit.unwrap_or(50).clamp(1, 200);

    let raw = match state.store.list_txs(None, addr_filter, 1, 500).await {
        Ok(page) => page.items,
        Err(err) => return Json(json!({ "error": format!("{err:#}") })),
    };

    let filtered: Vec<_> = raw
        .into_iter()
        .filter(|tx| {
            if let Some(f) = from_filter
                && tx.from != f
            {
                return false;
            }
            if let Some(t) = to_filter
                && tx.to != Some(t)
            {
                return false;
            }
            if let Some(m) = &method_lower
                && !tx.method_name.to_lowercase().contains(m)
            {
                return false;
            }
            if let Some(tt) = q.tx_type
                && tx.tx_type != tt
            {
                return false;
            }
            if let Some(st) = q.status.as_deref() {
                if st.eq_ignore_ascii_case("success") && tx.status != Some(true) {
                    return false;
                }
                if st.eq_ignore_ascii_case("failed") && !tx.failed() {
                    return false;
                }
            }
            let eth_val = tx.value_wei as f64 / 1e18;
            if let Some(min) = q.min_eth
                && eth_val < min
            {
                return false;
            }
            if let Some(max) = q.max_eth
                && eth_val > max
            {
                return false;
            }
            if let Some(fb) = q.from_block
                && tx.block_number < fb
            {
                return false;
            }
            if let Some(tb) = q.to_block
                && tx.block_number > tb
            {
                return false;
            }
            true
        })
        .take(limit)
        .collect();

    Json(json!({
        "count": filtered.len(),
        "items": filtered,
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
