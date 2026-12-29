pub mod clickhouse;
pub mod hybrid;
pub mod memory;
pub mod postgres;
#[cfg(test)]
mod test_data;

use anyhow::Result;
use async_trait::async_trait;
use ethrex_scan_primitives::{
    Address, AddressLabelRecord, Block, ChainStats, ContractInfo, ForkedBlock, H256, InternalTx,
    LogEntry, TokenHolder, TokenInfo, TokenTransfer, Transaction, lookup_label_record,
    register_labels,
};

#[derive(Debug, Clone)]
pub struct PageResult<T> {
    pub items: Vec<T>,
    pub total: usize,
    pub page: usize,
    pub page_size: usize,
}

impl<T> PageResult<T> {
    /// Page `page`, counted from 1, of a complete list.
    pub fn from_all(all: Vec<T>, page: usize, page_size: usize) -> Self {
        let page = page.max(1);
        Self {
            total: all.len(),
            items: all
                .into_iter()
                .skip((page - 1).saturating_mul(page_size))
                .take(page_size)
                .collect(),
            page,
            page_size,
        }
    }

    pub fn total_pages(&self) -> usize {
        if self.total == 0 {
            1
        } else {
            self.total.div_ceil(self.page_size)
        }
    }
}

/// A change to some fields of [`ChainStats`].
pub type StatsUpdate = Box<dyn FnOnce(&mut ChainStats) + Send>;

/// What the durable stores have, so that indexing can go on after a restart.
#[derive(Debug, Clone, Default)]
pub struct DurableTail {
    /// Number and hash of the newest blocks that every store has completely, oldest first.
    pub blocks: Vec<(u64, H256)>,
    /// Data outlives this process, and is not to be deleted without a good reason.
    pub durable: bool,
    /// Blocks are stored with their transactions, so indexing continues where it stopped.
    pub ledger: bool,
}

#[async_trait]
pub trait ExplorerStore: Send + Sync {
    fn backend_name(&self) -> String {
        "memory".to_string()
    }

    async fn insert_block_with_txs(&self, block: Block, txs: Vec<Transaction>) -> Result<()>;
    async fn rollback_from_block(&self, block_number: u64) -> Result<()>;

    async fn durable_tail(&self, _limit: usize) -> Result<DurableTail> {
        Ok(DurableTail::default())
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

    /// Promotes canonical unfinalized blocks `<= finalized_block` once consensus finality advances.
    async fn promote_finalized_up_to(&self, _finalized_block: u64) -> Result<u64> {
        Ok(0)
    }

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
