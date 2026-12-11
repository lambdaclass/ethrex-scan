CREATE DATABASE IF NOT EXISTS ethrex_scan;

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
