# ethrex-scan Feature Parity & Roadmap vs. Etherscan

This document tracks every feature Etherscan offers that we must build to achieve **100% drop-in parity**, plus the **next-gen upgrades** (`ethrex-levm` debugging, `ethlambda` consensus telemetry, zero ads, open labels) where `ethrex-scan` beats Etherscan.

Status legend:
- `[x]` Implemented (MVP / live)
- `[~]` Partial (basic version exists; production upgrade required)
- `[ ]` Missing (required)

---

## P0 — Must-Have Blockers (Users Bounce Back to Etherscan Without These)

### 1. Persistent Full Mainnet Storage & Backfill
- [x] ClickHouse write pipeline (`blocks`, `transactions`, `address_transactions`)
- [x] ClickHouse **read queries** backing all pages & APIs (sub-50ms lookups on mega-addresses like USDT/Uniswap)
- [x] PostgreSQL repository (`sqlx`) for durable mutable state (verified contracts, tokens, daily stats, unfinalized blocks)
- [ ] Two-tier finality & reorg query router (unfinalized tail in Postgres/Valkey + immutable finalized partitions in ClickHouse)
- [ ] Parallel historical Mainnet backfill (`0 → tip`) directly from `ethrex` storage / Cryo Parquet dumps

### 2. Smart Contract Verification & Full Contract Tab
- [x] **Sourcify v2 / Verifier Alliance** live verification & multi-file source/ABI sync (hundreds of thousands of verified Mainnet contracts on Day 1)
- [~] `POST /v2/api?module=contract&action=verifysourcecode` & `checkverifystatus` (Sourcify + submission store; sandboxed local `solc`/`vyper` container compilation next)
- [x] Automatic **Proxy Detection**: EIP-1967 (implementation & beacon), EIP-1167 minimal clones, OpenZeppelin Legacy (USDC)
- [x] Multi-file source code viewer, compiler settings, match badge, proxy implementation banner, and full ABI JSON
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
- [ ] Open Git-backed **Community Address Labels Registry** + automated ScamSniffer/Chainabuse feeds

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

- [ ] **Rich DeFi Transaction Action Interpreter**: Uniswap V2/V3/V4, Curve, Balancer, 1inch, CoW Swap, Aave, Compound, Lido, EigenLayer, Seaport/Blur NFT trades, L2 bridges, ENS, Safe multisig
- [ ] **Live Market & Historical USD Pricing**: Live ETH/USD + token prices + click-to-toggle historical USD value at tx timestamp
- [ ] **Mempool / Pending Transactions (`/txsPending`)**: Live `ethrex` txpool stream + dropped/replaced tx tracking
- [ ] **Advanced Filter (`/advanced-filter`)**: Filter by address, method, token, date range, min/max amount + bulk CSV export
- [ ] **Address & Token Analytics (`/address/{addr}?tab=analytics`)**: ETH balance history, tx count, and gas spent charts
- [ ] **Top Accounts (`/accounts`)**: Ranked ETH rich list with labels & % of supply
- [ ] **Token Approvals Checker & Revoker (`/tokenapprovalchecker`)**: Inspect and revoke ERC-20/721/1155 approvals
- [ ] **Developer Utilities**:
  - [x] Unit Converter (`/unitconverter`)
  - [ ] Broadcast Raw Transaction (`/pushTx`)
  - [ ] Verified Signatures (`/verifiedSignatures` — EIP-191 / EIP-712)
  - [ ] Contract Diff Checker (`/contractdiffchecker`)
  - [ ] Bytecode to Opcode Disassembler (`/opcode-tool`)
- [ ] **Network Charts & Stats (`/charts`)**: Daily Txns, Active Addresses, Avg Gas Price, Block Size, Burnt ETH, Blob Usage
- [ ] **Modern Ethereum Protocol Views**:
  - [ ] EIP-4844 Blobs (`/blobs`, `/blob/{versioned_hash}`, rollup blob submitters)
  - [ ] Beacon Withdrawals (`/txsBeaconWithdrawal`) & Beacon Deposits (`/txsBeaconDeposit`)
  - [ ] ERC-4337 Account Abstraction (`UserOperations`) & EIP-7702 Delegated EOA badges
  - [ ] Forked / Reorged Blocks (`/blocks_forked`)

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
