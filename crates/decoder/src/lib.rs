pub mod abi;
pub mod opcodes;
pub mod openchain;
mod signatures;
mod value;

pub use abi::*;
pub use opcodes::{DisassembledOp, disassemble_bytecode};
pub use openchain::{lookup_event_signature, lookup_function_signature};
pub use signatures::known_function_signature;
pub use value::DecodeBudget;

use ethrex_scan_primitives::{
    Address, H256, LogEntry, TokenStandard, TokenTransfer, format_eth, format_token_units,
    lookup_known_token, lookup_label_record,
};

/// keccak256("Transfer(address,address,uint256)")
pub const TOPIC_TRANSFER: &str =
    "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";
/// keccak256("Approval(address,address,uint256)")
pub const TOPIC_APPROVAL: &str =
    "0x8c5be1e5ebec7d5bd14f71427d1e84f3dd0314c0f7b2291e5b200ac8c7c3b925";
/// keccak256("ApprovalForAll(address,address,bool)")
pub const TOPIC_APPROVAL_FOR_ALL: &str =
    "0x17307eab39ab6107e8899845ad3d59bd9653f200f220920489ca2b5937696c31";
/// keccak256("TransferSingle(address,address,address,uint256,uint256)")
pub const TOPIC_TRANSFER_SINGLE: &str =
    "0xc3d58168c5ae7397731d063d5bbf3d657854427343f4c083240f7aacaa2d0f62";
/// keccak256("Swap(address,address,int256,int256,uint160,uint128,int24)") (Uniswap V3)
pub const TOPIC_SWAP_V3: &str =
    "0xc42079f94a6350d7e6235f29174924f928cc2ac818eb64fed8004e115fbcca67";
/// keccak256("Swap(address,uint256,uint256,uint256,uint256,address)") (Uniswap V2)
pub const TOPIC_SWAP_V2: &str =
    "0xd78ad95fa46c994b6551d0da85fc275fe613ce37657fb8d5e3d130840159d822";
/// keccak256("Deposit(address,uint256)") (WETH)
pub const TOPIC_WETH_DEPOSIT: &str =
    "0xe1fffcc4923d04b559f4d29a8bfc6cda04eb5b0d3c460751c2402c5c5cc9109c";
/// keccak256("Withdrawal(address,uint256)") (WETH)
pub const TOPIC_WETH_WITHDRAWAL: &str =
    "0x7fcf532c15f0a6db0bd6d0e038bea71d30d808c7d98cb3bf7268a95bf5081b65";
/// keccak256("UserOperationEvent(bytes32,address,address,uint256,bool,uint256,uint256)") (ERC-4337)
pub const TOPIC_USER_OP_EVENT: &str =
    "0x49628fd1471006c1482da88028e9ce4dbb080b815c9b0344d39e5a8e6ec1419f";
/// keccak256("Trade(address,address,address,uint256,uint256,uint256,bytes)") (CoW Protocol)
pub const TOPIC_COW_TRADE: &str =
    "0xa07a543ab8a018198e99ca0184c93fe9050a79400a0a723441f84de1d972cc17";
/// keccak256("Supply(address,address,address,uint256,uint16)") (Aave V3)
pub const TOPIC_AAVE_SUPPLY: &str =
    "0x2b627736bca15cd5381dcf80b0bf11fd197d01a037c52b927a881a10fb73ba61";
/// keccak256("Borrow(address,address,address,uint256,uint8,uint256,uint16)") (Aave V3)
pub const TOPIC_AAVE_BORROW: &str =
    "0xb3d084820fb1a9decffb176436bd02558d15fac9b0ddfed8c465bc7359d7dce0";

pub fn decode_method_name(input: &[u8], to: Option<Address>) -> (Option<[u8; 4]>, String) {
    if to.is_none() {
        return (None, "Contract Creation".to_string());
    }
    if input.len() < 4 {
        return (None, "Transfer".to_string());
    }
    let selector: [u8; 4] = [input[0], input[1], input[2], input[3]];
    let name = match selector {
        [0xa9, 0x05, 0x9c, 0xbb] => "Transfer",
        [0x09, 0x5e, 0xa7, 0xb3] => "Approve",
        [0x23, 0xb8, 0x72, 0xdd] => "Transfer From",
        [0x42, 0x84, 0x2e, 0x0e] => "Safe Transfer From",
        [0xb8, 0x8d, 0x4f, 0xde] => "Safe Transfer From",
        [0xa2, 0x2c, 0xb4, 0x65] => "Set Approval For All",
        [0x35, 0x93, 0x56, 0x4c] => "Execute",
        [0xac, 0x96, 0x50, 0xd8] => "Multicall",
        [0x5a, 0xe4, 0x01, 0xdc] => "Multicall",
        [0x41, 0x4b, 0xf3, 0x89] => "Exact Input Single",
        [0xc0, 0x4b, 0x8d, 0x59] => "Exact Input",
        [0x04, 0xe4, 0x5a, 0xaf] => "Exact Input Single",
        [0x38, 0xed, 0x17, 0x39] => "Swap Exact Tokens",
        [0x7f, 0xf3, 0x6a, 0xb5] => "Swap Exact ETH",
        [0x18, 0xcb, 0xaf, 0xe5] => "Swap Tokens For ETH",
        [0x12, 0xaa, 0x3c, 0xaf] => "Swap",
        [0x05, 0x02, 0xb1, 0xc5] => "Unoswap",
        [0xd0, 0xe3, 0x0d, 0xb0] => "Deposit",
        [0x2e, 0x1a, 0x7d, 0x4d] => "Withdraw",
        [0x61, 0x7b, 0xa0, 0x37] => "Supply",
        [0xa4, 0x15, 0xbc, 0xad] => "Borrow",
        [0x57, 0x3a, 0xde, 0x81] => "Repay",
        [0xa1, 0x90, 0x3e, 0xab] => "Submit",
        [0x22, 0x89, 0x51, 0x18] => "Deposit",
        [0xd5, 0x05, 0xac, 0xcf] => "Permit",
        [0x2b, 0x67, 0xb5, 0x70] => "Permit",
        [0x6a, 0x76, 0x12, 0x02] => "Exec Transaction",
        [0x40, 0xc1, 0x0f, 0x19] => "Mint",
        [0x42, 0x96, 0x6c, 0x68] => "Burn",
        [0x4e, 0x71, 0xd9, 0x2d] => "Claim",
        [0x1f, 0xad, 0x94, 0x8c] => "Handle Ops", // ERC-4337 EntryPoint v0.6
        [0x76, 0x5e, 0x82, 0x7f] => "Handle Ops", // ERC-4337 EntryPoint v0.7
        [0x13, 0xd7, 0x9a, 0x0b] => "Settle",     // CoW Protocol
        [0xfb, 0x0f, 0x3e, 0xe1] => "Fulfill Basic Order", // Seaport
        [0x87, 0x20, 0x1b, 0x41] => "Fulfill Order", // Seaport
        [0x69, 0x32, 0x8d, 0xec] => "Withdraw",   // Aave V3
        [0xe8, 0xed, 0xa9, 0xdf] => "Deposit",    // Aave V2
        _ => return (Some(selector), format!("0x{}", hex::encode(selector))),
    };
    (Some(selector), name.to_string())
}

pub fn decode_event_name(topic0: &H256) -> Option<String> {
    let hex_str = topic0.to_hex();
    let name = match hex_str.as_str() {
        TOPIC_TRANSFER => {
            "Transfer (index_topic_1 address from, index_topic_2 address to, uint256 value)"
        }
        TOPIC_APPROVAL => {
            "Approval (index_topic_1 address owner, index_topic_2 address spender, uint256 value)"
        }
        TOPIC_APPROVAL_FOR_ALL => {
            "ApprovalForAll (index_topic_1 address owner, index_topic_2 address operator, bool approved)"
        }
        TOPIC_TRANSFER_SINGLE => {
            "TransferSingle (index_topic_1 address operator, index_topic_2 address from, index_topic_3 address to, uint256 id, uint256 value)"
        }
        TOPIC_SWAP_V3 => {
            "Swap (index_topic_1 address sender, index_topic_2 address recipient, int256 amount0, int256 amount1, uint160 sqrtPriceX96, uint128 liquidity, int24 tick)"
        }
        TOPIC_SWAP_V2 => {
            "Swap (index_topic_1 address sender, uint256 amount0In, uint256 amount1In, uint256 amount0Out, uint256 amount1Out, index_topic_2 address to)"
        }
        TOPIC_WETH_DEPOSIT => "Deposit (index_topic_1 address dst, uint256 wad)",
        TOPIC_WETH_WITHDRAWAL => "Withdrawal (index_topic_1 address src, uint256 wad)",
        TOPIC_USER_OP_EVENT => {
            "UserOperationEvent (index_topic_1 bytes32 userOpHash, index_topic_2 address sender, index_topic_3 address paymaster, uint256 nonce, bool success, uint256 actualGasCost, uint256 actualGasUsed)"
        }
        TOPIC_COW_TRADE => {
            "Trade (index_topic_1 address owner, address sellToken, address buyToken, uint256 sellAmount, uint256 buyAmount, uint256 feeAmount, bytes orderUid)"
        }
        TOPIC_AAVE_SUPPLY => {
            "Supply (index_topic_1 address reserve, address user, index_topic_2 address onBehalfOf, uint256 amount, index_topic_3 uint16 referralCode)"
        }
        TOPIC_AAVE_BORROW => {
            "Borrow (index_topic_1 address reserve, address user, index_topic_2 address onBehalfOf, uint256 amount, uint8 interestRateMode, uint256 borrowRate, index_topic_3 uint16 referralCode)"
        }
        _ => return None,
    };
    Some(name.to_string())
}

pub fn extract_token_transfers(logs: &[LogEntry], timestamp: u64) -> Vec<TokenTransfer> {
    let mut out = Vec::new();
    for log in logs {
        let Some(t0) = log.topics.first() else {
            continue;
        };
        let t0_hex = t0.to_hex();
        if t0_hex == TOPIC_TRANSFER {
            if log.topics.len() == 3 && log.data.len() >= 32 {
                // ERC-20 Transfer(address indexed from, address indexed to, uint256 value)
                let from = log.topics[1].as_address();
                let to = log.topics[2].as_address();
                let amount_hex = format!("0x{}", hex::encode(&log.data[..32]));
                out.push(TokenTransfer {
                    standard: TokenStandard::Erc20,
                    token_address: log.address,
                    from,
                    to,
                    amount_hex,
                    token_id_hex: None,
                    block_number: log.block_number,
                    tx_hash: log.tx_hash,
                    log_index: log.log_index,
                    timestamp,
                });
            } else if log.topics.len() == 4 {
                // ERC-721 Transfer(address indexed from, address indexed to, uint256 indexed tokenId)
                let from = log.topics[1].as_address();
                let to = log.topics[2].as_address();
                let token_id_hex = Some(log.topics[3].to_hex());
                out.push(TokenTransfer {
                    standard: TokenStandard::Erc721,
                    token_address: log.address,
                    from,
                    to,
                    amount_hex: "0x1".to_string(),
                    token_id_hex,
                    block_number: log.block_number,
                    tx_hash: log.tx_hash,
                    log_index: log.log_index,
                    timestamp,
                });
            }
        } else if t0_hex == TOPIC_TRANSFER_SINGLE && log.topics.len() == 4 && log.data.len() >= 64 {
            // ERC-1155 TransferSingle(operator, from, to, id, value)
            let from = log.topics[2].as_address();
            let to = log.topics[3].as_address();
            let token_id_hex = Some(format!("0x{}", hex::encode(&log.data[..32])));
            let amount_hex = format!("0x{}", hex::encode(&log.data[32..64]));
            out.push(TokenTransfer {
                standard: TokenStandard::Erc1155,
                token_address: log.address,
                from,
                to,
                amount_hex,
                token_id_hex,
                block_number: log.block_number,
                tx_hash: log.tx_hash,
                log_index: log.log_index,
                timestamp,
            });
        }
    }
    out
}

/// Synthesizes an Etherscan-style human-readable "Transaction Action" summary.
pub fn synthesize_action_summary(
    to: Option<Address>,
    value_wei: u128,
    method_name: &str,
    logs: &[LogEntry],
    transfers: &[TokenTransfer],
) -> Option<String> {
    if to.is_none() {
        return Some("Deploy Smart Contract".to_string());
    }

    // ERC-4337 Account Abstraction UserOperations
    let user_op_count = logs
        .iter()
        .filter(|l| {
            l.topics
                .first()
                .map(|t| t.to_hex() == TOPIC_USER_OP_EVENT)
                .unwrap_or(false)
        })
        .count();
    if user_op_count > 0 {
        return Some(format!(
            "Execute {user_op_count} ERC-4337 UserOperation{} via EntryPoint",
            if user_op_count == 1 { "" } else { "s" }
        ));
    }

    // Aave V3 Supply / Borrow
    let has_aave_supply = logs.iter().any(|l| {
        l.topics
            .first()
            .map(|t| t.to_hex() == TOPIC_AAVE_SUPPLY)
            .unwrap_or(false)
    });
    if has_aave_supply {
        if let Some(t) = transfers.first() {
            let (amt, sym) = describe_transfer_amount(t);
            return Some(format!("Supply {amt} {sym} On Aave V3"));
        }
        return Some("Supply Liquidity On Aave V3".to_string());
    }
    let has_aave_borrow = logs.iter().any(|l| {
        l.topics
            .first()
            .map(|t| t.to_hex() == TOPIC_AAVE_BORROW)
            .unwrap_or(false)
    });
    if has_aave_borrow {
        if let Some(t) = transfers.last() {
            let (amt, sym) = describe_transfer_amount(t);
            return Some(format!("Borrow {amt} {sym} From Aave V3"));
        }
        return Some("Borrow Assets From Aave V3".to_string());
    }

    // WETH Wrap / Unwrap
    if logs.iter().any(|l| {
        l.topics
            .first()
            .map(|t| t.to_hex() == TOPIC_WETH_DEPOSIT)
            .unwrap_or(false)
    }) && value_wei > 0
        && transfers.is_empty()
    {
        return Some(format!("Wrap {} ETH to WETH", format_eth(value_wei)));
    }
    if logs.iter().any(|l| {
        l.topics
            .first()
            .map(|t| t.to_hex() == TOPIC_WETH_WITHDRAWAL)
            .unwrap_or(false)
    }) && transfers.is_empty()
        && method_name == "Withdraw"
    {
        return Some("Unwrap WETH to ETH".to_string());
    }

    // CoW Protocol Batch Settlement
    let cow_trades = logs
        .iter()
        .filter(|l| {
            l.topics
                .first()
                .map(|t| t.to_hex() == TOPIC_COW_TRADE)
                .unwrap_or(false)
        })
        .count();
    if cow_trades > 0 {
        return Some(format!(
            "Settle {cow_trades} Trade{} On CoW Protocol",
            if cow_trades == 1 { "" } else { "s" }
        ));
    }

    // Lido ETH Staking
    if method_name == "Submit" && value_wei > 0 {
        let target = to
            .and_then(|a| lookup_label_record(&a))
            .map(|l| l.name_tag)
            .unwrap_or_else(|| "Lido".to_string());
        if target.contains("Lido") {
            return Some(format!(
                "Stake {} ETH via Lido (stETH)",
                format_eth(value_wei)
            ));
        }
    }

    let has_swap = logs.iter().any(|l| {
        l.topics
            .first()
            .map(|t| {
                let h = t.to_hex();
                h == TOPIC_SWAP_V2 || h == TOPIC_SWAP_V3
            })
            .unwrap_or(false)
    });
    if has_swap {
        let protocol = to
            .and_then(|a| lookup_label_record(&a))
            .map(|l| l.name_tag)
            .unwrap_or_else(|| "DEX".to_string());
        if transfers.len() >= 2 {
            let first = &transfers[0];
            let last = &transfers[transfers.len() - 1];
            let (amt_in, sym_in) = describe_transfer_amount(first);
            let (amt_out, sym_out) = describe_transfer_amount(last);
            return Some(format!(
                "Swap {amt_in} {sym_in} For {amt_out} {sym_out} On {protocol}"
            ));
        }
        return Some(format!("Swap Tokens On {protocol}"));
    }

    if method_name == "Deposit" && value_wei > 0 {
        let target = to
            .and_then(|a| lookup_label_record(&a))
            .map(|l| l.name_tag)
            .unwrap_or_else(|| "Contract".to_string());
        return Some(format!("Deposit {} ETH to {target}", format_eth(value_wei)));
    }

    if method_name == "Approve"
        && let Some(target_addr) = to
    {
        let sym = lookup_known_token(&target_addr)
            .map(|t| t.symbol.as_str())
            .unwrap_or("Token");
        return Some(format!("Approve {sym} For Spending"));
    }

    if transfers.len() == 1 {
        let t = &transfers[0];
        let (amt, sym) = describe_transfer_amount(t);
        let dest = lookup_label_record(&t.to)
            .map(|l| l.name_tag)
            .unwrap_or_else(|| t.to.short());
        return Some(format!("Transfer {amt} {sym} to {dest}"));
    }

    None
}

fn describe_transfer_amount(t: &TokenTransfer) -> (String, String) {
    let info = lookup_known_token(&t.token_address);
    let decimals = match t.standard {
        TokenStandard::Erc20 => info.and_then(|i| i.decimals),
        // Whole pieces.
        TokenStandard::Erc721 | TokenStandard::Erc1155 => Some(0),
    };
    let symbol = info.map_or_else(|| t.token_address.short(), |i| i.symbol.clone());
    (format_token_units(&t.amount_hex, decimals), symbol)
}

/// Splits raw calldata into (selector, 32-byte parameter words) for Etherscan-style Input Data views.
pub fn split_calldata_words(input: &[u8]) -> (Option<String>, Vec<String>) {
    if input.len() < 4 {
        return (None, Vec::new());
    }
    let selector = format!("0x{}", hex::encode(&input[..4]));
    let words = input[4..].chunks(32).map(hex::encode).collect();
    (Some(selector), words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_erc20_transfer_selector() {
        let data =
            hex::decode("a9059cbb0000000000000000000000000000000000000000000000000000000000000001")
                .unwrap();
        let (sel, name) = decode_method_name(&data, Some(Address::ZERO));
        assert_eq!(sel, Some([0xa9, 0x05, 0x9c, 0xbb]));
        assert_eq!(name, "Transfer");
    }
}
