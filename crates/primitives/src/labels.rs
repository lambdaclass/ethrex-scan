use crate::types::{Address, AddressLabelRecord, TokenInfo, TokenStandard};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{OnceLock, RwLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddressLabel {
    pub name: &'static str,
    pub category: &'static str,
    pub is_warning: bool,
}

static LABELS: OnceLock<HashMap<Address, AddressLabel>> = OnceLock::new();
static DYNAMIC_LABELS: OnceLock<RwLock<HashMap<Address, AddressLabelRecord>>> = OnceLock::new();
static KNOWN_TOKENS: OnceLock<HashMap<Address, TokenInfo>> = OnceLock::new();

/// The chain being explored, 0 until the node has said which one it is.
static CHAIN_ID: AtomicU64 = AtomicU64::new(0);

/// Sets the chain being explored. The built-in labels and tokens only apply to Mainnet, because
/// the same address can be anything on another chain.
pub fn set_chain_id(chain_id: u64) {
    CHAIN_ID.store(chain_id, Ordering::Relaxed);
}

fn is_mainnet() -> bool {
    CHAIN_ID.load(Ordering::Relaxed) == 1
}

fn dynamic_labels() -> &'static RwLock<HashMap<Address, AddressLabelRecord>> {
    DYNAMIC_LABELS.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Registers dynamic community or PostgreSQL-backed address labels into the in-process hot cache.
pub fn register_labels(records: impl IntoIterator<Item = AddressLabelRecord>) {
    if let Ok(mut guard) = dynamic_labels().write() {
        for rec in records {
            guard.insert(rec.address, rec);
        }
    }
}

/// Looks up an address label from dynamic Postgres/community labels first, falling back to curated defaults.
pub fn lookup_label_record(addr: &Address) -> Option<AddressLabelRecord> {
    if let Ok(guard) = dynamic_labels().read()
        && let Some(rec) = guard.get(addr)
        // PostgreSQL also stores the built-in labels.
        && (rec.source != "builtin" || is_mainnet())
    {
        return Some(rec.clone());
    }
    lookup_label(addr)
        .filter(|_| is_mainnet())
        .map(|l| AddressLabelRecord {
            address: *addr,
            name_tag: l.name.to_string(),
            category: l.category.to_string(),
            is_warning: l.is_warning,
            source: "builtin".to_string(),
        })
}

pub fn lookup_label(addr: &Address) -> Option<&'static AddressLabel> {
    LABELS
        .get_or_init(|| {
            let entries: &[(&str, &str, &str, bool)] = &[
                // Block Builders & MEV
                (
                    "0x95222290DD7278Aa3Ddd389Cc1E1d165CC4BAfe5",
                    "beaverbuild",
                    "builder",
                    false,
                ),
                (
                    "0x4838B106FCe9647Bdf1E7877BF73cE8B0BAD5f97",
                    "Titan Builder",
                    "builder",
                    false,
                ),
                (
                    "0x1f9090aaE28b8a3dCeaDf281B0F12828e676c326",
                    "rsync-builder",
                    "builder",
                    false,
                ),
                (
                    "0xDAFEA492D9c6733ae3d56b7Ed1ADB60692c98Bc5",
                    "Flashbots: Builder",
                    "builder",
                    false,
                ),
                (
                    "0x388C818CA8B9251b393131C08a736A67ccB19297",
                    "Lido: Execution Layer Rewards Vault",
                    "defi",
                    false,
                ),
                // Core Protocols & Tokens
                (
                    "0xdAC17F958D2ee523a2206206994597C13D831ec7",
                    "Tether: USDT Stablecoin",
                    "token",
                    false,
                ),
                (
                    "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48",
                    "Circle: USDC Token",
                    "token",
                    false,
                ),
                (
                    "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2",
                    "Wrapped Ether (WETH)",
                    "token",
                    false,
                ),
                (
                    "0x6B175474E89094C44Da98b954EedeAC495271d0F",
                    "Maker: DAI Stablecoin",
                    "token",
                    false,
                ),
                (
                    "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599",
                    "Wrapped BTC (WBTC)",
                    "token",
                    false,
                ),
                (
                    "0xae7ab96520DE3A18E5e111B5EaAb095312D7fE84",
                    "Lido: stETH Token",
                    "defi",
                    false,
                ),
                (
                    "0x7f39C581F595B53c5cb19bD0b3f8dA6c935E2Ca0",
                    "Lido: wstETH Token",
                    "defi",
                    false,
                ),
                (
                    "0x514910771AF9Ca656af840dff83E8264EcF986CA",
                    "ChainLink Token (LINK)",
                    "token",
                    false,
                ),
                (
                    "0x1f9840a85d5aF5bf1D1762F925BDADdC4201F984",
                    "Uniswap (UNI)",
                    "token",
                    false,
                ),
                // DeFi Routers & Pools
                (
                    "0x3fC91A3afd70395Cd496C647d5a6CC9D4B2b7FAD",
                    "Uniswap: Universal Router",
                    "defi",
                    false,
                ),
                (
                    "0x68b3465833fb72A70ecDF485E0e4C7bD8665Fc45",
                    "Uniswap V3: Router 2",
                    "defi",
                    false,
                ),
                (
                    "0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D",
                    "Uniswap V2: Router 2",
                    "defi",
                    false,
                ),
                (
                    "0x87870Bca3F3fD6335C3F4ce8392D69350B4fA4E2",
                    "Aave: Pool V3",
                    "defi",
                    false,
                ),
                (
                    "0x1111111254EEB25477B68fb85Ed929f73A960582",
                    "1inch v5: Aggregation Router",
                    "defi",
                    false,
                ),
                (
                    "0x111111125421cA6dc452d289314280a0f8842A65",
                    "1inch v6: Aggregation Router",
                    "defi",
                    false,
                ),
                (
                    "0x000000000022D473030F116dDEE9F6B43aC78BA3",
                    "Uniswap: Permit2",
                    "defi",
                    false,
                ),
                (
                    "0x00000000219ab540356cBB839Cbe05303d7705Fa",
                    "Beacon Deposit Contract",
                    "consensus",
                    false,
                ),
                (
                    "0x0000000000000000000000000000000000000000",
                    "Null: 0x000...000",
                    "system",
                    false,
                ),
                (
                    "0x000000000000000000000000000000000000dEaD",
                    "Null: 0x000...dEaD",
                    "system",
                    false,
                ),
                // Exchanges
                (
                    "0x28C6c06298d514Db089934071355E5743bf21d60",
                    "Binance 14",
                    "exchange",
                    false,
                ),
                (
                    "0x21a31Ee1afC51d94C2eFcCAa2092aD1028285549",
                    "Binance 15",
                    "exchange",
                    false,
                ),
                (
                    "0xA9D1e08C7793af67e9d92fe308d5697FB81d3E43",
                    "Coinbase 10",
                    "exchange",
                    false,
                ),
                (
                    "0x71660c4005BA85c37ccec55d0C4493E66Fe775d3",
                    "Coinbase 1",
                    "exchange",
                    false,
                ),
                (
                    "0x2910543Af39abA0Cd09dBb2D50200b3E800A63D2",
                    "Kraken 13",
                    "exchange",
                    false,
                ),
                (
                    "0x6cC5F688a315f3dC28A7781717a9A798a59fDA7b",
                    "OKX",
                    "exchange",
                    false,
                ),
                // Notable EOAs & Security Warnings
                (
                    "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045",
                    "vitalik.eth",
                    "ens",
                    false,
                ),
                (
                    "0x098B716B8Aaf21512996dC57EB0615e2383E2f96",
                    "Ronin Bridge Exploiter",
                    "exploit",
                    true,
                ),
                (
                    "0x56D8B635A7C88FD1104D23d632AF40c1C3Aac4e3",
                    "Nomad Bridge Exploiter",
                    "exploit",
                    true,
                ),
                // ENS & L2 Bridges
                (
                    "0x00000000000C2E074eC69A0dFb2997BA6C7d2e1e",
                    "ENS: Registry with Fallback",
                    "ens",
                    false,
                ),
                (
                    "0x49048044D57e1C92A77f79988d21Fa8fAF74E97e",
                    "Base: Portal",
                    "bridge",
                    false,
                ),
                (
                    "0x8315177aB297bA92A06054cE80a67Ed4DBd7ed3a",
                    "Arbitrum: Bridge",
                    "bridge",
                    false,
                ),
                (
                    "0xbEb5Fc579115071764c7423A4f12eDde41f106Ed",
                    "Optimism: Portal",
                    "bridge",
                    false,
                ),
                // L2 Rollup Blob Submitters (EIP-4844)
                (
                    "0x5050F69a9786F081509234F1a7F4684b5E5b76C9",
                    "Base: Batcher",
                    "rollup",
                    false,
                ),
                (
                    "0xFF00000000000000000000000000000000008453",
                    "Base: Batch Inbox",
                    "rollup",
                    false,
                ),
                (
                    "0x1c479675ad559DC151F6Ec7ed3FbF8ceE79582B6",
                    "Arbitrum: Sequencer Inbox",
                    "rollup",
                    false,
                ),
                (
                    "0xC1b634853Cb333D3aD8663715b08f41A3Aec47cc",
                    "Arbitrum: Batch Poster",
                    "rollup",
                    false,
                ),
                (
                    "0x6887246668a3b87F54DeB3b94Ba47a6f63F32985",
                    "Optimism: Batcher",
                    "rollup",
                    false,
                ),
                (
                    "0xFF00000000000000000000000000000000000010",
                    "Optimism: Batch Inbox",
                    "rollup",
                    false,
                ),
                (
                    "0xC70ae19B5FeAA5c19f576e621d2bad9771864fe2",
                    "Scroll: Sequencer",
                    "rollup",
                    false,
                ),
                (
                    "0xd19d4B5d358258f05D7B411E21A1460D11B0876F",
                    "Linea: Rollup",
                    "rollup",
                    false,
                ),
                (
                    "0x32400084C286CF3E17e7B677ea9583e60a000324",
                    "zkSync Era: Diamond Proxy",
                    "rollup",
                    false,
                ),
                (
                    "0x06a9Ab27c7e2255df1815E6CC0194d7E32C60ab9",
                    "Taiko: L1 Inbox",
                    "rollup",
                    false,
                ),
                (
                    "0x2C169DFe5fBbA12957Bdd0Ba47d9CEDbFE260CA7",
                    "Starknet: Operator",
                    "rollup",
                    false,
                ),
                // ERC-4337 Account Abstraction & DeFi
                (
                    "0x5FF137D4b0FDCD49DcA30c7CF57E578a026d2789",
                    "ERC-4337: EntryPoint v0.6",
                    "aa",
                    false,
                ),
                (
                    "0x0000000071727De22E5E9d8BAf0edAc6f37da032",
                    "ERC-4337: EntryPoint v0.7",
                    "aa",
                    false,
                ),
                (
                    "0x9008D19f58AAbD9eD0D60971565AA8510560ab41",
                    "CoW Protocol: GPv2Settlement",
                    "defi",
                    false,
                ),
                (
                    "0x0000000000000068F116a894984e2DB1123eB395",
                    "OpenSea: Seaport 1.6",
                    "nft",
                    false,
                ),
            ];
            let mut map = HashMap::with_capacity(entries.len());
            for &(addr_str, name, category, is_warning) in entries {
                if let Ok(addr) = addr_str.parse::<Address>() {
                    map.insert(
                        addr,
                        AddressLabel {
                            name,
                            category,
                            is_warning,
                        },
                    );
                }
            }
            map
        })
        .get(addr)
}

pub fn all_default_labels() -> Vec<(Address, &'static AddressLabel)> {
    // Ensure static map is initialized
    let _ = lookup_label(&Address::ZERO);
    LABELS
        .get()
        .map(|m| m.iter().map(|(k, v)| (*k, v)).collect())
        .unwrap_or_default()
}

pub fn lookup_known_token(addr: &Address) -> Option<&'static TokenInfo> {
    if !is_mainnet() {
        return None;
    }
    KNOWN_TOKENS
        .get_or_init(|| {
            let entries: &[(&str, &str, &str, u8)] = &[
                (
                    "0xdAC17F958D2ee523a2206206994597C13D831ec7",
                    "Tether USD",
                    "USDT",
                    6,
                ),
                (
                    "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48",
                    "USD Coin",
                    "USDC",
                    6,
                ),
                (
                    "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2",
                    "Wrapped Ether",
                    "WETH",
                    18,
                ),
                (
                    "0x6B175474E89094C44Da98b954EedeAC495271d0F",
                    "Dai Stablecoin",
                    "DAI",
                    18,
                ),
                (
                    "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599",
                    "Wrapped BTC",
                    "WBTC",
                    8,
                ),
                (
                    "0xae7ab96520DE3A18E5e111B5EaAb095312D7fE84",
                    "Liquid staked Ether 2.0",
                    "stETH",
                    18,
                ),
                (
                    "0x7f39C581F595B53c5cb19bD0b3f8dA6c935E2Ca0",
                    "Wrapped liquid staked Ether 2.0",
                    "wstETH",
                    18,
                ),
                (
                    "0x514910771AF9Ca656af840dff83E8264EcF986CA",
                    "ChainLink Token",
                    "LINK",
                    18,
                ),
                (
                    "0x1f9840a85d5aF5bf1D1762F925BDADdC4201F984",
                    "Uniswap",
                    "UNI",
                    18,
                ),
            ];
            let mut map = HashMap::with_capacity(entries.len());
            for &(addr_str, name, symbol, decimals) in entries {
                if let Ok(address) = addr_str.parse::<Address>() {
                    map.insert(
                        address,
                        TokenInfo {
                            address,
                            standard: TokenStandard::Erc20,
                            name: name.to_string(),
                            symbol: symbol.to_string(),
                            decimals: Some(decimals),
                            total_supply_hex: None,
                            transfers_count: 0,
                        },
                    );
                }
            }
            map
        })
        .get(addr)
}
