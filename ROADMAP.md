# ethrex-scan Roadmap

**Mission:** Build the fastest, most transparent, open-source Ethereum block explorer—combining **Etherscan's zero-friction flows and completeness**, **Otterscan's raw speed**, **Tenderly/Phalcon's transaction debugging**, and a **100% LambdaClass Rust stack (`ethrex` EL + `ethlambda` CL)** with zero ads and zero paywall hostility.

---

## 1. Competitive Landscape & Strategic Edge (2026)

| Competitor | What They Win On | Structural Weaknesses | How `ethrex-scan` Wins |
| :--- | :--- | :--- | :--- |
| **Etherscan** | Complete Mainnet history, API v2 (`chainid` across 60+ chains + `agent_help`), EIP-7702 & Blob views, massive address labels, ubiquitous muscle memory | Closed-source, ad-heavy legacy UI, restrictive paid API tiers, shallow internal tx/debugging UX, proprietary verification silo | **Same zero-friction flows** in a crisp ad-free editorial UI; 100% open source; generous Etherscan V2 API; embedded `ethrex-levm` debugging; open Git-backed labels |
| **Blockscout** | Open-source, rollup/L2 default, evolving toward Rust microservices (`blockscout-rs`: `smart-contract-verifier`, `eth-bytecode-db`, `bens`, `stats`, `user-ops-indexer`) | Heavy Elixir + PostgreSQL core bloats to 25–45 TB on Mainnet; SPA spinner latency on mega-addresses; operational complexity across 10+ microservices; noisy scam tokens | **100% Rust end-to-end** (zero Elixir/JS split, microsecond compile-time SSR); **ClickHouse** columnar ledger (~8x smaller, <50ms mega-address queries); strict spam filtering |
| **Otterscan** | Instant local node speed, zero ads, clean call traces, Sourcify-native | No public Etherscan V2 API, no token holder rankings/analytics, requires local archive RPC | Matches Otterscan's instant feel & zero ads while delivering full indexed history, holders, analytics, and V2 API |
| **Tenderly / Phalcon** | Best-in-class decoded call trees, net balance changes, storage state diffs, tx simulation | Closed-source, expensive ($500+/mo), not a public block explorer | Embeds **`ethrex-levm`** directly in the explorer for free, open-source call trees, state diffs, and 1-click tx simulation |
| **Routescan** | Familiar explorer flows across multichain/subnets | Closed managed backend, not self-hostable | Parameterized `chain_id` architecture supporting Ethereum Mainnet, `ethrex` L2s, and self-hosted appchains |

### Current Competitive Gap Tracker (What's Missing to Match & Beat Competitors)

| # | Gap Area | Competitor Baseline (Etherscan / Blockscout / Tenderly) | Current `ethrex-scan` Status | Target Milestone |
| :-: | :--- | :--- | :--- | :--- |
| **1** | **Full Historical Mainnet Data** | 22M+ blocks (`0 → tip`), billions of txns/logs/transfers, ~1M+ verified contracts locally indexed (`<80ms` on USDT/Uniswap) | ClickHouse + Postgres + `backfill` CLI built; needs bare-metal `0 → tip` Mainnet sync + Verifier Alliance v2 Parquet (~1M contracts) bulk import | **M2 + Infra** |
| **2** | **Portfolios, Historical USD & Spam Filter** | Full ERC-20/NFT portfolio USD totals, click-to-toggle tx-time historical USD price, scam airdrop hiding | Live ETH balance + recent transfers; missing full ERC-20 balance index, DefiLlama/CoinGecko token prices, historical USD prices, NFT gallery & spam filter | **M6** |
| **3** | **Deep DeFi Actions & 100k+ Labels** | Plain-English swap/borrow/stake actions + 100,000+ exchange/MEV/DAO labels & real-time drainer warnings | Basic swap/approve/deposit summaries + ~40 built-in labels + Postgres `import-labels` CLI; needs rich DeFi/ERC-4337 decoders + automated ScamSniffer/Chainabuse/DefiLlama feeds | **M5 + M6** |
| **4** | **Modern Ethereum Native Views** | Pectra EIP-7702 (`0x04` Set-Code + Delegated EOA badge), EIP-4844 `/blobs` + L2 leaderboard, live `/txsPending` mempool, Beacon withdrawals/deposits | **EIP-7702, `/blobs`, `/txsPending`, `/beacon`, `/blocks_forked` live**; Beacon withdrawals/deposits feeds remaining | **M5** |
| **5** | **Daily Power Tools & Multi-Version Compilers** | Token Approvals Checker/Revoker, Advanced Filter + CSV, Broadcast Raw Tx, Verified Signatures, Contract Diff, Opcode Disassembler, `solc` `0.4–0.8` + Vyper | **Approvals Checker/Revoker, Advanced Filter + CSV, `/pushTx`, `/opcode-tool`, local `solc`, Simulator & Gas Tracker live**; Verified Signatures, Contract Diff & multi-version `solc`/Vyper pool remaining | **M3 + M6** |
| **6** | **Tenderly-Grade State Diffs (`ethrex-levm`)** | Decoded Storage State Diffs (`slot → Solidity variable name: old → new`) & local historical replay without external archive RPC | Net Balance Changes Matrix + RPC Simulator (`/simulate`) + Call Trace live; needs embedded `ethrex-levm` execution & storage-layout diff decoding | **M4** |

---

## 2. Target Engineering SLAs & Benchmarks

We measure competitiveness objectively—not by guesswork:

| Metric | Target SLA | Verification Method |
| :--- | :--- | :--- |
| **SSR Page Render (p95)** | `< 50 ms` (Blocks, Txs, Home) | `oha` / `wrk` benchmark suite |
| **Mega-Address Load (USDT / Uniswap Router)** | `< 80 ms` (p95) | ClickHouse partitioned `address_transactions` benchmark |
| **Live Chain-Tip Indexing Lag** | `< 500 ms` from `ethrex` head | End-to-end slot timestamp delta telemetry |
| **Full Mainnet Storage Footprint** | `< 6 TB` (ClickHouse ZSTD + PG metadata) | Production Mainnet backfill audit |
| **Etherscan V2 API Parity** | `100%` field match on 50 golden Mainnet fixtures | Automated differential CI harness |
| **Foundry / Hardhat Compatibility** | `forge verify-contract` & `cast` pass unmodified | Live E2E CI test against local `ethrex` testnet |
| **Page Weight (JS Payload)** | `< 10 KB` gzipped (zero SPA bloat) | CI bundle size check |

---

## 3. Phased Milestones

### Milestone 0 — Core Foundation & LambdaClass Stack ✅ *Done*
- [x] Cargo workspace (`primitives`, `ethrex-client`, `storage`, `decoder`, `indexer`, `api`, `web`, `cmd/ethrex-scan`) dual-licensed `MIT OR Apache-2.0`
- [x] Native **`ethrex`** HTTP JSON-RPC & Unix IPC client + **`ethlambda`** Beacon API client (`:5052`)
- [x] Reorg-aware live block & receipt indexer with on-demand historical RPC fallback
- [x] Zero-ad compile-time Rust SSR UI (`maud` + `axum`) with Warm Editorial Paper + Burnt Orange visual identity (Light & Dark modes) preserving Etherscan flows and micro-UX (`Age`/`UTC`, `Txn Fee`/`Gas Price`, eye preview popover, `IN`/`OUT`/`SELF` pills, `/` & `⌘K` search)
- [x] Docker Compose stacks (Full Mainnet `ethrex` + `ethlambda` + ClickHouse + Postgres + Valkey; Private Testnet; Local Dev) + Nix Flake (`nix develop`, `nix run .#testnet`, `nix run .#mainnet`)
- [x] Private `ethrex --dev` testnet (`testnet/genesis.json`, Chain ID `31338`, pre-funded dev accounts)

### Milestone 1 — P0 Dealbreakers v1 ✅ *Done*
- [x] **Sourcify v2 + v1 Live Verification** (`crates/verifier`) fetching multi-file sources, compiler metadata, and ABIs automatically
- [x] **Automatic Proxy Detection**: EIP-1167 minimal clones, EIP-1967 logic & beacon slots, OpenZeppelin Legacy (verified live on USDC `FiatTokenProxy`)
- [x] **Interactive Contract Tab**: `Code | Read Contract | Write Contract | Read as Proxy | Write as Proxy` with live `eth_call` backend and browser wallet connect (Rabby / MetaMask)
- [x] **Pure On-Chain ENS Forward & Reverse Resolution** (search `vitalik.eth`, display `.eth` badges via `eth_call`, zero external API keys)
- [x] **Full ABI Input Data Table & Revert Decoder** (`Error(string)`, `Panic(uint256)`, custom errors) + live **OpenChain 4-byte** function/event lookup
- [x] **On-Chain ERC-20 Token Enricher** (`name`, `symbol`, `decimals`, `totalSupply`), **Top Holders** tab, and live `balanceOf()` on `/token/{addr}?a={holder}`
- [x] **Internal Transactions Views** (`/txsInternal`, `/tx/{hash}?tab=internaltx`, `/address/{addr}?tab=internaltx`)
- [x] **ClickHouse Read Queries** (`SELECT ... FORMAT JSONEachRow`) + live ETH/USD spot price feed
- [x] **Expanded Etherscan V1/V2 API** (`balance`, `balancemulti`, `txlist`, `txlistinternal`, `tokentx`, `tokennfttx`, `token1155tx`, `tokenbalance`, `getabi`, `getsourcecode`, `verifysourcecode`, `checkverifystatus`, `getstatus`, `gettxreceiptstatus`, `getblockreward`, `getblockcountdown`, `getLogs`, `gasoracle`, `ethprice`, full `proxy` `eth_*`)

---

### Milestone 2 — Production Storage, Historical Backfill & Verifier Alliance Sync (Weeks 1–4)
*Goal: Eliminate cold-start gaps and handle full 22M+ block Ethereum Mainnet history durably.*
- [x] **PostgreSQL Repository (`sqlx`)**: Persist `verified_contracts`, `tokens`, `address_labels`, `daily_stats`, and `unfinalized_blocks` via 3-tier `HybridStore` (`memory+postgres+clickhouse`)
- [x] **Two-Tier Finality & Reorg Router**: Track unfinalized tail in Postgres, auto-promote finalized blocks anchored to `ethlambda` finalized checkpoints, record orphaned blocks for `/blocks_forked`, and roll back ClickHouse unfinalized rows on reorgs
- [x] **Parallel Historical Backfill & Bulk Importers (`crates/backfill`)**:
  - `ethrex-scan backfill` parallel range indexer (`--from-block`, `--to-block`, `--concurrency`, `--trace-internal`) writing to ClickHouse + Postgres
  - Full ClickHouse write & read pipelines for `blocks`, `transactions`, `address_transactions`, `token_transfers`, `logs`, and `internal_traces` with bloom-filter skipping indexes + auto schema init
  - `ethrex-scan import-contracts` bulk verifier (`--jsonl` Verifier Alliance / Sourcify exports or `--top-mainnet` / `--addresses` live Sourcify v2 + automatic proxy & implementation resolution)
  - `ethrex-scan import-labels` bulk importer for community tags & ScamSniffer security warnings into Postgres `address_labels`
- [x] **Real Network Charts (`/charts` & `/api/v1/charts`)**: Daily transaction charts computed directly from ClickHouse `blocks` / Postgres `daily_stats`
- [ ] **Verifier Alliance v2 Parquet Bulk Importer (`~1M+` Contracts)**: Native Parquet stream importer syncing `s3://verifier-alliance-parquet-export/v2/` directly into PostgreSQL + R2/S3 so historical Mainnet contracts resolve locally in `<5ms` with zero external Sourcify dependency
- [ ] **Direct `ethrex` DB / Cryo Parquet Zero-RPC Importer & Valkey Caching**: Optional direct local DB reader (100k–500k+ rows/sec) for `0 → tip` Mainnet backfill + Valkey hot API caching & rate-limiting layer
- [ ] **Full Bare-Metal Mainnet Archive Backfill**: Sync `ethrex` + `ethlambda` + ClickHouse + PostgreSQL from Genesis `0 → tip` and verify `<80ms` p95 on USDT / Uniswap mega-addresses

### Milestone 3 — Sandboxed Compiler Verification & Bytecode Intelligence (Weeks 5–8)
*Goal: 100% drop-in `forge verify-contract` and Hardhat verification without external dependencies.*
- [x] **Local `solc --standard-json` Compiler Verifier (`crates/verifier/src/compiler.rs`)**: Supports `solidity-standard-json-input` (including Etherscan `{{...}}` wrapping) and `solidity-single-file`, strict 15s timeout, no filesystem imports, interactive `/verifyContract` UI + Etherscan V2 `verifysourcecode` API
- [x] **Exact + Partial Bytecode Matching & Similar Contracts**: CBOR metadata stripping (`ipfs`/`bzzr`/`solc`) + Solidity `immutableReferences` masking + normalized Keccak-256 `code_hash` lookup in PostgreSQL so identical factory clones auto-verify as `similar_match`
- [x] **Extended Proxy Standards**: EIP-1167, EIP-1967 Logic/Beacon, OpenZeppelin Legacy, **Gnosis Safe (`masterCopy()`)**, **EIP-2535 Diamond (`facetAddresses()` + multi-facet ABI merging)**, and custom `implementation()` getters
- [x] **Syntax-Highlighted Source Viewer**: Zero-dependency server-side Rust Solidity syntax highlighter (`crates/web/src/highlight.rs`) with line numbers and Light/Dark editorial theme
- [ ] **Multi-Version `solc`/`vyper` Container Pool & Foundry CI Gate**: Rootless container pool for historical `solc` `0.4.x–0.8.x` + Vyper + automated `forge verify-contract` GitHub Actions job

### Milestone 4 — Embedded `ethrex-levm` Debugger & Simulator (Weeks 9–12)
*Goal: Deliver Tenderly/Phalcon-grade transaction comprehension for free inside Etherscan's familiar `/tx/{hash}` flow.*
- [x] **Net Balance Changes Matrix (`crates/debugger`)**: Consolidated table on `/tx/{hash}?tab=state` showing net ETH + gas + builder tip + ERC-20/721/1155 deltas per address
- [x] **1-Click Replay & Simulate Tool (`/simulate`)**: Modify `from`, `to`, `value`, `calldata`, or `blockNumber` and run live `eth_call` + `eth_estimateGas` + `debug_traceCall` against `ethrex`
- [x] **Execution views from the node's own LEVM**: the call tree, state changes and revert reasons come from `debug_traceTransaction` (`callTracer` and `prestateTracer` in `diffMode`). A running ethrex holds an exclusive lock on its datadir, so an EVM embedded in the explorer could only read a stopped node or a snapshot. The item below is for those.
- [ ] **Direct `ethrex-levm` Inspector Integration (`crates/debugger`)**:
  - Execute transactions directly in-process against `ethrex` historical state without needing an external archive `debug_traceTransaction` endpoint or storing 50 TB of raw opcodes
  - Cache hot debug traces in Valkey / R2
- [~] **Decoded Call Tree Tab**: function names, arguments, return values and gas per frame, and the contract and custom error that made a transaction fail. Solidity line highlighting next
- [~] **Storage State Diffs**: changed slots, nonces and code per account (`/tx/{hash}?tab=state`, `/api/v1/txs/{hash}/state-diff`). Next: map modified storage slots back to Solidity state variable names (`oldValue → newValue`) using verified contract storage layouts (beats Etherscan & matches Tenderly)

### Milestone 5 — Modern Ethereum Protocol & DeFi Intelligence (Months 4–5)
*Goal: Best-in-class support for 2025/2026 Ethereum upgrades (Pectra, Fusaka, Amsterdam, Blobs, AA).*
- [x] **Pectra / EIP-7702 First-Class Views**:
  - Type `0x04` Set-Code transaction decoding & Authorization List viewer (`[chain_id, address, nonce]`) on `/tx/{hash}`
  - Delegated EOA detection (`0xef0100...` code prefix), badge, target contract link, and Read/Write as Proxy on `/address/{addr}`
- [x] **EIP-4844 / PeerDAS Blob Explorer**:
  - `/blobs` & `/api/v1/blobs` backed by `ethrex` blob base fee + Type 3 versioned hashes
  - L2 Rollup blob submitter leaderboard (Base, Arbitrum, Optimism, Scroll, Linea, zkSync, Taiko, Starknet)
- [ ] **Beacon Withdrawals & Deposits**: Dedicated `/txsBeaconWithdrawal` and `/txsBeaconDeposit` feeds backed by `ethrex` + `ethlambda`
- [~] **ERC-4337 Account Abstraction**: EntryPoint v0.6/v0.7 `handleOps` & `UserOperationEvent` decoding live; dedicated `UserOperations` table/indexer next
- [x] **Rich DeFi `Transaction Action` Engine**: Rust decoders for Uniswap V2/V3/V4, Aave V3 Supply/Borrow, Lido stETH Stake, WETH Wrap/Unwrap, CoW Protocol, ERC-4337 `UserOperations`, EIP-4844 Blobs, and EIP-7702 Delegations
- [x] **Live Mempool (`/txsPending`)**: Live pending transactions via `ethrex` `txpool_content` / pending block + `/api/v1/txs/pending`
- [~] **MEV & Builder Analytics**: Forked/reorged blocks (`/blocks_forked`) live; block builder profitability, proposer fee breakdown, and sandwich/arbitrage tagging next

### Milestone 6 — Open Labels, Security, Portfolios & Power Tools (Months 5–6)
*Goal: Break Etherscan's proprietary label moat and cover every daily power-user utility.*
- [~] **Open Community Labels Registry (`labels/`)**: PostgreSQL `address_labels` + `ethrex-scan import-labels` CLI ready; add Git-backed PR registry + automated DefiLlama protocol, exchange-cluster & builder sync (targeting 100,000+ tags)
- [ ] **Live Phishing & Risk Engine**: Scheduled ingestion of ScamSniffer, Chainabuse, and Forta feeds for instant red warning banners & scam-token flagging
- [ ] **Accurate Multi-Token Portfolios, Historical USD Pricing & Spam Filter**:
  - Full-history indexed ERC-20 / ERC-721 / ERC-1155 balance engine + live DefiLlama/CoinGecko token USD pricing (`$Total` portfolio header on `/address/{addr}`)
  - Historical tx-time ETH/token USD pricing with Etherscan-style click-to-toggle (`Value at Txn Time` vs `Current Value`)
  - Liquidity & heuristic spam filter hiding fake airdrops by default
  - NFT Inventory tab + `/nft/{addr}/{tokenId}` metadata & media viewer
- [~] **Essential Power Tools**:
  - [x] **Token Approvals Checker & Revoker (`/tokenapprovalchecker` + `/api/v1/approvals/{addr}`)**: Scan ERC-20 `Approval` logs, verify live on-chain `allowance()`, flag Unlimited risks, and revoke in 1 click via connected wallet
  - [x] **Advanced Filter (`/advanced-filter` + `/api/v1/filter`)**: Multi-criteria filter (address, from, to, method, tx type, status, min/max ETH, block range) + 1-click CSV export
  - [x] **Broadcast Raw Tx (`/pushTx` + `POST /api/v1/tx/broadcast`)** & **Bytecode-to-Opcode Disassembler (`/opcode-tool` + `POST /api/v1/disassemble`)**
  - [ ] **Top Accounts (`/accounts`)**, **Address Analytics (`/address/{addr}?tab=analytics`)**, **Verified Signatures (`/verifiedSignatures` EIP-191/712)**, & **Contract Diff Checker (`/contractdiffchecker`)**

### Milestone 7 — Multi-Chain, AI Agents, Differential Parity CI & Distribution (Month 7+)
*Goal: Scale adoption across Ethereum Mainnet, L2s, developers, and AI agents.*
- [ ] **Unified Multi-Chain (`chainid`) Engine**: Single deployment indexing Ethereum Mainnet, Sepolia, Hoodi, `ethrex` L2 rollups, and arbitrary EVM chains under unified `/v2/api?chainid=...`
- [ ] **AI-Agent-Native Explorer**:
  - Structured `agent_help` hints in API responses (matching & exceeding Etherscan V2)
  - Built-in **MCP Server** exposing verified source code, decoded transactions, traces, and state diffs directly to coding agents
- [ ] **Optional Privacy-First Accounts**: Private name tags, address watchlists (webhook / Telegram / email alerts), and free/generous API key portal
- [ ] **Automated Differential Parity CI Suite**: Field-by-field comparison against 50 golden Mainnet "boss-fight" fixtures + latency benchmarks
- [ ] **1-Click Browser Extension**: Open-source Chrome/Firefox extension redirecting `etherscan.io/*` → `ethrex-scan`

---

## 4. Production Mainnet Infrastructure Blueprint (Bare-Metal NVMe)

Hosting full Mainnet on cloud hyperscalers (AWS/GCP EBS + RDS) costs `$5,000–$15,000/mo`. Bare-metal NVMe (Hetzner / Latitude / OVH) cuts this by **~8x**:

| Node | Role | Target Spec | Est. Cost / Mo |
| :--- | :--- | :--- | :--- |
| **Node 1** | **`ethrex` (EL) + `ethlambda` (CL)** | 16–24 cores, 128 GB RAM, 2× 3.84 TB NVMe | ~$180–$280 |
| **Node 2** | **ClickHouse + PostgreSQL + Valkey** | 24–32 cores, 128–256 GB RAM, 4× 3.84 TB NVMe | ~$300–$500 |
| **Node 3** | **`ethrex-scan` (Web + API) + Verifier Sandbox** | 16 cores, 64 GB RAM, 1 TB NVMe | ~$100–$180 |
| **Edge** | **Cloudflare R2 + CDN + WAF** | Source bundles, cached traces, DDoS protection | ~$20–$60 |
| **Total** | **Full Ethereum Mainnet Archive + Explorer** | **22M+ blocks + traces + verified contracts** | **~$600–$1,020/mo** |
