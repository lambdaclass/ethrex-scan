use crate::memory::MemoryStore;
use crate::{ExplorerStore, PageResult, StatsUpdate};
use anyhow::Result;
use async_trait::async_trait;
use ethrex_scan_primitives::{
    Address, Block, ChainStats, ContractInfo, DailyStat, H256, InternalTx, LogEntry, TokenHolder,
    TokenInfo, TokenStandard, TokenTransfer, Transaction, parse_hex_u128,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;
use tracing::warn;

const INIT_CH_SQL: &str = include_str!("../../../migrations/clickhouse/001_init.sql");

/// ClickHouse columnar ledger store for full Ethereum Mainnet history.
///
/// Persists `blocks`, `transactions`, `address_transactions`, `token_transfers`,
/// `logs`, and `internal_traces` with fast ZSTD/Delta compression and bloom-filter
/// indices, plus an embedded hot `MemoryStore` when used standalone.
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

#[derive(Serialize, Deserialize)]
struct ChTokenTransferRow {
    token_address: String,
    standard: String,
    from_address: String,
    to_address: String,
    amount_hex: String,
    token_id_hex: String,
    block_number: u64,
    tx_hash: String,
    log_index: u32,
    timestamp: u64,
}

#[derive(Serialize, Deserialize)]
struct ChLogRow {
    block_number: u64,
    tx_index: u32,
    log_index: u32,
    tx_hash: String,
    address: String,
    topic0: String,
    topics: Vec<String>,
    data_hex: String,
    decoded_name: String,
}

#[derive(Serialize, Deserialize)]
struct ChInternalTraceRow {
    block_number: u64,
    tx_hash: String,
    trace_id: String,
    call_type: String,
    from_address: String,
    to_address: String,
    value_wei: String,
    gas: u64,
    gas_used: u64,
    is_error: u8,
    error: String,
    timestamp: u64,
}

#[derive(Deserialize)]
struct ChDailyStatRow {
    stat_date: String,
    tx_count: u64,
}

/// The `status` column: 0 failed, 1 succeeded, 2 not known.
fn status_code(status: Option<bool>) -> u8 {
    status.map_or(2, u8::from)
}

impl ClickHouseStore {
    pub fn new(url: String, database: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("failed to build ClickHouse HTTP client");
        Self {
            url: url.trim_end_matches('/').to_string(),
            database,
            http,
            hot: MemoryStore::new(),
        }
    }

    /// Executes `migrations/clickhouse/001_init.sql` idempotently against the target ClickHouse instance.
    pub async fn init_schema(&self) -> Result<()> {
        let sql_rendered = INIT_CH_SQL.replace("ethrex_scan", &self.database);
        for stmt in sql_rendered.split(';') {
            let trimmed = stmt.trim();
            if trimmed.is_empty() {
                continue;
            }
            self.execute_ddl(trimmed).await?;
        }
        Ok(())
    }

    pub async fn ping(&self) -> bool {
        self.http
            .get(format!("{}/ping", self.url))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
    }

    async fn execute_ddl(&self, sql: &str) -> Result<()> {
        let resp = self
            .http
            .post(&self.url)
            .body(sql.to_string())
            .send()
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("ClickHouse statement failed ({status}): {text}");
        }
        Ok(())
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

    /// Writes a block plus all transactions, address indices, token transfers, and logs into ClickHouse
    /// without mutating the internal hot memory cache (used by `HybridStore` & `BackfillRunner`).
    pub async fn write_block_ledger(&self, block: &Block, txs: &[Transaction]) -> Result<()> {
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
        self.insert_json_each_row("blocks", &[ch_block]).await?;

        let mut ch_txs = Vec::with_capacity(txs.len());
        let mut ch_addr_txs = Vec::with_capacity(txs.len() * 2);
        let mut ch_transfers = Vec::new();
        let mut ch_logs = Vec::new();

        for tx in txs {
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
                status: status_code(tx.status),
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
                status: status_code(tx.status),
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
                    status: status_code(tx.status),
                    timestamp: tx.timestamp,
                });
            }

            for tr in &tx.token_transfers {
                ch_transfers.push(token_transfer_to_ch_row(tr));
            }
            for log in &tx.logs {
                ch_logs.push(log_to_ch_row(log));
            }
        }

        self.insert_json_each_row("transactions", &ch_txs).await?;
        self.insert_json_each_row("address_transactions", &ch_addr_txs)
            .await?;
        self.insert_json_each_row("token_transfers", &ch_transfers)
            .await?;
        self.insert_json_each_row("logs", &ch_logs).await?;
        Ok(())
    }

    pub async fn write_internal_traces(&self, txs: &[InternalTx]) -> Result<()> {
        let rows: Vec<ChInternalTraceRow> = txs.iter().map(internal_tx_to_ch_row).collect();
        self.insert_json_each_row("internal_traces", &rows).await
    }

    /// Removes reorged unfinalized rows from ClickHouse tables using lightweight deletes.
    pub async fn rollback_ledger_from(&self, block_number: u64) -> Result<()> {
        for table in [
            "blocks",
            "transactions",
            "address_transactions",
            "token_transfers",
            "logs",
            "internal_traces",
        ] {
            let sql = format!(
                "DELETE FROM {}.{} WHERE block_number >= {block_number}",
                self.database, table
            );
            self.execute_ddl(&sql).await?;
        }
        Ok(())
    }

    /// Computes real daily transaction counts directly from ClickHouse `blocks`.
    pub async fn list_daily_stats(&self, limit: usize) -> Result<Vec<DailyStat>> {
        let sql = format!(
            "SELECT formatDateTime(toDateTime(timestamp), '%Y-%m-%d') AS stat_date, \
                    toUInt64(sum(tx_count)) AS tx_count \
             FROM {}.blocks FINAL \
             GROUP BY stat_date \
             ORDER BY stat_date DESC \
             LIMIT {limit}",
            self.database
        );
        let mut rows = self.select_json_each_row::<ChDailyStatRow>(&sql).await?;
        rows.reverse();
        Ok(rows
            .into_iter()
            .map(|r| DailyStat {
                date: r.stat_date,
                tx_count: r.tx_count,
            })
            .collect())
    }

    pub async fn query_token_transfers(
        &self,
        token_filter: Option<Address>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<TokenTransfer>> {
        let offset = (page.max(1) - 1) * page_size;
        let mut clauses = Vec::new();
        if let Some(tok) = token_filter {
            clauses.push(format!("token_address = '{}'", tok.to_hex_lower()));
        }
        if let Some(addr) = address_filter {
            let a = addr.to_hex_lower();
            clauses.push(format!("(from_address = '{a}' OR to_address = '{a}')"));
        }
        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };
        let sql = format!(
            "SELECT * FROM {}.token_transfers FINAL {where_sql} \
             ORDER BY block_number DESC, log_index DESC \
             LIMIT {page_size} OFFSET {offset}",
            self.database
        );
        let rows = self
            .select_json_each_row::<ChTokenTransferRow>(&sql)
            .await?;
        let items: Vec<TokenTransfer> = rows.into_iter().map(ch_row_to_token_transfer).collect();
        let total = offset + items.len();
        Ok(PageResult {
            items,
            total,
            page,
            page_size,
        })
    }

    pub async fn query_internal_txs(
        &self,
        tx_filter: Option<H256>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<InternalTx>> {
        let offset = (page.max(1) - 1) * page_size;
        let mut clauses = Vec::new();
        if let Some(tx) = tx_filter {
            clauses.push(format!("tx_hash = '{}'", tx.to_hex()));
        }
        if let Some(addr) = address_filter {
            let a = addr.to_hex_lower();
            clauses.push(format!("(from_address = '{a}' OR to_address = '{a}')"));
        }
        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };
        let sql = format!(
            "SELECT * FROM {}.internal_traces FINAL {where_sql} \
             ORDER BY block_number DESC, tx_hash DESC, trace_id ASC \
             LIMIT {page_size} OFFSET {offset}",
            self.database
        );
        let rows = self
            .select_json_each_row::<ChInternalTraceRow>(&sql)
            .await?;
        let items: Vec<InternalTx> = rows.into_iter().map(ch_row_to_internal_tx).collect();
        let total = offset + items.len();
        Ok(PageResult {
            items,
            total,
            page,
            page_size,
        })
    }

    pub async fn query_logs(
        &self,
        address_filter: Option<Address>,
        topic0_filter: Option<H256>,
        limit: usize,
    ) -> Result<Vec<LogEntry>> {
        let mut clauses = Vec::new();
        if let Some(addr) = address_filter {
            clauses.push(format!("address = '{}'", addr.to_hex_lower()));
        }
        if let Some(t0) = topic0_filter {
            clauses.push(format!("topic0 = '{}'", t0.to_hex()));
        }
        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };
        let sql = format!(
            "SELECT * FROM {}.logs FINAL {where_sql} \
             ORDER BY block_number DESC, log_index DESC \
             LIMIT {limit}",
            self.database
        );
        let rows = self.select_json_each_row::<ChLogRow>(&sql).await?;
        Ok(rows.into_iter().map(ch_row_to_log).collect())
    }

    pub async fn query_token_holders(
        &self,
        token: Address,
        limit: usize,
    ) -> Result<Vec<TokenHolder>> {
        let t = token.to_hex_lower();
        let sql = format!(
            "SELECT * FROM {}.token_transfers FINAL WHERE token_address = '{t}' \
             ORDER BY block_number ASC, log_index ASC LIMIT 10000",
            self.database
        );
        let rows = self
            .select_json_each_row::<ChTokenTransferRow>(&sql)
            .await?;
        let transfers: Vec<TokenTransfer> =
            rows.into_iter().map(ch_row_to_token_transfer).collect();
        Ok(compute_holders_from_transfers(&transfers, limit))
    }
}

fn token_transfer_to_ch_row(tr: &TokenTransfer) -> ChTokenTransferRow {
    let standard = match tr.standard {
        TokenStandard::Erc20 => "erc20",
        TokenStandard::Erc721 => "erc721",
        TokenStandard::Erc1155 => "erc1155",
    };
    ChTokenTransferRow {
        token_address: tr.token_address.to_hex_lower(),
        standard: standard.to_string(),
        from_address: tr.from.to_hex_lower(),
        to_address: tr.to.to_hex_lower(),
        amount_hex: tr.amount_hex.clone(),
        token_id_hex: tr.token_id_hex.clone().unwrap_or_default(),
        block_number: tr.block_number,
        tx_hash: tr.tx_hash.to_hex(),
        log_index: tr.log_index,
        timestamp: tr.timestamp,
    }
}

fn ch_row_to_token_transfer(r: ChTokenTransferRow) -> TokenTransfer {
    let standard = match r.standard.as_str() {
        "erc721" => TokenStandard::Erc721,
        "erc1155" => TokenStandard::Erc1155,
        _ => TokenStandard::Erc20,
    };
    TokenTransfer {
        standard,
        token_address: r.token_address.parse().unwrap_or(Address::ZERO),
        from: r.from_address.parse().unwrap_or(Address::ZERO),
        to: r.to_address.parse().unwrap_or(Address::ZERO),
        amount_hex: r.amount_hex,
        token_id_hex: if r.token_id_hex.is_empty() {
            None
        } else {
            Some(r.token_id_hex)
        },
        block_number: r.block_number,
        tx_hash: r.tx_hash.parse().unwrap_or(H256::ZERO),
        log_index: r.log_index,
        timestamp: r.timestamp,
    }
}

fn log_to_ch_row(log: &LogEntry) -> ChLogRow {
    let topic0 = log.topics.first().map(|t| t.to_hex()).unwrap_or_default();
    ChLogRow {
        block_number: log.block_number,
        tx_index: log.tx_index,
        log_index: log.log_index,
        tx_hash: log.tx_hash.to_hex(),
        address: log.address.to_hex_lower(),
        topic0,
        topics: log.topics.iter().map(|t| t.to_hex()).collect(),
        data_hex: format!("0x{}", hex::encode(&log.data)),
        decoded_name: log.decoded_name.clone().unwrap_or_default(),
    }
}

fn ch_row_to_log(r: ChLogRow) -> LogEntry {
    let topics = r
        .topics
        .into_iter()
        .filter_map(|t| t.parse::<H256>().ok())
        .collect();
    let stripped = r
        .data_hex
        .strip_prefix("0x")
        .or_else(|| r.data_hex.strip_prefix("0X"))
        .unwrap_or(&r.data_hex);
    let data = hex::decode(stripped).unwrap_or_default();
    LogEntry {
        address: r.address.parse().unwrap_or(Address::ZERO),
        topics,
        data,
        block_number: r.block_number,
        tx_hash: r.tx_hash.parse().unwrap_or(H256::ZERO),
        tx_index: r.tx_index,
        log_index: r.log_index,
        decoded_name: if r.decoded_name.is_empty() {
            None
        } else {
            Some(r.decoded_name)
        },
    }
}

fn internal_tx_to_ch_row(it: &InternalTx) -> ChInternalTraceRow {
    ChInternalTraceRow {
        block_number: it.block_number,
        tx_hash: it.tx_hash.to_hex(),
        trace_id: it.trace_id.clone(),
        call_type: it.call_type.clone(),
        from_address: it.from.to_hex_lower(),
        to_address: it.to.map(|a| a.to_hex_lower()).unwrap_or_default(),
        value_wei: it.value_wei.to_string(),
        gas: it.gas,
        gas_used: it.gas_used,
        is_error: u8::from(it.is_error),
        error: it.error.clone().unwrap_or_default(),
        timestamp: it.timestamp,
    }
}

fn ch_row_to_internal_tx(r: ChInternalTraceRow) -> InternalTx {
    InternalTx {
        block_number: r.block_number,
        tx_hash: r.tx_hash.parse().unwrap_or(H256::ZERO),
        trace_id: r.trace_id,
        call_type: r.call_type,
        from: r.from_address.parse().unwrap_or(Address::ZERO),
        to: if r.to_address.is_empty() {
            None
        } else {
            r.to_address.parse().ok()
        },
        value_wei: r.value_wei.parse::<u128>().unwrap_or(0),
        gas: r.gas,
        gas_used: r.gas_used,
        is_error: r.is_error != 0,
        error: if r.error.is_empty() {
            None
        } else {
            Some(r.error)
        },
        timestamp: r.timestamp,
    }
}

pub fn compute_holders_from_transfers(
    transfers: &[TokenTransfer],
    limit: usize,
) -> Vec<TokenHolder> {
    let mut balances: HashMap<Address, u128> = HashMap::new();
    for tr in transfers {
        let amt = parse_hex_u128(&tr.amount_hex);
        if amt == 0 {
            continue;
        }
        if !tr.from.is_zero() {
            let entry = balances.entry(tr.from).or_insert(0);
            *entry = entry.saturating_sub(amt);
        }
        if !tr.to.is_zero() {
            let entry = balances.entry(tr.to).or_insert(0);
            *entry = entry.saturating_add(amt);
        }
    }
    let total: u128 = balances.values().copied().sum();
    let mut holders: Vec<TokenHolder> = balances
        .into_iter()
        .filter(|(_, b)| *b > 0)
        .map(|(address, balance_raw)| TokenHolder {
            address,
            balance_raw,
            share_pct: if total > 0 {
                (balance_raw as f64 / total as f64) * 100.0
            } else {
                0.0
            },
        })
        .collect();
    holders.sort_by_key(|h| std::cmp::Reverse(h.balance_raw));
    holders.truncate(limit);
    holders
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
        status: match r.status {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        },
        blob_versioned_hashes: Vec::new(),
        authorization_list: Vec::new(),
        logs: Vec::new(),
        token_transfers: Vec::new(),
    }
}

#[async_trait]
impl ExplorerStore for ClickHouseStore {
    fn backend_name(&self) -> String {
        "clickhouse".to_string()
    }

    async fn insert_block_with_txs(&self, block: Block, txs: Vec<Transaction>) -> Result<()> {
        self.write_block_ledger(&block, &txs).await?;
        self.hot.insert_block_with_txs(block, txs).await
    }

    async fn rollback_from_block(&self, block_number: u64) -> Result<()> {
        self.rollback_ledger_from(block_number).await?;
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
            let mut tx = ch_row_to_tx(row);
            // Hydrate logs & token transfers from ClickHouse for full transaction detail view
            let log_sql = format!(
                "SELECT * FROM {}.logs FINAL WHERE tx_hash = '{h}' ORDER BY log_index ASC",
                self.database
            );
            if let Ok(log_rows) = self.select_json_each_row::<ChLogRow>(&log_sql).await {
                tx.logs = log_rows.into_iter().map(ch_row_to_log).collect();
            }
            let tt_sql = format!(
                "SELECT * FROM {}.token_transfers FINAL WHERE tx_hash = '{h}' ORDER BY log_index ASC",
                self.database
            );
            if let Ok(tt_rows) = self
                .select_json_each_row::<ChTokenTransferRow>(&tt_sql)
                .await
            {
                tx.token_transfers = tt_rows.into_iter().map(ch_row_to_token_transfer).collect();
            }
            return Ok(Some(tx));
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
        let hot = self
            .hot
            .list_token_transfers(token_filter, address_filter, page, page_size)
            .await?;
        if !hot.items.is_empty() {
            return Ok(hot);
        }
        if let Ok(res) = self
            .query_token_transfers(token_filter, address_filter, page, page_size)
            .await
        {
            return Ok(res);
        }
        Ok(hot)
    }

    async fn insert_internal_txs(&self, txs: Vec<InternalTx>) -> Result<()> {
        if let Err(err) = self.write_internal_traces(&txs).await {
            warn!("ClickHouse internal_traces write warning: {err}");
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
        let hot = self
            .hot
            .list_internal_txs(tx_filter, address_filter, page, page_size)
            .await?;
        if !hot.items.is_empty() {
            return Ok(hot);
        }
        if let Ok(res) = self
            .query_internal_txs(tx_filter, address_filter, page, page_size)
            .await
        {
            return Ok(res);
        }
        Ok(hot)
    }

    async fn list_token_holders(&self, token: Address, limit: usize) -> Result<Vec<TokenHolder>> {
        let hot = self.hot.list_token_holders(token, limit).await?;
        if !hot.is_empty() {
            return Ok(hot);
        }
        if let Ok(holders) = self.query_token_holders(token, limit).await {
            return Ok(holders);
        }
        Ok(hot)
    }

    async fn list_logs(
        &self,
        address_filter: Option<Address>,
        topic0_filter: Option<H256>,
        limit: usize,
    ) -> Result<Vec<LogEntry>> {
        let hot = self
            .hot
            .list_logs(address_filter, topic0_filter, limit)
            .await?;
        if !hot.is_empty() {
            return Ok(hot);
        }
        if let Ok(logs) = self.query_logs(address_filter, topic0_filter, limit).await {
            return Ok(logs);
        }
        Ok(hot)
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
        let mut stats = self.hot.get_stats().await?;
        if let Ok(daily) = self.list_daily_stats(14).await
            && !daily.is_empty()
        {
            stats.daily_tx_history = daily;
        }
        Ok(stats)
    }

    async fn update_stats(&self, update: StatsUpdate) -> Result<()> {
        self.hot.update_stats(update).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_token_transfer_log_and_internal_rows() {
        let token: Address = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"
            .parse()
            .unwrap();
        let from: Address = "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"
            .parse()
            .unwrap();
        let to: Address = "0x28C6c06298d514Db089934071355E5743bf21d60"
            .parse()
            .unwrap();
        let tx_hash: H256 = "0x1111111111111111111111111111111111111111111111111111111111111111"
            .parse()
            .unwrap();

        let tr = TokenTransfer {
            standard: TokenStandard::Erc20,
            token_address: token,
            from,
            to,
            amount_hex: "0x0f4240".to_string(),
            token_id_hex: None,
            block_number: 22_000_000,
            tx_hash,
            log_index: 7,
            timestamp: 1_750_000_000,
        };
        let decoded_tr = ch_row_to_token_transfer(token_transfer_to_ch_row(&tr));
        assert_eq!(decoded_tr.token_address, token);
        assert_eq!(decoded_tr.amount_hex, "0x0f4240");
        assert_eq!(decoded_tr.log_index, 7);

        let log = LogEntry {
            address: token,
            topics: vec![tx_hash],
            data: vec![0xde, 0xad, 0xbe, 0xef],
            block_number: 22_000_000,
            tx_hash,
            tx_index: 3,
            log_index: 7,
            decoded_name: Some("Transfer".to_string()),
        };
        let decoded_log = ch_row_to_log(log_to_ch_row(&log));
        assert_eq!(decoded_log.data, vec![0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(decoded_log.decoded_name.as_deref(), Some("Transfer"));

        let it = InternalTx {
            block_number: 22_000_000,
            tx_hash,
            trace_id: "0_1".to_string(),
            call_type: "CALL".to_string(),
            from,
            to: Some(to),
            value_wei: 1_000_000_000_000_000_000,
            gas: 100_000,
            gas_used: 21_000,
            is_error: false,
            error: None,
            timestamp: 1_750_000_000,
        };
        let decoded_it = ch_row_to_internal_tx(internal_tx_to_ch_row(&it));
        assert_eq!(decoded_it.trace_id, "0_1");
        assert_eq!(decoded_it.value_wei, 1_000_000_000_000_000_000);
        assert_eq!(decoded_it.to, Some(to));

        let holders = compute_holders_from_transfers(&[decoded_tr], 10);
        assert_eq!(holders.len(), 1);
        assert_eq!(holders[0].address, to);
        assert_eq!(holders[0].balance_raw, 1_000_000);
    }
}
