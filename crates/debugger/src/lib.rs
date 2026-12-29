use ethrex_scan_client::{EthrexClient, RpcError, decode_hex_bytes};
use ethrex_scan_decoder::decode_revert_reason;
use ethrex_scan_primitives::{
    AccountDiff, Address, CallTrace, TokenStandard, Transaction, format_eth, format_token_amount,
    lookup_known_token, parse_hex_u128,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetDelta {
    pub symbol: String,
    pub token_address: Option<Address>,
    pub standard: String,
    pub is_positive: bool,
    pub formatted_amount: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountBalanceChange {
    pub address: Address,
    pub role_hint: Option<String>,
    pub deltas: Vec<AssetDelta>,
}

/// The net asset changes of a transaction: ether, and ERC-20/721/1155 transfers from its logs.
///
/// With `state_diff` the ether changes are exact. Without it they are derived from the value and
/// the fee of the transaction, which misses ether that contracts moved.
pub fn compute_balance_changes(
    tx: &Transaction,
    block_miner: Option<Address>,
    base_fee_per_gas: Option<u128>,
    state_diff: Option<&[AccountDiff]>,
) -> Vec<AccountBalanceChange> {
    let mut eth_net: BTreeMap<Address, i128> = BTreeMap::new();
    let mut erc20_net: BTreeMap<(Address, Address), i128> = BTreeMap::new();
    let mut nft_deltas: BTreeMap<Address, Vec<AssetDelta>> = BTreeMap::new();
    let mut roles: BTreeMap<Address, String> = BTreeMap::new();

    roles.insert(tx.from, "Sender".to_string());
    if let Some(to) = tx.to {
        roles
            .entry(to)
            .or_insert_with(|| "Recipient / Contract".to_string());
    }

    let fee_wei = tx.fee_wei();
    let total_sender_out = tx.value_wei.saturating_add(fee_wei);
    *eth_net.entry(tx.from).or_insert(0) -= total_sender_out as i128;

    if !tx.failed()
        && tx.value_wei > 0
        && let Some(to) = tx.to
    {
        *eth_net.entry(to).or_insert(0) += tx.value_wei as i128;
    }

    if let Some(miner) = block_miner {
        let burnt = base_fee_per_gas
            .map(|bf| bf.saturating_mul(tx.gas_used as u128))
            .unwrap_or(0);
        let tip = fee_wei.saturating_sub(burnt);
        if tip > 0 {
            *eth_net.entry(miner).or_insert(0) += tip as i128;
            roles
                .entry(miner)
                .or_insert_with(|| "Fee Recipient".to_string());
        }
    }

    for tt in &tx.token_transfers {
        match tt.standard {
            TokenStandard::Erc20 => {
                let amt = parse_hex_u128(&tt.amount_hex).min(i128::MAX as u128) as i128;
                if amt == 0 {
                    continue;
                }
                if !tt.from.is_zero() {
                    *erc20_net.entry((tt.from, tt.token_address)).or_insert(0) -= amt;
                }
                if !tt.to.is_zero() {
                    *erc20_net.entry((tt.to, tt.token_address)).or_insert(0) += amt;
                }
            }
            TokenStandard::Erc721 | TokenStandard::Erc1155 => {
                let sym = lookup_known_token(&tt.token_address)
                    .map(|t| t.symbol.clone())
                    .unwrap_or_else(|| tt.token_address.short());
                let tid = tt
                    .token_id_hex
                    .as_deref()
                    .map(|h| format!("#{}", format_token_amount(h, 0)))
                    .unwrap_or_default();
                if !tt.from.is_zero() {
                    nft_deltas.entry(tt.from).or_default().push(AssetDelta {
                        symbol: format!("{sym} {tid}"),
                        token_address: Some(tt.token_address),
                        standard: tt.standard.to_string(),
                        is_positive: false,
                        formatted_amount: "1".to_string(),
                    });
                }
                if !tt.to.is_zero() {
                    nft_deltas.entry(tt.to).or_default().push(AssetDelta {
                        symbol: format!("{sym} {tid}"),
                        token_address: Some(tt.token_address),
                        standard: tt.standard.to_string(),
                        is_positive: true,
                        formatted_amount: "1".to_string(),
                    });
                }
            }
        }
    }

    let mut by_addr: BTreeMap<Address, Vec<AssetDelta>> = BTreeMap::new();

    if let Some(diff) = state_diff {
        for account in diff {
            let Some(change) = &account.balance else {
                continue;
            };
            let (is_positive, amount) = change.delta();
            by_addr
                .entry(account.address)
                .or_default()
                .push(AssetDelta {
                    symbol: "ETH".to_string(),
                    token_address: None,
                    standard: "Native".to_string(),
                    is_positive,
                    formatted_amount: format_token_amount(&amount.to_hex(), 18),
                });
        }
        eth_net.clear();
    }
    for (addr, delta) in eth_net {
        if delta == 0 {
            continue;
        }
        by_addr.entry(addr).or_default().push(AssetDelta {
            symbol: "ETH".to_string(),
            token_address: None,
            standard: "Native".to_string(),
            is_positive: delta > 0,
            formatted_amount: format_eth(delta.unsigned_abs()),
        });
    }

    for ((addr, token_addr), delta) in erc20_net {
        if delta == 0 {
            continue;
        }
        let info = lookup_known_token(&token_addr);
        let sym = info
            .map(|i| i.symbol.clone())
            .unwrap_or_else(|| token_addr.short());
        let decimals = info.map(|i| i.decimals).unwrap_or(18);
        let hx = format!("0x{:x}", delta.unsigned_abs());
        by_addr.entry(addr).or_default().push(AssetDelta {
            symbol: sym,
            token_address: Some(token_addr),
            standard: "ERC-20".to_string(),
            is_positive: delta > 0,
            formatted_amount: format_token_amount(&hx, decimals),
        });
    }

    for (addr, list) in nft_deltas {
        by_addr.entry(addr).or_default().extend(list);
    }

    let mut out: Vec<AccountBalanceChange> = by_addr
        .into_iter()
        .map(|(address, deltas)| AccountBalanceChange {
            role_hint: roles.get(&address).cloned(),
            address,
            deltas,
        })
        .collect();

    // Put sender first for intuitive reading
    out.sort_by_key(|c| if c.address == tx.from { 0 } else { 1 });
    out
}

/// The call that caused a failed transaction to fail: the deepest frame that failed with the
/// same return data as the transaction.
pub fn failing_frame(root: &CallTrace) -> Option<&CallTrace> {
    root.error.as_ref()?;
    let mut frame = root;
    while let Some(cause) = frame
        .calls
        .iter()
        .rev()
        .find(|c| c.error.is_some() && !c.output.is_empty() && c.output == root.output)
    {
        frame = cause;
    }
    Some(frame)
}

#[derive(Debug, Clone, Deserialize)]
pub struct SimulationRequest {
    pub from: Option<String>,
    pub to: String,
    pub value_wei: Option<String>,
    pub data: Option<String>,
    pub block_tag: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimulationResult {
    pub ok: bool,
    pub gas_estimate: Option<u64>,
    pub return_data: String,
    pub decoded_revert: Option<String>,
    pub error: Option<String>,
    pub trace: Option<CallTrace>,
    pub elapsed_ms: u64,
}

/// Executes a live transaction simulation against `ethrex` (`eth_call` + `eth_estimateGas` + `debug_traceCall`).
pub async fn simulate_transaction(
    client: &EthrexClient,
    req: &SimulationRequest,
) -> SimulationResult {
    let start = Instant::now();
    let block_tag = req
        .block_tag
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            let trimmed = s.trim();
            if let Ok(n) = trimmed.parse::<u64>() {
                format!("0x{n:x}")
            } else {
                trimmed.to_string()
            }
        })
        .unwrap_or_else(|| "latest".to_string());

    let mut call_obj = serde_json::Map::new();
    if let Some(from) = req.from.as_deref().filter(|s| !s.trim().is_empty()) {
        call_obj.insert("from".into(), json!(from.trim()));
    }
    call_obj.insert("to".into(), json!(req.to.trim()));
    if let Some(val) = req.value_wei.as_deref().filter(|s| !s.trim().is_empty()) {
        let trimmed = val.trim();
        let hex_val = if trimmed.starts_with("0x") {
            trimmed.to_string()
        } else if let Ok(v) = trimmed.parse::<u128>() {
            format!("0x{v:x}")
        } else {
            "0x0".to_string()
        };
        call_obj.insert("value".into(), json!(hex_val));
    }
    if let Some(data) = req.data.as_deref().filter(|s| !s.trim().is_empty()) {
        let trimmed = data.trim();
        let norm = if trimmed.starts_with("0x") {
            trimmed.to_string()
        } else {
            format!("0x{trimmed}")
        };
        call_obj.insert("data".into(), json!(norm));
    }

    let obj_val = serde_json::Value::Object(call_obj);
    let (call_res, gas_res, trace_res) = tokio::join!(
        client.eth_call_obj(obj_val.clone(), &block_tag),
        client.estimate_gas(obj_val.clone()),
        client.debug_trace_call(obj_val, &block_tag),
    );

    let elapsed_ms = start.elapsed().as_millis() as u64;
    let gas_estimate = gas_res.ok();
    let trace = trace_res.ok();

    match call_res {
        Ok(ret_bytes) => SimulationResult {
            ok: true,
            gas_estimate,
            return_data: format!("0x{}", hex::encode(&ret_bytes)),
            decoded_revert: None,
            error: None,
            trace,
            elapsed_ms,
        },
        Err(err) => {
            let err_str = err.to_string();
            let decoded_revert = extract_revert_from_rpc_err(&err);
            SimulationResult {
                ok: false,
                gas_estimate,
                return_data: "0x".to_string(),
                decoded_revert,
                error: Some(err_str),
                trace,
                elapsed_ms,
            }
        }
    }
}

fn extract_revert_from_rpc_err(err: &RpcError) -> Option<String> {
    if let RpcError::Rpc { message, data, .. } = err {
        if let Some(data) = data.as_ref().and_then(|d| d.as_str())
            && let Some(reason) = decode_revert_reason(&decode_hex_bytes(data))
        {
            return Some(reason);
        }
        if let Some(idx) = message.find("0x") {
            let tail = &message[idx..];
            let hex_part: String = tail
                .chars()
                .take_while(|c| c.is_ascii_hexdigit() || *c == 'x' || *c == 'X')
                .collect();
            let bytes = decode_hex_bytes(&hex_part);
            if let Some(reason) = decode_revert_reason(&bytes) {
                return Some(reason);
            }
        }
        return Some(message.clone());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use ethrex_scan_primitives::{H256, TokenTransfer};

    #[test]
    fn computes_net_balance_changes_for_swap_tx() {
        ethrex_scan_primitives::set_chain_id(1);
        let sender: Address = "0x1111111111111111111111111111111111111111"
            .parse()
            .unwrap();
        let router: Address = "0x2222222222222222222222222222222222222222"
            .parse()
            .unwrap();
        let usdc: Address = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"
            .parse()
            .unwrap();
        let tx = Transaction {
            hash: H256::ZERO,
            block_number: 100,
            block_hash: H256::ZERO,
            tx_index: 0,
            timestamp: 1_700_000_000,
            tx_type: 2,
            from: sender,
            to: Some(router),
            created_contract: None,
            value_wei: 1_000_000_000_000_000_000,
            gas_limit: 100_000,
            gas_used: 50_000,
            gas_price: 10_000_000_000,
            effective_gas_price: 10_000_000_000,
            max_fee_per_gas: None,
            max_priority_fee_per_gas: None,
            nonce: 1,
            input: Vec::new(),
            method_selector: None,
            method_name: "Swap".to_string(),
            action_summary: None,
            status: Some(true),
            blob_versioned_hashes: Vec::new(),
            authorization_list: Vec::new(),
            logs: Vec::new(),
            token_transfers: vec![TokenTransfer {
                standard: TokenStandard::Erc20,
                token_address: usdc,
                from: router,
                to: sender,
                amount_hex: "0x3b9aca00".to_string(), // 1,000 USDC
                token_id_hex: None,
                block_number: 100,
                tx_hash: H256::ZERO,
                log_index: 0,
                timestamp: 1_700_000_000,
            }],
        };

        let changes = compute_balance_changes(&tx, None, None, None);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].address, sender);
        assert!(
            changes[0]
                .deltas
                .iter()
                .any(|d| d.symbol == "USDC" && d.is_positive && d.formatted_amount == "1,000")
        );
    }

    #[test]
    fn the_failing_frame_is_the_deepest_one_with_the_same_revert_data() {
        let frame = |to: u8, output: &[u8], error: Option<&str>, calls: Vec<CallTrace>| CallTrace {
            call_type: "CALL".into(),
            from: Address::ZERO,
            to: Some(Address([to; 20])),
            value_wei: 0,
            gas: 0,
            gas_used: 0,
            input: vec![],
            output: output.to_vec(),
            error: error.map(str::to_string),
            calls,
        };
        let reverted = Some("execution reverted");
        // The first child fails for another reason, which the root handles.
        let root = frame(
            1,
            &[9],
            reverted,
            vec![
                frame(2, &[5], reverted, vec![]),
                frame(3, &[9], reverted, vec![frame(4, &[9], reverted, vec![])]),
            ],
        );
        assert_eq!(failing_frame(&root).unwrap().to, Some(Address([4; 20])));
        assert!(failing_frame(&frame(1, &[], None, vec![])).is_none());
    }
}
