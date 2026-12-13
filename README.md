# ethrex-scan

[![CI](https://github.com/lambdaclass/ethrex-scan/actions/workflows/ci.yml/badge.svg)](https://github.com/lambdaclass/ethrex-scan/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-d9480f.svg)](LICENSE-MIT)

**Ultra-fast, open-source Ethereum block explorer written end-to-end in Rust on a 100% LambdaClass execution ([ethrex](https://github.com/lambdaclass/ethrex)) + consensus ([ethlambda](https://github.com/lambdaclass/ethlambda)) stack.**

![ethrex-scan Ethereum Mainnet Explorer](assets/screenshot-home.png)

Dual-licensed under **MIT** and **Apache-2.0**.

---

## Why ethrex-scan?

- **Zero-friction explorer flows, original editorial design, zero ads**: Identical high-density routes (`/block/N`, `/tx/0x...`, `/address/0x...`, `/token/0x...?a=0x...`, `/txsInternal`), `Age`/`UTC` & `Txn Fee`/`Gas Price` header toggles, eye-icon Tx quick preview popover, `IN`/`OUT`/`SELF` pills, `View Input As` switcher, `Hex`/`Dec` log toggles, live Sourcify v2 verified contracts, automatic proxy detection, interactive Read/Write Contract (and Read/Write as Proxy), pure on-chain ENS resolution, and decoded transaction actions.
- **Fastest possible Rust web stack**: Compile-time checked HTML rendering (`maud` + `axum`) renders full SEO-ready pages in tens of microseconds with zero SPA spinner lag and `<6 KB` of progressive JS.
- **100% LambdaClass EL + CL backend**: Connects to **`ethrex`** (HTTP JSON-RPC or Unix IPC for `eth_getBlockReceipts`, `debug_traceTransaction`, `eth_blobBaseFee`, `eth_getBalance`, `eth_getCode`, `eth_getStorageAt`) and **`ethlambda`** (Beacon API `:5052` for live slots, finalized/justified epochs, and consensus block headers).
- **Hybrid ClickHouse + Hot Memory / PostgreSQL storage**: Sub-millisecond hot-head reads with columnar ClickHouse persistence for full Mainnet history.
- **Drop-in Etherscan V1 / V2 API**: `/api` and `/v2/api` compatibility alongside modern `/api/v1/*` REST and `/events/live` SSE endpoints.

See [ROADMAP.md](ROADMAP.md) for the full competitive strategy & milestone plan, and [PARITY.md](PARITY.md) for the live Etherscan feature-parity checklist.

---

## Quick Start

### 1. Run Directly with Cargo (Zero DB Setup)

Point `ethrex-scan` at a running `ethrex` node (HTTP or Unix IPC socket) + `ethlambda` Beacon API:

```bash
cargo run --release -- \
  --ethrex-rpc http://127.0.0.1:8545 \
  --ethlambda-beacon http://127.0.0.1:5052 \
  --bind 0.0.0.0:3000
```

Or using `ethrex` over local Unix IPC for lowest latency:

```bash
cargo run --release -- --ethrex-rpc /path/to/ethrex.ipc --ethlambda-beacon http://127.0.0.1:5052
```

Open [http://localhost:3000](http://localhost:3000).

### 2. Run with Nix Flakes

```bash
# Enter dev shell with Rust, ClickHouse, and PostgreSQL tools
nix develop

# Or build & run directly
nix run . -- --ethrex-rpc http://127.0.0.1:8545 --ethlambda-beacon http://127.0.0.1:5052
```

### 3. Run Your Own Private `ethrex` Testnet (Chain ID `31338`)

Spin up a private local `ethrex --dev` testnet with pre-funded dev accounts (`10,000 ETH` each) and `ethrex-scan` pointed straight at it:

```bash
# Via Nix / local ethrex binary
./testnet/run-testnet.sh
# or:
nix run .#testnet

# Or 100% containerized with Docker Compose (ethrex + ClickHouse + Postgres + Valkey + ethrex-scan)
docker compose -f docker-compose.testnet.yml up -d
```

Genesis config lives in [testnet/genesis.json](testnet/genesis.json).

### 4. Full Production Mainnet Stack with Docker Compose (`ethrex` + `ethlambda` + `ClickHouse` + `Postgres` + `Valkey`)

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
│   ├── ethrex-client/     # Async HTTP + Unix IPC ethrex RPC client & ethlambda Beacon API client
│   ├── storage/           # ExplorerStore trait + MemoryStore + ClickHouseStore (reads & writes)
│   ├── decoder/           # ABI input/output/revert decoder, OpenChain 4byte lookup, ERC-20/721/1155 parser
│   ├── verifier/          # Sourcify v2/v1 verifier, EIP-1167/1967/Beacon/OZ proxy detector, on-chain ENS
│   ├── debugger/          # Net Balance Changes matrix + live ethrex Tx Simulator (/simulate)
│   ├── indexer/           # Reorg-aware live tailer, token enricher, live ETH/USD price, on-demand RPC fetcher
│   ├── api/               # Etherscan V1/V2 drop-in API + REST v1 + Contract Read/Encode + Live SSE
│   └── web/               # Compile-time Rust SSR (Maud) Warm Editorial UI
├── testnet/               # Private ethrex --dev testnet genesis (Chain ID 31338) & 1-command launcher
├── migrations/
│   ├── clickhouse/        # Partitioned ClickHouse ledger DDL
│   └── postgres/          # Verified contracts, labels, and token registry DDL
├── Dockerfile
├── docker-compose.yml     # Full Mainnet stack (ethrex + ethlambda + ClickHouse + Postgres + Valkey)
├── docker-compose.testnet.yml
├── flake.nix              # Reproducible Nix build, devShell & testnet/mainnet apps
├── ROADMAP.md             # Competitive research, SLAs, milestones (M0–M7) & infra blueprint
└── PARITY.md              # Feature-by-feature Etherscan parity tracker
```

---

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
