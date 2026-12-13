pub mod clickhouse;
pub mod hybrid;
pub mod memory;
pub mod postgres;

use anyhow::Result;
use async_trait::async_trait;
use ethrex_scan_primitives::{
    Address, Block, ChainStats, ContractInfo, H256, InternalTx, LogEntry, TokenHolder, TokenInfo,
    TokenTransfer, Transaction,
};

#[derive(Debug, Clone)]
pub struct PageResult<T> {
    pub items: Vec<T>,
    pub total: usize,
    pub page: usize,
    pub page_size: usize,
}

impl<T> PageResult<T> {
    pub fn total_pages(&self) -> usize {
        if self.total == 0 {
            1
        } else {
            self.total.div_ceil(self.page_size)
        }
    }
}

#[async_trait]
pub trait ExplorerStore: Send + Sync {
    fn backend_name(&self) -> String {
        "memory".to_string()
    }

    async fn insert_block_with_txs(&self, block: Block, txs: Vec<Transaction>) -> Result<()>;
    async fn rollback_from_block(&self, block_number: u64) -> Result<()>;

    async fn get_block_by_number(&self, number: u64) -> Result<Option<Block>>;
    async fn get_block_by_hash(&self, hash: H256) -> Result<Option<Block>>;
    async fn list_blocks(&self, page: usize, page_size: usize) -> Result<PageResult<Block>>;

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
    async fn upsert_contract(&self, info: ContractInfo) -> Result<()>;
    async fn list_verified_contracts(&self, limit: usize) -> Result<Vec<ContractInfo>>;

    async fn get_stats(&self) -> Result<ChainStats>;
    async fn update_stats(&self, stats: ChainStats) -> Result<()>;
}
