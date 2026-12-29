# ethrex-scan

[![CI](https://github.com/lambdaclass/ethrex-scan/actions/workflows/ci.yml/badge.svg)](https://github.com/lambdaclass/ethrex-scan/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-d9480f.svg)](LICENSE-MIT)

**An ultra-fast, zero-ad, open-source Ethereum block explorer written end-to-end in Rust on LambdaClass's execution ([`ethrex`](https://github.com/lambdaclass/ethrex)) and consensus ([`ethlambda`](https://github.com/lambdaclass/ethlambda)) stack.**

Familiar Etherscan-compatible routes, dense tables, and drop-in V1/V2 APIs—paired with an original editorial UI, microsecond compile-time Rust SSR, live Sourcify v2 verification, automatic proxy detection, and built-in transaction debugging.

![ethrex-scan live Ethereum Mainnet Explorer](assets/screenshot-home.png)

---

## Status: What Works Today vs. What's Next

| Category | Working Today | In Progress / Planned ([ROADMAP.md](ROADMAP.md)) |
| :--- | :--- | :--- |
| **Core Explorer** | Live blocks, transactions, logs, internal txns, `/search`, CSV export, Light & Dark modes, live SSE updates, **PostgreSQL metadata store (`sqlx`)** | Full ClickHouse read/write coverage for logs & internal traces |
| **LambdaClass EL + CL** | Native `ethrex` (HTTP JSON-RPC + Unix IPC) & `ethlambda` Beacon API (`:5052`) finality/slot views | Direct `ethrex` DB / Cryo Parquet historical Mainnet backfill (`0 → tip`) |
| **Smart Contracts** | Live Sourcify v2/v1 multi-file source + ABI, EIP-1167/1967/Beacon/OZ proxy detection, interactive **Read/Write Contract** & **Read/Write as Proxy** (Rabby/MetaMask) | Local Verifier Alliance v2 Parquet bulk sync, sandboxed `solc`/`vyper` compiler pool, Diamond (EIP-2535) proxies |
| **Decoding & Debugging** | OpenChain 4-byte method/event lookup, decoded Input Data parameter table, Solidity `Error`/`Panic` revert decoding, **Net Balance Changes Matrix**, interactive **`/simulate`** | Embedded `ethrex-levm` call-tree & decoded storage state diffs, EIP-7702 & EIP-4844 blob explorer |
| **Tokens & ENS** | ERC-20/721/1155 transfers, on-chain metadata enricher (`name`/`symbol`/`decimals`/`totalSupply`), **Top Holders**, `/token/{addr}?a={holder}` live `balanceOf()`, pure on-chain **ENS** (`vitalik.eth`) | Full-history USD token portfolios, NFT gallery, scam-airdrop filter, Token Approvals revoker |
| **Etherscan V1/V2 API** | `/api` & `/v2/api` (`balance`, `balancemulti`, `txlist`, `txlistinternal`, `tokentx`, `tokennfttx`, `tokenbalance`, `getabi`, `getsourcecode`, `verifysourcecode`, `getLogs`, `gasoracle`, `ethprice`, `proxy` `eth_*`) | Multi-chain `chainid` routing, AI `agent_help` responses, MCP server, automated differential parity CI |

See [PARITY.md](PARITY.md) for the complete feature-by-feature checklist and [ROADMAP.md](ROADMAP.md) for milestones M0–M7 and Mainnet bare-metal sizing.

---

## Quick Start

### Option 1: Try Live Ethereum Mainnet in 30 Seconds (Zero DB Setup)

Point `ethrex-scan` at any Ethereum Mainnet JSON-RPC + Beacon API (or your local `ethrex` + `ethlambda` nodes):

```bash
cargo run --release -- \
  --ethrex-rpc https://ethereum-rpc.publicnode.com \
  --ethlambda-beacon https://ethereum-beacon-api.publicnode.com \
  --bind 127.0.0.1:3000
```

Or with Nix (including an optional zero-Docker local PostgreSQL database):

```bash
# Terminal 1 (optional): start isolated local Nix PostgreSQL
nix run .#postgres

# Terminal 2: launch live Mainnet explorer (add --postgres-url to persist metadata)
nix run .#mainnet
```

Open **http://localhost:3000** (try searching `vitalik.eth`, opening USDC's `Contract ✓ → Read as Proxy` tab, or visiting `/simulate`).

---

### Option 2: Spin Up Your Own Private `ethrex` Testnet (Chain ID `31338`)

Runs a local `ethrex --dev` node using [testnet/genesis.json](testnet/genesis.json) (Cancun/Prague/Osaka active at genesis, 5 pre-funded dev accounts with `10,000 ETH` each) wired directly to `ethrex-scan`:

```bash
# Local binary / Nix
./testnet/run-testnet.sh
# or:
nix run .#testnet

# In another terminal: send transfers, deployments, token activity and a revert
nix develop -c ./testnet/seed.sh

# Or 100% containerized (ethrex + ClickHouse + PostgreSQL + Valkey + ethrex-scan)
docker compose -f docker-compose.testnet.yml up -d
```

---

### Option 3: Full Production Mainnet Stack (Docker Compose)

Runs the complete LambdaClass execution + consensus + storage + explorer stack (`ethrex` + `ethlambda` + `ClickHouse` + `PostgreSQL` + `Valkey` + `ethrex-scan`):

```bash
ETHREX_NETWORK=mainnet docker compose up -d
```

To connect a local `ethrex-scan` binary directly to a local `ethrex` Unix IPC socket for minimum latency:

```bash
cargo run --release -- \
  --ethrex-rpc /path/to/ethrex.ipc \
  --ethlambda-beacon http://127.0.0.1:5052 \
  --clickhouse-url http://127.0.0.1:8123
```

---

## Configuration

Every CLI flag can also be passed via environment variable:

| Flag | Environment Variable | Default | Description |
| :--- | :--- | :--- | :--- |
| `--bind` | `ETHREX_SCAN_BIND` | `0.0.0.0:3000` | HTTP listen address & port |
| `--ethrex-rpc` | `ETHREX_RPC_URL` | `http://127.0.0.1:8545` | `ethrex` HTTP JSON-RPC URL or Unix IPC socket path |
| `--ethlambda-beacon` | `ETHLAMBDA_BEACON_URL` | `http://127.0.0.1:5052` | `ethlambda` Beacon API URL (empty string disables) |
| `--postgres-url` | `DATABASE_URL` | *(none)* | Optional PostgreSQL URL for verified contracts, tokens, labels and forked blocks |
| `--clickhouse-url` | `CLICKHOUSE_URL` | *(none)* | Optional ClickHouse HTTP URL (e.g. `http://127.0.0.1:8123`) |
| `--clickhouse-db` | `CLICKHOUSE_DB` | `ethrex_scan` | ClickHouse database name |
| `--backfill-blocks` | `INITIAL_BACKFILL_BLOCKS` | `20` | Recent blocks to index immediately on startup |
| `--offline` | `ETHREX_SCAN_OFFLINE` | `false` | Contact only the configured nodes: no Sourcify, OpenChain, price feed or web fonts |
| `--poll-interval-ms` | `POLL_INTERVAL_MS` | `1500` | Polling interval in milliseconds for new head blocks |

---

## Key Routes & API Examples

### Explorer UI Routes (Etherscan-Compatible URLs)

- `/` — Live dashboard, search (`/` or `⌘K`), bento telemetry, latest blocks & transactions
- `/blocks`, `/blocks_forked`, & `/block/{number}` — Blocks list, reorged/forked blocks, gas utilization, MEV/blob details, and `ethlambda` Consensus tab
- `/charts` — Network charts & daily transaction history of the indexed blocks
- `/txs`, `/txsPending`, `/txsInternal`, & `/tx/{hash}` — Overview, EIP-7702 Authorization List, decoded Input Data, Logs (`Hex`/`Dec`), **Net Balance Changes Matrix**, Internal Txns, and Call Trace
- `/blobs` & `/advanced-filter` — EIP-4844 Blob Explorer + L2 rollup submitter leaderboard & multi-criteria filter with CSV export
- `/address/{addr}` — Live balance, ENS badge, EIP-7702 Delegated EOA detection, transactions, internal txns, token transfers, CSV export, and **`Contract ✓`** (`Code` with Solidity syntax highlighting, `Read`, `Write`, `Read as Proxy`, `Write as Proxy`)
- `/token/{addr}`, `/token/{addr}?a={holder}`, & `/tokenapprovalchecker` — Token metadata, transfers, top holders, live `balanceOf()`, and 1-click ERC-20 approval revoker
- `/simulate`, `/verifyContract`, `/opcode-tool`, `/pushTx`, `/beacon`, `/gastracker`, `/unitconverter`, `/apis`

### Data Backfill & Bulk Import CLI

```bash
# Extend the ClickHouse ledger to older blocks. Run the explorer once before, and beside it if you like.
# Stopping is safe, and running it again goes on from there.
ethrex-scan backfill --from-block 22000000 --concurrency 16 --clickhouse-url "$CLICKHOUSE_URL"

# Warm local PostgreSQL cache with Top Mainnet verified contracts (+ proxy implementations)
ethrex-scan import-contracts --top-mainnet --postgres-url "$DATABASE_URL"

# Bulk-import Verifier Alliance / Sourcify JSONL exports or community labels
ethrex-scan import-contracts --jsonl ./contracts.jsonl --postgres-url "$DATABASE_URL"
ethrex-scan import-labels --file ./labels.json --postgres-url "$DATABASE_URL"
```

### Drop-In Etherscan V1 / V2 & REST API

```bash
# Node & index health: 200 when the index follows the node, 503 when it is behind or the node is unreachable
curl http://localhost:3000/healthz

# Etherscan V2 drop-in: fetch verified source & proxy implementation (USDC)
curl "http://localhost:3000/v2/api?module=contract&action=getsourcecode&address=0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"

# Etherscan V2 drop-in: ERC-20 token balance
curl "http://localhost:3000/v2/api?module=account&action=tokenbalance&contractaddress=0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48&address=0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"

# Live transaction simulation
curl -X POST http://localhost:3000/api/v1/simulate \
  -H 'content-type: application/json' \
  -d '{"to":"0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2","data":"0x95d89b41","block_tag":"latest"}'
```

---

## Architecture & Workspace Layout

```mermaid
flowchart LR
    EL["ethrex (EL)"] --> IDX["crates/indexer"]
    CL["ethlambda (CL)"] --> IDX
    IDX --> STORE["crates/storage (Memory + Postgres + ClickHouse)"]
    STORE --> API["crates/api (Etherscan V2 + REST + SSE)"]
    STORE --> WEB["crates/web (Maud SSR UI)"]
    VER["crates/verifier (Sourcify v2 + Proxy + ENS)"] --> WEB
    VER --> API
    DBG["crates/debugger (Balance Matrix + Simulator)"] --> WEB
    DBG --> API
```

```text
ethrex-scan/
├── cmd/ethrex-scan/            # Main server binary (Axum + live indexer + CLI)
├── crates/
│   ├── primitives/             # EIP-55 Address, H256, Block, Tx, Logs, Formatters, Labels
│   ├── ethrex-client/          # Async HTTP + Unix IPC ethrex client & ethlambda Beacon API client
│   ├── storage/                # ExplorerStore trait + MemoryStore + PostgresStore + ClickHouseStore + HybridStore
│   ├── decoder/                # ABI encode/decode, revert decoder, OpenChain 4byte, ERC-20/721/1155
│   ├── verifier/               # Sourcify v2/v1 verifier, EIP-1167/1967/Beacon/OZ proxy detector, ENS
│   ├── debugger/               # Net Balance Changes matrix + live ethrex Tx Simulator
│   ├── indexer/                # Reorg-aware tailer, finality promoter, token metadata enricher, live ETH/USD price
│   ├── backfill/               # Parallel historical range backfiller + Verifier Alliance/Sourcify & label importers
│   ├── api/                    # Etherscan V1/V2 API + REST v1 + Contract Read/Encode + SSE
│   └── web/                    # Compile-time Rust SSR (Maud) UI + progressive JS
├── testnet/                    # Private ethrex --dev genesis (Chain ID 31338) & launcher
├── migrations/
│   ├── clickhouse/             # Partitioned ClickHouse ledger DDL
│   └── postgres/               # Verified contracts, labels, and token registry DDL
├── Dockerfile                  # Multi-stage Rust release image
├── docker-compose.yml          # Full Mainnet stack (ethrex + ethlambda + ClickHouse + Postgres + Valkey)
├── docker-compose.testnet.yml  # Containerized private ethrex testnet stack
├── flake.nix                   # Reproducible Nix package, devShell, and apps
├── ROADMAP.md                  # Competitive research, SLAs, milestones (M0–M7) & infra sizing
└── PARITY.md                   # Feature-by-feature Etherscan parity tracker
```

---

## Development & Testing

```bash
# Enter Nix dev shell (optional)
nix develop

# Run formatting, lints, and tests (exact CI checks)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
nix flake check --no-build

# Latency of every page and API route against a running explorer
./scripts/bench-routes.sh http://127.0.0.1:3000 ADDRESS TOKEN TX_HASH
```

---

## License

Dual-licensed under either of:

- **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE))
- **MIT License** ([LICENSE-MIT](LICENSE-MIT))

at your option.
