# ethrex-scan

**Ultra-fast, open-source Ethereum block explorer written end-to-end in Rust and powered by [ethrex](https://github.com/lambdaclass/ethrex).**

Dual-licensed under **MIT** and **Apache-2.0**.

---

## Why ethrex-scan?

- **Etherscan-parity density & muscle memory, zero ads**: Identical scannable layout, URL routes (`/block/N`, `/tx/0x...`, `/address/0x...`, `/token/0x...?a=0x...`), `Age`/`UTC` toggles, `IN`/`OUT`/`SELF` pills, inline token transfers, and decoded transaction actions.
- **Fastest possible Rust web stack**: Compile-time checked HTML rendering (`maud` + `axum`) renders full SEO-ready pages in tens of microseconds with zero SPA spinner lag and <2 KB of progressive JS.
- **Native `ethrex` backend**: Connects to your `ethrex` node over HTTP JSON-RPC or Unix IPC (`eth_getBlockReceipts`, `debug_traceTransaction`, `eth_blobBaseFee`, `eth_getCode`, on-demand historical lookups, and reorg detection).
- **Hybrid ClickHouse + Hot Memory / PostgreSQL storage**: Sub-millisecond hot-head reads with columnar ClickHouse persistence for full Mainnet history.
- **Drop-in Etherscan V1 / V2 API**: `/api` and `/v2/api` compatibility alongside modern `/api/v1/*` REST and `/events/live` SSE endpoints.

---

## Quick Start

### 1. Run Directly with Cargo (Zero DB Setup)

Point `ethrex-scan` at a running `ethrex` node (HTTP or Unix IPC socket) or any Ethereum Mainnet JSON-RPC endpoint:

```bash
cargo run --release -- --ethrex-rpc http://127.0.0.1:8545 --bind 0.0.0.0:3000
```

Or using `ethrex` over local Unix IPC for lowest latency:

```bash
cargo run --release -- --ethrex-rpc /path/to/ethrex.ipc
```

Open [http://localhost:3000](http://localhost:3000).

### 2. Run with Nix Flakes

```bash
# Enter dev shell with Rust, ClickHouse, and PostgreSQL tools
nix develop

# Or build & run directly
nix run . -- --ethrex-rpc http://127.0.0.1:8545
```

### 3. Full Production Stack with Docker Compose (`ethrex` + `Lighthouse` + `ClickHouse` + `Postgres` + `Valkey`)

```bash
ETHREX_NETWORK=mainnet docker compose up -d
```

For local development databases only:

```bash
docker compose -f docker-compose.dev.yml up -d
cargo run -- --ethrex-rpc http://127.0.0.1:8545 --clickhouse-url http://127.0.0.1:8123
```

---

## Workspace Architecture

```text
ethrex-scan/
├── cmd/ethrex-scan/       # Main binary (Axum server + live indexer + CLI)
├── crates/
│   ├── primitives/        # EIP-55 Address, H256, Block, Tx, Logs, Formatters, Mainnet Labels
│   ├── ethrex-client/     # Async HTTP + Unix IPC JSON-RPC client for ethrex
│   ├── storage/           # ExplorerStore trait + MemoryStore + ClickHouseStore
│   ├── decoder/           # 4byte method decoder, ERC-20/721/1155 transfer parser, Tx Actions
│   ├── indexer/           # Reorg-aware live tailer + on-demand historical ethrex fetcher
│   ├── api/               # Etherscan V1/V2 drop-in API + REST v1 + Live SSE
│   └── web/               # Compile-time Rust SSR (Maud) Etherscan-parity UI
├── migrations/
│   ├── clickhouse/        # Partitioned ClickHouse ledger DDL
│   └── postgres/          # Verified contracts, labels, and token registry DDL
├── Dockerfile
├── docker-compose.yml     # Full Mainnet stack (ethrex + lighthouse + ClickHouse + Postgres)
└── flake.nix              # Reproducible Nix build & devShell
```

---

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
