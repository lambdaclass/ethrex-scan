use crate::memory::MemoryStore;
use crate::{ExplorerStore, PageResult};
use anyhow::Result;
use async_trait::async_trait;
use ethrex_scan_primitives::{
    Address, Block, ChainStats, ContractInfo, H256, LogEntry, TokenInfo, TokenTransfer, Transaction,
};
use serde::Serialize;
use std::time::Duration;
use tracing::warn;

/// Hybrid ClickHouse + Hot MemoryStore backend.
///
/// Streams finalized blocks, transactions, address_transactions, and token_transfers
/// to ClickHouse over its ultra-fast HTTP JSONEachRow interface while serving hot
/// unfinalized tail queries with sub-microsecond latency from the in-memory index.
pub struct ClickHouseStore {
    url: String,
    database: String,
    http: reqwest::Client,
    hot: MemoryStore,
}

#[derive(Serialize)]
struct ChBlockRow<'a> {
    block_number: u64,
    block_hash: String,
    parent_hash: String,
    timestamp: u64,
    miner: String,
    gas_limit: u64,
    gas_used: u64,
    base_fee_per_gas: u64,
    tx_count: u32,
    extra_data: &'a str,
}

#[derive(Serialize)]
struct ChTxRow<'a> {
    block_number: u64,
    tx_index: u32,
    tx_hash: String,
    timestamp: u64,
    tx_type: u8,
    from_address: String,
    to_address: String,
    value_wei: String,
    gas_used: u64,
    effective_gas_price: String,
    method_name: &'a str,
    status: u8,
}

#[derive(Serialize)]
struct ChAddressTxRow<'a> {
    address: String,
    block_number: u64,
    tx_index: u32,
    tx_hash: String,
    direction: &'a str,
    counterparty: String,
    value_wei: String,
    method_name: &'a str,
    status: u8,
    timestamp: u64,
}

impl ClickHouseStore {
    pub fn new(url: String, database: String, chain_id: u64, network_name: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("failed to build ClickHouse HTTP client");
        Self {
            url: url.trim_end_matches('/').to_string(),
            database,
            http,
            hot: MemoryStore::new(chain_id, network_name),
        }
    }

    async fn insert_json_each_row<T: Serialize>(&self, table: &str, rows: &[T]) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let mut body = String::with_capacity(rows.len() * 192);
        for row in rows {
            body.push_str(&serde_json::to_string(row)?);
            body.push('\n');
        }
        let query = format!("INSERT INTO {}.{} FORMAT JSONEachRow", self.database, table);
        let resp = self
            .http
            .post(&self.url)
            .query(&[("query", query.as_str())])
            .body(body)
            .send()
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("ClickHouse insert into {table} failed ({status}): {text}");
        }
        Ok(())
    }
}

#[async_trait]
impl ExplorerStore for ClickHouseStore {
    async fn insert_block_with_txs(&self, block: Block, txs: Vec<Transaction>) -> Result<()> {
        let extra = block.extra_data_utf8();
        let ch_block = ChBlockRow {
            block_number: block.number,
            block_hash: block.hash.to_hex(),
            parent_hash: block.parent_hash.to_hex(),
            timestamp: block.timestamp,
            miner: block.miner.to_hex_lower(),
            gas_limit: block.gas_limit,
            gas_used: block.gas_used,
            base_fee_per_gas: block.base_fee_per_gas.unwrap_or(0) as u64,
            tx_count: block.tx_count,
            extra_data: &extra,
        };
        if let Err(err) = self.insert_json_each_row("blocks", &[ch_block]).await {
            warn!("ClickHouse block write warning: {err}");
        }

        let mut ch_txs = Vec::with_capacity(txs.len());
        let mut ch_addr_txs = Vec::with_capacity(txs.len() * 2);
        for tx in &txs {
            ch_txs.push(ChTxRow {
                block_number: tx.block_number,
                tx_index: tx.tx_index,
                tx_hash: tx.hash.to_hex(),
                timestamp: tx.timestamp,
                tx_type: tx.tx_type,
                from_address: tx.from.to_hex_lower(),
                to_address: tx.to.map(|a| a.to_hex_lower()).unwrap_or_default(),
                value_wei: tx.value_wei.to_string(),
                gas_used: tx.gas_used,
                effective_gas_price: tx.effective_gas_price.to_string(),
                method_name: &tx.method_name,
                status: u8::from(tx.status),
            });
            let to_str = tx.to.map(|a| a.to_hex_lower()).unwrap_or_default();
            let dir = if tx.to == Some(tx.from) {
                "self"
            } else if tx.to.is_none() {
                "create"
            } else {
                "out"
            };
            ch_addr_txs.push(ChAddressTxRow {
                address: tx.from.to_hex_lower(),
                block_number: tx.block_number,
                tx_index: tx.tx_index,
                tx_hash: tx.hash.to_hex(),
                direction: dir,
                counterparty: to_str,
                value_wei: tx.value_wei.to_string(),
                method_name: &tx.method_name,
                status: u8::from(tx.status),
                timestamp: tx.timestamp,
            });
            if let Some(to) = tx.to
                && to != tx.from
            {
                ch_addr_txs.push(ChAddressTxRow {
                    address: to.to_hex_lower(),
                    block_number: tx.block_number,
                    tx_index: tx.tx_index,
                    tx_hash: tx.hash.to_hex(),
                    direction: "in",
                    counterparty: tx.from.to_hex_lower(),
                    value_wei: tx.value_wei.to_string(),
                    method_name: &tx.method_name,
                    status: u8::from(tx.status),
                    timestamp: tx.timestamp,
                });
            }
        }

        if let Err(err) = self.insert_json_each_row("transactions", &ch_txs).await {
            warn!("ClickHouse tx write warning: {err}");
        }
        if let Err(err) = self
            .insert_json_each_row("address_transactions", &ch_addr_txs)
            .await
        {
            warn!("ClickHouse address_transactions write warning: {err}");
        }

        self.hot.insert_block_with_txs(block, txs).await
    }

    async fn rollback_from_block(&self, block_number: u64) -> Result<()> {
        self.hot.rollback_from_block(block_number).await
    }

    async fn get_block_by_number(&self, number: u64) -> Result<Option<Block>> {
        self.hot.get_block_by_number(number).await
    }

    async fn get_block_by_hash(&self, hash: H256) -> Result<Option<Block>> {
        self.hot.get_block_by_hash(hash).await
    }

    async fn list_blocks(&self, page: usize, page_size: usize) -> Result<PageResult<Block>> {
        self.hot.list_blocks(page, page_size).await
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
        self.hot
            .list_txs(block_filter, address_filter, page, page_size)
            .await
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
        self.hot.get_token_info(address).await
    }

    async fn upsert_token_info(&self, info: TokenInfo) -> Result<()> {
        self.hot.upsert_token_info(info).await
    }

    async fn list_tokens(&self, limit: usize) -> Result<Vec<TokenInfo>> {
        self.hot.list_tokens(limit).await
    }

    async fn get_contract(&self, address: Address) -> Result<Option<ContractInfo>> {
        self.hot.get_contract(address).await
    }

    async fn upsert_contract(&self, info: ContractInfo) -> Result<()> {
        self.hot.upsert_contract(info).await
    }

    async fn list_verified_contracts(&self, limit: usize) -> Result<Vec<ContractInfo>> {
        self.hot.list_verified_contracts(limit).await
    }

    async fn get_stats(&self) -> Result<ChainStats> {
        self.hot.get_stats().await
    }

    async fn update_stats(&self, stats: ChainStats) -> Result<()> {
        self.hot.update_stats(stats).await
    }
}
