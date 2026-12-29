use crate::{ExplorerStore, PageResult, StatsUpdate, page_bounds};
use anyhow::Result;
use async_trait::async_trait;
use ethrex_scan_primitives::{
    Address, Block, ChainStats, ContractInfo, DailyStat, H256, InternalTx, LogEntry, TokenHolder,
    TokenInfo, TokenStandard, TokenTransfer, Transaction, format_utc_date, lookup_known_token,
};
use parking_lot::RwLock;
use std::collections::{BTreeMap, HashMap, HashSet};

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
    internal_txs: Vec<InternalTx>,
    internal_by_tx: HashMap<H256, Vec<usize>>,
    internal_by_address: HashMap<Address, Vec<usize>>,
    tokens: HashMap<Address, TokenInfo>,
    contracts: HashMap<Address, ContractInfo>,
    stats: ChainStats,
}

impl Inner {
    fn index_transfer(&mut self, transfer: TokenTransfer) {
        let idx = self.token_transfers.len();
        let (token, from, to) = (transfer.token_address, transfer.from, transfer.to);
        self.transfers_by_token.entry(token).or_default().push(idx);
        self.transfers_by_address.entry(from).or_default().push(idx);
        if to != from {
            self.transfers_by_address.entry(to).or_default().push(idx);
        }
        let info = self.tokens.entry(token).or_insert_with(|| {
            lookup_known_token(&token)
                .cloned()
                .unwrap_or_else(|| TokenInfo::unknown(token, transfer.standard))
        });
        info.transfers_count += 1;
        self.token_transfers.push(transfer);
    }

    fn index_internal_tx(&mut self, tx: InternalTx) {
        let idx = self.internal_txs.len();
        self.internal_by_tx.entry(tx.tx_hash).or_default().push(idx);
        self.internal_by_address
            .entry(tx.from)
            .or_default()
            .push(idx);
        if let Some(to) = tx.to
            && to != tx.from
        {
            self.internal_by_address.entry(to).or_default().push(idx);
        }
        self.internal_txs.push(tx);
    }
}

/// Ultra-fast in-memory indexed store (sub-microsecond lookups, zero setup).
/// Used as the hot unfinalized cache or standalone dev/fast-explorer backend.
pub struct MemoryStore {
    inner: RwLock<Inner>,
}

impl Default for MemoryStore {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryStore {
    pub fn new() -> Self {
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
                internal_txs: Vec::new(),
                internal_by_tx: HashMap::new(),
                internal_by_address: HashMap::new(),
                tokens: HashMap::new(),
                contracts: HashMap::new(),
                stats: ChainStats::unknown(),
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
    let (page, page_size) = page_bounds(page, page_size);
    let start = (page - 1).saturating_mul(page_size).min(items.len());
    let end = start.saturating_add(page_size).min(items.len());
    PageResult {
        items: items[start..end].to_vec(),
        total: Some(items.len()),
        has_more: end < items.len(),
        page,
        page_size,
    }
}

impl MemoryStore {
    /// The blocks from `number` on.
    pub(crate) fn blocks_from(&self, number: u64) -> Vec<Block> {
        let guard = self.inner.read();
        let blocks = guard.blocks_by_num.range(number..);
        blocks.map(|(_, block)| block.clone()).collect()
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
                guard.index_transfer(transfer.clone());
            }

            guard.txs_by_hash.insert(tx_hash, tx);
        }

        guard.txs_by_block.insert(num, block_hashes);
        guard.stats.indexed_blocks = guard.blocks_by_num.len() as u64;
        guard.stats.indexed_txs = guard.txs_by_hash.len() as u64;
        guard.stats.indexed_token_transfers = Some(guard.token_transfers.len() as u64);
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
        let valid_hashes: HashSet<H256> = guard.txs_by_hash.keys().copied().collect();
        guard.tx_order.retain(|h| valid_hashes.contains(h));
        for list in guard.txs_by_address.values_mut() {
            list.retain(|h| valid_hashes.contains(h));
        }
        guard.txs_by_address.retain(|_, list| !list.is_empty());

        // Positions in the lists below change, so build them and what depends on them again.
        let transfers = std::mem::take(&mut guard.token_transfers);
        guard.transfers_by_token.clear();
        guard.transfers_by_address.clear();
        for token in guard.tokens.values_mut() {
            token.transfers_count = 0;
        }
        for transfer in transfers {
            if transfer.block_number < block_number {
                guard.index_transfer(transfer);
            }
        }
        let internal_txs = std::mem::take(&mut guard.internal_txs);
        guard.internal_by_tx.clear();
        guard.internal_by_address.clear();
        for tx in internal_txs {
            if tx.block_number < block_number {
                guard.index_internal_tx(tx);
            }
        }

        guard.stats.indexed_blocks = guard.blocks_by_num.len() as u64;
        guard.stats.indexed_txs = guard.txs_by_hash.len() as u64;
        guard.stats.indexed_token_transfers = Some(guard.token_transfers.len() as u64);
        guard.stats.head_block = guard.blocks_by_num.keys().next_back().copied().unwrap_or(0);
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
            let mut hashes = guard.txs_by_block.get(&bnum).cloned().unwrap_or_default();
            if let Some(address) = address_filter {
                hashes.retain(|h| {
                    guard
                        .txs_by_hash
                        .get(h)
                        .is_some_and(|t| t.involves(address))
                });
            }
            hashes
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
            has_more: page_hashes.has_more,
            page: page_hashes.page,
            page_size: page_hashes.page_size,
        })
    }

    async fn list_token_transfers(
        &self,
        token_filter: Option<Address>,
        address_filter: Option<Address>,
        standard: Option<TokenStandard>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<TokenTransfer>> {
        let guard = self.inner.read();
        let mut indices: Vec<usize> = match (token_filter, address_filter) {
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
        if let Some(standard) = standard {
            indices.retain(|&i| guard.token_transfers[i].standard == standard);
        }
        let page_idxs = paginate(&indices, page, page_size);
        let items = page_idxs
            .items
            .into_iter()
            .map(|i| guard.token_transfers[i].clone())
            .collect();
        Ok(PageResult {
            items,
            total: page_idxs.total,
            has_more: page_idxs.has_more,
            page: page_idxs.page,
            page_size: page_idxs.page_size,
        })
    }

    async fn insert_internal_txs(&self, txs: Vec<InternalTx>) -> Result<()> {
        let mut guard = self.inner.write();
        // Two requests can trace the same transaction at once. Its calls are always stored
        // together, so what is there is complete.
        let known: HashSet<H256> = txs
            .iter()
            .map(|t| t.tx_hash)
            .filter(|hash| guard.internal_by_tx.contains_key(hash))
            .collect();
        for tx in txs {
            if !known.contains(&tx.tx_hash) {
                guard.index_internal_tx(tx);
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
            has_more: page_idxs.has_more,
            page: page_idxs.page,
            page_size: page_idxs.page_size,
        })
    }

    async fn list_token_holders(&self, token: Address, limit: usize) -> Result<Vec<TokenHolder>> {
        let guard = self.inner.read();
        let transfers = guard.transfers_by_token.get(&token).into_iter().flatten();
        let erc20 = transfers
            .map(|&i| &guard.token_transfers[i])
            .filter(|t| t.standard == TokenStandard::Erc20);
        crate::holders::rank(erc20, limit)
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
        let mut guard = self.inner.write();
        // The count belongs to the index, which may have moved on since `info` was read.
        let known = guard.tokens.get(&info.address);
        let transfers_count = known.map_or(0, |t| t.transfers_count);
        let info = TokenInfo {
            transfers_count,
            ..info
        };
        guard.tokens.insert(info.address, info);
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

    async fn update_stats(&self, update: StatsUpdate) -> Result<()> {
        update(&mut self.inner.write().stats);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_calls_of_a_transaction_are_stored_once() {
        let store = MemoryStore::new();
        let call = |id: &str| InternalTx {
            block_number: 1,
            tx_hash: H256([1; 32]),
            trace_id: id.to_string(),
            call_type: "CALL".to_string(),
            from: Address::ZERO,
            to: None,
            value_wei: 0,
            gas: 0,
            gas_used: 0,
            is_error: false,
            error: None,
            timestamp: 0,
        };
        for _ in 0..2 {
            let calls = vec![call("0"), call("1")];
            store.insert_internal_txs(calls).await.unwrap();
        }
        let page = store.list_internal_txs(None, None, 1, 25).await.unwrap();
        assert_eq!(page.total, Some(2));
    }
}
