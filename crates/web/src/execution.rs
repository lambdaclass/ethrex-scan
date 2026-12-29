//! What happened inside a transaction: decoded call tree, state changes and failure reason.

use crate::layout::render_address_link;
use ethrex_scan_debugger::matching_failure;
use ethrex_scan_decoder::{
    AbiFunction, AbiParam, DecodeBudget, DecodedParam, decode_abi_values_within,
    decode_custom_error, decode_revert_reason, function_from_signature, known_function_signature,
    lookup_function_signature, parse_abi_functions,
};
use ethrex_scan_primitives::{
    AccountDiff, Address, CallTrace, Lifecycle, format_eth_short, format_token_amount,
    format_u64_commas,
};
use ethrex_scan_storage::ExplorerStore;
use futures::future::join_all;
use maud::{Markup, html};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Unknown selectors of one trace that are looked up in the signature database.
const MAX_LOOKUPS: usize = 16;
/// Contracts of one trace whose ABI is looked up.
const MAX_CONTRACTS: usize = 256;
/// Calls of one trace that are shown.
const MAX_CALLS: usize = 2000;
/// 32-byte words decoded for one trace.
const MAX_WORDS: usize = 65_536;
/// Storage slots of one transaction that are shown.
const MAX_SLOTS: usize = 2000;
/// Accounts with changes that are shown.
const MAX_ACCOUNTS: usize = 500;

type Selector = [u8; 4];

/// Everything the transaction page shows about the execution. A field is `None` when the open
/// tab does not need it, and an `Err` holds why the node could not answer.
#[derive(Default)]
pub struct ExecutionView {
    pub trace: Option<Result<CallTrace, String>>,
    pub state_diff: Option<Result<Vec<AccountDiff>, String>>,
    pub functions: Functions,
    pub failure: Option<Failure>,
}

/// Why a transaction failed.
pub struct Failure {
    pub reason: String,
    /// A called contract that failed with the same error, and may be where it comes from.
    pub same_error_in: Option<Address>,
}

/// The functions called in a trace.
#[derive(Default)]
pub struct Functions {
    /// From verified ABIs, which say what a selector means in one contract.
    verified: HashMap<(Address, Selector), AbiFunction>,
    /// From the selector alone. Another function can have the same one.
    guessed: HashMap<Selector, AbiFunction>,
}

impl Functions {
    /// Finds the called functions in verified ABIs, then among well-known signatures, then in
    /// the signature database if third-party lookups are allowed.
    pub async fn resolve(store: &dyn ExplorerStore, trace: &CallTrace) -> Self {
        let mut called: BTreeMap<Address, BTreeSet<Selector>> = BTreeMap::new();
        visit(trace, &mut |frame| {
            if let Some((to, selector)) = called_function(frame) {
                called.entry(to).or_default().insert(selector);
            }
        });

        let mut functions = Self::default();
        for (address, selectors) in called.iter().take(MAX_CONTRACTS) {
            if let Ok(Some(contract)) = store.get_contract(*address).await {
                for function in parse_abi_functions(&contract.abi_json) {
                    if selectors.contains(&function.selector) {
                        functions
                            .verified
                            .insert((*address, function.selector), function);
                    }
                }
            }
        }

        let mut unknown = BTreeSet::new();
        visit(trace, &mut |frame| {
            if let Some((_, selector)) = called_function(frame)
                && functions.verified(frame).is_none()
                && functions.of_implementation(frame).is_none()
            {
                unknown.insert(selector);
            }
        });
        let mut not_known = Vec::new();
        for selector in unknown {
            match known_function_signature(selector).and_then(function_from_signature) {
                Some(function) => {
                    functions.guessed.insert(selector, function);
                }
                None => not_known.push(selector),
            }
        }
        not_known.truncate(MAX_LOOKUPS);
        let looked_up = join_all(not_known.into_iter().map(lookup_function_signature)).await;
        for function in looked_up
            .into_iter()
            .flatten()
            .filter_map(|signature| function_from_signature(&signature))
        {
            functions.guessed.insert(function.selector, function);
        }
        functions
    }

    /// The function of a call according to the ABI of the called contract.
    fn verified(&self, frame: &CallTrace) -> Option<&AbiFunction> {
        self.verified.get(&called_function(frame)?)
    }

    /// The function according to the ABI of an implementation, if the call did nothing but pass
    /// itself on to it: the same input went in and the same answer came back out.
    fn of_implementation(&self, frame: &CallTrace) -> Option<(Address, &AbiFunction)> {
        let [only] = &frame.calls[..] else {
            return None;
        };
        let passed_on = only.call_type == "DELEGATECALL"
            && only.input == frame.input
            && only.output == frame.output
            && only.error == frame.error
            // Failures without data all look the same.
            && (frame.error.is_none() || !frame.output.is_empty());
        if !passed_on {
            return None;
        }
        self.verified(only)
            .and_then(|function| Some((only.to?, function)))
            .or_else(|| self.of_implementation(only))
    }
}

impl Failure {
    pub async fn find(store: &dyn ExplorerStore, trace: &CallTrace) -> Option<Self> {
        let error = trace.error.clone()?;
        let same_error_in = matching_failure(trace).and_then(|frame| frame.to);
        let mut reason = None;
        for address in [same_error_in, trace.to].into_iter().flatten() {
            if let Ok(Some(contract)) = store.get_contract(address).await {
                reason = reason.or_else(|| decode_custom_error(&trace.output, &contract.abi_json));
            }
        }
        Some(Self {
            // Without return data there is only the kind of failure, for example out of gas.
            reason: reason
                .or_else(|| decode_revert_reason(&trace.output))
                .unwrap_or(error),
            same_error_in,
        })
    }
}

fn visit<'a>(frame: &'a CallTrace, f: &mut impl FnMut(&'a CallTrace)) {
    f(frame);
    for call in &frame.calls {
        visit(call, f);
    }
}

/// The contract and selector of a call, `None` for creations, plain transfers and precompiles,
/// whose input is not ABI-encoded.
fn called_function(frame: &CallTrace) -> Option<(Address, Selector)> {
    let to = frame.to.filter(|a| a.0[..18] != [0u8; 18])?;
    if frame.call_type.starts_with("CREATE") {
        return None;
    }
    Some((to, frame.input.get(..4)?.try_into().ok()?))
}

fn arguments(params: &[DecodedParam]) -> Markup {
    html! {
        @for (i, p) in params.iter().enumerate() {
            @if i > 0 { ", " }
            span class="muted" { (p.name) ": " }
            @let short: String = p.value.chars().take(80).collect();
            @if short.len() < p.value.len() {
                span title=(p.value) { (short) "…" }
            } @else {
                (short)
            }
        }
    }
}

/// What may still be shown of a trace.
struct Remaining {
    calls: usize,
    words: DecodeBudget,
}

pub fn call_tree(root: &CallTrace, functions: &Functions) -> Markup {
    let mut total = 0usize;
    visit(root, &mut |_| total += 1);
    let mut remaining = Remaining {
        calls: MAX_CALLS,
        words: DecodeBudget::new(MAX_WORDS),
    };
    html! {
        (call(root, functions, 0, &mut remaining))
        @if total > MAX_CALLS {
            p class="muted small" {
                "Showing the first " (format_u64_commas(MAX_CALLS as u64)) " of "
                (format_u64_commas(total as u64)) " calls."
            }
        }
    }
}

fn call(
    frame: &CallTrace,
    functions: &Functions,
    depth: usize,
    remaining: &mut Remaining,
) -> Markup {
    let Some(calls) = remaining.calls.checked_sub(1) else {
        return html! {};
    };
    remaining.calls = calls;
    let called = called_function(frame);
    let verified = functions.verified(frame);
    let implementation = match verified {
        Some(_) => None,
        None => functions.of_implementation(frame),
    };
    let function = verified
        .or(implementation.map(|(_, function)| function))
        .or_else(|| functions.guessed.get(&called?.1));
    let mut decode = |data: &[u8], params: &[AbiParam]| {
        arguments(&decode_abi_values_within(
            data,
            params,
            &mut remaining.words,
        ))
    };
    let signature = function.map(|function| {
        let inputs = decode(&frame.input[4..], &function.inputs);
        let outputs = (frame.error.is_none() && !function.outputs.is_empty())
            .then(|| decode(&frame.output, &function.outputs));
        (&function.name, inputs, outputs)
    });
    html! {
        div class=(if depth > 0 { "trace-node" } else { "" }) {
            div class="small" style="padding:4px 0;overflow-wrap:anywhere;" {
                span class="pill" style="margin-right:6px;" { (frame.call_type) }
                @match &frame.to {
                    Some(to) => (render_address_link(to, false)),
                    None => span class="muted" { "[not created]" },
                }
                @if let Some((name, inputs, outputs)) = signature {
                    " " strong { (name) }
                    @if let Some((address, _)) = implementation {
                        " " span class="muted xsmall" title="Decoded with the ABI of the implementation" {
                            "via " (render_address_link(&address, false))
                        }
                        " "
                    } @else if verified.is_none() {
                        span class="muted" title="Guessed from the selector. The contract is not verified." { "?" }
                    }
                    "(" (inputs) ")"
                    @if let Some(outputs) = outputs { " → " (outputs) }
                } @else if let Some((_, selector)) = called {
                    " " code { "0x" (hex::encode(selector)) }
                }
                @if frame.value_wei > 0 {
                    " " span class="pill" { (format_eth_short(frame.value_wei)) " ETH" }
                }
                " " span class="xsmall muted" { (format_u64_commas(frame.gas_used)) " gas" }
                @if let Some(err) = &frame.error {
                    " " span class="pill pill-fail" { (err) }
                }
            }
            @for child in &frame.calls {
                (call(child, functions, depth + 1, remaining))
            }
        }
    }
}

pub fn state_changes(accounts: &[AccountDiff]) -> Markup {
    let changed: Vec<&AccountDiff> = accounts
        .iter()
        .filter(|a| {
            a.lifecycle.is_some()
                || a.nonce.is_some()
                || a.code_size.is_some()
                || !a.storage.is_empty()
        })
        .collect();
    let accounts = changed.len();
    let total: usize = changed.iter().map(|a| a.storage.len()).sum();
    // How many slots of each account are shown.
    let mut left = MAX_SLOTS;
    let changed = changed.into_iter().take(MAX_ACCOUNTS).map(|account| {
        let shown = account.storage.len().min(left);
        left -= shown;
        (account, &account.storage[..shown])
    });
    let changed: Vec<_> = changed.collect();
    let shown: usize = changed.iter().map(|(_, slots)| slots.len()).sum();
    html! {
        div class="card" style="margin-top:16px;" {
            div class="card-header" {
                span { "Storage, Nonce and Code Changes" }
                span class="xsmall muted" { "Re-executed by the node" }
            }
            div class="card-body" {
                @if changed.is_empty() {
                    p class="muted" { "Nothing but balances changed." }
                }
                @if accounts > MAX_ACCOUNTS {
                    p class="muted small" {
                        "Showing the first " (MAX_ACCOUNTS) " of "
                        (format_u64_commas(accounts as u64)) " accounts. The API has all of them."
                    }
                }
                @if shown < total {
                    p class="muted small" {
                        "Showing the first " (format_u64_commas(shown as u64)) " of "
                        (format_u64_commas(total as u64)) " storage changes. The API has all of them."
                    }
                }
                @for (account, slots) in &changed {
                    div style="padding:8px 0;border-bottom:1px solid var(--border);" {
                        (render_address_link(&account.address, true))
                        @match account.lifecycle {
                            Some(Lifecycle::Created) => { " " span class="pill" { "Created" } }
                            Some(Lifecycle::Destroyed) => { " " span class="pill pill-fail" { "Destroyed" } }
                            None => {}
                        }
                        @if let Some(nonce) = &account.nonce {
                            div class="small" { span class="muted" { "Nonce: " } (nonce.before) " → " (nonce.after) }
                        }
                        @if let Some(code) = &account.code_size {
                            div class="small" {
                                span class="muted" { "Code: " }
                                (format_u64_commas(code.before as u64)) " → " (format_u64_commas(code.after as u64)) " bytes"
                                @if code.before == code.after { ", replaced by other code of the same size" }
                            }
                        }
                        @for change in *slots {
                            div class="mono xsmall" style="margin:6px 0 0 12px;overflow-wrap:anywhere;" {
                                span class="muted" { "Slot " } (change.slot)
                                div { (storage_word(&change.value.before.0)) " → " (storage_word(&change.value.after.0)) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Small numbers read best in decimal. Anything longer than 16 bytes is likely an address, a
/// hash or packed fields.
fn storage_word(word: &[u8; 32]) -> String {
    let hex = format!("0x{}", hex::encode(word));
    if word[..16] == [0u8; 16] {
        format_token_amount(&hex, 0)
    } else {
        hex
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ethrex_scan_primitives::ContractInfo;
    use ethrex_scan_storage::memory::MemoryStore;

    fn frame(call_type: &str, to: u8, output: u8, calls: Vec<CallTrace>) -> CallTrace {
        let mut word = vec![0; 32];
        word[31] = output;
        CallTrace {
            call_type: call_type.into(),
            from: Address::ZERO,
            to: Some(Address([to; 20])),
            value_wei: 0,
            gas: 0,
            gas_used: 0,
            // query()
            input: vec![0x2c, 0x46, 0xb2, 0x05],
            output: word,
            error: None,
            calls,
        }
    }

    async fn verify(store: &MemoryStore, address: u8, output_type: &str) {
        let info = ContractInfo {
            address: Address([address; 20]),
            code_hash: None,
            name: "C".into(),
            compiler_version: String::new(),
            evm_version: None,
            optimizer_enabled: false,
            optimizer_runs: 0,
            abi_json: format!(
                r#"[{{"type":"function","name":"query","inputs":[],"outputs":[{{"name":"r","type":"{output_type}"}}]}}]"#
            ),
            source_code: String::new(),
            source_files: vec![],
            match_type: String::new(),
            verified: true,
            proxy_type: None,
            proxy_implementation: None,
        };
        store.upsert_contract(info).await.unwrap();
    }

    #[tokio::test]
    async fn each_contract_is_read_with_its_own_abi() {
        let store = MemoryStore::new();
        verify(&store, 1, "bool").await;
        verify(&store, 2, "uint256").await;
        // 3 is a proxy of 2 and 4 is not verified.
        let calls = vec![
            frame("CALL", 2, 42, vec![]),
            frame("CALL", 3, 43, vec![frame("DELEGATECALL", 2, 43, vec![])]),
            frame("CALL", 4, 44, vec![]),
        ];
        let trace = frame("CALL", 1, 1, calls);
        let functions = Functions::resolve(&store, &trace).await;
        let shown = |f: &CallTrace| {
            let function = functions
                .verified(f)
                .or(functions.of_implementation(f).map(|(_, function)| function))?;
            let values = ethrex_scan_decoder::decode_abi_values(&f.output, &function.outputs);
            Some(values[0].value.clone())
        };
        assert_eq!(shown(&trace).as_deref(), Some("true"));
        assert_eq!(shown(&trace.calls[0]).as_deref(), Some("42"));
        assert_eq!(shown(&trace.calls[1]).as_deref(), Some("43"));
        assert_eq!(shown(&trace.calls[2]), None);

        // This one delegated the call too, but then answered something else.
        let mut other = frame("CALL", 3, 1, vec![frame("DELEGATECALL", 2, 43, vec![])]);
        assert_eq!(shown(&other), None);
        other.output = other.calls[0].output.clone();
        assert_eq!(shown(&other).as_deref(), Some("43"));
        other.calls[0].error = Some("execution reverted".into());
        assert_eq!(shown(&other), None);
        // Both failed without data, which can have different reasons.
        other.error = Some("execution reverted".into());
        other.output.clear();
        other.calls[0].output.clear();
        assert!(functions.of_implementation(&other).is_none());
    }

    #[test]
    fn a_large_trace_is_cut_and_says_so() {
        let calls = (0..MAX_CALLS)
            .map(|_| frame("CALL", 9, 0, vec![]))
            .collect();
        let html = call_tree(&frame("CALL", 9, 0, calls), &Functions::default()).into_string();
        assert_eq!(html.matches("trace-node").count(), MAX_CALLS - 1);
        assert!(html.contains("Showing the first 2,000 of 2,001 calls."));
    }
}
