use crate::{LedgerRange, PageResult, StoredBlock, holders, page_bounds};
use anyhow::{Context, Result};
use ethrex_scan_primitives::{
    Address, Block, DailyStat, H256, InternalTx, LogEntry, TokenHolder, TokenStandard,
    TokenTransfer, Transaction,
};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const INIT_CH_SQL: &str = include_str!("../../../migrations/clickhouse/001_init.sql");

/// ClickHouse columnar ledger store for full Ethereum Mainnet history.
///
/// Persists `blocks`, `transactions`, `address_transactions`, `token_transfers`,
/// `logs`, and `internal_traces` with fast ZSTD/Delta compression and bloom-filter
/// indices. Rows hold what lists need. Full blocks and transactions come from the node.
pub struct ClickHouseStore {
    url: String,
    database: String,
    http: reqwest::Client,
    summary: Mutex<Option<(Instant, LedgerSummary)>>,
    activity: Mutex<Option<(Instant, usize, Vec<TokenActivity>)>>,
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

#[derive(Deserialize)]
struct ChFormatRow {
    version: u32,
    blocks: u64,
}

#[derive(Deserialize)]
struct ChIdRow {
    id: String,
}

#[derive(Deserialize)]
struct ChLinksRow {
    blocks: u64,
    broken: u64,
    first_broken: u64,
}

#[derive(Deserialize)]
struct ChTokenActivityRow {
    token_address: String,
    standard: String,
    transfers: u64,
}

/// How often a token was transferred.
#[derive(Debug, Clone)]
pub struct TokenActivity {
    pub address: Address,
    pub standard: TokenStandard,
    pub transfers: u64,
}

const ACTIVITY_MAX_AGE: Duration = Duration::from_secs(30);

#[derive(Deserialize)]
struct ChCountsRow {
    blocks: u64,
    txs: u64,
}

/// Totals of the ledger.
#[derive(Debug, Clone)]
pub struct LedgerSummary {
    pub blocks: u64,
    pub txs: u64,
    pub daily: Vec<DailyStat>,
}

const SUMMARY_MAX_AGE: Duration = Duration::from_secs(5);

/// The way blocks are written. Raise it when a ledger from before cannot be trusted any more.
const LEDGER_FORMAT: u32 = 3;

/// Blocks per partition of `blocks`, as in the migration.
const PARTITION_BLOCKS: u64 = 1_000_000;

/// The `status` column: 0 failed, 1 succeeded, 2 not known.
fn status_code(status: Option<bool>) -> u8 {
    status.map_or(2, u8::from)
}

impl ClickHouseStore {
    pub fn new(url: String, database: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("failed to build ClickHouse HTTP client");
        Self {
            url: url.trim_end_matches('/').to_string(),
            database,
            http,
            summary: Mutex::new(None),
            activity: Mutex::new(None),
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
        self.check_format().await
    }

    /// Refuses a ledger that an older version has written. Those could mix two forks, and nothing
    /// in them says so.
    async fn check_format(&self) -> Result<()> {
        let db = &self.database;
        let sql = format!(
            "SELECT (SELECT max(version) FROM {db}.ledger_info) AS version, \
                    (SELECT count() FROM {db}.blocks) AS blocks"
        );
        let rows = self.select_json_each_row::<ChFormatRow>(&sql).await?;
        let found = rows.first().context("ClickHouse returned no format")?;
        if found.version == LEDGER_FORMAT {
            return Ok(());
        }
        anyhow::ensure!(
            found.version == 0 && found.blocks == 0,
            "the ClickHouse database {db} was written by another version of ethrex-scan. Use an \
             empty database with --clickhouse-db"
        );
        self.execute_ddl(&format!(
            "INSERT INTO {db}.ledger_info VALUES ({LEDGER_FORMAT})"
        ))
        .await
    }

    /// What identifies this ledger, however its address is written. ClickHouse gives each database
    /// an ID when it is created.
    pub async fn ledger_id(&self) -> Result<String> {
        let sql = format!(
            "SELECT toString(uuid) AS id FROM system.databases WHERE name = '{}'",
            self.database
        );
        let rows = self.select_json_each_row::<ChIdRow>(&sql).await?;
        let row = rows.into_iter().next().context("the database is gone")?;
        anyhow::ensure!(
            row.id.bytes().any(|b| b != b'0' && b != b'-'),
            "the ClickHouse database {} has no ID. Use one with the Atomic engine",
            self.database
        );
        Ok(row.id)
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
            .await
            .map_err(unreachable)?;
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
            .query(&[
                ("query", query.as_str()),
                // Newer servers collect inserts for a while by default, which only delays them.
                ("async_insert", "0"),
                // Shorter than the timeout of the client, so an insert that is given up here does
                // not finish there later.
                ("max_execution_time", "45"),
            ])
            .body(body)
            .send()
            .await
            .map_err(unreachable)?;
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
            .query(&[
                ("query", query.as_str()),
                // Older servers send 64-bit integers as strings by default.
                ("output_format_json_quote_64bit_integers", "0"),
            ])
            .send()
            .await
            .map_err(unreachable)?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("ClickHouse select failed ({status}): {text}");
        }
        let text = resp.text().await?;
        text.lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str(line).context("ClickHouse returned an unexpected row"))
            .collect()
    }

    pub async fn write_block_ledger(&self, block: &Block, txs: &[Transaction]) -> Result<()> {
        self.write_blocks([(block, txs)].into_iter()).await
    }

    /// The condition that a row belongs to a complete block. The rows of a block are written
    /// before the block itself, and the ledger has no gaps.
    fn is_complete(&self) -> String {
        let db = &self.database;
        format!(
            "block_number BETWEEN (SELECT minOrNull(block_number) FROM {db}.blocks) \
                              AND (SELECT maxOrNull(block_number) FROM {db}.blocks)"
        )
    }

    /// Writes blocks with everything that belongs to them. The rows in `blocks` go last, and in
    /// one insert, which ClickHouse does completely or not at all within a partition. So a block
    /// that has its row is complete.
    async fn write_blocks<'a>(
        &self,
        blocks: impl Iterator<Item = (&'a Block, &'a [Transaction])>,
    ) -> Result<()> {
        let mut ch_blocks = Vec::new();
        let mut ch_txs = Vec::new();
        let mut ch_addr_txs = Vec::new();
        let mut ch_transfers = Vec::new();
        let mut ch_logs = Vec::new();

        let mut all_txs = Vec::new();
        for (block, txs) in blocks {
            ch_blocks.push(ChBlockRow {
                block_number: block.number,
                block_hash: block.hash.to_hex(),
                parent_hash: block.parent_hash.to_hex(),
                timestamp: block.timestamp,
                miner: block.miner.to_hex_lower(),
                gas_limit: block.gas_limit,
                gas_used: block.gas_used,
                base_fee_per_gas: u64::try_from(block.base_fee_per_gas.unwrap_or(0))
                    .context("the base fee does not fit into the ledger")?,
                tx_count: block.tx_count,
                extra_data: block.extra_data_utf8(),
            });
            all_txs.extend(txs);
        }
        for tx in all_txs {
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

            if let Some(created) = tx.created_contract {
                ch_addr_txs.push(ChAddressTxRow {
                    address: created.to_hex_lower(),
                    block_number: tx.block_number,
                    tx_index: tx.tx_index,
                    tx_hash: tx.hash.to_hex(),
                    direction: "created",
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
        self.insert_json_each_row("blocks", &ch_blocks).await
    }

    pub async fn write_internal_traces(&self, txs: &[InternalTx]) -> Result<()> {
        let rows: Vec<ChInternalTraceRow> = txs.iter().map(internal_tx_to_ch_row).collect();
        self.insert_json_each_row("internal_traces", &rows).await
    }

    /// Removes the blocks from `block_number` on. `blocks` goes first, so an interrupted rollback
    /// leaves no block that looks complete.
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
        *self.summary.lock() = None;
        *self.activity.lock() = None;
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
        standard: Option<TokenStandard>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<TokenTransfer>> {
        let (page, page_size) = page_bounds(page, page_size);
        let offset = (page - 1).saturating_mul(page_size);
        let mut clauses = vec![self.is_complete()];
        if let Some(tok) = token_filter {
            clauses.push(format!("token_address = '{}'", tok.to_hex_lower()));
        }
        if let Some(addr) = address_filter {
            let a = addr.to_hex_lower();
            clauses.push(format!("(from_address = '{a}' OR to_address = '{a}')"));
        }
        if let Some(standard) = standard {
            clauses.push(format!("standard = '{}'", standard_name(standard)));
        }
        let where_sql = format!("WHERE {}", clauses.join(" AND "));
        let sql = format!(
            "SELECT * FROM {}.token_transfers FINAL {where_sql} \
             ORDER BY block_number DESC, log_index DESC \
             LIMIT {} OFFSET {offset}",
            self.database,
            page_size + 1
        );
        let rows = self
            .select_json_each_row::<ChTokenTransferRow>(&sql)
            .await?;
        Ok(PageResult::from_rows(
            rows.into_iter().map(ch_row_to_token_transfer).collect(),
            page,
            page_size,
        ))
    }

    pub async fn query_internal_txs(
        &self,
        tx_filter: Option<H256>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<InternalTx>> {
        let (page, page_size) = page_bounds(page, page_size);
        let offset = (page - 1).saturating_mul(page_size);
        let mut clauses = vec![self.is_complete()];
        if let Some(tx) = tx_filter {
            clauses.push(format!("tx_hash = '{}'", tx.to_hex()));
        }
        if let Some(addr) = address_filter {
            let a = addr.to_hex_lower();
            clauses.push(format!("(from_address = '{a}' OR to_address = '{a}')"));
        }
        let where_sql = format!("WHERE {}", clauses.join(" AND "));
        let sql = format!(
            "SELECT * FROM {}.internal_traces FINAL {where_sql} \
             ORDER BY block_number DESC, tx_hash DESC, \
                      arrayMap(i -> toUInt32(i), splitByChar('_', trace_id)) ASC \
             LIMIT {} OFFSET {offset}",
            self.database,
            page_size + 1
        );
        let rows = self
            .select_json_each_row::<ChInternalTraceRow>(&sql)
            .await?;
        Ok(PageResult::from_rows(
            rows.into_iter().map(ch_row_to_internal_tx).collect(),
            page,
            page_size,
        ))
    }

    pub async fn query_logs(
        &self,
        address_filter: Option<Address>,
        topic0_filter: Option<H256>,
        limit: usize,
    ) -> Result<Vec<LogEntry>> {
        let mut clauses = vec![self.is_complete()];
        if let Some(addr) = address_filter {
            clauses.push(format!("address = '{}'", addr.to_hex_lower()));
        }
        if let Some(t0) = topic0_filter {
            clauses.push(format!("topic0 = '{}'", t0.to_hex()));
        }
        let where_sql = format!("WHERE {}", clauses.join(" AND "));
        let sql = format!(
            "SELECT * FROM {}.logs FINAL {where_sql} \
             ORDER BY block_number DESC, log_index DESC \
             LIMIT {limit}",
            self.database
        );
        let rows = self.select_json_each_row::<ChLogRow>(&sql).await?;
        Ok(rows.into_iter().map(ch_row_to_log).collect())
    }

    /// See [`crate::ExplorerStore::prepend_blocks`].
    pub async fn prepend_blocks(&self, blocks: &[(Block, Vec<Transaction>)]) -> Result<()> {
        // An insert into two partitions can succeed in only one of them, so it is split there,
        // with the higher blocks first.
        let partition = |entry: &(Block, Vec<Transaction>)| entry.0.number / PARTITION_BLOCKS;
        for part in blocks.chunk_by(|a, b| partition(a) == partition(b)) {
            self.write_blocks(part.iter().map(|(block, txs)| (block, &txs[..])))
                .await?;
        }
        Ok(())
    }

    /// See [`crate::ExplorerStore::delete_unfinished_before`].
    pub async fn delete_unfinished_before(&self, first_block: u64) -> Result<()> {
        // Not `blocks`: a row there means that the block is complete.
        for table in [
            "transactions",
            "address_transactions",
            "token_transfers",
            "logs",
        ] {
            let db = &self.database;
            self.execute_ddl(&format!(
                "DELETE FROM {db}.{table} WHERE block_number < {first_block} \
                 AND block_number NOT IN (SELECT block_number FROM {db}.blocks)"
            ))
            .await?;
        }
        Ok(())
    }

    /// See [`crate::ExplorerStore::check_ledger`].
    pub async fn check_ledger(&self) -> Result<Option<LedgerRange>> {
        let sql = format!(
            "SELECT count() AS blocks, countIf(NOT linked) AS broken, \
                    minIf(block_number, NOT linked) AS first_broken \
             FROM (SELECT block_number, \
                          row_number() OVER w = 1 \
                          OR (lagInFrame(block_hash) OVER w = parent_hash \
                              AND lagInFrame(block_number) OVER w + 1 = block_number) AS linked \
                   FROM {}.blocks FINAL \
                   WINDOW w AS (ORDER BY block_number \
                                ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW))",
            self.database
        );
        let rows = self.select_json_each_row::<ChLinksRow>(&sql).await?;
        let links = rows.first().context("ClickHouse returned no counts")?;
        if links.blocks == 0 {
            return Ok(None);
        }
        anyhow::ensure!(
            links.broken == 0,
            "block {} of the ledger does not follow the one before it, so the ledger cannot be \
             trusted. Use an empty database with --clickhouse-db",
            links.first_broken
        );
        let end = async |order: &str| {
            let sql = format!(
                "SELECT * FROM {}.blocks FINAL ORDER BY block_number {order} LIMIT 1",
                self.database
            );
            let rows = self.select_json_each_row::<ChBlockRow>(&sql).await?;
            let row = rows.first().context("the ledger became empty")?;
            stored_block(row)
        };
        Ok(Some(LedgerRange {
            first: end("ASC").await?,
            last: end("DESC").await?,
        }))
    }

    /// The most transferred tokens, at most half a minute old. This reads all transfers.
    pub async fn token_activity(&self, limit: usize) -> Result<Vec<TokenActivity>> {
        if let Some((read_at, read_limit, tokens)) = &*self.activity.lock()
            && read_at.elapsed() < ACTIVITY_MAX_AGE
            && *read_limit >= limit
        {
            return Ok(tokens.iter().take(limit).cloned().collect());
        }
        let sql = format!(
            "SELECT token_address, any(standard) AS standard, count() AS transfers \
             FROM {}.token_transfers FINAL WHERE {} GROUP BY token_address \
             ORDER BY transfers DESC, token_address LIMIT {limit}",
            self.database,
            self.is_complete()
        );
        let rows = self
            .select_json_each_row::<ChTokenActivityRow>(&sql)
            .await?;
        let tokens = rows.into_iter().map(|row| {
            Ok(TokenActivity {
                address: row.token_address.parse()?,
                standard: parse_standard(&row.standard),
                transfers: row.transfers,
            })
        });
        let tokens = tokens.collect::<Result<Vec<_>>>()?;
        *self.activity.lock() = Some((Instant::now(), limit, tokens.clone()));
        Ok(tokens)
    }

    /// The newest complete blocks, oldest first.
    pub async fn newest_blocks(&self, limit: usize) -> Result<Vec<StoredBlock>> {
        let sql = format!(
            "SELECT * FROM {}.blocks FINAL ORDER BY block_number DESC LIMIT {limit}",
            self.database
        );
        let rows = self.select_json_each_row::<ChBlockRow>(&sql).await?;
        rows.into_iter()
            .rev()
            .map(|row| stored_block(&row))
            .collect()
    }

    pub async fn has_block(&self, number: u64) -> Result<bool> {
        let sql = format!(
            "SELECT count() AS blocks, 0 AS txs FROM {}.blocks FINAL WHERE block_number = {number}",
            self.database
        );
        let rows = self.select_json_each_row::<ChCountsRow>(&sql).await?;
        let counts = rows.first().context("ClickHouse returned no counts")?;
        Ok(counts.blocks > 0)
    }

    pub async fn query_blocks(&self, page: usize, page_size: usize) -> Result<PageResult<Block>> {
        let (page, page_size) = page_bounds(page, page_size);
        let offset = (page - 1).saturating_mul(page_size);
        let sql = format!(
            "SELECT * FROM {}.blocks FINAL ORDER BY block_number DESC LIMIT {} OFFSET {offset}",
            self.database,
            page_size + 1
        );
        let rows = self.select_json_each_row::<ChBlockRow>(&sql).await?;
        Ok(PageResult::from_rows(
            rows.into_iter().map(ch_row_to_block).collect(),
            page,
            page_size,
        ))
    }

    pub async fn query_txs(
        &self,
        block_filter: Option<u64>,
        address_filter: Option<Address>,
        page: usize,
        page_size: usize,
    ) -> Result<PageResult<Transaction>> {
        let db = &self.database;
        let complete = self.is_complete();
        let (page, page_size) = page_bounds(page, page_size);
        let offset = (page - 1).saturating_mul(page_size);
        let limit = page_size + 1;
        let sql = match (block_filter, address_filter) {
            (Some(number), Some(address)) => format!(
                "SELECT * FROM {db}.transactions FINAL \
                 WHERE block_number = {number} AND {complete} AND tx_index IN ( \
                   SELECT tx_index FROM {db}.address_transactions FINAL \
                   WHERE address = '{}' AND block_number = {number}) \
                 ORDER BY tx_index ASC LIMIT {limit} OFFSET {offset}",
                address.to_hex_lower()
            ),
            (Some(number), None) => format!(
                "SELECT * FROM {db}.transactions FINAL WHERE block_number = {number} AND {complete} \
                 ORDER BY tx_index ASC LIMIT {limit} OFFSET {offset}"
            ),
            // The block numbers of the page let ClickHouse skip all other transactions.
            (None, Some(address)) => {
                let page_of_address = format!(
                    "SELECT block_number, tx_index FROM {db}.address_transactions FINAL \
                     WHERE address = '{}' AND {complete} ORDER BY block_number DESC, tx_index DESC \
                     LIMIT {limit} OFFSET {offset}",
                    address.to_hex_lower()
                );
                format!(
                    "SELECT * FROM {db}.transactions FINAL \
                     WHERE (block_number, tx_index) IN ({page_of_address}) \
                     ORDER BY block_number DESC, tx_index DESC"
                )
            }
            (None, None) => format!(
                "SELECT * FROM {db}.transactions FINAL WHERE {complete} \
                 ORDER BY block_number DESC, tx_index DESC LIMIT {limit} OFFSET {offset}"
            ),
        };
        let rows = self.select_json_each_row::<ChTxRow>(&sql).await?;
        Ok(PageResult::from_rows(
            rows.into_iter().map(ch_row_to_tx).collect(),
            page,
            page_size,
        ))
    }

    /// Totals of the ledger, at most a few seconds old. They scan all blocks, and every page
    /// shows them.
    pub async fn summary(&self) -> Result<LedgerSummary> {
        if let Some((read_at, summary)) = &*self.summary.lock()
            && read_at.elapsed() < SUMMARY_MAX_AGE
        {
            return Ok(summary.clone());
        }
        let sql = format!(
            "SELECT count() AS blocks, toUInt64(sum(tx_count)) AS txs FROM {}.blocks FINAL",
            self.database
        );
        let rows = self.select_json_each_row::<ChCountsRow>(&sql).await?;
        let counts = rows.first().context("ClickHouse returned no counts")?;
        let summary = LedgerSummary {
            blocks: counts.blocks,
            txs: counts.txs,
            daily: self.list_daily_stats(14).await?,
        };
        *self.summary.lock() = Some((Instant::now(), summary.clone()));
        Ok(summary)
    }

    pub async fn query_token_holders(
        &self,
        token: Address,
        limit: usize,
    ) -> Result<Vec<TokenHolder>> {
        let t = token.to_hex_lower();
        let sql = format!(
            "SELECT * FROM {}.token_transfers FINAL \
             WHERE token_address = '{t}' AND standard = 'erc20' AND {} \
             ORDER BY block_number ASC, log_index ASC LIMIT {}",
            self.database,
            self.is_complete(),
            holders::MAX_TRANSFERS + 1
        );
        let rows = self
            .select_json_each_row::<ChTokenTransferRow>(&sql)
            .await?;
        let transfers: Vec<TokenTransfer> =
            rows.into_iter().map(ch_row_to_token_transfer).collect();
        holders::rank(transfers.iter(), limit)
    }
}

/// The error of a request, without its URL, which can have a password in it.
fn unreachable(err: reqwest::Error) -> anyhow::Error {
    anyhow::Error::new(err.without_url()).context("ClickHouse did not answer")
}

fn stored_block(row: &ChBlockRow) -> Result<StoredBlock> {
    Ok(StoredBlock {
        number: row.block_number,
        hash: row.block_hash.parse()?,
        parent_hash: row.parent_hash.parse()?,
    })
}

fn standard_name(standard: TokenStandard) -> &'static str {
    match standard {
        TokenStandard::Erc20 => "erc20",
        TokenStandard::Erc721 => "erc721",
        TokenStandard::Erc1155 => "erc1155",
    }
}

fn parse_standard(standard: &str) -> TokenStandard {
    match standard {
        "erc721" => TokenStandard::Erc721,
        "erc1155" => TokenStandard::Erc1155,
        _ => TokenStandard::Erc20,
    }
}

fn token_transfer_to_ch_row(tr: &TokenTransfer) -> ChTokenTransferRow {
    let standard = standard_name(tr.standard);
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
    let standard = parse_standard(&r.standard);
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

        let holders = holders::rank([decoded_tr].iter(), 10).unwrap();
        assert_eq!(holders.len(), 1);
        assert_eq!(holders[0].address, to);
        assert_eq!(holders[0].balance_raw, 1_000_000);
    }

    /// Needs an empty server: `TEST_CLICKHOUSE_URL=... cargo test -- --ignored`.
    #[tokio::test]
    #[ignore = "needs ClickHouse"]
    async fn a_ledger_is_read_back_and_rolled_back() {
        let url = std::env::var("TEST_CLICKHOUSE_URL").expect("TEST_CLICKHOUSE_URL");
        let store = ClickHouseStore::new(url, "scan_test".to_string());
        store.init_schema().await.unwrap();
        for number in 1..=5 {
            let (block, txs) = crate::test_data::block_with_transfer(number, 1);
            store.write_block_ledger(&block, &txs).await.unwrap();
            // Indexing a block again must not duplicate it.
            store.write_block_ledger(&block, &txs).await.unwrap();
        }
        let (_, txs) = crate::test_data::block_with_transfer(5, 1);
        let from = txs[0].from;

        let page = store.query_txs(None, Some(from), 1, 2).await.unwrap();
        let numbers: Vec<u64> = page.items.iter().map(|t| t.block_number).collect();
        assert_eq!(numbers, [5, 4]);
        assert!(page.has_more);
        let last = store.query_txs(None, Some(from), 3, 2).await.unwrap();
        assert_eq!((last.items.len(), last.total), (1, Some(5)));
        assert_eq!(page.total, None);
        let transfers = async || {
            let page = store
                .query_token_transfers(None, Some(from), None, 1, 25)
                .await;
            page.unwrap().items.len()
        };
        assert_eq!(transfers().await, 5);
        let nfts = Some(TokenStandard::Erc721);
        let page = store.query_token_transfers(None, None, nfts, 1, 25).await;
        assert_eq!(page.unwrap().total, Some(0));
        for (address, count) in [(from, 1), (Address([9; 20]), 0)] {
            let page = store
                .query_txs(Some(3), Some(address), 1, 25)
                .await
                .unwrap();
            assert_eq!(page.total, Some(count));
        }
        let beyond = store.query_txs(None, Some(from), 9, 2).await.unwrap();
        assert_eq!((beyond.items.len(), beyond.total), (0, None));
        let one = store.query_txs(None, None, 0, 0).await.unwrap();
        assert_eq!(one.items.len(), 1);
        assert!(store.has_block(5).await.unwrap());
        assert!(!store.has_block(6).await.unwrap());
        let range = store.check_ledger().await.unwrap().unwrap();
        assert_eq!((range.first.number, range.last.number), (1, 5));
        let activity = store.token_activity(10).await.unwrap();
        assert_eq!((activity.len(), activity[0].transfers), (1, 5));

        // Calls come back in the order of the trace.
        let calls = (0..101).map(|i| InternalTx {
            block_number: 5,
            tx_hash: txs[0].hash,
            trace_id: i.to_string(),
            call_type: "CALL".to_string(),
            from,
            to: None,
            value_wei: 0,
            gas: 0,
            gas_used: 0,
            is_error: false,
            error: None,
            timestamp: 0,
        });
        let calls: Vec<_> = calls.collect();
        store.write_internal_traces(&calls).await.unwrap();
        let hash = Some(txs[0].hash);
        let page = store.query_internal_txs(hash, None, 1, 100).await.unwrap();
        let ids: Vec<String> = page.items.iter().map(|c| c.trace_id.clone()).collect();
        assert_eq!(ids, (0..100).map(|i| i.to_string()).collect::<Vec<_>>());

        let summary = store.summary().await.unwrap();
        assert_eq!((summary.blocks, summary.txs), (5, 5));
        assert_eq!(summary.daily[0].tx_count, 5);

        // A block without its row in `blocks` was interrupted while it was written.
        store
            .execute_ddl("DELETE FROM scan_test.blocks WHERE block_number = 5")
            .await
            .unwrap();
        let newest = store.newest_blocks(2).await.unwrap();
        assert_eq!(newest.iter().map(|b| b.number).collect::<Vec<_>>(), [3, 4]);

        store.rollback_ledger_from(3).await.unwrap();
        assert_eq!(transfers().await, 2);
        let left = store.query_txs(None, None, 1, 25).await.unwrap();
        assert_eq!(left.items.len(), 2);
    }

    #[tokio::test]
    #[ignore = "needs ClickHouse"]
    async fn only_a_linked_ledger_of_this_version_is_accepted() {
        let url = std::env::var("TEST_CLICKHOUSE_URL").expect("TEST_CLICKHOUSE_URL");
        let store = ClickHouseStore::new(url, "scan_links".to_string());
        store.init_schema().await.unwrap();
        assert_eq!(store.check_ledger().await.unwrap(), None);
        // Without any complete block, not even rows of block 0 are shown.
        let (_, txs) = crate::test_data::block_with_transfer(0, 1);
        let rows: Vec<_> = txs[0]
            .token_transfers
            .iter()
            .map(token_transfer_to_ch_row)
            .collect();
        store
            .insert_json_each_row("token_transfers", &rows)
            .await
            .unwrap();
        let page = store
            .query_token_transfers(None, None, None, 1, 25)
            .await
            .unwrap();
        assert_eq!(page.total, Some(0));
        store.rollback_ledger_from(0).await.unwrap();
        // Across a partition boundary, in descending order.
        let chain = |numbers: std::ops::RangeInclusive<u64>| {
            let blocks = numbers.rev().map(|n| {
                let (mut block, txs) = crate::test_data::block_with_transfer(n, 1);
                block.parent_hash = crate::test_data::block_with_transfer(n - 1, 1).0.hash;
                (block, txs)
            });
            blocks.collect::<Vec<_>>()
        };
        store
            .prepend_blocks(&chain(999_998..=1_000_001))
            .await
            .unwrap();
        let range = store.check_ledger().await.unwrap().unwrap();
        assert_eq!(range.first.number, 999_998);

        // Rows of a block that never got its row in `blocks`.
        let (_, txs) = crate::test_data::block_with_transfer(999_997, 1);
        store.write_blocks([].into_iter()).await.unwrap();
        let rows: Vec<_> = txs[0]
            .token_transfers
            .iter()
            .map(token_transfer_to_ch_row)
            .collect();
        store
            .insert_json_each_row("token_transfers", &rows)
            .await
            .unwrap();
        // They are not shown, and a cleanup does not touch complete blocks, even if it is told a
        // boundary that is too high.
        let shown = async || {
            let page = store.query_token_transfers(None, None, None, 1, 25).await;
            page.unwrap().total
        };
        assert_eq!(shown().await, Some(4));
        assert_eq!(store.token_activity(5).await.unwrap()[0].transfers, 4);
        let id = store.ledger_id().await.unwrap();
        store.init_schema().await.unwrap();
        assert_eq!(store.ledger_id().await.unwrap(), id);
        store.delete_unfinished_before(1_000_001).await.unwrap();
        let stored = "SELECT count() AS blocks, 0 AS version FROM scan_links.token_transfers";
        let rows = store.select_json_each_row::<ChFormatRow>(stored).await;
        assert_eq!(rows.unwrap()[0].blocks, 4);
        let transfers = store
            .query_token_transfers(None, None, None, 1, 25)
            .await
            .unwrap();
        assert_eq!(transfers.total, Some(4));

        store
            .prepend_blocks(&chain(999_990..=999_990))
            .await
            .unwrap();
        let err = store.check_ledger().await.unwrap_err();
        assert!(err.to_string().contains("block 999998 of the ledger"));

        store.init_schema().await.unwrap();
        store
            .execute_ddl("TRUNCATE TABLE scan_links.ledger_info")
            .await
            .unwrap();
        let err = store.init_schema().await.unwrap_err();
        assert!(err.to_string().contains("another version"));
    }
}
