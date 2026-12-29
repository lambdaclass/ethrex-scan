pub mod execution;
pub mod highlight;
pub mod layout;
pub mod pages;
pub mod style;

use axum::{
    Router,
    extract::{Path, Query, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use ethrex_scan_client::{EthlambdaClient, EthrexClient, RpcError, quantity, quantity_u64};
use ethrex_scan_debugger::{TokenUnit, TokenUnits, compute_balance_changes};
use ethrex_scan_decoder::{
    decode_abi_string_or_bytes32, decode_calldata_with_abi, decode_calldata_with_signature,
    decode_method_name, lookup_event_signature, lookup_function_signature,
};
use ethrex_scan_indexer::{
    TxLookup, decode_decimals, enrich_token_metadata, enrich_tx_signatures, fetch_block_from_node,
    fetch_erc20_balance, find_block, find_block_by_hash, find_tx, flatten_call_trace,
};
use ethrex_scan_primitives::{
    Address, ChainStats, ContractInfo, H256, TokenStandard, TokenTransfer, csv_field,
    format_units_plain, format_utc, parse_eip7702_delegation,
};
use ethrex_scan_storage::{ExplorerStore, PageResult};
use ethrex_scan_verifier::{
    EnsResolver, SourcifyClient, compute_normalized_code_hash, detect_proxy, merge_abi_jsons,
};
use execution::{ExecutionView, Failure, Functions};
use layout::HtmlPage;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone)]
pub struct WebState {
    pub store: Arc<dyn ExplorerStore>,
    pub client: Arc<EthrexClient>,
    pub beacon: Option<Arc<EthlambdaClient>>,
    pub sourcify: Arc<SourcifyClient>,
    pub ens: Arc<EnsResolver>,
}

pub fn router(state: WebState) -> Router {
    Router::new()
        .route("/", get(home))
        .route("/blocks", get(blocks_list))
        .route("/blocks_forked", get(forked_blocks_list))
        .route("/block/{id}", get(block_detail))
        .route("/txs", get(txs_list))
        .route("/txsPending", get(pending_txs_list))
        .route("/txsInternal", get(internal_txs_list))
        .route("/tx/{hash}", get(tx_detail))
        .route("/blobs", get(blobs_explorer))
        .route("/address/{addr}", get(address_detail))
        .route("/export/address/{addr}", get(export_address_csv))
        .route("/token/{addr}", get(token_detail))
        .route("/tokens", get(tokens_list))
        .route("/tokentxns", get(tokentxns_list))
        .route("/tokenapprovalchecker", get(token_approval_checker))
        .route("/advanced-filter", get(advanced_filter_view))
        .route("/pushTx", get(push_tx_view))
        .route("/opcode-tool", get(opcode_tool_view))
        .route("/beacon", get(beacon_status))
        .route("/charts", get(charts_page))
        .route("/simulate", get(simulate_view))
        .route("/unitconverter", get(unit_converter))
        .route("/gastracker", get(gas_tracker))
        .route("/verifyContract", get(verify_contract))
        .route("/apis", get(apis_docs))
        .route("/search", get(search_redirect))
        // Every page shows statistics. Without them there would be zeros that look measured.
        .route_layer(middleware::from_fn_with_state(state.clone(), require_stats))
        .route("/assets/app.css", get(serve_css))
        .route("/assets/app.js", get(serve_js))
        .with_state(state)
}

async fn resolve_contract_with_proxy(
    state: &WebState,
    chain_id: u64,
    addr: Address,
    bytecode: &[u8],
) -> (Option<ContractInfo>, Option<ContractInfo>) {
    let code_hash = if !bytecode.is_empty() {
        Some(compute_normalized_code_hash(bytecode))
    } else {
        None
    };

    let mut is_similar = false;
    let mut contract = state.store.get_contract(addr).await.ok().flatten();
    if contract.is_none()
        && let Some(mut sf) = state.sourcify.fetch_verified_contract(chain_id, addr).await
    {
        sf.code_hash = code_hash;
        contract = Some(sf);
    }
    if contract.is_none()
        && let Some(ch) = code_hash
        && let Ok(Some(mut sim)) = state.store.find_contract_by_code_hash(ch).await
    {
        sim.address = addr;
        sim.match_type = "similar_match".to_string();
        is_similar = true;
        contract = Some(sim);
    }

    let proxy = detect_proxy(&state.client, addr, bytecode).await;
    if let Some(p) = &proxy
        && let Some(c) = contract.as_mut()
    {
        c.proxy_type = Some(p.proxy_type.clone());
        c.proxy_implementation = Some(p.implementation);
    }
    if !is_similar && let Some(c) = &contract {
        let _ = state.store.upsert_contract(c.clone()).await;
    }

    let impl_addr = contract
        .as_ref()
        .and_then(|c| c.proxy_implementation)
        .or_else(|| proxy.as_ref().map(|p| p.implementation));

    // EIP-2535 Diamond multi-facet ABI merging
    let proxy_impl_contract = if let Some(p) = &proxy
        && p.facets.len() > 1
    {
        let mut facet_abis = Vec::new();
        let mut primary_facet: Option<ContractInfo> = None;
        for &facet in p.facets.iter().take(12) {
            let mut fc = state.store.get_contract(facet).await.ok().flatten();
            if fc.is_none()
                && let Some(sf) = state
                    .sourcify
                    .fetch_verified_contract(chain_id, facet)
                    .await
            {
                let _ = state.store.upsert_contract(sf.clone()).await;
                fc = Some(sf);
            }
            if let Some(info) = fc {
                facet_abis.push(info.abi_json.clone());
                if primary_facet.is_none() {
                    primary_facet = Some(info);
                }
            }
        }
        primary_facet.map(|mut pf| {
            pf.abi_json = merge_abi_jsons(&facet_abis);
            pf.name = format!("Diamond ({} verified facets)", facet_abis.len());
            pf
        })
    } else if let Some(ia) = impl_addr {
        let mut impl_c = state.store.get_contract(ia).await.ok().flatten();
        if impl_c.is_none()
            && let Some(sf) = state.sourcify.fetch_verified_contract(chain_id, ia).await
        {
            let _ = state.store.upsert_contract(sf.clone()).await;
            impl_c = Some(sf);
        }
        impl_c
    } else {
        None
    };

    (contract, proxy_impl_contract)
}

async fn serve_css() -> impl IntoResponse {
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/css; charset=utf-8"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=3600"),
            ),
        ],
        style::STYLESHEET,
    )
}

async fn serve_js() -> impl IntoResponse {
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/javascript; charset=utf-8"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=3600"),
            ),
        ],
        style::INLINE_JS,
    )
}

async fn home(State(state): State<WebState>) -> Result<HtmlPage, Failed> {
    let stats = current_stats(&state).await;
    let blocks = state.store.list_blocks(1, 6).await?.items;
    let txs = state.store.list_txs(None, None, 1, 6).await?.items;
    Ok(pages::home_page(&stats, &blocks, &txs))
}

#[derive(Deserialize)]
struct PageParams {
    p: Option<usize>,
    block: Option<u64>,
    tab: Option<String>,
    a: Option<String>,
}

async fn require_stats(
    State(state): State<WebState>,
    request: Request,
    next: Next,
) -> Result<Response, Failed> {
    state.store.get_stats().await?;
    Ok(next.run(request).await)
}

/// The statistics for the frame of a page. [`require_stats`] has just read them, so an error here
/// is rare. The page then says why there are none.
async fn current_stats(state: &WebState) -> ChainStats {
    let result = state.store.get_stats().await;
    result.unwrap_or_else(|err| ChainStats {
        index_error: Some(format!("{err:#}")),
        ..ChainStats::unknown()
    })
}

/// A page whose data the index did not return.
struct Failed(anyhow::Error);

impl From<anyhow::Error> for Failed {
    fn from(err: anyhow::Error) -> Self {
        Self(err)
    }
}

impl IntoResponse for Failed {
    fn into_response(self) -> Response {
        // The page itself says what is wrong.
        let stats = ChainStats {
            index_error: None,
            ..ChainStats::unknown()
        };
        unavailable(&stats, "This page", &self.0)
    }
}

fn unavailable(stats: &ChainStats, what: &str, err: &anyhow::Error) -> Response {
    tracing::warn!("{what} could not be shown: {err:#}");
    (
        StatusCode::BAD_GATEWAY,
        pages::unavailable_page(stats, what, &format!("{err:#}")),
    )
        .into_response()
}

async fn blocks_list(
    State(state): State<WebState>,
    Query(q): Query<PageParams>,
) -> Result<HtmlPage, Failed> {
    let stats = current_stats(&state).await;
    let page = state.store.list_blocks(q.p.unwrap_or(1), 25).await?;
    Ok(pages::blocks_page(&stats, &page))
}

async fn block_detail(
    State(state): State<WebState>,
    Path(id): Path<String>,
    Query(q): Query<PageParams>,
) -> Response {
    let stats = current_stats(&state).await;
    let block = if let Ok(num) = id.parse::<u64>() {
        find_block(&state.client, state.store.as_ref(), num).await
    } else if let Ok(hash) = id.parse::<H256>() {
        find_block_by_hash(&state.client, state.store.as_ref(), hash).await
    } else {
        Ok(None)
    };

    let b = match block {
        Ok(Some(b)) => b,
        Ok(None) => {
            return (StatusCode::NOT_FOUND, pages::not_found_page(&stats, &id)).into_response();
        }
        Err(err) => return unavailable(&stats, &format!("Block {id}"), &err),
    };
    let tab = q.tab.as_deref().unwrap_or("overview");
    let consensus = if tab == "consensus" {
        if let Some(beacon) = &state.beacon {
            beacon.fetch_head_header().await.ok()
        } else {
            None
        }
    } else {
        None
    };
    pages::block_detail_page(&stats, &b, tab, consensus.as_ref()).into_response()
}

async fn txs_list(
    State(state): State<WebState>,
    Query(q): Query<PageParams>,
) -> Result<Response, Failed> {
    let stats = current_stats(&state).await;
    let addr = q.a.as_deref().and_then(|s| s.parse::<Address>().ok());
    let number = q.p.unwrap_or(1);
    let not_indexed = match q.block {
        Some(block) if !state.store.is_indexed(block).await? => Some(block),
        _ => None,
    };
    let page = match not_indexed {
        None => state.store.list_txs(q.block, addr, number, 25).await?,
        Some(block) => match fetch_block_from_node(&state.client, block).await {
            Ok(Some((_, mut txs))) => {
                txs.retain(|tx| addr.is_none_or(|a| tx.involves(a)));
                PageResult::from_all(txs, number, 25)
            }
            Ok(None) => {
                let page = pages::not_found_page(&stats, &format!("block {block}"));
                return Ok((StatusCode::NOT_FOUND, page).into_response());
            }
            Err(err) => return Ok(unavailable(&stats, &format!("Block {block}"), &err)),
        },
    };
    let from_node = not_indexed.is_some();
    Ok(pages::txs_page(&stats, &page, q.block, addr, from_node).into_response())
}

async fn internal_txs_list(
    State(state): State<WebState>,
    Query(q): Query<PageParams>,
) -> Result<HtmlPage, Failed> {
    let stats = current_stats(&state).await;
    let page = state
        .store
        .list_internal_txs(None, None, q.p.unwrap_or(1), 25)
        .await?;
    Ok(pages::internal_txs_page(&stats, &page))
}

/// Internal transactions on the page of one transaction.
const INTERNAL_TXS_SHOWN: usize = 100;

async fn tx_detail(
    State(state): State<WebState>,
    Path(hash_str): Path<String>,
    Query(q): Query<PageParams>,
) -> Response {
    let stats = current_stats(&state).await;
    let Ok(hash) = hash_str.parse::<H256>() else {
        return (
            StatusCode::NOT_FOUND,
            pages::not_found_page(&stats, &hash_str),
        )
            .into_response();
    };
    let mut tx = match find_tx(&state.client, state.store.as_ref(), hash).await {
        Ok(TxLookup::Mined(tx)) => *tx,
        Ok(TxLookup::Pending) => {
            return pages::notice_page(
                &stats,
                "Pending Transaction",
                "The node has this transaction in its mempool. No block includes it yet.",
            )
            .into_response();
        }
        Ok(TxLookup::Unknown) => {
            return (
                StatusCode::NOT_FOUND,
                pages::not_found_page(&stats, &hash_str),
            )
                .into_response();
        }
        Err(err) => return unavailable(&stats, "This transaction", &err),
    };

    // Enrich unknown 4-byte method & event names live via OpenChain
    enrich_tx_signatures(&mut tx).await;
    for log in &mut tx.logs {
        if log.decoded_name.is_none()
            && let Some(t0) = log.topics.first()
            && let Some(sig) = lookup_event_signature(&t0.to_hex()).await
        {
            log.decoded_name = Some(sig);
        }
    }

    // Decode calldata using verified Sourcify ABI first, falling back to OpenChain signature
    let mut decoded_input = None;
    if tx.input.len() >= 4 {
        if let Some(to_addr) = tx.to
            && let Some(c) = state.store.get_contract(to_addr).await.ok().flatten()
        {
            decoded_input = decode_calldata_with_abi(&tx.input, &c.abi_json);
        }
        if decoded_input.is_none()
            && let Some(sel) = tx.method_selector
            && let Some(sig) = lookup_function_signature(sel).await
        {
            decoded_input = decode_calldata_with_signature(&tx.input, &sig);
        }
    }

    let tab = q.tab.as_deref().unwrap_or("overview");
    let mut internal_txs = state
        .store
        .list_internal_txs(Some(hash), None, 1, INTERNAL_TXS_SHOWN)
        .await
        .unwrap_or_else(|_| PageResult::from_all(Vec::new(), 1, INTERNAL_TXS_SHOWN));

    let store = state.store.as_ref();
    let mut execution = ExecutionView::default();
    let explain_failure = tx.failed() && tab == "overview";
    if tab == "traces" || (tab == "internaltx" && internal_txs.items.is_empty()) || explain_failure
    {
        let trace = state.client.debug_trace_transaction(hash).await;
        if let Ok(trace) = &trace {
            if internal_txs.items.is_empty() {
                let flat = flatten_call_trace(trace, tx.block_number, tx.hash, tx.timestamp);
                if !flat.is_empty() {
                    // Only kept for an indexed block, so that a reorg deletes it again.
                    if store.get_tx(hash).await.is_ok_and(|t| t.is_some()) {
                        let _ = store.insert_internal_txs(flat.clone()).await;
                    }
                    internal_txs = PageResult::from_all(flat, 1, INTERNAL_TXS_SHOWN);
                }
            }
            if tab == "traces" {
                execution.functions = Functions::resolve(store, trace).await;
            }
            if explain_failure {
                execution.failure = Failure::find(store, trace).await;
            }
        }
        execution.trace = Some(trace.map_err(|e| e.to_string()));
    }
    if tab == "state" {
        let diff = state.client.debug_state_diff(hash).await;
        execution.state_diff = Some(diff.map_err(|e| e.to_string()));
    }

    let block_meta = find_block(&state.client, state.store.as_ref(), tx.block_number)
        .await
        .ok()
        .flatten();
    let units = if matches!(tab, "state" | "overview") {
        token_units(&state.client, &tx.token_transfers).await
    } else {
        TokenUnits::new()
    };
    let balance_changes = compute_balance_changes(
        &tx,
        block_meta.as_ref().map(|b| b.miner),
        block_meta.as_ref().and_then(|b| b.base_fee_per_gas),
        execution
            .state_diff
            .as_ref()
            .and_then(|d| d.as_deref().ok()),
        &units,
    );

    pages::tx_detail_page(
        &stats,
        &tx,
        tab,
        decoded_input.as_ref(),
        &balance_changes,
        &units,
        &internal_txs,
        &execution,
    )
    .into_response()
}

/// Units that are read for one page.
const MAX_UNITS: usize = 128;

/// Symbols and decimals of the ERC-20 tokens in `transfers`, from the token contracts at the block
/// of each transfer. A token that does not say its decimals there is left out.
async fn token_units(client: &EthrexClient, transfers: &[TokenTransfer]) -> TokenUnits {
    let wanted: BTreeSet<(Address, u64)> = transfers
        .iter()
        .filter(|t| t.standard == TokenStandard::Erc20)
        .map(|t| (t.token_address, t.block_number))
        .collect();
    let lookups = wanted.into_iter().take(MAX_UNITS);
    let lookups = lookups.map(|(token, number)| async move {
        let then = token_unit(client, token, &format!("0x{number:x}")).await;
        let unit = match then {
            Ok(unit) => unit?,
            // Nodes drop old state. The units of today are most likely the same, and are marked.
            Err(_) => TokenUnit {
                current: true,
                ..token_unit(client, token, "latest").await.ok()??
            },
        };
        Some(((token, number), unit))
    });
    futures::future::join_all(lookups)
        .await
        .into_iter()
        .flatten()
        .collect()
}

/// The units of a token at a block, `None` if the contract does not have any. An error if the
/// node could not run the call.
async fn token_unit(
    client: &EthrexClient,
    token: Address,
    block: &str,
) -> Result<Option<TokenUnit>, RpcError> {
    let read = |selector: &str| {
        let call = json!({ "to": token.to_hex_lower(), "data": selector });
        client.eth_call_obj(call, block)
    };
    let (decimals, symbol) = tokio::join!(read("0x313ce567"), read("0x95d89b41"));
    let decimals = match decimals {
        Ok(answer) => decode_decimals(&answer),
        // Execution reverted.
        Err(RpcError::Rpc { code: 3, .. }) => None,
        Err(err) => return Err(err),
    };
    let symbol = symbol.ok().and_then(|b| decode_abi_string_or_bytes32(&b));
    Ok(decimals.map(|decimals| TokenUnit {
        symbol: symbol.unwrap_or_else(|| token.short()),
        decimals,
        current: false,
    }))
}

async fn address_detail(
    State(state): State<WebState>,
    Path(addr_str): Path<String>,
    Query(q): Query<PageParams>,
) -> Result<Response, Failed> {
    let stats = current_stats(&state).await;
    let Ok(addr) = addr_str.parse::<Address>() else {
        return Ok((
            StatusCode::NOT_FOUND,
            pages::not_found_page(&stats, &addr_str),
        )
            .into_response());
    };
    let (balance_res, nonce_res, code_res, ens_name) = tokio::join!(
        state.client.get_balance(addr),
        state.client.get_transaction_count(addr),
        state.client.get_code(addr),
        state.ens.reverse_resolve(&state.client, addr),
    );
    let balance = balance_res.ok();
    let nonce = nonce_res.ok();
    // Without the code it is not known whether this is a contract.
    let code = match code_res {
        Ok(code) => code,
        Err(err) => return Ok(unavailable(&stats, "This address", &err.into())),
    };
    let eip7702_delegate = parse_eip7702_delegation(&code);
    let is_contract = !code.is_empty() && eip7702_delegate.is_none();

    let (contract, proxy_impl_contract) = if let Some(delegate) = eip7702_delegate {
        let del_code = state.client.get_code(delegate).await.unwrap_or_default();
        let (del_contract, _) =
            resolve_contract_with_proxy(&state, stats.chain_id, delegate, &del_code).await;
        (None, del_contract)
    } else if is_contract {
        resolve_contract_with_proxy(&state, stats.chain_id, addr, &code).await
    } else {
        (None, None)
    };

    let page_num = q.p.unwrap_or(1);
    let txs = state.store.list_txs(None, Some(addr), page_num, 25).await?;
    let internal_txs = state
        .store
        .list_internal_txs(None, Some(addr), page_num, 25)
        .await?;
    let transfers = state
        .store
        .list_token_transfers(None, Some(addr), None, page_num, 25)
        .await?;
    let units = token_units(&state.client, &transfers.items).await;
    let tab = q.tab.as_deref().unwrap_or("txs");
    Ok(pages::address_page(
        &stats,
        addr,
        ens_name.as_deref(),
        eip7702_delegate,
        balance,
        nonce,
        is_contract,
        code.len(),
        contract.as_ref(),
        proxy_impl_contract.as_ref(),
        &txs,
        &internal_txs,
        &transfers,
        &units,
        tab,
    )
    .into_response())
}

async fn export_address_csv(
    State(state): State<WebState>,
    Path(addr_csv): Path<String>,
) -> Result<Response, Failed> {
    let addr_str = addr_csv.strip_suffix(".csv").unwrap_or(&addr_csv);
    let Ok(addr) = addr_str.parse::<Address>() else {
        return Ok((StatusCode::BAD_REQUEST, "invalid address").into_response());
    };
    let txs = state.store.list_txs(None, Some(addr), 1, 100).await?.items;
    let mut csv =
        String::from("Txhash,Blockno,DateTime_UTC,From,To,Value_ETH,TxnFee_ETH,Method,Status\n");
    for t in txs {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            t.hash,
            t.block_number,
            format_utc(t.timestamp),
            t.from,
            t.to.map(|a| a.to_checksum()).unwrap_or_default(),
            format_units_plain(t.value_wei, 18),
            format_units_plain(t.fee_wei(), 18),
            csv_field(&t.method_name),
            t.status_label()
        ));
    }
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/csv; charset=utf-8"),
            ),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_str(&format!(
                    "attachment; filename=\"{}.csv\"",
                    addr.to_checksum()
                ))
                .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
            ),
        ],
        csv,
    )
        .into_response())
}

async fn token_detail(
    State(state): State<WebState>,
    Path(addr_str): Path<String>,
    Query(q): Query<PageParams>,
) -> Result<Response, Failed> {
    let stats = current_stats(&state).await;
    let Ok(addr) = addr_str.parse::<Address>() else {
        return Ok((
            StatusCode::NOT_FOUND,
            pages::not_found_page(&stats, &addr_str),
        )
            .into_response());
    };
    let holder = q.a.as_deref().and_then(|s| s.parse::<Address>().ok());
    let info = enrich_token_metadata(&state.client, state.store.as_ref(), addr).await;
    let holder_balance = if let Some(h) = holder {
        fetch_erc20_balance(&state.client, addr, h).await
    } else {
        None
    };
    let transfers = state
        .store
        .list_token_transfers(Some(addr), holder, None, q.p.unwrap_or(1), 25)
        .await?;
    let holders = state
        .store
        .list_token_holders(addr, 50)
        .await
        .map_err(|err| format!("{err:#}"));
    let units = token_units(&state.client, &transfers.items).await;
    let tab = q.tab.as_deref().unwrap_or("transfers");
    Ok(pages::token_page(
        &stats,
        addr,
        info.as_ref(),
        holder,
        holder_balance.as_deref(),
        &transfers,
        &units,
        holders.as_deref(),
        tab,
    )
    .into_response())
}

async fn tokens_list(State(state): State<WebState>) -> Result<HtmlPage, Failed> {
    let stats = current_stats(&state).await;
    let tokens = state.store.list_tokens(100).await?;
    Ok(pages::tokens_list_page(&stats, &tokens))
}

async fn tokentxns_list(
    State(state): State<WebState>,
    Query(q): Query<PageParams>,
) -> Result<HtmlPage, Failed> {
    let stats = current_stats(&state).await;
    let page = state
        .store
        .list_token_transfers(None, None, None, q.p.unwrap_or(1), 25)
        .await?;
    let units = token_units(&state.client, &page.items).await;
    Ok(pages::tokentxns_page(&stats, &page, &units))
}

async fn beacon_status(State(state): State<WebState>) -> HtmlPage {
    let stats = current_stats(&state).await;
    let head = if let Some(beacon) = &state.beacon {
        beacon.fetch_head_header().await.ok()
    } else {
        None
    };
    pages::beacon_page(&stats, head.as_ref())
}

#[derive(Deserialize)]
struct SimQuery {
    tx: Option<String>,
}

async fn simulate_view(State(state): State<WebState>, Query(q): Query<SimQuery>) -> Response {
    let stats = current_stats(&state).await;
    let Some(asked) = q.tx else {
        return pages::simulate_page(&stats, None).into_response();
    };
    // Never falls back to another call than the one that was asked for.
    let found = match asked.parse::<H256>() {
        Ok(hash) => find_tx(&state.client, state.store.as_ref(), hash).await,
        Err(_) => Ok(TxLookup::Unknown),
    };
    match found {
        Ok(TxLookup::Mined(tx)) => pages::simulate_page(&stats, Some(&tx)).into_response(),
        Ok(TxLookup::Pending) => {
            let text = "No block includes this transaction yet, so it cannot be replayed.";
            pages::notice_page(&stats, "Pending Transaction", text).into_response()
        }
        Ok(TxLookup::Unknown) => {
            (StatusCode::NOT_FOUND, pages::not_found_page(&stats, &asked)).into_response()
        }
        Err(err) => unavailable(&stats, "This transaction", &err),
    }
}

async fn unit_converter(State(state): State<WebState>) -> HtmlPage {
    let stats = current_stats(&state).await;
    pages::unit_converter_page(&stats)
}

async fn gas_tracker(State(state): State<WebState>) -> HtmlPage {
    let stats = current_stats(&state).await;
    pages::gas_tracker_page(&stats)
}

async fn verify_contract(State(state): State<WebState>, Query(q): Query<PageParams>) -> HtmlPage {
    let stats = current_stats(&state).await;
    pages::verify_contract_page(&stats, q.a.as_deref())
}

async fn apis_docs(State(state): State<WebState>) -> HtmlPage {
    let stats = current_stats(&state).await;
    pages::apis_page(&stats)
}

#[derive(Deserialize)]
struct SearchParams {
    q: Option<String>,
}

async fn charts_page(State(state): State<WebState>) -> HtmlPage {
    let stats = current_stats(&state).await;
    let backend = state.store.backend_name();
    pages::charts_page(&stats, &backend)
}

async fn forked_blocks_list(State(state): State<WebState>) -> Result<HtmlPage, Failed> {
    let stats = current_stats(&state).await;
    let forked = state.store.list_forked_blocks(50).await?;
    Ok(pages::forked_blocks_page(&stats, &forked))
}

async fn blobs_explorer(State(state): State<WebState>) -> Result<HtmlPage, Failed> {
    let stats = current_stats(&state).await;
    let txs = state.store.list_txs(None, None, 1, 500).await?.items;
    let blob_txs: Vec<_> = txs
        .into_iter()
        .filter(|t| t.tx_type == 3 || !t.blob_versioned_hashes.is_empty())
        .collect();
    Ok(pages::blobs_page(&stats, &blob_txs))
}

async fn pending_txs_list(State(state): State<WebState>) -> Result<HtmlPage, Failed> {
    let stats = current_stats(&state).await;
    let raw = state.client.get_pending_transactions(50).await;
    let raw = raw.map_err(|err| anyhow::Error::new(err).context("the mempool of the node"))?;
    let items: Vec<pages::PendingTxView> = raw
        .into_iter()
        .filter_map(|t| {
            let input_bytes = ethrex_scan_client::decode_hex_bytes(&t.input);
            let (_, method_name) = decode_method_name(&input_bytes, t.to);
            let gas_price = t.gas_price.as_deref().or(t.max_fee_per_gas.as_deref());
            // Leaves out a transaction with malformed numbers.
            Some(pages::PendingTxView {
                hash: t.hash,
                from: t.from,
                to: t.to,
                value_wei: quantity(&t.value).ok()?,
                gas_price_wei: gas_price.map_or(Ok(0), quantity).ok()?,
                nonce: quantity_u64(&t.nonce).ok()?,
                tx_type: t.tx_type.as_deref().map_or(Ok(0), quantity_u64).ok()? as u8,
                method_name,
            })
        })
        .collect();
    Ok(pages::pending_txs_page(&stats, &items))
}

async fn token_approval_checker(
    State(state): State<WebState>,
    Query(q): Query<PageParams>,
) -> HtmlPage {
    let stats = current_stats(&state).await;
    pages::token_approval_checker_page(&stats, q.a.as_deref())
}

#[derive(Deserialize, Default)]
struct AdvancedFilterParams {
    address: Option<String>,
    from: Option<String>,
    to: Option<String>,
    method: Option<String>,
    tx_type: Option<String>,
    status: Option<String>,
    min_eth: Option<String>,
    max_eth: Option<String>,
    from_block: Option<String>,
    to_block: Option<String>,
    export: Option<String>,
}

async fn advanced_filter_view(
    State(state): State<WebState>,
    Query(q): Query<AdvancedFilterParams>,
) -> Result<Response, Failed> {
    let stats = current_stats(&state).await;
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
    let tx_type_filter = q
        .tx_type
        .as_deref()
        .and_then(|s| s.trim().parse::<u8>().ok());
    let min_eth = q
        .min_eth
        .as_deref()
        .and_then(|s| s.trim().parse::<f64>().ok());
    let max_eth = q
        .max_eth
        .as_deref()
        .and_then(|s| s.trim().parse::<f64>().ok());
    let from_blk = q
        .from_block
        .as_deref()
        .and_then(|s| s.trim().parse::<u64>().ok());
    let to_blk = q
        .to_block
        .as_deref()
        .and_then(|s| s.trim().parse::<u64>().ok());

    let raw = state.store.list_txs(None, addr_filter, 1, 500).await?.items;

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
            if let Some(tt) = tx_type_filter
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
            if let Some(min) = min_eth
                && eth_val < min
            {
                return false;
            }
            if let Some(max) = max_eth
                && eth_val > max
            {
                return false;
            }
            if let Some(fb) = from_blk
                && tx.block_number < fb
            {
                return false;
            }
            if let Some(tb) = to_blk
                && tx.block_number > tb
            {
                return false;
            }
            true
        })
        .take(100)
        .collect();

    if q.export.as_deref() == Some("csv") {
        let mut csv = String::from(
            "Txhash,Blockno,TimestampUTC,Type,Method,From,To,ValueETH,TxnFeeETH,Status\n",
        );
        for tx in &filtered {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{}\n",
                tx.hash.to_hex(),
                tx.block_number,
                format_utc(tx.timestamp),
                tx.tx_type,
                csv_field(&tx.method_name),
                tx.from.to_checksum(),
                tx.to.map(|a| a.to_checksum()).unwrap_or_default(),
                format_units_plain(tx.value_wei, 18),
                format_units_plain(tx.fee_wei(), 18),
                tx.status_label()
            ));
        }
        return Ok((
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("text/csv; charset=utf-8"),
                ),
                (
                    header::CONTENT_DISPOSITION,
                    HeaderValue::from_static(
                        "attachment; filename=\"ethrex-scan-filtered-txs.csv\"",
                    ),
                ),
            ],
            csv,
        )
            .into_response());
    }

    let filter_view = pages::FilterFormState {
        address: q.address.unwrap_or_default(),
        from: q.from.unwrap_or_default(),
        to: q.to.unwrap_or_default(),
        method: q.method.unwrap_or_default(),
        tx_type: q.tx_type.unwrap_or_default(),
        status: q.status.unwrap_or_default(),
        min_eth: q.min_eth.unwrap_or_default(),
        max_eth: q.max_eth.unwrap_or_default(),
        from_block: q.from_block.unwrap_or_default(),
        to_block: q.to_block.unwrap_or_default(),
    };
    Ok(pages::advanced_filter_page(&stats, &filter_view, &filtered).into_response())
}

async fn push_tx_view(State(state): State<WebState>) -> HtmlPage {
    let stats = current_stats(&state).await;
    pages::push_tx_page(&stats)
}

async fn opcode_tool_view(State(state): State<WebState>, Query(q): Query<PageParams>) -> HtmlPage {
    let stats = current_stats(&state).await;
    pages::opcode_tool_page(&stats, q.a.as_deref())
}

async fn search_redirect(
    State(state): State<WebState>,
    Query(params): Query<SearchParams>,
) -> Response {
    let raw = params.q.unwrap_or_default();
    let q = raw.trim();
    if q.is_empty() {
        return Redirect::to("/").into_response();
    }
    if q.parse::<u64>().is_ok() {
        return Redirect::to(&format!("/block/{q}")).into_response();
    }
    if let Ok(addr) = q.parse::<Address>() {
        return Redirect::to(&format!("/address/{}", addr.to_checksum())).into_response();
    }
    if let Ok(hash) = q.parse::<H256>() {
        if find_block_by_hash(&state.client, state.store.as_ref(), hash)
            .await
            .ok()
            .flatten()
            .is_some()
        {
            return Redirect::to(&format!("/block/{}", hash.to_hex())).into_response();
        }
        return Redirect::to(&format!("/tx/{}", hash.to_hex())).into_response();
    }
    // Live on-chain ENS resolution (e.g. vitalik.eth)
    if q.ends_with(".eth")
        && let Some(addr) = state.ens.resolve_name(&state.client, q).await
    {
        return Redirect::to(&format!("/address/{}", addr.to_checksum())).into_response();
    }
    let upper = q.to_uppercase();
    let known = [
        ("USDT", "0xdAC17F958D2ee523a2206206994597C13D831ec7"),
        ("USDC", "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"),
        ("WETH", "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"),
        ("DAI", "0x6B175474E89094C44Da98b954EedeAC495271d0F"),
        ("WBTC", "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599"),
        ("STETH", "0xae7ab96520DE3A18E5e111B5EaAb095312D7fE84"),
        ("LINK", "0x514910771AF9Ca656af840dff83E8264EcF986CA"),
        ("UNI", "0x1f9840a85d5aF5bf1D1762F925BDADdC4201F984"),
    ];
    for (sym, addr) in known {
        if upper == sym {
            return Redirect::to(&format!("/token/{addr}")).into_response();
        }
    }
    let stats = current_stats(&state).await;
    (StatusCode::NOT_FOUND, pages::not_found_page(&stats, q)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, routing::post};
    use serde_json::Value;

    /// A token with six decimals until block 20 and eighteen after. The node has no state before
    /// block 10, and the token does not exist before block 15.
    async fn node(Json(req): Json<Value>) -> Json<Value> {
        let block = req["params"][1].as_str().unwrap();
        let number = match block {
            "latest" => 100,
            hex => quantity_u64(hex).unwrap(),
        };
        let decimals = if number <= 20 { 6 } else { 18 };
        let answer = match req["params"][0]["data"].as_str().unwrap() {
            "0x313ce567" => format!("0x{decimals:064x}"),
            _ => format!("0x{:0<64}", hex::encode("TOK")),
        };
        Json(match number {
            ..10 => json!({ "id": req["id"], "error": { "code": -32000, "message": "no state" } }),
            10..15 => json!({ "id": req["id"], "result": "0x" }),
            _ => json!({ "id": req["id"], "result": answer }),
        })
    }

    #[tokio::test]
    async fn units_are_those_of_the_block_of_each_transfer() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let app = Router::new().route("/", post(node));
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let token = Address([7; 20]);
        let transfers: Vec<_> = [5, 12, 17, 30]
            .into_iter()
            .map(|block_number| TokenTransfer {
                standard: TokenStandard::Erc20,
                token_address: token,
                from: Address::ZERO,
                to: Address::ZERO,
                amount_hex: "0x1".to_string(),
                token_id_hex: None,
                block_number,
                tx_hash: H256::ZERO,
                log_index: 0,
                timestamp: 0,
            })
            .collect();
        let units = token_units(&EthrexClient::from_url_or_ipc(&url), &transfers).await;
        let shown = |block| units.get(&(token, block)).map(|u| (u.decimals, u.label()));
        assert_eq!(shown(5), Some((18, "TOK (current units)".to_string())));
        assert_eq!(shown(12), None);
        assert_eq!(shown(17), Some((6, "TOK".to_string())));
        assert_eq!(shown(30), Some((18, "TOK".to_string())));
    }
}
