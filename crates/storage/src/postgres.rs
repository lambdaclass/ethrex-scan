use anyhow::Result;
use ethrex_scan_primitives::{
    Address, AddressLabelRecord, Block, ContractInfo, ContractSourceFile, DailyStat, ForkedBlock,
    H256, TokenInfo, TokenStandard, all_default_labels, format_utc_date, register_labels,
};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgConnection, PgPool, Row};
use std::time::Duration;

const INIT_SQL: &str = include_str!("../../../migrations/postgres/001_init.sql");

/// Durable PostgreSQL metadata store for verified contracts, token metadata,
/// address labels, daily stats, and unfinalized/forked block tracking.
#[derive(Clone)]
pub struct PostgresStore {
    pool: PgPool,
}

/// Removes the blocks that match `condition` from `block_tx_counts` and from their days.
async fn subtract_from_daily(
    db: &mut PgConnection,
    condition: &'static str,
    block_number: u64,
) -> Result<()> {
    sqlx::query(&format!(
        "WITH gone AS (
           DELETE FROM block_tx_counts WHERE {condition} RETURNING stat_date, tx_count
         ), days AS (
           SELECT stat_date, SUM(tx_count) AS tx_count FROM gone GROUP BY stat_date
         )
         UPDATE daily_tx_counts d SET tx_count = d.tx_count - days.tx_count
         FROM days WHERE d.stat_date = days.stat_date"
    ))
    .bind(block_number as i64)
    .execute(&mut *db)
    .await?;
    // A day whose blocks are all gone would take the place of one with data.
    sqlx::query(
        "DELETE FROM daily_tx_counts d WHERE tx_count = 0 AND NOT EXISTS (
           SELECT 1 FROM block_tx_counts b WHERE b.stat_date = d.stat_date)",
    )
    .execute(db)
    .await?;
    Ok(())
}

impl PostgresStore {
    pub async fn connect(database_url: &str) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(16)
            .acquire_timeout(Duration::from_secs(5))
            .connect(database_url)
            .await?;
        let store = Self { pool };
        store.init_schema().await?;
        store.seed_default_labels().await?;
        if let Ok(labels) = store.list_address_labels(10_000).await {
            register_labels(labels);
        }
        Ok(store)
    }

    pub async fn init_schema(&self) -> Result<()> {
        for stmt in INIT_SQL.split(';') {
            let trimmed = stmt.trim();
            if trimmed.is_empty() {
                continue;
            }
            sqlx::query(trimmed).execute(&self.pool).await?;
        }
        Ok(())
    }

    pub async fn ping(&self) -> bool {
        sqlx::query("SELECT 1").execute(&self.pool).await.is_ok()
    }

    /// Seeds curated Mainnet labels into `address_labels` without overwriting custom tags.
    pub async fn seed_default_labels(&self) -> Result<()> {
        for (addr, label) in all_default_labels() {
            sqlx::query(
                "INSERT INTO address_labels (address, name_tag, category, is_warning, source)
                 VALUES ($1, $2, $3, $4, 'builtin')
                 ON CONFLICT (address) DO NOTHING",
            )
            .bind(addr.0.as_slice())
            .bind(label.name)
            .bind(label.category)
            .bind(label.is_warning)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    pub async fn get_address_label(&self, address: Address) -> Result<Option<AddressLabelRecord>> {
        let row = sqlx::query(
            "SELECT address, name_tag, category, is_warning, source
             FROM address_labels WHERE address = $1",
        )
        .bind(address.0.as_slice())
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(row_to_label))
    }

    pub async fn upsert_address_label(&self, label: &AddressLabelRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO address_labels (address, name_tag, category, is_warning, source, updated_at)
             VALUES ($1, $2, $3, $4, $5, NOW())
             ON CONFLICT (address) DO UPDATE SET
               name_tag = EXCLUDED.name_tag,
               category = EXCLUDED.category,
               is_warning = EXCLUDED.is_warning,
               source = EXCLUDED.source,
               updated_at = NOW()",
        )
        .bind(label.address.0.as_slice())
        .bind(&label.name_tag)
        .bind(&label.category)
        .bind(label.is_warning)
        .bind(&label.source)
        .execute(&self.pool)
        .await?;
        register_labels([label.clone()]);
        Ok(())
    }

    pub async fn list_address_labels(&self, limit: usize) -> Result<Vec<AddressLabelRecord>> {
        let rows = sqlx::query(
            "SELECT address, name_tag, category, is_warning, source
             FROM address_labels ORDER BY updated_at DESC LIMIT $1",
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(row_to_label).collect())
    }

    /// Records a canonical block and counts its transactions in the total of its day.
    ///
    /// `block_tx_counts` remembers what each block added, so a block that is recorded again, or
    /// replaced by another one at its height, is never counted twice.
    pub async fn record_block(&self, block: &Block) -> Result<()> {
        let mut db = self.pool.begin().await?;
        subtract_from_daily(&mut db, "block_number = $1", block.number).await?;
        let date = format_utc_date(block.timestamp);
        sqlx::query(
            "INSERT INTO block_tx_counts (block_number, block_hash, stat_date, tx_count)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(block.number as i64)
        .bind(block.hash.0.as_slice())
        .bind(&date)
        .bind(block.tx_count as i32)
        .execute(&mut *db)
        .await?;
        sqlx::query(
            "INSERT INTO daily_tx_counts (stat_date, tx_count) VALUES ($1, $2)
             ON CONFLICT (stat_date) DO UPDATE SET
               tx_count = daily_tx_counts.tx_count + EXCLUDED.tx_count",
        )
        .bind(&date)
        .bind(block.tx_count as i64)
        .execute(&mut *db)
        .await?;

        sqlx::query(
            "INSERT INTO unfinalized_blocks (block_number, block_hash, parent_hash, timestamp, tx_count, is_canonical)
             VALUES ($1, $2, $3, $4, $5, TRUE)
             ON CONFLICT (block_number) DO UPDATE SET
               block_hash = EXCLUDED.block_hash,
               parent_hash = EXCLUDED.parent_hash,
               timestamp = EXCLUDED.timestamp,
               tx_count = EXCLUDED.tx_count,
               is_canonical = TRUE",
        )
        .bind(block.number as i64)
        .bind(block.hash.0.as_slice())
        .bind(block.parent_hash.0.as_slice())
        .bind(block.timestamp as i64)
        .bind(block.tx_count as i32)
        .execute(&mut *db)
        .await?;
        // Without finality from the node, keep the latest 128 blocks.
        sqlx::query("DELETE FROM unfinalized_blocks WHERE block_number < $1")
            .bind(block.number.saturating_sub(128) as i64)
            .execute(&mut *db)
            .await?;
        db.commit().await?;
        Ok(())
    }

    /// Number and hash of the newest recorded blocks, oldest first.
    pub async fn newest_blocks(&self, limit: usize) -> Result<Vec<(u64, H256)>> {
        let rows = sqlx::query(
            "SELECT block_number, block_hash FROM block_tx_counts
             ORDER BY block_number DESC LIMIT $1",
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .rev()
            .map(|row| {
                let hash: Vec<u8> = row.get("block_hash");
                Ok((
                    row.get::<i64, _>("block_number") as u64,
                    H256::from_slice(&hash)?,
                ))
            })
            .collect()
    }

    /// Forgets the unfinalized copies of blocks that can no longer be reorganized.
    pub async fn promote_finalized_up_to(&self, finalized_block: u64) -> Result<u64> {
        let res = sqlx::query("DELETE FROM unfinalized_blocks WHERE block_number <= $1")
            .bind(finalized_block as i64)
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected())
    }

    /// Takes back the blocks from `block_number` on, and remembers them as forked.
    pub async fn rollback_from(&self, block_number: u64) -> Result<()> {
        let mut db = self.pool.begin().await?;
        subtract_from_daily(&mut db, "block_number >= $1", block_number).await?;
        sqlx::query(
            "WITH gone AS (
               DELETE FROM unfinalized_blocks WHERE block_number >= $1
               RETURNING block_hash, block_number, parent_hash, timestamp, tx_count
             )
             INSERT INTO forked_blocks (block_hash, block_number, parent_hash, timestamp, tx_count)
             SELECT * FROM gone ON CONFLICT (block_hash) DO NOTHING",
        )
        .bind(block_number as i64)
        .execute(&mut *db)
        .await?;
        db.commit().await?;
        Ok(())
    }

    pub async fn list_forked_blocks(&self, limit: usize) -> Result<Vec<ForkedBlock>> {
        let rows = sqlx::query(
            "SELECT block_number, block_hash, parent_hash, timestamp, tx_count
             FROM forked_blocks
             ORDER BY block_number DESC
             LIMIT $1",
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let bh: Vec<u8> = r.get("block_hash");
                let ph: Vec<u8> = r.get("parent_hash");
                ForkedBlock {
                    block_number: r.get::<i64, _>("block_number").max(0) as u64,
                    block_hash: H256::from_slice(&bh).unwrap_or(H256::ZERO),
                    parent_hash: H256::from_slice(&ph).unwrap_or(H256::ZERO),
                    timestamp: r.get::<i64, _>("timestamp").max(0) as u64,
                    tx_count: r.get::<i32, _>("tx_count").max(0) as u32,
                }
            })
            .collect())
    }

    pub async fn highest_canonical_block(&self) -> Result<Option<u64>> {
        let row = sqlx::query(
            "SELECT MAX(block_number) AS max_num FROM unfinalized_blocks WHERE is_canonical = TRUE",
        )
        .fetch_one(&self.pool)
        .await?;
        let max_num: Option<i64> = row.get("max_num");
        Ok(max_num.and_then(|v| u64::try_from(v).ok()))
    }

    pub async fn list_daily_stats(&self, limit: i64) -> Result<Vec<DailyStat>> {
        let rows = sqlx::query(
            "SELECT stat_date, tx_count FROM daily_tx_counts ORDER BY stat_date DESC LIMIT $1",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        let mut out: Vec<DailyStat> = rows
            .into_iter()
            .map(|r| DailyStat {
                date: r.get::<String, _>("stat_date"),
                tx_count: r.get::<i64, _>("tx_count").max(0) as u64,
            })
            .collect();
        out.reverse();
        Ok(out)
    }

    pub async fn get_contract(&self, address: Address) -> Result<Option<ContractInfo>> {
        let row = sqlx::query(
            "SELECT address, code_hash, match_type, contract_name, compiler_version, evm_version,
                    optimizer_enabled, optimizer_runs, abi::text AS abi_text, source_code,
                    source_files::text AS source_files_text, proxy_type, implementation_addr
             FROM verified_contracts WHERE address = $1",
        )
        .bind(address.0.as_slice())
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(row_to_contract))
    }

    pub async fn find_contract_by_code_hash(
        &self,
        code_hash: H256,
    ) -> Result<Option<ContractInfo>> {
        let row = sqlx::query(
            "SELECT address, code_hash, match_type, contract_name, compiler_version, evm_version,
                    optimizer_enabled, optimizer_runs, abi::text AS abi_text, source_code,
                    source_files::text AS source_files_text, proxy_type, implementation_addr
             FROM verified_contracts WHERE code_hash = $1 LIMIT 1",
        )
        .bind(code_hash.0.as_slice())
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(row_to_contract))
    }

    pub async fn upsert_contract(&self, info: &ContractInfo) -> Result<()> {
        let abi_val: serde_json::Value =
            serde_json::from_str(&info.abi_json).unwrap_or_else(|_| serde_json::json!([]));
        let files_val =
            serde_json::to_value(&info.source_files).unwrap_or_else(|_| serde_json::json!([]));
        let impl_bytes: Option<&[u8]> = info.proxy_implementation.as_ref().map(|a| a.0.as_slice());
        let code_hash_bytes: &[u8] = info
            .code_hash
            .as_ref()
            .map(|h| h.0.as_slice())
            .unwrap_or(&[]);

        sqlx::query(
            "INSERT INTO verified_contracts (
                address, code_hash, match_type, contract_name, compiler_version, evm_version,
                optimizer_enabled, optimizer_runs, abi, source_code, source_files,
                proxy_type, implementation_addr, verified_at
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, NOW())
             ON CONFLICT (address) DO UPDATE SET
                code_hash = CASE WHEN octet_length(EXCLUDED.code_hash) = 32 THEN EXCLUDED.code_hash ELSE verified_contracts.code_hash END,
                match_type = EXCLUDED.match_type,
                contract_name = EXCLUDED.contract_name,
                compiler_version = EXCLUDED.compiler_version,
                evm_version = EXCLUDED.evm_version,
                optimizer_enabled = EXCLUDED.optimizer_enabled,
                optimizer_runs = EXCLUDED.optimizer_runs,
                abi = EXCLUDED.abi,
                source_code = EXCLUDED.source_code,
                source_files = EXCLUDED.source_files,
                proxy_type = COALESCE(EXCLUDED.proxy_type, verified_contracts.proxy_type),
                implementation_addr = COALESCE(EXCLUDED.implementation_addr, verified_contracts.implementation_addr),
                verified_at = NOW()",
        )
        .bind(info.address.0.as_slice())
        .bind(code_hash_bytes)
        .bind(&info.match_type)
        .bind(&info.name)
        .bind(&info.compiler_version)
        .bind(&info.evm_version)
        .bind(info.optimizer_enabled)
        .bind(info.optimizer_runs as i32)
        .bind(sqlx::types::Json(abi_val))
        .bind(&info.source_code)
        .bind(sqlx::types::Json(files_val))
        .bind(&info.proxy_type)
        .bind(impl_bytes)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_verified_contracts(&self, limit: usize) -> Result<Vec<ContractInfo>> {
        let rows = sqlx::query(
            "SELECT address, code_hash, match_type, contract_name, compiler_version, evm_version,
                    optimizer_enabled, optimizer_runs, abi::text AS abi_text, source_code,
                    source_files::text AS source_files_text, proxy_type, implementation_addr
             FROM verified_contracts ORDER BY verified_at DESC LIMIT $1",
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(row_to_contract).collect())
    }

    pub async fn get_token_info(&self, address: Address) -> Result<Option<TokenInfo>> {
        let row = sqlx::query(
            "SELECT address, standard, name, symbol, decimals, total_supply_hex, transfers_count
             FROM tokens WHERE address = $1",
        )
        .bind(address.0.as_slice())
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(row_to_token))
    }

    pub async fn upsert_token_info(&self, info: &TokenInfo) -> Result<()> {
        let std_str = match info.standard {
            TokenStandard::Erc20 => "erc20",
            TokenStandard::Erc721 => "erc721",
            TokenStandard::Erc1155 => "erc1155",
        };
        sqlx::query(
            "INSERT INTO tokens (address, standard, name, symbol, decimals, total_supply_hex, transfers_count, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
             ON CONFLICT (address) DO UPDATE SET
                name = EXCLUDED.name,
                symbol = EXCLUDED.symbol,
                decimals = EXCLUDED.decimals,
                total_supply_hex = COALESCE(EXCLUDED.total_supply_hex, tokens.total_supply_hex),
                transfers_count = GREATEST(tokens.transfers_count, EXCLUDED.transfers_count),
                updated_at = NOW()",
        )
        .bind(info.address.0.as_slice())
        .bind(std_str)
        .bind(&info.name)
        .bind(&info.symbol)
        .bind(info.decimals as i16)
        .bind(&info.total_supply_hex)
        .bind(info.transfers_count as i64)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_tokens(&self, limit: usize) -> Result<Vec<TokenInfo>> {
        let rows = sqlx::query(
            "SELECT address, standard, name, symbol, decimals, total_supply_hex, transfers_count
             FROM tokens WHERE is_spam = FALSE ORDER BY transfers_count DESC LIMIT $1",
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(row_to_token).collect())
    }
}

fn row_to_label(r: sqlx::postgres::PgRow) -> AddressLabelRecord {
    let addr_bytes: Vec<u8> = r.get("address");
    let address = Address::from_slice(&addr_bytes).unwrap_or(Address::ZERO);
    AddressLabelRecord {
        address,
        name_tag: r.get("name_tag"),
        category: r.get("category"),
        is_warning: r.get("is_warning"),
        source: r.get("source"),
    }
}

fn row_to_contract(r: sqlx::postgres::PgRow) -> ContractInfo {
    let addr_bytes: Vec<u8> = r.get("address");
    let address = Address::from_slice(&addr_bytes).unwrap_or(Address::ZERO);
    let ch_bytes: Vec<u8> = r.get("code_hash");
    let code_hash = H256::from_slice(&ch_bytes).ok();
    let impl_bytes: Option<Vec<u8>> = r.get("implementation_addr");
    let proxy_implementation = impl_bytes.and_then(|b| Address::from_slice(&b).ok());
    let files_text: String = r.get("source_files_text");
    let source_files: Vec<ContractSourceFile> =
        serde_json::from_str(&files_text).unwrap_or_default();

    ContractInfo {
        address,
        code_hash,
        name: r.get("contract_name"),
        compiler_version: r.get("compiler_version"),
        evm_version: r.get("evm_version"),
        optimizer_enabled: r.get("optimizer_enabled"),
        optimizer_runs: r.get::<i32, _>("optimizer_runs").max(0) as u32,
        abi_json: r.get("abi_text"),
        source_code: r.get("source_code"),
        source_files,
        match_type: r.get("match_type"),
        verified: true,
        proxy_type: r.get("proxy_type"),
        proxy_implementation,
    }
}

fn row_to_token(r: sqlx::postgres::PgRow) -> TokenInfo {
    let addr_bytes: Vec<u8> = r.get("address");
    let address = Address::from_slice(&addr_bytes).unwrap_or(Address::ZERO);
    let std_str: String = r.get("standard");
    let standard = match std_str.as_str() {
        "erc721" => TokenStandard::Erc721,
        "erc1155" => TokenStandard::Erc1155,
        _ => TokenStandard::Erc20,
    };
    TokenInfo {
        address,
        standard,
        name: r.get("name"),
        symbol: r.get("symbol"),
        decimals: r.get::<i16, _>("decimals").clamp(0, 255) as u8,
        total_supply_hex: r.get("total_supply_hex"),
        transfers_count: r.get::<i64, _>("transfers_count").max(0) as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(number: u64, hash: u8, tx_count: u32) -> Block {
        let (block, _) = crate::test_data::block_with_transfer(number, 1);
        Block {
            hash: H256([hash; 32]),
            tx_count,
            ..block
        }
    }

    /// Needs an empty database: `TEST_DATABASE_URL=... cargo test -- --ignored`.
    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_block_counts_once_across_restarts_and_reorgs() {
        let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL");
        let store = PostgresStore::connect(&url).await.unwrap();
        let total = async || store.list_daily_stats(14).await.unwrap()[0].tx_count;

        store.record_block(&block(1, 1, 3)).await.unwrap();
        store.record_block(&block(2, 2, 5)).await.unwrap();
        assert_eq!(total().await, 8);

        // A restart indexes finalized blocks again.
        store.promote_finalized_up_to(2).await.unwrap();
        store.record_block(&block(1, 1, 3)).await.unwrap();
        store.record_block(&block(2, 2, 5)).await.unwrap();
        assert_eq!(total().await, 8);

        // A reorg replaces block 2, and the old one stays visible as forked.
        store.rollback_from(2).await.unwrap();
        assert_eq!(total().await, 3);
        store.record_block(&block(2, 9, 1)).await.unwrap();
        assert_eq!(total().await, 4);
        let forked = store.list_forked_blocks(10).await.unwrap();
        assert_eq!(forked.len(), 1);
        assert_eq!(forked[0].block_hash, H256([2; 32]));
        assert_eq!(store.newest_blocks(1).await.unwrap(), [(2, H256([9; 32]))]);

        store.rollback_from(0).await.unwrap();
        assert!(store.list_daily_stats(14).await.unwrap().is_empty());
    }
}
