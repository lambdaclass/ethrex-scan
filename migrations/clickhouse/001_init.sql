CREATE DATABASE IF NOT EXISTS ethrex_scan;

CREATE TABLE IF NOT EXISTS ethrex_scan.ledger_info (
    version UInt32,
    id      UUID DEFAULT generateUUIDv4()
) ENGINE = MergeTree()
ORDER BY version;

CREATE TABLE IF NOT EXISTS ethrex_scan.blocks (
    block_number     UInt64 CODEC(Delta, ZSTD(3)),
    block_hash       String,
    parent_hash      String,
    timestamp        UInt64 CODEC(Delta, ZSTD(3)),
    miner            String,
    gas_limit        UInt64 CODEC(T64, ZSTD(3)),
    gas_used         UInt64 CODEC(T64, ZSTD(3)),
    base_fee_per_gas UInt64,
    tx_count         UInt32,
    extra_data       String
) ENGINE = ReplacingMergeTree()
PARTITION BY intDiv(block_number, 1000000)
ORDER BY block_number;

CREATE TABLE IF NOT EXISTS ethrex_scan.transactions (
    block_number        UInt64 CODEC(Delta, ZSTD(3)),
    tx_index            UInt32 CODEC(Delta, ZSTD(3)),
    tx_hash             String,
    timestamp           UInt64 CODEC(Delta, ZSTD(3)),
    tx_type             UInt8,
    from_address        String,
    to_address          String,
    value_wei           String,
    gas_used            UInt64,
    effective_gas_price String,
    method_name         LowCardinality(String),
    status              UInt8
) ENGINE = ReplacingMergeTree()
PARTITION BY intDiv(block_number, 1000000)
ORDER BY (block_number, tx_index);

CREATE TABLE IF NOT EXISTS ethrex_scan.address_transactions (
    address       String,
    block_number  UInt64 CODEC(Delta, ZSTD(3)),
    tx_index      UInt32,
    tx_hash       String,
    direction     LowCardinality(String),
    counterparty  String,
    value_wei     String,
    method_name   LowCardinality(String),
    status        UInt8,
    timestamp     UInt64 CODEC(Delta, ZSTD(3))
) ENGINE = ReplacingMergeTree()
PARTITION BY xxHash32(address) % 64
ORDER BY (address, block_number, tx_index);

CREATE TABLE IF NOT EXISTS ethrex_scan.token_transfers (
    token_address String,
    standard      LowCardinality(String),
    from_address  String,
    to_address    String,
    amount_hex    String,
    token_id_hex  String,
    block_number  UInt64 CODEC(Delta, ZSTD(3)),
    tx_hash       String,
    log_index     UInt32,
    timestamp     UInt64 CODEC(Delta, ZSTD(3)),
    INDEX idx_tt_from from_address TYPE bloom_filter(0.01) GRANULARITY 4,
    INDEX idx_tt_to   to_address   TYPE bloom_filter(0.01) GRANULARITY 4,
    INDEX idx_tt_tx   tx_hash      TYPE bloom_filter(0.01) GRANULARITY 4
) ENGINE = ReplacingMergeTree()
PARTITION BY intDiv(block_number, 1000000)
ORDER BY (token_address, block_number, log_index);

CREATE TABLE IF NOT EXISTS ethrex_scan.logs (
    block_number  UInt64 CODEC(Delta, ZSTD(3)),
    tx_index      UInt32,
    log_index     UInt32,
    tx_hash       String,
    address       String,
    topic0        String,
    topics        Array(String),
    data_hex      String,
    decoded_name  LowCardinality(String),
    INDEX idx_logs_addr   address TYPE bloom_filter(0.01) GRANULARITY 4,
    INDEX idx_logs_topic0 topic0  TYPE bloom_filter(0.01) GRANULARITY 4,
    INDEX idx_logs_tx     tx_hash TYPE bloom_filter(0.01) GRANULARITY 4
) ENGINE = ReplacingMergeTree()
PARTITION BY intDiv(block_number, 1000000)
ORDER BY (address, topic0, block_number, log_index);

CREATE TABLE IF NOT EXISTS ethrex_scan.internal_traces (
    block_number UInt64 CODEC(Delta, ZSTD(3)),
    tx_hash      String,
    trace_id     String,
    call_type    LowCardinality(String),
    from_address String,
    to_address   String,
    value_wei    String,
    gas          UInt64,
    gas_used     UInt64,
    is_error     UInt8,
    error        String,
    timestamp    UInt64 CODEC(Delta, ZSTD(3)),
    INDEX idx_it_from from_address TYPE bloom_filter(0.01) GRANULARITY 4,
    INDEX idx_it_to   to_address   TYPE bloom_filter(0.01) GRANULARITY 4,
    INDEX idx_it_tx   tx_hash      TYPE bloom_filter(0.01) GRANULARITY 4
) ENGINE = ReplacingMergeTree()
PARTITION BY intDiv(block_number, 1000000)
ORDER BY (block_number, tx_hash, trace_id);
