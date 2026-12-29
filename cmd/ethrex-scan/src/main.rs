use anyhow::{Context, Result};
use axum::Router;
use clap::{Parser, Subcommand};
use ethrex_scan_api::ApiState;
use ethrex_scan_backfill::{
    BackfillOptions, TOP_MAINNET_CONTRACTS, import_contracts_from_jsonl,
    import_contracts_from_sourcify, import_labels_from_file, run_backfill,
};
use ethrex_scan_client::{EthlambdaClient, EthrexClient, redacted_url};
use ethrex_scan_indexer::{Indexer, IndexerConfig};
use ethrex_scan_primitives::{Address, LiveEvent, set_chain_id, set_external_lookups};
use ethrex_scan_storage::{
    ExplorerStore, clickhouse::ClickHouseStore, hybrid::HybridStore, postgres::PostgresStore,
};
use ethrex_scan_verifier::{EnsResolver, SourcifyClient};
use ethrex_scan_web::WebState;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(
    name = "ethrex-scan",
    about = "Ultra-fast open-source Ethereum block explorer powered by ethrex + ethlambda"
)]
struct Args {
    /// Address and port to bind the HTTP server to
    #[arg(long, env = "ETHREX_SCAN_BIND", default_value = "0.0.0.0:3000")]
    bind: SocketAddr,

    /// ethrex execution client JSON-RPC HTTP URL or Unix IPC socket path
    #[arg(
        long,
        global = true,
        env = "ETHREX_RPC_URL",
        default_value = "http://127.0.0.1:8545"
    )]
    ethrex_rpc: String,

    /// ethlambda consensus client Beacon API URL (e.g. http://127.0.0.1:5052)
    #[arg(
        long,
        global = true,
        env = "ETHLAMBDA_BEACON_URL",
        default_value = "http://127.0.0.1:5052"
    )]
    ethlambda_beacon: String,

    /// Optional PostgreSQL URL (e.g. postgres://ethrex_scan:ethrex_scan_dev@127.0.0.1:5432/ethrex_scan)
    #[arg(long, global = true, env = "DATABASE_URL")]
    postgres_url: Option<String>,

    /// Optional ClickHouse HTTP URL (e.g. http://127.0.0.1:8123) for durable Mainnet storage
    #[arg(long, global = true, env = "CLICKHOUSE_URL")]
    clickhouse_url: Option<String>,

    /// ClickHouse database name
    #[arg(
        long,
        global = true,
        env = "CLICKHOUSE_DB",
        default_value = "ethrex_scan"
    )]
    clickhouse_db: String,

    /// Contact only the configured nodes: no Sourcify, OpenChain, price feed or web fonts.
    /// A browser wallet still uses its own provider
    #[arg(
        long,
        global = true,
        env = "ETHREX_SCAN_OFFLINE",
        default_value_t = false
    )]
    offline: bool,

    /// Number of recent blocks to backfill immediately on startup
    #[arg(long, env = "INITIAL_BACKFILL_BLOCKS", default_value_t = 20)]
    backfill_blocks: u64,

    /// Polling interval in milliseconds for new head blocks from ethrex
    #[arg(long, env = "POLL_INTERVAL_MS", default_value_t = 1500)]
    poll_interval_ms: u64,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Extend the ClickHouse ledger to older blocks. Can run beside the explorer
    Backfill {
        /// The oldest block to index. Blocks are added from the first one of the ledger down
        #[arg(long)]
        from_block: u64,
        /// Number of concurrent block fetch/index workers
        #[arg(long, default_value_t = 12)]
        concurrency: usize,
        /// Also call `debug_traceTransaction` to extract and persist internal transactions
        #[arg(long, default_value_t = false)]
        trace_internal: bool,
    },
    /// Bulk-import verified smart contracts into PostgreSQL from Verifier Alliance JSONL or Sourcify v2
    ImportContracts {
        /// Path to a Verifier Alliance / Sourcify JSONL export file
        #[arg(long)]
        jsonl: Option<PathBuf>,
        /// Comma-separated contract addresses to fetch live from Sourcify v2 + proxy detection
        #[arg(long)]
        addresses: Option<String>,
        /// Import the curated Top Ethereum Mainnet contracts (USDT, USDC, WETH, Uniswap, Aave, Lido, etc.)
        #[arg(long, default_value_t = false)]
        top_mainnet: bool,
        /// EVM chain ID for Sourcify v2 lookups
        #[arg(long, default_value_t = 1)]
        chain_id: u64,
        /// Concurrent Sourcify fetch workers
        #[arg(long, default_value_t = 6)]
        concurrency: usize,
    },
    /// Bulk-import community address labels & ScamSniffer security warnings (JSON or JSONL) into PostgreSQL
    ImportLabels {
        /// Path to JSON array or JSONL labels file
        #[arg(long)]
        file: PathBuf,
    },
}

async fn build_store(args: &Args) -> Result<Arc<HybridStore>> {
    let pg_store = if let Some(pg_url) = args
        .postgres_url
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        info!("Connecting to PostgreSQL metadata store...");
        Some(PostgresStore::connect(pg_url).await?)
    } else {
        None
    };

    let ch_store = if let Some(ch_url) = args
        .clickhouse_url
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        info!(
            "Enabling ClickHouse ledger backend ({})",
            redacted_url(ch_url)
        );
        let ch = ClickHouseStore::new(ch_url.to_string(), args.clickhouse_db.clone());
        ch.init_schema().await.context("setting up ClickHouse")?;
        Some(ch)
    } else {
        None
    };

    let hybrid = Arc::new(HybridStore::new(pg_store, ch_store));
    info!("Active storage backend: {}", hybrid.backend_summary());
    Ok(hybrid)
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = Args::parse();
    set_external_lookups(!args.offline);
    let client = Arc::new(EthrexClient::from_url_or_ipc(&args.ethrex_rpc));
    let hybrid = build_store(&args).await?;
    let store: Arc<dyn ExplorerStore> = hybrid.clone();

    let _lock = match &args.command {
        None => lock_ledger(&hybrid, "explorer").await?,
        Some(Command::Backfill { .. }) => lock_ledger(&hybrid, "backfill").await?,
        Some(_) => None,
    };
    if let Some(cmd) = args.command {
        return run_subcommand(cmd, client, store).await;
    }
    if hybrid.clickhouse().is_some() {
        store.check_ledger().await.context("checking the ledger")?;
    }

    let node = client.endpoint_label();
    let beacon_label = match args.ethlambda_beacon.trim() {
        "" => "none".to_string(),
        url => redacted_url(url),
    };
    let beacon = if args.ethlambda_beacon.trim().is_empty() {
        None
    } else {
        Some(Arc::new(EthlambdaClient::new(
            args.ethlambda_beacon.clone(),
        )))
    };

    let (live_tx, _) = broadcast::channel::<LiveEvent>(128);

    let indexer = Arc::new(Indexer::new(
        client.clone(),
        beacon.clone(),
        store.clone(),
        live_tx.clone(),
        IndexerConfig {
            initial_backfill_blocks: args.backfill_blocks,
            poll_interval: Duration::from_millis(args.poll_interval_ms),
            concurrency: 8,
        },
    ));
    tokio::spawn(indexer.run());

    let sourcify = Arc::new(SourcifyClient::new());
    let ens = Arc::new(EnsResolver::new());

    let web_router = ethrex_scan_web::router(WebState {
        store: store.clone(),
        client: client.clone(),
        beacon: beacon.clone(),
        sourcify: sourcify.clone(),
        ens,
    });
    let api_router = ethrex_scan_api::router(ApiState {
        store,
        client,
        sourcify,
        live_tx,
    });

    let app = Router::new()
        .merge(web_router)
        .merge(api_router)
        .layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());

    info!(
        "ethrex-scan listening on http://{} (EL: ethrex @ {}, CL: ethlambda @ {})",
        args.bind, node, beacon_label
    );
    let listener = tokio::net::TcpListener::bind(args.bind).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

/// Makes sure that only one process on this machine writes to one end of a ledger: the explorer
/// adds blocks at the top, a backfill at the bottom. The lock is held until the result is dropped
/// or the process ends.
async fn lock_ledger(store: &HybridStore, end: &str) -> Result<Option<LedgerLock>> {
    let Some(ledger) = store.clickhouse() else {
        return Ok(None);
    };
    let name = format!("ethrex-scan-{end}-{}", ledger.ledger_id().await?);
    let lock = take_lock(&name).context("another ethrex-scan is writing to this ledger")?;
    Ok(Some(lock))
}

/// A socket name that the kernel gives to one process at a time. Unlike a file, it does not
/// depend on a directory that processes may not share, such as `TMPDIR`.
#[cfg(target_os = "linux")]
type LedgerLock = std::os::unix::net::UnixListener;

#[cfg(target_os = "linux")]
fn take_lock(name: &str) -> std::io::Result<LedgerLock> {
    use std::os::linux::net::SocketAddrExt;
    let address = std::os::unix::net::SocketAddr::from_abstract_name(name)?;
    LedgerLock::bind_addr(&address)
}

#[cfg(not(target_os = "linux"))]
type LedgerLock = std::fs::File;

#[cfg(not(target_os = "linux"))]
fn take_lock(name: &str) -> std::io::Result<LedgerLock> {
    let file = std::fs::File::create(std::path::Path::new("/tmp").join(name))?;
    file.try_lock()?;
    Ok(file)
}

async fn run_subcommand(
    cmd: Command,
    client: Arc<EthrexClient>,
    store: Arc<dyn ExplorerStore>,
) -> Result<()> {
    match cmd {
        Command::Backfill {
            from_block,
            concurrency,
            trace_internal,
        } => {
            set_chain_id(client.chain_id().await?);
            let report = run_backfill(
                client,
                store,
                BackfillOptions {
                    from_block,
                    concurrency,
                    trace_internal,
                },
            )
            .await?;
            println!(
                "Backfill complete: {} blocks, {} txs, {} internal txs in {:.2}s",
                report.blocks_indexed,
                report.txs_indexed,
                report.internal_txs_indexed,
                report.elapsed_secs
            );
            Ok(())
        }
        Command::ImportContracts {
            jsonl,
            addresses,
            top_mainnet,
            chain_id,
            concurrency,
        } => {
            let mut total_imported = 0u64;
            let mut total_proxies = 0u64;
            let mut total_failed = 0u64;

            if let Some(path) = jsonl {
                let rep = import_contracts_from_jsonl(&path, &*store).await?;
                total_imported += rep.imported;
                total_failed += rep.skipped_or_failed;
            }

            let mut addrs: Vec<Address> = Vec::new();
            if top_mainnet {
                for s in TOP_MAINNET_CONTRACTS {
                    if let Ok(a) = s.parse::<Address>() {
                        addrs.push(a);
                    }
                }
            }
            if let Some(list) = addresses {
                for part in list.split(',') {
                    let trimmed = part.trim();
                    if let Ok(a) = trimmed.parse::<Address>()
                        && !addrs.contains(&a)
                    {
                        addrs.push(a);
                    }
                }
            }

            if !addrs.is_empty() {
                let sourcify = Arc::new(SourcifyClient::new());
                let rep = import_contracts_from_sourcify(
                    client,
                    sourcify,
                    store,
                    chain_id,
                    addrs,
                    concurrency,
                )
                .await?;
                total_imported += rep.imported;
                total_proxies += rep.proxies_resolved;
                total_failed += rep.skipped_or_failed;
            }

            println!(
                "Contract import complete: {total_imported} imported, {total_proxies} proxies resolved, {total_failed} skipped/failed"
            );
            Ok(())
        }
        Command::ImportLabels { file } => {
            let rep = import_labels_from_file(&file, &*store).await?;
            println!(
                "Label import complete: {} imported, {} skipped",
                rep.imported, rep.skipped
            );
            Ok(())
        }
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("Shutting down ethrex-scan...");
}
