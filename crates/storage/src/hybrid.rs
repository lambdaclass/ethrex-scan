use crate::clickhouse::ClickHouseStore;
use crate::memory::MemoryStore;
use crate::postgres::PostgresStore;
use crate::{ExplorerStore, LedgerRange, PageResult, StatsUpdate, StoredBlock};
use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use ethrex_scan_primitives::{
    Address, AddressLabelRecord, Block, ChainStats, ContractInfo, ForkedBlock, H256, InternalTx,
    LogEntry, TokenHolder, TokenInfo, TokenStandard, TokenTransfer, Transaction,
    lookup_label_record, register_labels,
};
use std::sync::atomic::{AtomicBool, Ordering};
use tracing::warn;

/// Production 3-tier storage router:
/// - Hot `MemoryStore` for sub-microsecond live head reads & instant startup
/// - Optional `PostgresStore` for durable OLTP metadata (verified contracts, tokens, labels, unfinalized/forked tail)
/// - Optional `ClickHouseStore` for columnar full-history blockchain ledger reads & writes
pub struct HybridStore {
    hot: MemoryStore,
    postgres: Option<PostgresStore>,
    clickhouse: Option<ClickHouseStore>,
    /// The ledger has passed its last check. Nothing is read from it otherwise.
    ledger_is_good: AtomicBool,
}

impl HybridStore {
    pub fn new(postgres: Option<PostgresStore>, clickhouse: Option<ClickHouseStore>) -> Self {
        Self {
            hot: MemoryStore::new(),
            postgres,
            clickhouse,
            ledger_is_good: AtomicBool::new(false),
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

    pub fn postgres(&self) -> Option<&PostgresStore> {
        self.postgres.as_ref()
    }

    /// The ledger for reading, `None` if there is none.
    fn readable_ledger(&self) -> Result<Option<&ClickHouseStore>> {
        let good = self.ledger_is_good.load(Ordering::Acquire);
        ensure!(
            self.clickhouse.is_none() || good,
            "the ledger has not passed its check, see /healthz"
        );
        Ok(self.clickhouse.as_ref())
    }

    fn ledger(&self) -> Result<&ClickHouseStore> {
        self.clickhouse
            .as_ref()
            .context("this needs --clickhouse-url, because nothing else keeps the blocks")
    }

    pub fn clickhouse(&self) -> Option<&ClickHouseStore> {
        self.clickhouse.as_ref()
    }
}

#[async_trait]
impl ExplorerStore for HybridStore {
    fn backend_name(&self) -> String {
        self.backend_summary()
    }

    async fn insert_block_with_txs(&self, block: Block, txs: Vec<Transaction>) -> Result<()> {
        if let Some(ch) = &self.clickhouse {
            ch.write_block_ledger(&block, &txs).await?;
        }
        self.hot.insert_block_with_txs(block, txs).await
    }

    async fn rollback_from_block(&self, block_number: u64) -> Result<()> {
        if let Some(pg) = &self.postgres {
            let forked = self.hot.blocks_from(block_number);
            if let Err(err) = pg.record_forked_blocks(&forked).await {
                warn!("Forked blocks were not recorded: {err:#}");
            }
        }
        if let Some(ch) = &self.clickhouse {
            ch.rollback_ledger_from(block_number).await?;
        }
        self.hot.rollback_from_block(block_number).await
    }

    async fn check_ledger(&self) -> Result<Option<LedgerRange>> {
        let result = self.ledger()?.check_ledger().await;
        self.ledger_is_good.store(result.is_ok(), Ordering::Release);
        result
    }

    async fn prepend_blocks(&self, blocks: Vec<(Block, Vec<Transaction>)>) -> Result<()> {
        self.ledger()?.prepend_blocks(&blocks).await
    }

    async fn delete_unfinished_before(&self, first_block: u64) -> Result<()> {
        self.ledger()?.delete_unfinished_before(first_block).await
    }

    async fn ledger_tail(&self, limit: usize) -> Result<Option<Vec<StoredBlock>>> {
        match &self.clickhouse {
            Some(ch) => ch.newest_blocks(limit).await.map(Some),
            None => Ok(None),
        }
    }

    async fn get_block_by_number(&self, number: u64) -> Result<Option<Block>> {
        self.hot.get_block_by_number(number).await
    }

    async fn get_block_by_hash(&self, hash: H256) -> Result<Option<Block>> {
        self.hot.get_block_by_hash(hash).await
    }

    // Lists come from the ledger if there is one, because memory only has the blocks of this run.
    // Rows that memory also has are replaced by the complete record.

    async fn is_indexed(&self, number: u64) -> Result<bool> {
        match self.readable_ledger()? {
            Some(ch) => ch.has_block(number).await,
            None => self.hot.is_indexed(number).await,
        }
    }

    async fn list_blocks(&self, page: usize, page_size: usize) -> Result<PageResult<Block>> {
        let Some(ch) = self.readable_ledger()? else {
            return self.hot.list_blocks(page, page_size).await;
        };
        let mut result = ch.query_blocks(page, page_size).await?;
        for item in &mut result.items {
            if let Some(full) = self.hot.get_block_by_hash(item.hash).await? {
                *item = full;
            }
        }
        Ok(result)
    }

    async fn get_tx(&self, hash: H256) -> Result<Option<Transaction>> {
        self.hot.get_tx(hash).await
    }

    async fn list_txs(
        &self,
        block_filter: Option<u64>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<Transaction>> {
        let Some(ch) = self.readable_ledger()? else {
            return self
                .hot
                .list_txs(block_filter, address_filter, page, page_size)
                .await;
        };
        let mut result = ch
            .query_txs(block_filter, address_filter, page, page_size)
            .await?;
        for item in &mut result.items {
            if let Some(full) = self.hot.get_tx(item.hash).await? {
                *item = full;
            }
        }
        Ok(result)
    }

    async fn list_token_transfers(
        &self,
        token_filter: Option<Address>,
        address_filter: Option<Address>,
        standard: Option<TokenStandard>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<TokenTransfer>> {
        match self.readable_ledger()? {
            Some(ch) => {
                ch.query_token_transfers(token_filter, address_filter, standard, page, page_size)
                    .await
            }
            None => {
                self.hot
                    .list_token_transfers(token_filter, address_filter, standard, page, page_size)
                    .await
            }
        }
    }

    async fn insert_internal_txs(&self, txs: Vec<InternalTx>) -> Result<()> {
        if let Some(ch) = &self.clickhouse {
            ch.write_internal_traces(&txs).await?;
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
        match self.readable_ledger()? {
            Some(ch) => {
                ch.query_internal_txs(tx_filter, address_filter, page, page_size)
                    .await
            }
            None => {
                self.hot
                    .list_internal_txs(tx_filter, address_filter, page, page_size)
                    .await
            }
        }
    }

    async fn list_token_holders(&self, token: Address, limit: usize) -> Result<Vec<TokenHolder>> {
        match self.readable_ledger()? {
            Some(ch) => ch.query_token_holders(token, limit).await,
            None => self.hot.list_token_holders(token, limit).await,
        }
    }

    async fn list_logs(
        &self,
        address_filter: Option<Address>,
        topic0_filter: Option<H256>,
        limit: usize,
    ) -> Result<Vec<LogEntry>> {
        match self.readable_ledger()? {
            Some(ch) => ch.query_logs(address_filter, topic0_filter, limit).await,
            None => {
                self.hot
                    .list_logs(address_filter, topic0_filter, limit)
                    .await
            }
        }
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
        let Some(ch) = self.readable_ledger()? else {
            return self.hot.list_tokens(limit).await;
        };
        let mut tokens = Vec::new();
        for token in ch.token_activity(limit).await? {
            let info = self.get_token_info(token.address).await?;
            tokens.push(TokenInfo {
                transfers_count: token.transfers,
                ..info.unwrap_or_else(|| TokenInfo::unknown(token.address, token.standard))
            });
        }
        Ok(tokens)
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

    async fn find_contract_by_code_hash(&self, code_hash: H256) -> Result<Option<ContractInfo>> {
        if let Some(c) = self.hot.find_contract_by_code_hash(code_hash).await? {
            return Ok(Some(c));
        }
        if let Some(pg) = &self.postgres
            && let Ok(Some(c)) = pg.find_contract_by_code_hash(code_hash).await
        {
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
        if let Some(ch) = self.readable_ledger()? {
            let ledger = ch.summary().await?;
            stats.daily_tx_history = ledger.daily;
            stats.indexed_blocks = ledger.blocks;
            stats.indexed_txs = ledger.txs;
            // Counting the transfers of a whole ledger takes too long.
            stats.indexed_token_transfers = None;
            return Ok(stats);
        }
        Ok(stats)
    }

    async fn update_stats(&self, update: StatsUpdate) -> Result<()> {
        self.hot.update_stats(update).await
    }

    async fn list_forked_blocks(&self, limit: usize) -> Result<Vec<ForkedBlock>> {
        if let Some(pg) = &self.postgres {
            return pg.list_forked_blocks(limit).await;
        }
        Ok(Vec::new())
    }

    async fn get_address_label(&self, address: Address) -> Result<Option<AddressLabelRecord>> {
        if let Some(pg) = &self.postgres
            && let Ok(Some(lbl)) = pg.get_address_label(address).await
        {
            return Ok(Some(lbl));
        }
        Ok(lookup_label_record(&address))
    }

    async fn upsert_address_label(&self, label: AddressLabelRecord) -> Result<()> {
        if let Some(pg) = &self.postgres {
            pg.upsert_address_label(&label).await?;
        } else {
            register_labels([label]);
        }
        Ok(())
    }

    async fn list_address_labels(&self, limit: usize) -> Result<Vec<AddressLabelRecord>> {
        if let Some(pg) = &self.postgres {
            return pg.list_address_labels(limit).await;
        }
        Ok(Vec::new())
    }
}
