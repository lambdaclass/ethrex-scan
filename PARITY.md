# ethrex-scan Feature Parity & Roadmap vs. Etherscan

This document tracks every feature Etherscan offers that we must build to achieve **100% drop-in parity**, plus the **next-gen upgrades** (`ethrex-levm` debugging, `ethlambda` consensus telemetry, zero ads, open labels) where `ethrex-scan` beats Etherscan.

Status legend:
- `[x]` Implemented (MVP / live)
- `[~]` Partial (basic version exists; production upgrade required)
- `[ ]` Missing (required)

---

## P0 — Must-Have Blockers (Users Bounce Back to Etherscan Without These)

### 1. Persistent Full Mainnet Storage & Backfill
- [x] ClickHouse write pipeline (`blocks`, `transactions`, `address_transactions`, `token_transfers`, `logs`, `internal_traces`)
- [x] ClickHouse **read queries** backing all pages & APIs (sub-50ms lookups on mega-addresses like USDT/Uniswap, plus token transfers, logs, internal traces, holders & daily charts)
- [x] PostgreSQL repository (`sqlx`) for durable mutable state (verified contracts, tokens, address labels, daily stats, unfinalized & forked blocks)
- [x] Two-tier finality & reorg query router (unfinalized tail in Postgres + `ethlambda`-anchored finality promotion + ClickHouse ledger rollback on reorg)
- [x] Parallel historical Mainnet backfill CLI (`crates/backfill` — `ethrex-scan backfill`, `import-contracts`, `import-labels`)

### 2. Smart Contract Verification & Full Contract Tab
- [x] **Sourcify v2 / Verifier Alliance** live verification & multi-file source/ABI sync (hundreds of thousands of verified Mainnet contracts on Day 1)
- [x] `POST /v2/api?module=contract&action=verifysourcecode` & `checkverifystatus` (real local `solc --standard-json` compilation, CBOR metadata stripping, immutable masking, exact/partial bytecode matching + Sourcify v2 fallback)
- [x] Automatic **Proxy Detection**: EIP-1167 minimal clones, EIP-1967 (implementation & beacon), OpenZeppelin Legacy (USDC), Gnosis Safe (`masterCopy()`), EIP-2535 Diamond (`facetAddresses()` + multi-facet ABI merging), and generic `implementation()`
- [x] Multi-file **syntax-highlighted** source code viewer with line numbers, compiler settings, match badge (`exact_match`, `partial_match`, `similar_match`), **Similar Contracts** `code_hash` auto-matching, proxy implementation banner, and full ABI JSON
- [x] Interactive **`Read Contract`** & **`Read as Proxy`** (`eth_call` form UI against `ethrex`)
- [x] Interactive **`Write Contract`** & **`Write as Proxy`** (browser wallet connect: Rabby, MetaMask)

### 3. Complete ABI, Calldata, Revert & Event Log Decoding
- [x] Full **OpenChain / 4byte signature lookup** (live cached fallback decoding for unverified contracts & events)
- [x] Full **verified ABI decoding** for Input Data (`Decode Input Data` table with parameter names, types, decoded values)
- [x] **Decoded Revert Reasons** (`Error(string)`, `Panic(uint256)` descriptions, custom error selectors)
- [x] Event Logs decoding with inline `Hex` / `Dec` switchers & decoded address links

### 4. Internal Transactions (`Internal Txns`)
- [x] On-demand `debug_traceTransaction` call tree + flattened internal tx indexing
- [x] `/tx/{hash}?tab=internaltx` (Etherscan-style internal value transfer list)
- [x] `/address/{addr}?tab=internaltx`
- [x] `/txsInternal` global internal transactions feed

### 5. Tokens, Portfolios, Holders & Spam Filtering
- [x] ERC-20 / ERC-721 / ERC-1155 transfer indexing + `/token/{addr}?a={holder}` holder filter with live `balanceOf()`
- [x] On-chain token metadata enricher (`name()`, `symbol()`, `decimals()`, `totalSupply()`)
- [x] **Top Token Holders** tab on `/token/{addr}` with supply percentage bars
- [ ] Full-history per-address USD portfolio & NFT media gallery + automated spam filter

### 6. Address Labels, ENS & Security Warnings
- [x] Seeded Mainnet labels + red **Security / Exploiter Alert Banners**
- [x] Live on-chain **ENS forward & reverse resolution** (search `vitalik.eth`, display primary ENS on addresses)
- [~] Open Git-backed **Community Address Labels Registry** + automated ScamSniffer/Chainabuse feeds (`address_labels` table + `ethrex-scan import-labels` CLI ready; scheduled feed sync next)

### 7. Complete Drop-In Etherscan V1 / V2 API Parity
- [x] `account`: `balance`, `balancemulti`, `txlist`, `txlistinternal`, `tokentx`, `tokennfttx`, `token1155tx`, `tokenbalance`
- [x] `contract`: `getabi`, `getsourcecode`, `verifysourcecode`, `checkverifystatus`
- [x] `transaction`: `getstatus`, `gettxreceiptstatus`
- [x] `block`: `getblockreward`, `getblockcountdown`
- [x] `logs`: `getLogs`
- [x] `proxy`: `eth_blockNumber`, `eth_getBlockByNumber`, `eth_getTransactionByHash`, `eth_getTransactionReceipt`, `eth_call`, `eth_getCode`, `eth_getStorageAt`, `eth_sendRawTransaction`
- [x] `stats` / `gastracker`: `gasoracle`, `ethprice`

---

## P1 — High-Value Features (Keeps Traders, Analysts & Devs From Switching Back)

- [x] **Rich DeFi Transaction Action Interpreter**: Uniswap V2/V3/V4, Aave V3 Supply/Borrow, Lido stETH Stake, WETH Wrap/Unwrap, CoW Protocol, ERC-4337 `UserOperations`, EIP-4844 Blobs, EIP-7702 Set-Code Delegations
- [ ] **Live Market & Historical USD Pricing**: Live ETH/USD + token prices + click-to-toggle historical USD value at tx timestamp
- [x] **Mempool / Pending Transactions (`/txsPending`)**: Live `ethrex` `txpool_content` / pending block feed + `/api/v1/txs/pending`
- [x] **Advanced Filter (`/advanced-filter`)**: Filter by address, from, to, method, tx type, status, min/max ETH, block range + 1-click CSV export
- [ ] **Address & Token Analytics (`/address/{addr}?tab=analytics`)**: ETH balance history, tx count, and gas spent charts
- [ ] **Top Accounts (`/accounts`)**: Ranked ETH rich list with labels & % of supply
- [x] **Token Approvals Checker & Revoker (`/tokenapprovalchecker`)**: Scan ERC-20 `Approval` logs, verify live on-chain `allowance()`, flag Unlimited risks, and revoke in 1 click via connected wallet
- [~] **Developer Utilities**:
  - [x] Unit Converter (`/unitconverter`)
  - [x] Broadcast Raw Transaction (`/pushTx` + `POST /api/v1/tx/broadcast`)
  - [ ] Verified Signatures (`/verifiedSignatures` — EIP-191 / EIP-712)
  - [ ] Contract Diff Checker (`/contractdiffchecker`)
  - [x] Bytecode to Opcode Disassembler (`/opcode-tool` + `POST /api/v1/disassemble`, full Cancun/Pectra opcodes)
- [x] **Network Charts & Stats (`/charts`)**: Daily Txns backed by real ClickHouse/Postgres `daily_stats` + `/api/v1/charts`
- [~] **Modern Ethereum Protocol Views**:
  - [x] EIP-4844 Blobs (`/blobs` + `/api/v1/blobs` + L2 rollup blob submitter leaderboard)
  - [ ] Beacon Withdrawals (`/txsBeaconWithdrawal`) & Beacon Deposits (`/txsBeaconDeposit`)
  - [x] EIP-7702 Pectra Set-Code (`type 0x04` Authorization List on `/tx/{hash}` + `0xef0100` Delegated EOA badge & Read/Write proxy on `/address/{addr}`) + ERC-4337 `UserOperations` action decoding
  - [x] Forked / Reorged Blocks (`/blocks_forked` + `/api/v1/blocks/forked`)

---

## P2 — Accounts & Where `ethrex-scan` Beats Etherscan

- [ ] **Optional Privacy-First Accounts**: Private name tags, address watchlists (webhook / Telegram / email alerts), API key portal
- [ ] **Embedded `ethrex-levm` Transaction Debugger (Tenderly killer, free & OSS)**:
  - Decoded hierarchical call tree with arguments, return values, per-call gas, and exact revert line
  - Net Balance Changes matrix + Decoded Storage State Diffs (variable names, old → new)
  - 1-click **Replay / Simulate Transaction** with modified calldata, caller, or block number
- [ ] **Native `ethlambda` Consensus Explorer**: Live slot/epoch finality, proposer index, attestations, sync committee, blob KZG proofs
- [ ] **1-Click Browser Redirect Extension**: Automatically open `etherscan.io/*` links in `ethrex-scan`
- [ ] **Automated Differential Parity CI Suite**: Field-by-field verification against 50 golden Mainnet fixtures + `forge verify-contract` E2E tests
