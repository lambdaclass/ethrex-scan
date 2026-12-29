use anyhow::{Context, Result, ensure};
use ethrex_scan_client::EthrexClient;
use ethrex_scan_indexer::{fetch_block_from_node, flatten_call_trace};
use ethrex_scan_primitives::{Address, AddressLabelRecord, ContractInfo, ContractSourceFile};
use ethrex_scan_storage::ExplorerStore;
use ethrex_scan_verifier::{SourcifyClient, compute_normalized_code_hash, detect_proxy};
use futures::stream::{self, StreamExt};
use serde::Deserialize;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use tracing::{info, warn};

/// Curated top Ethereum Mainnet contracts for instant 1-command local verification cache warm-up.
pub const TOP_MAINNET_CONTRACTS: &[&str] = &[
    "0xdAC17F958D2ee523a2206206994597C13D831ec7", // USDT
    "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", // USDC (Proxy)
    "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2", // WETH
    "0x6B175474E89094C44Da98b954EedeAC495271d0F", // DAI
    "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599", // WBTC
    "0xae7ab96520DE3A18E5e111B5EaAb095312D7fE84", // Lido stETH
    "0x7f39C581F595B53c5cb19bD0b3f8dA6c935E2Ca0", // Lido wstETH
    "0x514910771AF9Ca656af840dff83E8264EcF986CA", // LINK
    "0x1f9840a85d5aF5bf1D1762F925BDADdC4201F984", // UNI
    "0x3fC91A3afd70395Cd496C647d5a6CC9D4B2b7FAD", // Uniswap Universal Router
    "0x68b3465833fb72A70ecDF485E0e4C7bD8665Fc45", // Uniswap V3 Router 2
    "0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D", // Uniswap V2 Router 2
    "0x87870Bca3F3fD6335C3F4ce8392D69350B4fA4E2", // Aave Pool V3
    "0x000000000022D473030F116dDEE9F6B43aC78BA3", // Uniswap Permit2
    "0x00000000000C2E074eC69A0dFb2997BA6C7d2e1e", // ENS Registry
    "0x00000000219ab540356cBB839Cbe05303d7705Fa", // Beacon Deposit Contract
];

#[derive(Debug, Clone)]
pub struct BackfillOptions {
    pub from_block: u64,
    pub to_block: u64,
    pub concurrency: usize,
    pub trace_internal: bool,
}

#[derive(Debug, Clone, Default)]
pub struct BackfillReport {
    pub blocks_indexed: u64,
    pub txs_indexed: u64,
    pub internal_txs_indexed: u64,
    pub errors: u64,
    pub elapsed_secs: f64,
}

/// Runs parallel historical block ingestion from `ethrex` into `ExplorerStore`
/// (ClickHouse + Postgres + Memory).
pub async fn run_backfill(
    client: Arc<EthrexClient>,
    store: Arc<dyn ExplorerStore>,
    opts: BackfillOptions,
) -> Result<BackfillReport> {
    if opts.from_block > opts.to_block {
        anyhow::bail!(
            "from_block ({}) must be <= to_block ({})",
            opts.from_block,
            opts.to_block
        );
    }

    ensure!(
        store.ledger_tail(1).await?.is_some(),
        "a backfill needs --clickhouse-url, because nothing else keeps the blocks"
    );
    // Blocks are written in any order, so none may be replaced by a reorg.
    let finalized = client
        .block_number_by_tag("finalized")
        .await?
        .context("the node does not report a finalized block")?;
    ensure!(
        opts.to_block <= finalized,
        "to_block ({}) must not be after the finalized block ({finalized})",
        opts.to_block
    );

    let total_blocks = opts.to_block - opts.from_block + 1;
    let concurrency = opts.concurrency.max(1);
    let started = Instant::now();

    info!(
        "Starting parallel backfill: blocks {}..={} ({total_blocks} blocks, concurrency={concurrency}, trace_internal={})",
        opts.from_block, opts.to_block, opts.trace_internal
    );

    let blocks_done = Arc::new(AtomicU64::new(0));
    let txs_done = Arc::new(AtomicU64::new(0));
    let internal_done = Arc::new(AtomicU64::new(0));
    let errors = Arc::new(AtomicU64::new(0));

    let trace_internal = opts.trace_internal;

    stream::iter(opts.from_block..=opts.to_block)
        .map(|num| {
            let client = client.clone();
            let store = store.clone();
            let blocks_done = blocks_done.clone();
            let txs_done = txs_done.clone();
            let internal_done = internal_done.clone();
            let errors = errors.clone();
            async move {
                match fetch_and_store_single_block(&client, &*store, num, trace_internal).await {
                    Ok((tx_count, it_count)) => {
                        let done = blocks_done.fetch_add(1, Ordering::Relaxed) + 1;
                        let total_txs = txs_done.fetch_add(tx_count, Ordering::Relaxed) + tx_count;
                        internal_done.fetch_add(it_count, Ordering::Relaxed);
                        if done == total_blocks || done.is_multiple_of(25) {
                            let secs = started.elapsed().as_secs_f64().max(0.001);
                            let bps = done as f64 / secs;
                            let tps = total_txs as f64 / secs;
                            let remaining = total_blocks.saturating_sub(done);
                            let eta_secs = if bps > 0.0 {
                                remaining as f64 / bps
                            } else {
                                0.0
                            };
                            info!(
                                "Backfill progress: {done}/{total_blocks} blocks ({:.1} blk/s, {:.1} tx/s, ETA {:.0}s)",
                                bps, tps, eta_secs
                            );
                        }
                    }
                    Err(err) => {
                        errors.fetch_add(1, Ordering::Relaxed);
                        warn!("Backfill error at block #{num}: {err}");
                    }
                }
            }
        })
        .buffer_unordered(concurrency)
        .collect::<Vec<()>>()
        .await;

    let report = BackfillReport {
        blocks_indexed: blocks_done.load(Ordering::Relaxed),
        txs_indexed: txs_done.load(Ordering::Relaxed),
        internal_txs_indexed: internal_done.load(Ordering::Relaxed),
        errors: errors.load(Ordering::Relaxed),
        elapsed_secs: started.elapsed().as_secs_f64(),
    };
    info!(
        "Backfill finished: {} blocks, {} txs, {} internal txs, {} errors in {:.2}s",
        report.blocks_indexed,
        report.txs_indexed,
        report.internal_txs_indexed,
        report.errors,
        report.elapsed_secs
    );
    Ok(report)
}

async fn fetch_and_store_single_block(
    client: &EthrexClient,
    store: &dyn ExplorerStore,
    number: u64,
    trace_internal: bool,
) -> Result<(u64, u64)> {
    let (block, txs) = fetch_block_from_node(client, number)
        .await?
        .with_context(|| format!("block #{number} not found"))?;
    let tx_count = txs.len() as u64;

    let mut internal_count = 0u64;
    if trace_internal {
        let mut all_internal = Vec::new();
        for tx in &txs {
            if tx.to.is_some() && !tx.input.is_empty() {
                let trace = client
                    .debug_trace_transaction(tx.hash)
                    .await
                    .with_context(|| format!("tracing {}", tx.hash))?;
                let flat = flatten_call_trace(&trace, tx.block_number, tx.hash, tx.timestamp);
                all_internal.extend(flat);
            }
        }
        if !all_internal.is_empty() {
            internal_count = all_internal.len() as u64;
            store.insert_internal_txs(all_internal).await?;
        }
    }

    store.insert_block_with_txs(block, txs).await?;
    Ok((tx_count, internal_count))
}

#[derive(Debug, Clone, Default)]
pub struct ImportContractsReport {
    pub imported: u64,
    pub proxies_resolved: u64,
    pub skipped_or_failed: u64,
}

#[derive(Debug, Deserialize)]
struct JsonlContractRecord {
    address: String,
    #[serde(alias = "contract_name")]
    name: String,
    #[serde(default = "default_compiler")]
    compiler_version: String,
    #[serde(default)]
    evm_version: Option<String>,
    #[serde(default)]
    optimizer_enabled: bool,
    #[serde(default = "default_runs")]
    optimizer_runs: u32,
    #[serde(default)]
    abi: Option<serde_json::Value>,
    #[serde(default)]
    abi_json: Option<String>,
    #[serde(default)]
    source_code: Option<String>,
    #[serde(default)]
    source_files: Vec<ContractSourceFile>,
    #[serde(default = "default_match_type")]
    match_type: String,
    #[serde(default)]
    proxy_type: Option<String>,
    #[serde(default, alias = "implementation_addr")]
    proxy_implementation: Option<String>,
}

fn default_compiler() -> String {
    "unknown".to_string()
}

fn default_runs() -> u32 {
    200
}

fn default_match_type() -> String {
    "partial".to_string()
}

/// Parses a single Verifier Alliance / Sourcify JSONL line into a `ContractInfo`.
pub fn parse_contract_jsonl_line(line: &str) -> Result<ContractInfo> {
    let rec: JsonlContractRecord = serde_json::from_str(line)?;
    let address: Address = rec
        .address
        .parse()
        .with_context(|| format!("invalid contract address {}", rec.address))?;
    let abi_json = if let Some(s) = rec.abi_json {
        s
    } else if let Some(v) = rec.abi {
        serde_json::to_string(&v)?
    } else {
        "[]".to_string()
    };
    let source_code = rec.source_code.unwrap_or_else(|| {
        rec.source_files
            .first()
            .map(|f| f.content.clone())
            .unwrap_or_default()
    });
    let proxy_implementation = rec
        .proxy_implementation
        .as_deref()
        .and_then(|s| s.parse::<Address>().ok());

    Ok(ContractInfo {
        address,
        code_hash: None,
        name: rec.name,
        compiler_version: rec.compiler_version,
        evm_version: rec.evm_version,
        optimizer_enabled: rec.optimizer_enabled,
        optimizer_runs: rec.optimizer_runs,
        abi_json,
        source_code,
        source_files: rec.source_files,
        match_type: rec.match_type,
        verified: true,
        proxy_type: rec.proxy_type,
        proxy_implementation,
    })
}

/// Bulk-imports verified contracts from a JSONL file (e.g. converted Verifier Alliance v2 Parquet export)
/// directly into `ExplorerStore` (PostgreSQL `verified_contracts`).
pub async fn import_contracts_from_jsonl(
    path: &Path,
    store: &dyn ExplorerStore,
) -> Result<ImportContractsReport> {
    let content = tokio::fs::read_to_string(path)
        .await
        .with_context(|| format!("failed reading {}", path.display()))?;
    let mut report = ImportContractsReport::default();

    for (line_no, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match parse_contract_jsonl_line(trimmed) {
            Ok(info) => {
                if let Err(err) = store.upsert_contract(info).await {
                    warn!("Line {}: store upsert failed: {err}", line_no + 1);
                    report.skipped_or_failed += 1;
                } else {
                    report.imported += 1;
                }
            }
            Err(err) => {
                warn!("Line {}: parse error: {err}", line_no + 1);
                report.skipped_or_failed += 1;
            }
        }
    }
    Ok(report)
}

/// Fetches verified contracts concurrently from Sourcify v2, runs on-chain proxy detection via `ethrex`,
/// fetches proxy implementation contracts as well, and persists everything into `ExplorerStore`.
pub async fn import_contracts_from_sourcify(
    client: Arc<EthrexClient>,
    sourcify: Arc<SourcifyClient>,
    store: Arc<dyn ExplorerStore>,
    chain_id: u64,
    addresses: Vec<Address>,
    concurrency: usize,
) -> Result<ImportContractsReport> {
    let imported = Arc::new(AtomicU64::new(0));
    let proxies = Arc::new(AtomicU64::new(0));
    let failed = Arc::new(AtomicU64::new(0));

    info!(
        "Importing {} verified contracts from Sourcify v2 (chain_id={chain_id}, concurrency={})",
        addresses.len(),
        concurrency.max(1)
    );

    stream::iter(addresses)
        .map(|addr| {
            let client = client.clone();
            let sourcify = sourcify.clone();
            let store = store.clone();
            let imported = imported.clone();
            let proxies = proxies.clone();
            let failed = failed.clone();
            async move {
                let Some(mut info) = sourcify.fetch_verified_contract(chain_id, addr).await else {
                    failed.fetch_add(1, Ordering::Relaxed);
                    return;
                };
                let bytecode = client.get_code(addr).await.unwrap_or_default();
                if !bytecode.is_empty() {
                    info.code_hash = Some(compute_normalized_code_hash(&bytecode));
                }
                if let Some(proxy) = detect_proxy(&client, addr, &bytecode).await {
                    info.proxy_type = Some(proxy.proxy_type);
                    info.proxy_implementation = Some(proxy.implementation);
                    proxies.fetch_add(1, Ordering::Relaxed);
                    if let Some(impl_info) = sourcify
                        .fetch_verified_contract(chain_id, proxy.implementation)
                        .await
                    {
                        let _ = store.upsert_contract(impl_info).await;
                        imported.fetch_add(1, Ordering::Relaxed);
                    }
                }
                if store.upsert_contract(info).await.is_ok() {
                    imported.fetch_add(1, Ordering::Relaxed);
                } else {
                    failed.fetch_add(1, Ordering::Relaxed);
                }
            }
        })
        .buffer_unordered(concurrency.max(1))
        .collect::<Vec<()>>()
        .await;

    Ok(ImportContractsReport {
        imported: imported.load(Ordering::Relaxed),
        proxies_resolved: proxies.load(Ordering::Relaxed),
        skipped_or_failed: failed.load(Ordering::Relaxed),
    })
}

#[derive(Debug, Clone, Default)]
pub struct ImportLabelsReport {
    pub imported: u64,
    pub skipped: u64,
}

#[derive(Debug, Deserialize)]
struct LabelInputRecord {
    address: String,
    #[serde(alias = "name")]
    name_tag: String,
    #[serde(default = "default_category")]
    category: String,
    #[serde(default)]
    is_warning: bool,
    #[serde(default = "default_source")]
    source: String,
}

fn default_category() -> String {
    "general".to_string()
}

fn default_source() -> String {
    "community".to_string()
}

/// Parses a JSON array or JSONL document of community address labels / phishing warnings.
pub fn parse_labels_text(content: &str) -> Vec<AddressLabelRecord> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let raw: Vec<LabelInputRecord> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else {
        trimmed
            .lines()
            .filter_map(|line| {
                let l = line.trim();
                if l.is_empty() {
                    None
                } else {
                    serde_json::from_str::<LabelInputRecord>(l).ok()
                }
            })
            .collect()
    };

    raw.into_iter()
        .filter_map(|r| {
            let address = r.address.parse::<Address>().ok()?;
            Some(AddressLabelRecord {
                address,
                name_tag: r.name_tag,
                category: r.category,
                is_warning: r.is_warning,
                source: r.source,
            })
        })
        .collect()
}

/// Imports open community labels or ScamSniffer phishing lists into PostgreSQL `address_labels`.
pub async fn import_labels_from_file(
    path: &Path,
    store: &dyn ExplorerStore,
) -> Result<ImportLabelsReport> {
    let content = tokio::fs::read_to_string(path)
        .await
        .with_context(|| format!("failed reading {}", path.display()))?;
    let records = parse_labels_text(&content);
    let mut report = ImportLabelsReport::default();
    for rec in records {
        if store.upsert_address_label(rec).await.is_ok() {
            report.imported += 1;
        } else {
            report.skipped += 1;
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_verifier_alliance_jsonl_contract() {
        let line = r#"{"address":"0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2","contract_name":"WETH9","compiler_version":"v0.4.18+commit.9cf6e910","abi":[{"name":"deposit","type":"function","inputs":[],"outputs":[]}],"source_code":"contract WETH9 {}","match_type":"exact_match"}"#;
        let info = parse_contract_jsonl_line(line).unwrap();
        assert_eq!(info.name, "WETH9");
        assert_eq!(info.match_type, "exact_match");
        assert!(info.abi_json.contains("deposit"));
        assert_eq!(
            info.address.to_checksum(),
            "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"
        );
    }

    #[test]
    fn parses_community_labels_json_and_jsonl() {
        let json_arr = r#"[
            {"address":"0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045","name_tag":"vitalik.eth","category":"ens","is_warning":false,"source":"ens"},
            {"address":"0x098B716B8Aaf21512996dC57EB0615e2383E2f96","name":"Ronin Exploiter","category":"exploit","is_warning":true,"source":"scamsniffer"}
        ]"#;
        let parsed = parse_labels_text(json_arr);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name_tag, "vitalik.eth");
        assert!(parsed[1].is_warning);

        let jsonl = r#"{"address":"0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48","name_tag":"Circle USDC","category":"token"}"#;
        let parsed_l = parse_labels_text(jsonl);
        assert_eq!(parsed_l.len(), 1);
        assert_eq!(parsed_l[0].source, "community");
    }
}
