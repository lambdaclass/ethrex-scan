use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use thiserror::Error;
use tiny_keccak::{Hasher, Keccak};

#[derive(Debug, Error)]
pub enum PrimitiveError {
    #[error("invalid hex string: {0}")]
    InvalidHex(String),
    #[error("invalid length: expected {expected} bytes, got {actual}")]
    InvalidLength { expected: usize, actual: usize },
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Address(pub [u8; 20]);

impl Address {
    pub const ZERO: Self = Self([0u8; 20]);

    pub fn from_slice(slice: &[u8]) -> Result<Self, PrimitiveError> {
        if slice.len() != 20 {
            return Err(PrimitiveError::InvalidLength {
                expected: 20,
                actual: slice.len(),
            });
        }
        let mut out = [0u8; 20];
        out.copy_from_slice(slice);
        Ok(Self(out))
    }

    pub fn to_checksum(&self) -> String {
        let lower = hex::encode(self.0);
        let mut keccak = Keccak::v256();
        let mut hash = [0u8; 32];
        keccak.update(lower.as_bytes());
        keccak.finalize(&mut hash);

        let mut out = String::with_capacity(42);
        out.push_str("0x");
        for (i, ch) in lower.chars().enumerate() {
            let nibble = if i % 2 == 0 {
                hash[i / 2] >> 4
            } else {
                hash[i / 2] & 0x0f
            };
            if ch.is_ascii_alphabetic() && nibble >= 8 {
                out.push(ch.to_ascii_uppercase());
            } else {
                out.push(ch);
            }
        }
        out
    }

    pub fn to_hex_lower(&self) -> String {
        format!("0x{}", hex::encode(self.0))
    }

    pub fn short(&self) -> String {
        let full = self.to_checksum();
        format!("{}...{}", &full[..10], &full[34..])
    }

    pub fn is_zero(&self) -> bool {
        self.0 == [0u8; 20]
    }
}

impl FromStr for Address {
    type Err = PrimitiveError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let stripped = s
            .strip_prefix("0x")
            .or_else(|| s.strip_prefix("0X"))
            .unwrap_or(s);
        let bytes = hex::decode(stripped).map_err(|e| PrimitiveError::InvalidHex(e.to_string()))?;
        Self::from_slice(&bytes)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_checksum())
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_checksum())
    }
}

impl Serialize for Address {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_checksum())
    }
}

impl<'de> Deserialize<'de> for Address {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Address::from_str(&s).map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct H256(pub [u8; 32]);

impl H256 {
    pub const ZERO: Self = Self([0u8; 32]);

    pub fn from_slice(slice: &[u8]) -> Result<Self, PrimitiveError> {
        if slice.len() != 32 {
            return Err(PrimitiveError::InvalidLength {
                expected: 32,
                actual: slice.len(),
            });
        }
        let mut out = [0u8; 32];
        out.copy_from_slice(slice);
        Ok(Self(out))
    }

    pub fn to_hex(&self) -> String {
        format!("0x{}", hex::encode(self.0))
    }

    pub fn short(&self) -> String {
        let full = self.to_hex();
        format!("{}...", &full[..16])
    }

    pub fn as_address(&self) -> Address {
        let mut out = [0u8; 20];
        out.copy_from_slice(&self.0[12..32]);
        Address(out)
    }
}

impl FromStr for H256 {
    type Err = PrimitiveError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let stripped = s
            .strip_prefix("0x")
            .or_else(|| s.strip_prefix("0X"))
            .unwrap_or(s);
        let bytes = hex::decode(stripped).map_err(|e| PrimitiveError::InvalidHex(e.to_string()))?;
        Self::from_slice(&bytes)
    }
}

impl fmt::Display for H256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for H256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl Serialize for H256 {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for H256 {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        H256::from_str(&s).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    pub number: u64,
    pub hash: H256,
    pub parent_hash: H256,
    pub state_root: H256,
    pub timestamp: u64,
    pub miner: Address,
    pub gas_limit: u64,
    pub gas_used: u64,
    #[serde(with = "crate::amount::option")]
    pub base_fee_per_gas: Option<u128>,
    pub blob_gas_used: Option<u64>,
    pub excess_blob_gas: Option<u64>,
    pub size: u64,
    pub extra_data: Vec<u8>,
    pub tx_count: u32,
    pub withdrawals_count: u32,
    #[serde(with = "crate::amount")]
    pub total_fees_wei: u128,
    #[serde(with = "crate::amount")]
    pub burnt_fees_wei: u128,
    pub tx_hashes: Vec<H256>,
}

impl Block {
    pub fn reward_wei(&self) -> u128 {
        self.total_fees_wei.saturating_sub(self.burnt_fees_wei)
    }

    pub fn gas_used_pct(&self) -> f64 {
        if self.gas_limit == 0 {
            0.0
        } else {
            (self.gas_used as f64 / self.gas_limit as f64) * 100.0
        }
    }

    pub fn extra_data_utf8(&self) -> String {
        let s = String::from_utf8_lossy(&self.extra_data);
        let cleaned: String = s
            .chars()
            .filter(|c| c.is_ascii_graphic() || *c == ' ')
            .collect();
        if cleaned.trim().is_empty() {
            format!("0x{}", hex::encode(&self.extra_data))
        } else {
            cleaned.trim().to_string()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorizationItem {
    pub chain_id: u64,
    pub address: Address,
    pub nonce: u64,
}

/// Parses an EIP-7702 delegated EOA code designator (`0xef0100` + 20-byte target address).
pub fn parse_eip7702_delegation(bytecode: &[u8]) -> Option<Address> {
    if bytecode.len() == 23 && bytecode[0] == 0xef && bytecode[1] == 0x01 && bytecode[2] == 0x00 {
        Address::from_slice(&bytecode[3..23]).ok()
    } else {
        None
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub hash: H256,
    pub block_number: u64,
    pub block_hash: H256,
    pub tx_index: u32,
    pub timestamp: u64,
    pub tx_type: u8,
    pub from: Address,
    pub to: Option<Address>,
    pub created_contract: Option<Address>,
    #[serde(with = "crate::amount")]
    pub value_wei: u128,
    pub gas_limit: u64,
    pub gas_used: u64,
    #[serde(with = "crate::amount")]
    pub gas_price: u128,
    #[serde(with = "crate::amount")]
    pub effective_gas_price: u128,
    #[serde(with = "crate::amount::option")]
    pub max_fee_per_gas: Option<u128>,
    #[serde(with = "crate::amount::option")]
    pub max_priority_fee_per_gas: Option<u128>,
    pub nonce: u64,
    pub input: Vec<u8>,
    pub method_selector: Option<[u8; 4]>,
    pub method_name: String,
    pub action_summary: Option<String>,
    /// `None` for blocks before Byzantium, whose receipts do not say whether a transaction failed.
    pub status: Option<bool>,
    pub blob_versioned_hashes: Vec<H256>,
    #[serde(default)]
    pub authorization_list: Vec<AuthorizationItem>,
    pub logs: Vec<LogEntry>,
    pub token_transfers: Vec<TokenTransfer>,
}

impl Transaction {
    /// Whether the account sent or received the transaction, or was created by it.
    pub fn involves(&self, address: Address) -> bool {
        self.from == address || self.to == Some(address) || self.created_contract == Some(address)
    }

    pub fn failed(&self) -> bool {
        self.status == Some(false)
    }

    pub fn status_label(&self) -> &'static str {
        match self.status {
            Some(true) => "Success",
            Some(false) => "Fail",
            None => "Unknown",
        }
    }

    pub fn fee_wei(&self) -> u128 {
        (self.gas_used as u128).saturating_mul(self.effective_gas_price)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub address: Address,
    pub topics: Vec<H256>,
    pub data: Vec<u8>,
    pub block_number: u64,
    pub tx_hash: H256,
    pub tx_index: u32,
    pub log_index: u32,
    pub decoded_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TokenStandard {
    Erc20,
    Erc721,
    Erc1155,
}

impl fmt::Display for TokenStandard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenStandard::Erc20 => write!(f, "ERC-20"),
            TokenStandard::Erc721 => write!(f, "ERC-721"),
            TokenStandard::Erc1155 => write!(f, "ERC-1155"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenTransfer {
    pub standard: TokenStandard,
    pub token_address: Address,
    pub from: Address,
    pub to: Address,
    pub amount_hex: String,
    pub token_id_hex: Option<String>,
    pub block_number: u64,
    pub tx_hash: H256,
    pub log_index: u32,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenInfo {
    pub address: Address,
    pub standard: TokenStandard,
    pub name: String,
    pub symbol: String,
    /// `None` if the contract does not say.
    pub decimals: Option<u8>,
    pub total_supply_hex: Option<String>,
    pub transfers_count: u64,
}

impl TokenInfo {
    /// A token whose contract has not been asked yet.
    pub fn unknown(address: Address, standard: TokenStandard) -> Self {
        Self {
            address,
            standard,
            name: format!("Token {}", address.short()),
            symbol: "TOKEN".to_string(),
            decimals: None,
            total_supply_hex: None,
            transfers_count: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractSourceFile {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractInfo {
    pub address: Address,
    #[serde(default)]
    pub code_hash: Option<H256>,
    pub name: String,
    pub compiler_version: String,
    pub evm_version: Option<String>,
    pub optimizer_enabled: bool,
    pub optimizer_runs: u32,
    pub abi_json: String,
    pub source_code: String,
    #[serde(default)]
    pub source_files: Vec<ContractSourceFile>,
    pub match_type: String,
    pub verified: bool,
    pub proxy_type: Option<String>,
    pub proxy_implementation: Option<Address>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InternalTx {
    pub block_number: u64,
    pub tx_hash: H256,
    pub trace_id: String,
    pub call_type: String,
    pub from: Address,
    pub to: Option<Address>,
    #[serde(with = "crate::amount")]
    pub value_wei: u128,
    pub gas: u64,
    pub gas_used: u64,
    pub is_error: bool,
    pub error: Option<String>,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenHolder {
    pub address: Address,
    #[serde(with = "crate::amount")]
    pub balance_raw: u128,
    pub share_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallTrace {
    pub call_type: String,
    pub from: Address,
    pub to: Option<Address>,
    #[serde(with = "crate::amount")]
    pub value_wei: u128,
    pub gas: u64,
    pub gas_used: u64,
    pub input: Vec<u8>,
    pub output: Vec<u8>,
    pub error: Option<String>,
    pub calls: Vec<CallTrace>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyStat {
    pub date: String,
    pub tx_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddressLabelRecord {
    pub address: Address,
    pub name_tag: String,
    pub category: String,
    pub is_warning: bool,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForkedBlock {
    pub block_number: u64,
    pub block_hash: H256,
    pub parent_hash: H256,
    pub timestamp: u64,
    pub tx_count: u32,
}

/// State of the consensus node.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeaconInfo {
    pub client_version: String,
    pub head_slot: u64,
    pub head_epoch: u64,
    pub finalized_epoch: u64,
    pub justified_epoch: u64,
    pub sync_distance: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainStats {
    pub chain_id: u64,
    pub network_name: String,
    pub head_block: u64,
    /// `None` while the node reports no such block.
    pub safe_block: Option<u64>,
    pub finalized_block: Option<u64>,
    /// Why the indexer cannot go on, `None` while it can.
    pub index_error: Option<String>,
    pub indexed_blocks: u64,
    pub indexed_txs: u64,
    /// `None` where the store cannot count them quickly.
    pub indexed_token_transfers: Option<u64>,
    #[serde(with = "crate::amount")]
    pub base_fee_wei: u128,
    #[serde(with = "crate::amount")]
    pub priority_fee_wei: u128,
    #[serde(with = "crate::amount")]
    pub blob_base_fee_wei: u128,
    pub tps: f64,
    /// ETH/USD spot price, `None` until a price source has answered.
    pub eth_price_usd: Option<f64>,
    pub eth_change_24h_pct: Option<f64>,
    pub ethrex_client_version: String,
    /// `None` while no Beacon API answers.
    pub beacon: Option<BeaconInfo>,
    pub daily_tx_history: Vec<DailyStat>,
}

impl ChainStats {
    /// Statistics of a node that has not answered yet.
    pub fn unknown() -> Self {
        Self {
            chain_id: 0,
            network_name: "Unknown network".to_string(),
            head_block: 0,
            safe_block: None,
            finalized_block: None,
            index_error: Some("waiting for the node".to_string()),
            indexed_blocks: 0,
            indexed_txs: 0,
            indexed_token_transfers: Some(0),
            base_fee_wei: 0,
            priority_fee_wei: 0,
            blob_base_fee_wei: 0,
            tps: 0.0,
            eth_price_usd: None,
            eth_change_24h_pct: None,
            ethrex_client_version: "ethrex".to_string(),
            beacon: None,
            daily_tx_history: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveEvent {
    pub block: Block,
    pub latest_txs: Vec<Transaction>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eip55_checksum_matches_standard() {
        let addr: Address = "0xdac17f958d2ee523a2206206994597c13d831ec7"
            .parse()
            .unwrap();
        assert_eq!(
            addr.to_checksum(),
            "0xdAC17F958D2ee523a2206206994597C13D831ec7"
        );
    }

    #[test]
    fn h256_to_address_extracts_low_20_bytes() {
        let topic: H256 = "0x000000000000000000000000a0b86991c6218b36c1d19d4a2e9eb0ce3606eb48"
            .parse()
            .unwrap();
        assert_eq!(
            topic.as_address().to_checksum(),
            "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"
        );
    }

    #[test]
    fn parses_eip7702_delegated_eoa_code_designator() {
        let mut code = vec![0xef, 0x01, 0x00];
        let target: Address = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"
            .parse()
            .unwrap();
        code.extend_from_slice(&target.0);
        assert_eq!(parse_eip7702_delegation(&code), Some(target));
        assert_eq!(parse_eip7702_delegation(&[0x60, 0x80, 0x60, 0x40]), None);
    }
}
