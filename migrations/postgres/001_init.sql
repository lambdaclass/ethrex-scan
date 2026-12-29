CREATE TABLE IF NOT EXISTS verified_contracts (
    address               BYTEA PRIMARY KEY,
    code_hash             BYTEA NOT NULL DEFAULT '\x'::bytea,
    match_type            TEXT NOT NULL DEFAULT 'partial',
    language              TEXT NOT NULL DEFAULT 'solidity',
    contract_name         TEXT NOT NULL,
    compiler_version      TEXT NOT NULL,
    evm_version           TEXT,
    optimizer_enabled     BOOLEAN NOT NULL DEFAULT FALSE,
    optimizer_runs        INT NOT NULL DEFAULT 200,
    abi                   JSONB NOT NULL,
    source_code           TEXT NOT NULL,
    source_files          JSONB NOT NULL DEFAULT '[]'::jsonb,
    proxy_type            TEXT,
    implementation_addr   BYTEA,
    verified_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_verified_contracts_code_hash ON verified_contracts (code_hash);

CREATE TABLE IF NOT EXISTS address_labels (
    address     BYTEA PRIMARY KEY,
    name_tag    TEXT NOT NULL,
    category    TEXT NOT NULL DEFAULT 'general',
    is_warning  BOOLEAN NOT NULL DEFAULT FALSE,
    source      TEXT NOT NULL DEFAULT 'community',
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS tokens (
    address          BYTEA PRIMARY KEY,
    standard         TEXT NOT NULL,
    name             TEXT NOT NULL,
    symbol           TEXT NOT NULL,
    decimals         SMALLINT NOT NULL DEFAULT 18,
    total_supply_hex TEXT,
    transfers_count  BIGINT NOT NULL DEFAULT 0,
    is_spam          BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS daily_tx_counts (
    stat_date  TEXT PRIMARY KEY,
    tx_count   BIGINT NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS block_tx_counts (
    block_number BIGINT PRIMARY KEY,
    block_hash   BYTEA NOT NULL,
    stat_date    TEXT NOT NULL,
    tx_count     INT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_block_tx_counts_date ON block_tx_counts (stat_date);

CREATE TABLE IF NOT EXISTS unfinalized_blocks (
    block_number BIGINT PRIMARY KEY,
    block_hash   BYTEA NOT NULL,
    parent_hash  BYTEA NOT NULL,
    timestamp    BIGINT NOT NULL,
    tx_count     INT NOT NULL DEFAULT 0,
    is_canonical BOOLEAN NOT NULL DEFAULT TRUE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS forked_blocks (
    block_hash   BYTEA PRIMARY KEY,
    block_number BIGINT NOT NULL,
    parent_hash  BYTEA NOT NULL,
    timestamp    BIGINT NOT NULL,
    tx_count     INT NOT NULL,
    seen_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
