use crate::memory::MemoryStore;
use crate::{ExplorerStore, PageResult};
use anyhow::Result;
use async_trait::async_trait;
use ethrex_scan_primitives::{
    Address, Block, ChainStats, ContractInfo, H256, InternalTx, LogEntry, TokenHolder, TokenInfo,
    TokenTransfer, Transaction,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tracing::warn;

/// Hybrid ClickHouse + Hot MemoryStore backend.
///
/// Streams blocks, transactions, and address_transactions into ClickHouse for
/// durable Mainnet history while merging/serving hot unfinalized reads from memory.
pub struct ClickHouseStore {
    url: String,
    database: String,
    http: reqwest::Client,
    hot: MemoryStore,
}

#[derive(Serialize, Deserialize)]
struct ChBlockRow {
    block_number: u64,
    block_hash: String,
    parent_hash: String,
    timestamp: u64,
    miner: String,
    gas_limit: u64,
    gas_used: u64,
    base_fee_per_gas: u64,
    tx_count: u32,
    extra_data: String,
}

#[derive(Serialize, Deserialize)]
struct ChTxRow {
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
    method_name: String,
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

    async fn select_json_each_row<T: for<'de> Deserialize<'de>>(
        &self,
        sql: &str,
    ) -> Result<Vec<T>> {
        let query = format!("{sql} FORMAT JSONEachRow");
        let resp = self
            .http
            .get(&self.url)
            .query(&[("query", query.as_str())])
            .send()
            .await?;
        if !resp.status().is_success() {
            anyhow::bail!("ClickHouse select failed: {}", resp.status());
        }
        let text = resp.text().await?;
        let mut out = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(row) = serde_json::from_str::<T>(trimmed) {
                out.push(row);
            }
        }
        Ok(out)
    }
}

fn ch_row_to_block(r: ChBlockRow) -> Block {
    let base_fee = if r.base_fee_per_gas > 0 {
        Some(r.base_fee_per_gas as u128)
    } else {
        None
    };
    let burnt = base_fee
        .map(|bf| bf.saturating_mul(r.gas_used as u128))
        .unwrap_or(0);
    Block {
        number: r.block_number,
        hash: r.block_hash.parse().unwrap_or(H256::ZERO),
        parent_hash: r.parent_hash.parse().unwrap_or(H256::ZERO),
        state_root: H256::ZERO,
        timestamp: r.timestamp,
        miner: r.miner.parse().unwrap_or(Address::ZERO),
        gas_limit: r.gas_limit,
        gas_used: r.gas_used,
        base_fee_per_gas: base_fee,
        blob_gas_used: None,
        excess_blob_gas: None,
        size: 0,
        extra_data: r.extra_data.into_bytes(),
        tx_count: r.tx_count,
        withdrawals_count: 0,
        total_fees_wei: burnt,
        burnt_fees_wei: burnt,
        tx_hashes: Vec::new(),
    }
}

fn ch_row_to_tx(r: ChTxRow) -> Transaction {
    let to = if r.to_address.is_empty() {
        None
    } else {
        r.to_address.parse().ok()
    };
    let eff = r.effective_gas_price.parse::<u128>().unwrap_or(0);
    Transaction {
        hash: r.tx_hash.parse().unwrap_or(H256::ZERO),
        block_number: r.block_number,
        block_hash: H256::ZERO,
        tx_index: r.tx_index,
        timestamp: r.timestamp,
        tx_type: r.tx_type,
        from: r.from_address.parse().unwrap_or(Address::ZERO),
        to,
        created_contract: None,
        value_wei: r.value_wei.parse::<u128>().unwrap_or(0),
        gas_limit: r.gas_used,
        gas_used: r.gas_used,
        gas_price: eff,
        effective_gas_price: eff,
        max_fee_per_gas: None,
        max_priority_fee_per_gas: None,
        nonce: 0,
        input: Vec::new(),
        method_selector: None,
        method_name: r.method_name,
        action_summary: None,
        status: r.status != 0,
        blob_versioned_hashes: Vec::new(),
        logs: Vec::new(),
        token_transfers: Vec::new(),
    }
}

#[async_trait]
impl ExplorerStore for ClickHouseStore {
    async fn insert_block_with_txs(&self, block: Block, txs: Vec<Transaction>) -> Result<()> {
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
            extra_data: block.extra_data_utf8(),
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
                method_name: tx.method_name.clone(),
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
        if let Some(b) = self.hot.get_block_by_number(number).await? {
            return Ok(Some(b));
        }
        let sql = format!(
            "SELECT * FROM {}.blocks FINAL WHERE block_number = {number} LIMIT 1",
            self.database
        );
        if let Ok(rows) = self.select_json_each_row::<ChBlockRow>(&sql).await
            && let Some(row) = rows.into_iter().next()
        {
            return Ok(Some(ch_row_to_block(row)));
        }
        Ok(None)
    }

    async fn get_block_by_hash(&self, hash: H256) -> Result<Option<Block>> {
        if let Some(b) = self.hot.get_block_by_hash(hash).await? {
            return Ok(Some(b));
        }
        let h = hash.to_hex();
        let sql = format!(
            "SELECT * FROM {}.blocks FINAL WHERE block_hash = '{h}' LIMIT 1",
            self.database
        );
        if let Ok(rows) = self.select_json_each_row::<ChBlockRow>(&sql).await
            && let Some(row) = rows.into_iter().next()
        {
            return Ok(Some(ch_row_to_block(row)));
        }
        Ok(None)
    }

    async fn list_blocks(&self, page: usize, page_size: usize) -> Result<PageResult<Block>> {
        let hot = self.hot.list_blocks(page, page_size).await?;
        if !hot.items.is_empty() {
            return Ok(hot);
        }
        let offset = (page.max(1) - 1) * page_size;
        let sql = format!(
            "SELECT * FROM {}.blocks FINAL ORDER BY block_number DESC LIMIT {page_size} OFFSET {offset}",
            self.database
        );
        if let Ok(rows) = self.select_json_each_row::<ChBlockRow>(&sql).await {
            let items: Vec<Block> = rows.into_iter().map(ch_row_to_block).collect();
            let total = offset + items.len();
            return Ok(PageResult {
                items,
                total,
                page,
                page_size,
            });
        }
        Ok(hot)
    }

    async fn get_tx(&self, hash: H256) -> Result<Option<Transaction>> {
        if let Some(t) = self.hot.get_tx(hash).await? {
            return Ok(Some(t));
        }
        let h = hash.to_hex();
        let sql = format!(
            "SELECT * FROM {}.transactions FINAL WHERE tx_hash = '{h}' LIMIT 1",
            self.database
        );
        if let Ok(rows) = self.select_json_each_row::<ChTxRow>(&sql).await
            && let Some(row) = rows.into_iter().next()
        {
            return Ok(Some(ch_row_to_tx(row)));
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
        let offset = (page.max(1) - 1) * page_size;
        let sql = if let Some(bnum) = block_filter {
            format!(
                "SELECT * FROM {}.transactions FINAL WHERE block_number = {bnum} ORDER BY tx_index ASC LIMIT {page_size} OFFSET {offset}",
                self.database
            )
        } else if let Some(addr) = address_filter {
            let a = addr.to_hex_lower();
            format!(
                "SELECT t.* FROM {}.transactions AS t INNER JOIN (SELECT tx_hash, block_number, tx_index FROM {}.address_transactions WHERE address = '{a}' ORDER BY block_number DESC, tx_index DESC LIMIT {page_size} OFFSET {offset}) AS idx ON t.tx_hash = idx.tx_hash ORDER BY t.block_number DESC, t.tx_index DESC",
                self.database, self.database
            )
        } else {
            format!(
                "SELECT * FROM {}.transactions FINAL ORDER BY block_number DESC, tx_index DESC LIMIT {page_size} OFFSET {offset}",
                self.database
            )
        };
        if let Ok(rows) = self.select_json_each_row::<ChTxRow>(&sql).await {
            let items: Vec<Transaction> = rows.into_iter().map(ch_row_to_tx).collect();
            let total = offset + items.len();
            return Ok(PageResult {
                items,
                total,
                page,
                page_size,
            });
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
