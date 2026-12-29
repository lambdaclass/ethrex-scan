use ethrex_scan_client::{EthrexClient, RpcError, decode_hex_bytes};
use ethrex_scan_decoder::decode_revert_reason;
use ethrex_scan_primitives::{
    AccountDiff, Address, CallTrace, H256, TokenStandard, Transaction, format_units_exact,
};
use num_bigint::{BigInt, Sign};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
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

/// Symbol and decimals of a token at some block.
#[derive(Debug, Clone)]
pub struct TokenUnit {
    pub symbol: String,
    pub decimals: u8,
    /// The node no longer has the state of that block, so these are the units of today.
    pub current: bool,
}

impl TokenUnit {
    /// The symbol, with a remark if the units may have been others at the time.
    pub fn label(&self) -> String {
        match self.current {
            true => format!("{} (current units)", self.symbol),
            false => self.symbol.clone(),
        }
    }
}

/// Units by token and block, as far as they are known. A contract can change them.
pub type TokenUnits = HashMap<(Address, u64), TokenUnit>;

/// The net asset changes of a transaction.
///
/// With `state_diff` the ether changes are exact. Without it they are derived from the fee and,
/// if the transaction succeeded, from its value, which misses ether that contracts moved. Token
/// amounts are what the transfer events in the logs say. Amounts of tokens that are not in
/// `units` are in the smallest unit.
pub fn compute_balance_changes(
    tx: &Transaction,
    block_miner: Option<Address>,
    base_fee_per_gas: Option<u128>,
    state_diff: Option<&[AccountDiff]>,
    units: &TokenUnits,
) -> Vec<AccountBalanceChange> {
    let mut roles: BTreeMap<Address, &str> = BTreeMap::new();
    roles.insert(tx.from, "Sender");
    if let Some(to) = tx.to {
        roles.entry(to).or_insert("Recipient / Contract");
    }
    if let Some(miner) = block_miner {
        roles.entry(miner).or_insert("Fee Recipient");
    }

    let mut ether: BTreeMap<Address, BigInt> = BTreeMap::new();
    if let Some(diff) = state_diff {
        for account in diff {
            if let Some(change) = &account.balance {
                let number = |word: &H256| BigInt::from_bytes_be(Sign::Plus, &word.0);
                let net = number(&change.after) - number(&change.before);
                ether.insert(account.address, net);
            }
        }
    } else {
        let fee = tx.fee_wei();
        *ether.entry(tx.from).or_default() -= fee;
        if let (Some(miner), Some(base_fee)) = (block_miner, base_fee_per_gas) {
            let burnt = base_fee.saturating_mul(u128::from(tx.gas_used));
            *ether.entry(miner).or_default() += fee.saturating_sub(burnt);
        }
        if tx.status == Some(true)
            && let Some(to) = tx.to.or(tx.created_contract)
        {
            *ether.entry(tx.from).or_default() -= tx.value_wei;
            *ether.entry(to).or_default() += tx.value_wei;
        }
    }

    // Netted per token and ID, so a token that comes back is no change.
    let mut tokens: BTreeMap<(Address, Address, Option<&str>), (TokenStandard, BigInt)> =
        BTreeMap::new();
    for transfer in &tx.token_transfers {
        let digits = transfer.amount_hex.trim_start_matches("0x");
        let Some(amount) = BigInt::parse_bytes(digits.as_bytes(), 16) else {
            continue;
        };
        let (token, id) = (transfer.token_address, transfer.token_id_hex.as_deref());
        for (account, net) in [(transfer.from, -&amount), (transfer.to, amount)] {
            // The zero address stands for tokens that are created or burnt.
            if !account.is_zero() {
                let entry = tokens.entry((account, token, id));
                entry.or_insert_with(|| (transfer.standard, BigInt::ZERO)).1 += net;
            }
        }
    }

    let mut accounts: BTreeMap<Address, Vec<AssetDelta>> = BTreeMap::new();
    for (account, net) in ether {
        if net.sign() != Sign::NoSign {
            accounts.entry(account).or_default().push(AssetDelta {
                symbol: "ETH".to_string(),
                token_address: None,
                standard: "Native".to_string(),
                is_positive: net.sign() == Sign::Plus,
                formatted_amount: format_units_exact(&hex_amount(&net), 18),
            });
        }
    }
    for ((account, token, id), (standard, net)) in tokens {
        if net.sign() == Sign::NoSign {
            continue;
        }
        let known = units.get(&(token, tx.block_number));
        let name = known.map_or_else(|| token.short(), TokenUnit::label);
        let symbol = match (standard, id) {
            (TokenStandard::Erc20, _) if known.is_none() => format!("{name} (smallest units)"),
            (_, Some(id)) => format!("{name} #{}", format_units_exact(id, 0)),
            _ => name,
        };
        // Only ERC-20 amounts have decimals.
        let decimals = match standard {
            TokenStandard::Erc20 => known.map_or(0, |unit| unit.decimals),
            _ => 0,
        };
        accounts.entry(account).or_default().push(AssetDelta {
            symbol,
            token_address: Some(token),
            standard: standard.to_string(),
            is_positive: net.sign() == Sign::Plus,
            formatted_amount: format_units_exact(&hex_amount(&net), decimals),
        });
    }

    let mut out: Vec<AccountBalanceChange> = accounts
        .into_iter()
        .map(|(address, deltas)| AccountBalanceChange {
            role_hint: roles.get(&address).map(|role| role.to_string()),
            address,
            deltas,
        })
        .collect();
    // Put sender first for intuitive reading
    out.sort_by_key(|c| c.address != tx.from);
    out
}

fn hex_amount(net: &BigInt) -> String {
    format!("0x{}", net.magnitude().to_str_radix(16))
}

/// The deepest call that returned the same error data as the transaction, following only calls
/// that were the last thing their caller did.
///
/// A trace does not say that a caller passed the error on. It could also have raised an equal one
/// itself, so this is where the error may come from, not a proof.
pub fn matching_failure(root: &CallTrace) -> Option<&CallTrace> {
    root.error.as_ref()?;
    let mut frame = root;
    while let Some(last) = frame.calls.last()
        && last.error.is_some()
        && !last.output.is_empty()
        && last.output == root.output
    {
        frame = last;
    }
    (!std::ptr::eq(frame, root)).then_some(frame)
}

#[derive(Debug, Clone, Deserialize)]
pub struct SimulationRequest {
    pub from: Option<String>,
    /// Empty to create a contract with `data` as its init code.
    #[serde(default)]
    pub to: Option<String>,
    pub value_wei: Option<String>,
    pub data: Option<String>,
    pub block_tag: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Success,
    /// The contract gave up, possibly with a reason.
    Reverted,
    /// The EVM stopped it, for example because it ran out of gas.
    Halted,
    /// It never ran, because of the request or of the node.
    NotExecuted,
}

impl Outcome {
    fn of_error(err: &RpcError) -> Self {
        let RpcError::Rpc { code, message, .. } = err else {
            return Self::NotExecuted;
        };
        // Nodes use code 3 for both, and some use a general code when there is no reason.
        if message.to_lowercase().contains("execution reverted") {
            Self::Reverted
        } else if *code == 3 {
            Self::Halted
        } else {
            Self::NotExecuted
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SimulationResult {
    pub ok: bool,
    pub outcome: Outcome,
    pub gas_estimate: Option<u64>,
    pub return_data: String,
    pub decoded_revert: Option<String>,
    pub error: Option<String>,
    pub trace: Option<CallTrace>,
    pub elapsed_ms: u64,
}

impl SimulationResult {
    fn not_executed(error: String) -> Self {
        Self {
            ok: false,
            outcome: Outcome::NotExecuted,
            gas_estimate: None,
            return_data: "0x".to_string(),
            decoded_revert: None,
            error: Some(error),
            trace: None,
            elapsed_ms: 0,
        }
    }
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
    let given = |field: &Option<String>| field.as_deref().is_some_and(|s| !s.trim().is_empty());
    match req.to.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(to) => {
            call_obj.insert("to".into(), json!(to));
        }
        None if given(&req.data) => {}
        None => {
            let error = "enter a target, or init code to create a contract".to_string();
            return SimulationResult::not_executed(error);
        }
    }
    if let Some(val) = req.value_wei.as_deref().filter(|s| !s.trim().is_empty()) {
        let trimmed = val.trim();
        let hex_val = if trimmed.starts_with("0x") {
            trimmed.to_string()
        } else {
            match trimmed.parse::<u128>() {
                Ok(v) => format!("0x{v:x}"),
                Err(_) => {
                    let error = format!("the value is not a number of wei: {trimmed}");
                    return SimulationResult::not_executed(error);
                }
            }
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
        client.estimate_gas(obj_val.clone(), &block_tag),
        client.debug_trace_call(obj_val, &block_tag),
    );

    let elapsed_ms = start.elapsed().as_millis() as u64;
    let gas_estimate = gas_res.ok();
    let trace = trace_res.ok();

    match call_res {
        Ok(ret_bytes) => SimulationResult {
            ok: true,
            outcome: Outcome::Success,
            gas_estimate,
            return_data: format!("0x{}", hex::encode(&ret_bytes)),
            decoded_revert: None,
            error: None,
            trace,
            elapsed_ms,
        },
        Err(err) => {
            let err_str = err.to_string();
            let decoded_revert = match Outcome::of_error(&err) {
                Outcome::Reverted => extract_revert_from_rpc_err(&err),
                _ => None,
            };
            SimulationResult {
                ok: false,
                outcome: Outcome::of_error(&err),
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
    use ethrex_scan_primitives::TokenTransfer;

    #[test]
    fn computes_net_balance_changes_for_swap_tx() {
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

        let changes = compute_balance_changes(
            &tx,
            None,
            None,
            None,
            &TokenUnits::from([(
                (usdc, 100),
                TokenUnit {
                    symbol: "USDC".to_string(),
                    decimals: 6,
                    current: false,
                },
            )]),
        );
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
    fn only_the_last_call_can_be_where_the_error_comes_from() {
        let frame = |to: u8, output: &[u8], failed: bool, calls: Vec<CallTrace>| CallTrace {
            call_type: "CALL".into(),
            from: Address::ZERO,
            to: Some(Address([to; 20])),
            value_wei: 0,
            gas: 0,
            gas_used: 0,
            input: vec![],
            output: output.to_vec(),
            error: failed.then(|| "execution reverted".to_string()),
            calls,
        };
        let nested = frame(3, &[9], true, vec![frame(4, &[9], true, vec![])]);
        let root = frame(1, &[9], true, vec![frame(2, &[9], true, vec![]), nested]);
        assert_eq!(matching_failure(&root).unwrap().to, Some(Address([4; 20])));

        // The caller went on after the failed call, so it handled that error.
        let handled = vec![frame(2, &[9], true, vec![]), frame(3, &[], false, vec![])];
        assert!(matching_failure(&frame(1, &[9], true, handled)).is_none());
        assert!(matching_failure(&frame(1, &[], false, vec![])).is_none());
    }

    fn deltas(tx: &Transaction, address: u8) -> Vec<String> {
        compute_balance_changes(tx, None, None, None, &TokenUnits::new())
            .into_iter()
            .filter(|c| c.address == Address([address; 20]))
            .flat_map(|c| c.deltas)
            .map(|d| {
                let sign = if d.is_positive { "+" } else { "-" };
                format!("{sign}{} {}", d.formatted_amount, d.symbol)
            })
            .collect()
    }

    fn transaction(status: Option<bool>) -> Transaction {
        Transaction {
            hash: H256::ZERO,
            block_number: 1,
            block_hash: H256::ZERO,
            tx_index: 0,
            timestamp: 0,
            tx_type: 2,
            from: Address([1; 20]),
            to: Some(Address([2; 20])),
            created_contract: None,
            value_wei: 1_000_000_000_000_000_000,
            gas_limit: 50_000,
            gas_used: 50_000,
            gas_price: 10_000_000_000,
            effective_gas_price: 10_000_000_000,
            max_fee_per_gas: None,
            max_priority_fee_per_gas: None,
            nonce: 0,
            input: vec![],
            method_selector: None,
            method_name: String::new(),
            action_summary: None,
            status,
            blob_versioned_hashes: vec![],
            authorization_list: vec![],
            logs: vec![],
            token_transfers: vec![],
        }
    }

    #[test]
    fn a_failed_transaction_only_costs_its_fee() {
        assert_eq!(deltas(&transaction(Some(false)), 1), ["-0.0005 ETH"]);
        assert!(deltas(&transaction(Some(false)), 2).is_empty());
        assert_eq!(deltas(&transaction(Some(true)), 1), ["-1.0005 ETH"]);

        let mut creation = transaction(Some(true));
        creation.to = None;
        creation.created_contract = Some(Address([3; 20]));
        assert_eq!(deltas(&creation, 3), ["+1 ETH"]);
    }

    #[test]
    fn token_amounts_are_exact_and_netted() {
        let mut tx = transaction(Some(false));
        let mut transfer = |standard, from: u8, to: u8, amount: &str, id: Option<&str>| {
            tx.token_transfers.push(TokenTransfer {
                standard,
                token_address: Address([7; 20]),
                from: Address([from; 20]),
                to: Address([to; 20]),
                amount_hex: amount.to_string(),
                token_id_hex: id.map(str::to_string),
                block_number: 1,
                tx_hash: H256::ZERO,
                log_index: 0,
                timestamp: 0,
            });
        };
        transfer(TokenStandard::Erc1155, 1, 3, "0x7", Some("0x5"));
        // Goes to another account and back.
        transfer(TokenStandard::Erc721, 3, 4, "0x1", Some("0x9"));
        transfer(TokenStandard::Erc721, 4, 3, "0x1", Some("0x9"));
        // The largest amount, twice.
        let max = format!("0x{}", "f".repeat(64));
        transfer(TokenStandard::Erc20, 0, 5, &max, None);
        transfer(TokenStandard::Erc20, 0, 5, &max, None);

        let token = Address([7; 20]).short();
        assert_eq!(deltas(&tx, 3), [format!("+7 {token} #5")]);
        assert!(deltas(&tx, 4).is_empty());
        let huge = &deltas(&tx, 5)[0];
        assert!(huge.starts_with("+231,584,178,474,632,390,"), "{huge}");
        assert!(huge.ends_with("(smallest units)"));
    }
}
