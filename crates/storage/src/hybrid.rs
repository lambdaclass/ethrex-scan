use crate::clickhouse::ClickHouseStore;
use crate::memory::MemoryStore;
use crate::postgres::PostgresStore;
use crate::{ExplorerStore, PageResult};
use anyhow::Result;
use async_trait::async_trait;
use ethrex_scan_primitives::{
    Address, Block, ChainStats, ContractInfo, H256, InternalTx, LogEntry, TokenHolder, TokenInfo,
    TokenTransfer, Transaction,
};
use tracing::warn;

/// Production 3-tier storage router:
/// - Hot `MemoryStore` for sub-microsecond live head reads & instant startup
/// - Optional `PostgresStore` for durable OLTP metadata (verified contracts, tokens, labels, unfinalized tail)
/// - Optional `ClickHouseStore` for columnar full-history blockchain ledger reads & writes
pub struct HybridStore {
    hot: MemoryStore,
    postgres: Option<PostgresStore>,
    clickhouse: Option<ClickHouseStore>,
}

impl HybridStore {
    pub fn new(
        chain_id: u64,
        network_name: String,
        postgres: Option<PostgresStore>,
        clickhouse: Option<ClickHouseStore>,
    ) -> Self {
        Self {
            hot: MemoryStore::new(chain_id, network_name),
            postgres,
            clickhouse,
        }
    }

    pub fn backend_summary(&self) -> String {
        let mut parts = vec!["memory"];
        if self.postgres.is_some() {
            parts.push("postgres");
        }
        if self.clickhouse.is_some() {
            parts.push("clickhouse");
        }
        parts.join("+")
    }
}

#[async_trait]
impl ExplorerStore for HybridStore {
    fn backend_name(&self) -> String {
        self.backend_summary()
    }

    async fn insert_block_with_txs(&self, block: Block, txs: Vec<Transaction>) -> Result<()> {
        if let Some(pg) = &self.postgres
            && let Err(e) = pg.record_unfinalized_block(&block).await
        {
            warn!("Postgres unfinalized block write warning: {e}");
        }
        if let Some(ch) = &self.clickhouse
            && let Err(e) = ch.insert_block_with_txs(block.clone(), txs.clone()).await
        {
            warn!("ClickHouse ledger write warning: {e}");
        }
        self.hot.insert_block_with_txs(block, txs).await
    }

    async fn rollback_from_block(&self, block_number: u64) -> Result<()> {
        if let Some(pg) = &self.postgres
            && let Err(e) = pg.rollback_unfinalized_from(block_number).await
        {
            warn!("Postgres rollback warning: {e}");
        }
        if let Some(ch) = &self.clickhouse {
            let _ = ch.rollback_from_block(block_number).await;
        }
        self.hot.rollback_from_block(block_number).await
    }

    async fn get_block_by_number(&self, number: u64) -> Result<Option<Block>> {
        if let Some(b) = self.hot.get_block_by_number(number).await? {
            return Ok(Some(b));
        }
        if let Some(ch) = &self.clickhouse {
            return ch.get_block_by_number(number).await;
        }
        Ok(None)
    }

    async fn get_block_by_hash(&self, hash: H256) -> Result<Option<Block>> {
        if let Some(b) = self.hot.get_block_by_hash(hash).await? {
            return Ok(Some(b));
        }
        if let Some(ch) = &self.clickhouse {
            return ch.get_block_by_hash(hash).await;
        }
        Ok(None)
    }

    async fn list_blocks(&self, page: usize, page_size: usize) -> Result<PageResult<Block>> {
        let hot = self.hot.list_blocks(page, page_size).await?;
        if !hot.items.is_empty() {
            return Ok(hot);
        }
        if let Some(ch) = &self.clickhouse {
            return ch.list_blocks(page, page_size).await;
        }
        Ok(hot)
    }

    async fn get_tx(&self, hash: H256) -> Result<Option<Transaction>> {
        if let Some(t) = self.hot.get_tx(hash).await? {
            return Ok(Some(t));
        }
        if let Some(ch) = &self.clickhouse {
            return ch.get_tx(hash).await;
        }
        Ok(None)
    }

    async fn list_txs(
        &self,
        block_filter: Option<u64>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<Transaction>> {
        let hot = self
            .hot
            .list_txs(block_filter, address_filter, page, page_size)
            .await?;
        if !hot.items.is_empty() {
            return Ok(hot);
        }
        if let Some(ch) = &self.clickhouse {
            return ch
                .list_txs(block_filter, address_filter, page, page_size)
                .await;
        }
        Ok(hot)
    }

    async fn list_token_transfers(
        &self,
        token_filter: Option<Address>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<TokenTransfer>> {
        self.hot
            .list_token_transfers(token_filter, address_filter, page, page_size)
            .await
    }

    async fn insert_internal_txs(&self, txs: Vec<InternalTx>) -> Result<()> {
        if let Some(ch) = &self.clickhouse {
            let _ = ch.insert_internal_txs(txs.clone()).await;
        }
        self.hot.insert_internal_txs(txs).await
    }

    async fn list_internal_txs(
        &self,
        tx_filter: Option<H256>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<InternalTx>> {
        self.hot
            .list_internal_txs(tx_filter, address_filter, page, page_size)
            .await
    }

    async fn list_token_holders(&self, token: Address, limit: usize) -> Result<Vec<TokenHolder>> {
        self.hot.list_token_holders(token, limit).await
    }

    async fn list_logs(
        &self,
        address_filter: Option<Address>,
        topic0_filter: Option<H256>,
        limit: usize,
    ) -> Result<Vec<LogEntry>> {
        self.hot
            .list_logs(address_filter, topic0_filter, limit)
            .await
    }

    async fn get_token_info(&self, address: Address) -> Result<Option<TokenInfo>> {
        if let Some(t) = self.hot.get_token_info(address).await?
            && t.symbol != "TOKEN"
        {
            return Ok(Some(t));
        }
        if let Some(pg) = &self.postgres
            && let Ok(Some(tok)) = pg.get_token_info(address).await
        {
            let _ = self.hot.upsert_token_info(tok.clone()).await;
            return Ok(Some(tok));
        }
        self.hot.get_token_info(address).await
    }

    async fn upsert_token_info(&self, info: TokenInfo) -> Result<()> {
        if let Some(pg) = &self.postgres
            && let Err(e) = pg.upsert_token_info(&info).await
        {
            warn!("Postgres token upsert warning: {e}");
        }
        self.hot.upsert_token_info(info).await
    }

    async fn list_tokens(&self, limit: usize) -> Result<Vec<TokenInfo>> {
        let hot = self.hot.list_tokens(limit).await?;
        if !hot.is_empty() {
            return Ok(hot);
        }
        if let Some(pg) = &self.postgres
            && let Ok(rows) = pg.list_tokens(limit).await
        {
            return Ok(rows);
        }
        Ok(hot)
    }

    async fn get_contract(&self, address: Address) -> Result<Option<ContractInfo>> {
        if let Some(c) = self.hot.get_contract(address).await? {
            return Ok(Some(c));
        }
        if let Some(pg) = &self.postgres
            && let Ok(Some(c)) = pg.get_contract(address).await
        {
            let _ = self.hot.upsert_contract(c.clone()).await;
            return Ok(Some(c));
        }
        Ok(None)
    }

    async fn upsert_contract(&self, info: ContractInfo) -> Result<()> {
        if let Some(pg) = &self.postgres
            && let Err(e) = pg.upsert_contract(&info).await
        {
            warn!("Postgres contract upsert warning: {e}");
        }
        self.hot.upsert_contract(info).await
    }

    async fn list_verified_contracts(&self, limit: usize) -> Result<Vec<ContractInfo>> {
        if let Some(pg) = &self.postgres
            && let Ok(rows) = pg.list_verified_contracts(limit).await
            && !rows.is_empty()
        {
            return Ok(rows);
        }
        self.hot.list_verified_contracts(limit).await
    }

    async fn get_stats(&self) -> Result<ChainStats> {
        let mut stats = self.hot.get_stats().await?;
        if let Some(pg) = &self.postgres
            && let Ok(daily) = pg.list_daily_stats(14).await
            && daily.len() >= 2
        {
            stats.daily_tx_history = daily;
        }
        Ok(stats)
    }

    async fn update_stats(&self, stats: ChainStats) -> Result<()> {
        self.hot.update_stats(stats).await
    }
}
