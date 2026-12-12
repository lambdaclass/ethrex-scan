# ethrex-scan Feature Parity & Roadmap vs. Etherscan

This document tracks every feature Etherscan offers that we must build to achieve **100% drop-in parity**, plus the **next-gen upgrades** (`ethrex-levm` debugging, `ethlambda` consensus telemetry, zero ads, open labels) where `ethrex-scan` beats Etherscan.

Status legend:
- `[x]` Implemented (MVP / live)
- `[~]` Partial (basic version exists; production upgrade required)
- `[ ]` Missing (required)

---

## P0 — Must-Have Blockers (Users Bounce Back to Etherscan Without These)

### 1. Persistent Full Mainnet Storage & Backfill
- [~] ClickHouse write pipeline (`blocks`, `transactions`, `address_transactions`)
- [ ] ClickHouse **read queries** backing all pages & APIs (sub-50ms lookups on mega-addresses like USDT/Uniswap)
- [ ] PostgreSQL repository for mutable state (verified contracts, tokens, labels, verification jobs, API keys)
- [ ] Two-tier finality & reorg query router (unfinalized tail in Postgres/Valkey + immutable finalized partitions in ClickHouse)
- [ ] Parallel historical Mainnet backfill (`0 → tip`) directly from `ethrex` storage / Cryo Parquet dumps

### 2. Smart Contract Verification & Full Contract Tab
- [ ] **Sourcify v2 / Verifier Alliance** bulk corpus sync (hundreds of thousands of verified Mainnet contracts on Day 1)
- [ ] Sandboxed `solc` (`standard-json-input`, multi-file, flattened) & `vyper` verification workers
- [ ] Exact match + partial match (auxdata/immutables masked) + automatic **Similar Contracts** bytecode-hash matching
- [ ] Automatic **Proxy Detection**: EIP-1967 (implementation & admin), EIP-1167 minimal clones, Beacon, Diamond (EIP-2535), Gnosis Safe
- [ ] Multi-file syntax-highlighted source code viewer, compiler settings, decoded constructor arguments, ABI copy/export
- [ ] Interactive **`Read Contract`** & **`Read as Proxy`** (`eth_call` form UI with tuple/array rendering)
- [ ] Interactive **`Write Contract`** & **`Write as Proxy`** (EIP-6963 browser wallet connect: Rabby, MetaMask, Frame)

### 3. Complete ABI, Calldata, Revert & Event Log Decoding
- [~] Static 4-byte method selector & core event decoding (~30 methods / 8 events)
- [ ] Full **OpenChain / 4byte signature dictionary** (fallback decoding for unverified contracts)
- [ ] Full **verified ABI decoding** for Input Data (`Decode Input Data` table with parameter names, types, nested structs/arrays)
- [ ] **Decoded Revert Reasons** (`Error(string)`, `Panic(uint256)` descriptions, custom Solidity errors)
- [ ] Full verified ABI decoding on Event Logs (`Hex` / `Dec` / `Text` / `Address` inline per-parameter switchers)

### 4. Internal Transactions (`Internal Txns`)
- [~] On-demand `debug_traceTransaction` call tree on `/tx/{hash}?tab=traces`
- [ ] Block-level internal call extraction from `ethrex` (`CALL`, `DELEGATECALL`, `STATICCALL`, `CREATE`, `CREATE2`, `SELFDESTRUCT`)
- [ ] `/tx/{hash}?tab=internaltx` (Etherscan-style internal value transfer list)
- [ ] `/address/{addr}?tab=internaltx` (critical for ETH received via routers, multisigs, bridges, MEV)
- [ ] `/txsInternal` global internal transactions feed

### 5. Tokens, Portfolios, Holders & Spam Filtering
- [~] ERC-20 / ERC-721 / ERC-1155 transfer indexing + `/token/{addr}?a={holder}` holder filter
- [ ] On-chain token metadata enricher (`name()`, `symbol()`, `decimals()`, `totalSupply()`, NFT `tokenURI` + media)
- [ ] Indexed per-address token balances + live USD valuation in `/address/{addr}` **Token Holdings** dropdown
- [ ] **Top Token Holders** tab on `/token/{addr}` with supply percentage bars & total holder count
- [ ] **NFT Inventory & NFT Transfers** tabs on `/address/{addr}` + `/nft/{addr}/{tokenId}` item page
- [ ] Automated **Spam / Scam Airdrop Filter** (hiding zero-liquidity phishing tokens by default)

### 6. Address Labels, ENS & Security Warnings
- [~] Seeded Mainnet labels (~35 builders, tokens, routers, exchanges)
- [ ] Live **ENS forward & reverse resolution** (search `vitalik.eth`, display primary ENS on every address)
- [ ] Open Git-backed **Community Address Labels Registry** + DefiLlama protocol imports
- [ ] **Red Phishing / Exploiter / Scam Token Alert Banners** (ScamSniffer, Chainabuse, Forta feeds)

### 7. Complete Drop-In Etherscan V1 / V2 API Parity
- [~] Basic `/api` & `/v2/api` (`balance`, `txlist`, `tokentx`, `getblockreward`, `gasoracle`, `proxy` basics)
- [ ] `account`: `balancemulti`, `txlistinternal`, `tokennfttx`, `token1155tx`, `tokenbalance`, `getminedblocks`, `fundedby`
- [ ] `contract`: `getsourcecode`, `getcontractcreation`, `verifysourcecode`, `checkverifystatus`, `verifyproxycontract`
- [ ] `transaction`: `getstatus`, `gettxreceiptstatus`
- [ ] `block`: `getblockcountdown`, `getblocknobytime`
- [ ] `logs`: `getLogs` (address + topic0..3 + fromBlock/toBlock)
- [ ] `proxy`: `eth_call`, `eth_getStorageAt`, `eth_getCode`, `eth_estimateGas`, `eth_sendRawTransaction`
- [ ] `stats`: `ethsupply`, `ethsupply2`, `ethprice`, `chainsize`, `nodecount`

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
