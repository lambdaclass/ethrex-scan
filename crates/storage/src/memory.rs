use crate::{ExplorerStore, PageResult};
use anyhow::Result;
use async_trait::async_trait;
use ethrex_scan_primitives::{
    Address, Block, ChainStats, ContractInfo, DailyStat, H256, InternalTx, LogEntry, TokenHolder,
    TokenInfo, TokenStandard, TokenTransfer, Transaction, format_utc_date, lookup_known_token,
    parse_hex_u128,
};
use parking_lot::RwLock;
use std::collections::{BTreeMap, HashMap};

struct Inner {
    blocks_by_num: BTreeMap<u64, Block>,
    blocks_by_hash: HashMap<H256, u64>,
    txs_by_hash: HashMap<H256, Transaction>,
    tx_order: Vec<H256>,
    txs_by_block: HashMap<u64, Vec<H256>>,
    txs_by_address: HashMap<Address, Vec<H256>>,
    token_transfers: Vec<TokenTransfer>,
    transfers_by_token: HashMap<Address, Vec<usize>>,
    transfers_by_address: HashMap<Address, Vec<usize>>,
    token_balances: HashMap<Address, HashMap<Address, u128>>,
    internal_txs: Vec<InternalTx>,
    internal_by_tx: HashMap<H256, Vec<usize>>,
    internal_by_address: HashMap<Address, Vec<usize>>,
    tokens: HashMap<Address, TokenInfo>,
    contracts: HashMap<Address, ContractInfo>,
    stats: ChainStats,
}

/// Ultra-fast in-memory indexed store (sub-microsecond lookups, zero setup).
/// Used as the hot unfinalized cache or standalone dev/fast-explorer backend.
pub struct MemoryStore {
    inner: RwLock<Inner>,
}

impl MemoryStore {
    pub fn new(chain_id: u64, network_name: String) -> Self {
        Self {
            inner: RwLock::new(Inner {
                blocks_by_num: BTreeMap::new(),
                blocks_by_hash: HashMap::new(),
                txs_by_hash: HashMap::new(),
                tx_order: Vec::new(),
                txs_by_block: HashMap::new(),
                txs_by_address: HashMap::new(),
                token_transfers: Vec::new(),
                transfers_by_token: HashMap::new(),
                transfers_by_address: HashMap::new(),
                token_balances: HashMap::new(),
                internal_txs: Vec::new(),
                internal_by_tx: HashMap::new(),
                internal_by_address: HashMap::new(),
                tokens: HashMap::new(),
                contracts: HashMap::new(),
                stats: ChainStats {
                    chain_id,
                    network_name,
                    head_block: 0,
                    safe_block: 0,
                    finalized_block: 0,
                    indexed_blocks: 0,
                    indexed_txs: 0,
                    indexed_token_transfers: 0,
                    base_fee_wei: 0,
                    priority_fee_wei: 0,
                    blob_base_fee_wei: 0,
                    tps: 0.0,
                    eth_price_usd: None,
                    eth_change_24h_pct: None,
                    ethrex_client_version: "ethrex".to_string(),
                    ethlambda_client_version: "ethlambda".to_string(),
                    beacon_head_slot: 0,
                    beacon_head_epoch: 0,
                    beacon_finalized_epoch: 0,
                    beacon_justified_epoch: 0,
                    beacon_sync_distance: 0,
                    beacon_connected: false,
                    daily_tx_history: Vec::new(),
                },
            }),
        }
    }
}

/// Transactions per UTC day over the given blocks, for the last 14 days that have any.
fn daily_tx_history<'a>(blocks: impl Iterator<Item = &'a Block>) -> Vec<DailyStat> {
    let mut days: BTreeMap<u64, u64> = BTreeMap::new();
    for block in blocks {
        *days.entry(block.timestamp / 86_400).or_default() += u64::from(block.tx_count);
    }
    let skip = days.len().saturating_sub(14);
    days.into_iter()
        .skip(skip)
        .map(|(day, tx_count)| DailyStat {
            date: format_utc_date(day * 86_400),
            tx_count,
        })
        .collect()
}

fn paginate<T: Clone>(items: &[T], page: usize, page_size: usize) -> PageResult<T> {
    let page = page.max(1);
    let page_size = page_size.clamp(1, 100);
    let total = items.len();
    let start = (page - 1).saturating_mul(page_size);
    let slice = if start >= total {
        Vec::new()
    } else {
        let end = (start + page_size).min(total);
        items[start..end].to_vec()
    };
    PageResult {
        items: slice,
        total,
        page,
        page_size,
    }
}

#[async_trait]
impl ExplorerStore for MemoryStore {
    async fn insert_block_with_txs(&self, block: Block, txs: Vec<Transaction>) -> Result<()> {
        let mut guard = self.inner.write();
        let num = block.number;
        let hash = block.hash;
        if guard.blocks_by_num.contains_key(&num) {
            return Ok(());
        }
        guard.blocks_by_hash.insert(hash, num);
        guard.blocks_by_num.insert(num, block);

        let mut block_hashes = Vec::with_capacity(txs.len());
        for tx in txs {
            let tx_hash = tx.hash;
            block_hashes.push(tx_hash);
            guard.tx_order.push(tx_hash);

            guard
                .txs_by_address
                .entry(tx.from)
                .or_default()
                .push(tx_hash);
            if let Some(to) = tx.to
                && to != tx.from
            {
                guard.txs_by_address.entry(to).or_default().push(tx_hash);
            }
            if let Some(created) = tx.created_contract {
                guard
                    .txs_by_address
                    .entry(created)
                    .or_default()
                    .push(tx_hash);
            }

            for transfer in &tx.token_transfers {
                let idx = guard.token_transfers.len();
                let token_addr = transfer.token_address;
                let from = transfer.from;
                let to = transfer.to;
                guard.token_transfers.push(transfer.clone());
                guard
                    .transfers_by_token
                    .entry(token_addr)
                    .or_default()
                    .push(idx);
                guard
                    .transfers_by_address
                    .entry(from)
                    .or_default()
                    .push(idx);
                if to != from {
                    guard.transfers_by_address.entry(to).or_default().push(idx);
                }
                if transfer.standard == TokenStandard::Erc20 {
                    let amt = parse_hex_u128(&transfer.amount_hex);
                    let holders = guard.token_balances.entry(token_addr).or_default();
                    if !from.is_zero() {
                        let bal = holders.entry(from).or_insert(0);
                        *bal = bal.saturating_sub(amt);
                    }
                    if !to.is_zero() {
                        let bal = holders.entry(to).or_insert(0);
                        *bal = bal.saturating_add(amt);
                    }
                }
                let entry = guard.tokens.entry(token_addr).or_insert_with(|| {
                    lookup_known_token(&token_addr)
                        .cloned()
                        .unwrap_or_else(|| TokenInfo {
                            address: token_addr,
                            standard: transfer.standard,
                            name: format!("Token {}", token_addr.short()),
                            symbol: "TOKEN".to_string(),
                            decimals: 18,
                            total_supply_hex: None,
                            transfers_count: 0,
                        })
                });
                entry.transfers_count += 1;
            }

            guard.txs_by_hash.insert(tx_hash, tx);
        }

        guard.txs_by_block.insert(num, block_hashes);
        guard.stats.indexed_blocks = guard.blocks_by_num.len() as u64;
        guard.stats.indexed_txs = guard.txs_by_hash.len() as u64;
        guard.stats.indexed_token_transfers = guard.token_transfers.len() as u64;
        if num > guard.stats.head_block {
            guard.stats.head_block = num;
        }
        Ok(())
    }

    async fn rollback_from_block(&self, block_number: u64) -> Result<()> {
        let mut guard = self.inner.write();
        let to_remove: Vec<u64> = guard
            .blocks_by_num
            .range(block_number..)
            .map(|(k, _)| *k)
            .collect();
        for num in to_remove {
            if let Some(block) = guard.blocks_by_num.remove(&num) {
                guard.blocks_by_hash.remove(&block.hash);
            }
            if let Some(hashes) = guard.txs_by_block.remove(&num) {
                for h in hashes {
                    guard.txs_by_hash.remove(&h);
                }
            }
        }
        let valid_hashes: std::collections::HashSet<H256> =
            guard.txs_by_hash.keys().copied().collect();
        guard.tx_order.retain(|h| valid_hashes.contains(h));
        for list in guard.txs_by_address.values_mut() {
            list.retain(|h| valid_hashes.contains(h));
        }
        guard.stats.indexed_blocks = guard.blocks_by_num.len() as u64;
        guard.stats.indexed_txs = guard.txs_by_hash.len() as u64;
        if let Some((&top, _)) = guard.blocks_by_num.iter().next_back() {
            guard.stats.head_block = top;
        }
        Ok(())
    }

    async fn get_block_by_number(&self, number: u64) -> Result<Option<Block>> {
        Ok(self.inner.read().blocks_by_num.get(&number).cloned())
    }

    async fn get_block_by_hash(&self, hash: H256) -> Result<Option<Block>> {
        let guard = self.inner.read();
        Ok(guard
            .blocks_by_hash
            .get(&hash)
            .and_then(|n| guard.blocks_by_num.get(n))
            .cloned())
    }

    async fn list_blocks(&self, page: usize, page_size: usize) -> Result<PageResult<Block>> {
        let guard = self.inner.read();
        let all: Vec<Block> = guard.blocks_by_num.values().rev().cloned().collect();
        Ok(paginate(&all, page, page_size))
    }

    async fn get_tx(&self, hash: H256) -> Result<Option<Transaction>> {
        Ok(self.inner.read().txs_by_hash.get(&hash).cloned())
    }

    async fn list_txs(
        &self,
        block_filter: Option<u64>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<Transaction>> {
        let guard = self.inner.read();
        let hashes: Vec<H256> = if let Some(bnum) = block_filter {
            guard.txs_by_block.get(&bnum).cloned().unwrap_or_default()
        } else if let Some(addr) = address_filter {
            guard
                .txs_by_address
                .get(&addr)
                .map(|v| v.iter().rev().copied().collect())
                .unwrap_or_default()
        } else {
            guard.tx_order.iter().rev().copied().collect()
        };

        let page_hashes = paginate(&hashes, page, page_size);
        let items = page_hashes
            .items
            .into_iter()
            .filter_map(|h| guard.txs_by_hash.get(&h).cloned())
            .collect();
        Ok(PageResult {
            items,
            total: page_hashes.total,
            page: page_hashes.page,
            page_size: page_hashes.page_size,
        })
    }

    async fn list_token_transfers(
        &self,
        token_filter: Option<Address>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<TokenTransfer>> {
        let guard = self.inner.read();
        let indices: Vec<usize> = match (token_filter, address_filter) {
            (Some(tok), Some(addr)) => guard
                .transfers_by_token
                .get(&tok)
                .map(|idxs| {
                    idxs.iter()
                        .rev()
                        .copied()
                        .filter(|&i| {
                            let t = &guard.token_transfers[i];
                            t.from == addr || t.to == addr
                        })
                        .collect()
                })
                .unwrap_or_default(),
            (Some(tok), None) => guard
                .transfers_by_token
                .get(&tok)
                .map(|idxs| idxs.iter().rev().copied().collect())
                .unwrap_or_default(),
            (None, Some(addr)) => guard
                .transfers_by_address
                .get(&addr)
                .map(|idxs| idxs.iter().rev().copied().collect())
                .unwrap_or_default(),
            (None, None) => (0..guard.token_transfers.len()).rev().collect(),
        };
        let page_idxs = paginate(&indices, page, page_size);
        let items = page_idxs
            .items
            .into_iter()
            .map(|i| guard.token_transfers[i].clone())
            .collect();
        Ok(PageResult {
            items,
            total: page_idxs.total,
            page: page_idxs.page,
            page_size: page_idxs.page_size,
        })
    }

    async fn insert_internal_txs(&self, txs: Vec<InternalTx>) -> Result<()> {
        let mut guard = self.inner.write();
        for itx in txs {
            let idx = guard.internal_txs.len();
            let txh = itx.tx_hash;
            let from = itx.from;
            let to = itx.to;
            guard.internal_txs.push(itx);
            guard.internal_by_tx.entry(txh).or_default().push(idx);
            guard.internal_by_address.entry(from).or_default().push(idx);
            if let Some(to_addr) = to
                && to_addr != from
            {
                guard
                    .internal_by_address
                    .entry(to_addr)
                    .or_default()
                    .push(idx);
            }
        }
        Ok(())
    }

    async fn list_internal_txs(
        &self,
        tx_filter: Option<H256>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<InternalTx>> {
        let guard = self.inner.read();
        let indices: Vec<usize> = if let Some(txh) = tx_filter {
            guard.internal_by_tx.get(&txh).cloned().unwrap_or_default()
        } else if let Some(addr) = address_filter {
            guard
                .internal_by_address
                .get(&addr)
                .map(|v| v.iter().rev().copied().collect())
                .unwrap_or_default()
        } else {
            (0..guard.internal_txs.len()).rev().collect()
        };
        let page_idxs = paginate(&indices, page, page_size);
        let items = page_idxs
            .items
            .into_iter()
            .map(|i| guard.internal_txs[i].clone())
            .collect();
        Ok(PageResult {
            items,
            total: page_idxs.total,
            page: page_idxs.page,
            page_size: page_idxs.page_size,
        })
    }

    async fn list_token_holders(&self, token: Address, limit: usize) -> Result<Vec<TokenHolder>> {
        let guard = self.inner.read();
        let Some(map) = guard.token_balances.get(&token) else {
            return Ok(Vec::new());
        };
        let mut rows: Vec<(Address, u128)> = map
            .iter()
            .filter(|(_, b)| **b > 0)
            .map(|(&a, &b)| (a, b))
            .collect();
        rows.sort_by_key(|(_, b)| std::cmp::Reverse(*b));
        let total: u128 = rows.iter().map(|(_, b)| *b).sum();
        Ok(rows
            .into_iter()
            .take(limit)
            .map(|(address, balance_raw)| TokenHolder {
                address,
                balance_raw,
                share_pct: if total == 0 {
                    0.0
                } else {
                    (balance_raw as f64 / total as f64) * 100.0
                },
            })
            .collect())
    }

    async fn list_logs(
        &self,
        address_filter: Option<Address>,
        topic0_filter: Option<H256>,
        limit: usize,
    ) -> Result<Vec<LogEntry>> {
        let guard = self.inner.read();
        let mut out = Vec::new();
        for h in guard.tx_order.iter().rev() {
            if let Some(tx) = guard.txs_by_hash.get(h) {
                for log in &tx.logs {
                    if let Some(addr) = address_filter
                        && log.address != addr
                    {
                        continue;
                    }
                    if let Some(t0) = topic0_filter
                        && log.topics.first() != Some(&t0)
                    {
                        continue;
                    }
                    out.push(log.clone());
                    if out.len() >= limit {
                        return Ok(out);
                    }
                }
            }
        }
        Ok(out)
    }

    async fn get_token_info(&self, address: Address) -> Result<Option<TokenInfo>> {
        let guard = self.inner.read();
        if let Some(tok) = guard.tokens.get(&address) {
            return Ok(Some(tok.clone()));
        }
        Ok(lookup_known_token(&address).cloned())
    }

    async fn upsert_token_info(&self, info: TokenInfo) -> Result<()> {
        self.inner.write().tokens.insert(info.address, info);
        Ok(())
    }

    async fn list_tokens(&self, limit: usize) -> Result<Vec<TokenInfo>> {
        let guard = self.inner.read();
        let mut list: Vec<TokenInfo> = guard.tokens.values().cloned().collect();
        list.sort_by_key(|a| std::cmp::Reverse(a.transfers_count));
        list.truncate(limit);
        Ok(list)
    }

    async fn get_contract(&self, address: Address) -> Result<Option<ContractInfo>> {
        Ok(self.inner.read().contracts.get(&address).cloned())
    }

    async fn find_contract_by_code_hash(&self, code_hash: H256) -> Result<Option<ContractInfo>> {
        let guard = self.inner.read();
        Ok(guard
            .contracts
            .values()
            .find(|c| c.verified && c.code_hash == Some(code_hash))
            .cloned())
    }

    async fn upsert_contract(&self, info: ContractInfo) -> Result<()> {
        self.inner.write().contracts.insert(info.address, info);
        Ok(())
    }

    async fn list_verified_contracts(&self, limit: usize) -> Result<Vec<ContractInfo>> {
        let guard = self.inner.read();
        Ok(guard
            .contracts
            .values()
            .filter(|c| c.verified)
            .take(limit)
            .cloned()
            .collect())
    }

    async fn get_stats(&self) -> Result<ChainStats> {
        let guard = self.inner.read();
        let mut stats = guard.stats.clone();
        stats.daily_tx_history = daily_tx_history(guard.blocks_by_num.values());
        Ok(stats)
    }

    async fn update_stats(&self, stats: ChainStats) -> Result<()> {
        self.inner.write().stats = stats;
        Ok(())
    }
}
