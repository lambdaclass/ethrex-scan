use anyhow::Result;
use axum::Router;
use clap::Parser;
use ethrex_scan_api::ApiState;
use ethrex_scan_client::{EthlambdaClient, EthrexClient};
use ethrex_scan_indexer::{Indexer, IndexerConfig};
use ethrex_scan_primitives::LiveEvent;
use ethrex_scan_storage::{
    ExplorerStore, clickhouse::ClickHouseStore, hybrid::HybridStore, postgres::PostgresStore,
};
use ethrex_scan_verifier::{EnsResolver, SourcifyClient};
use ethrex_scan_web::WebState;
use std::net::SocketAddr;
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
    about = "Ultra-fast open-source Ethereum block explorer powered by ethrex"
)]
struct Args {
    /// Address and port to bind the HTTP server to
    #[arg(long, env = "ETHREX_SCAN_BIND", default_value = "0.0.0.0:3000")]
    bind: SocketAddr,

    /// ethrex execution client JSON-RPC HTTP URL or Unix IPC socket path
    #[arg(long, env = "ETHREX_RPC_URL", default_value = "http://127.0.0.1:8545")]
    ethrex_rpc: String,

    /// ethlambda consensus client Beacon API URL (e.g. http://127.0.0.1:5052)
    #[arg(
        long,
        env = "ETHLAMBDA_BEACON_URL",
        default_value = "http://127.0.0.1:5052"
    )]
    ethlambda_beacon: String,

    /// Optional PostgreSQL URL (e.g. postgres://ethrex_scan:ethrex_scan_dev@127.0.0.1:5432/ethrex_scan)
    #[arg(long, env = "DATABASE_URL")]
    postgres_url: Option<String>,

    /// Optional ClickHouse HTTP URL (e.g. http://127.0.0.1:8123) for durable Mainnet storage
    #[arg(long, env = "CLICKHOUSE_URL")]
    clickhouse_url: Option<String>,

    /// ClickHouse database name
    #[arg(long, env = "CLICKHOUSE_DB", default_value = "ethrex_scan")]
    clickhouse_db: String,

    /// Number of recent blocks to backfill immediately on startup
    #[arg(long, env = "INITIAL_BACKFILL_BLOCKS", default_value_t = 20)]
    backfill_blocks: u64,

    /// Polling interval in milliseconds for new head blocks from ethrex
    #[arg(long, env = "POLL_INTERVAL_MS", default_value_t = 1500)]
    poll_interval_ms: u64,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = Args::parse();
    let client = Arc::new(EthrexClient::from_url_or_ipc(&args.ethrex_rpc));
    let beacon = if args.ethlambda_beacon.trim().is_empty() {
        None
    } else {
        Some(Arc::new(EthlambdaClient::new(
            args.ethlambda_beacon.clone(),
        )))
    };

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

    let ch_store = args
        .clickhouse_url
        .filter(|s| !s.trim().is_empty())
        .map(|ch_url| {
            info!("Enabling ClickHouse ledger backend ({ch_url})");
            ClickHouseStore::new(
                ch_url,
                args.clickhouse_db,
                1,
                "Ethereum Mainnet".to_string(),
            )
        });

    let hybrid = HybridStore::new(1, "Ethereum Mainnet".to_string(), pg_store, ch_store);
    info!("Active storage backend: {}", hybrid.backend_summary());
    let store: Arc<dyn ExplorerStore> = Arc::new(hybrid);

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
        args.bind, args.ethrex_rpc, args.ethlambda_beacon
    );
    let listener = tokio::net::TcpListener::bind(args.bind).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("Shutting down ethrex-scan...");
}
