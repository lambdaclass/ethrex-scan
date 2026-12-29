pub mod clickhouse;
mod holders;
pub mod hybrid;
pub mod memory;
pub mod postgres;
#[cfg(test)]
mod test_data;

use anyhow::{Result, bail};
use async_trait::async_trait;
use ethrex_scan_primitives::{
    Address, AddressLabelRecord, Block, ChainStats, ContractInfo, ForkedBlock, H256, InternalTx,
    LogEntry, TokenHolder, TokenInfo, TokenStandard, TokenTransfer, Transaction, format_u64_commas,
    lookup_label_record, register_labels,
};

/// The largest page a store returns.
pub const MAX_PAGE_SIZE: usize = 500;

/// Brings a requested page and page size into the allowed range. Requests come from URLs.
pub(crate) fn page_bounds(page: usize, page_size: usize) -> (usize, usize) {
    (page.max(1), page_size.clamp(1, MAX_PAGE_SIZE))
}

#[derive(Debug, Clone)]
pub struct PageResult<T> {
    pub items: Vec<T>,
    /// Number of all items, if it is known.
    pub total: Option<usize>,
    /// There is a next page.
    pub has_more: bool,
    pub page: usize,
    pub page_size: usize,
}

impl<T> PageResult<T> {
    /// Page `page`, counted from 1, of a complete list.
    pub fn from_all(all: Vec<T>, page: usize, page_size: usize) -> Self {
        let (page, page_size) = page_bounds(page, page_size);
        let total = all.len();
        let start = (page - 1).saturating_mul(page_size);
        Self {
            items: all.into_iter().skip(start).take(page_size).collect(),
            total: Some(total),
            has_more: total > start.saturating_add(page_size),
            page,
            page_size,
        }
    }

    /// Makes a page of `rows`, which were read from the start of the page on, with one row more
    /// than the page has. That row says that there is a next page, but not how many.
    pub(crate) fn from_rows(rows: Vec<T>, page: usize, page_size: usize) -> Self {
        let before = (page - 1).saturating_mul(page_size);
        let has_more = rows.len() > page_size;
        // An empty page behind the first one does not say where the list ended.
        let ends_here = !has_more && (page == 1 || !rows.is_empty());
        Self {
            total: ends_here.then(|| before + rows.len()),
            items: rows.into_iter().take(page_size).collect(),
            has_more,
            page,
            page_size,
        }
    }

    /// The total as text, such as `1,234` or `more than 25`.
    pub fn total_text(&self) -> String {
        match self.total {
            Some(total) => format_u64_commas(total as u64),
            None if self.has_more => {
                let seen = self.page.saturating_mul(self.page_size);
                format!("more than {}", format_u64_commas(seen as u64))
            }
            None => "not known".to_string(),
        }
    }

    /// The number of the last page, if it is known.
    pub fn last_page(&self) -> Option<usize> {
        self.total
            .map(|total| total.div_ceil(self.page_size).max(1))
    }
}

/// A change to some fields of [`ChainStats`].
pub type StatsUpdate = Box<dyn FnOnce(&mut ChainStats) + Send>;

/// A block that the ledger has completely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredBlock {
    pub number: u64,
    pub hash: H256,
    pub parent_hash: H256,
}

/// The first and the last block of the ledger. All blocks between them are there, and each is the
/// child of the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedgerRange {
    pub first: StoredBlock,
    pub last: StoredBlock,
}

#[async_trait]
pub trait ExplorerStore: Send + Sync {
    fn backend_name(&self) -> String {
        "memory".to_string()
    }

    async fn insert_block_with_txs(&self, block: Block, txs: Vec<Transaction>) -> Result<()>;
    async fn rollback_from_block(&self, block_number: u64) -> Result<()>;

    /// Checks that the ledger is one chain without gaps, and says how far it goes. `None` if it
    /// has no blocks. Fails without a ledger.
    async fn check_ledger(&self) -> Result<Option<LedgerRange>> {
        bail!("no ClickHouse ledger is configured")
    }

    /// Extends the ledger downwards with blocks in descending order, the first of which is the
    /// parent of its first block. What an interrupted call has left does not count as stored.
    async fn prepend_blocks(&self, _blocks: Vec<(Block, Vec<Transaction>)>) -> Result<()> {
        bail!("no ClickHouse ledger is configured")
    }

    /// Deletes what an interrupted [`Self::prepend_blocks`] has left before `first_block`.
    async fn delete_unfinished_before(&self, _first_block: u64) -> Result<()> {
        bail!("no ClickHouse ledger is configured")
    }

    /// The newest blocks of the ledger, oldest first, so that indexing goes on after a restart.
    /// `None` without a ledger, when nothing outlives this process.
    async fn ledger_tail(&self, _limit: usize) -> Result<Option<Vec<StoredBlock>>> {
        Ok(None)
    }

    /// Whether a block is in the index, whatever a list with filters shows of it.
    async fn is_indexed(&self, number: u64) -> Result<bool> {
        Ok(self.get_block_by_number(number).await?.is_some())
    }

    /// A complete block, `None` if only the node has all of it.
    async fn get_block_by_number(&self, number: u64) -> Result<Option<Block>>;
    async fn get_block_by_hash(&self, hash: H256) -> Result<Option<Block>>;
    async fn list_blocks(&self, page: usize, page_size: usize) -> Result<PageResult<Block>>;

    /// A complete transaction, `None` if only the node has all of it.
    async fn get_tx(&self, hash: H256) -> Result<Option<Transaction>>;
    async fn list_txs(
        &self,
        block_filter: Option<u64>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<Transaction>>;

    async fn list_token_transfers(
        &self,
        token_filter: Option<Address>,
        address_filter: Option<Address>,
        standard: Option<TokenStandard>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<TokenTransfer>>;

    async fn insert_internal_txs(&self, txs: Vec<InternalTx>) -> Result<()>;
    async fn list_internal_txs(
        &self,
        tx_filter: Option<H256>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<InternalTx>>;

    async fn list_token_holders(&self, token: Address, limit: usize) -> Result<Vec<TokenHolder>>;

    async fn list_logs(
        &self,
        address_filter: Option<Address>,
        topic0_filter: Option<H256>,
        limit: usize,
    ) -> Result<Vec<LogEntry>>;

    async fn get_token_info(&self, address: Address) -> Result<Option<TokenInfo>>;
    async fn upsert_token_info(&self, info: TokenInfo) -> Result<()>;
    async fn list_tokens(&self, limit: usize) -> Result<Vec<TokenInfo>>;

    async fn get_contract(&self, address: Address) -> Result<Option<ContractInfo>>;
    async fn find_contract_by_code_hash(&self, _code_hash: H256) -> Result<Option<ContractInfo>> {
        Ok(None)
    }
    async fn upsert_contract(&self, info: ContractInfo) -> Result<()>;
    async fn list_verified_contracts(&self, limit: usize) -> Result<Vec<ContractInfo>>;

    async fn get_stats(&self) -> Result<ChainStats>;
    /// Changes fields of the statistics in one step. The counters of indexed data belong to
    /// the store.
    async fn update_stats(&self, update: StatsUpdate) -> Result<()>;

    /// Returns orphaned / reorged non-canonical blocks recorded during chain reorganizations.
    async fn list_forked_blocks(&self, _limit: usize) -> Result<Vec<ForkedBlock>> {
        Ok(Vec::new())
    }

    async fn get_address_label(&self, address: Address) -> Result<Option<AddressLabelRecord>> {
        Ok(lookup_label_record(&address))
    }

    async fn upsert_address_label(&self, label: AddressLabelRecord) -> Result<()> {
        register_labels([label]);
        Ok(())
    }

    async fn list_address_labels(&self, _limit: usize) -> Result<Vec<AddressLabelRecord>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_never_claim_a_total_they_do_not_know() {
        let page = |rows: usize, page| PageResult::from_rows(vec![0u8; rows], page, 25);
        assert_eq!((page(26, 1).total, page(26, 1).has_more), (None, true));
        assert_eq!((page(3, 2).total, page(3, 2).has_more), (Some(28), false));
        assert_eq!((page(0, 1).total, page(0, 1).has_more), (Some(0), false));
        assert_eq!((page(0, 2).total, page(0, 2).has_more), (None, false));
        assert_eq!(page(0, 2).total_text(), "not known");
    }

    #[test]
    fn any_requested_page_is_answered() {
        for (page, size) in [(0, 0), (usize::MAX, usize::MAX), (1, 0)] {
            let result = PageResult::from_all(vec![1, 2], page, size);
            assert!(result.page_size >= 1);
            assert!(result.last_page().unwrap() >= 1);
        }
    }
}
