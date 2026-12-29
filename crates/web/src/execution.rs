//! What happened inside a transaction: decoded call tree, state changes and failure reason.

use crate::layout::render_address_link;
use ethrex_scan_debugger::failing_frame;
use ethrex_scan_decoder::{
    AbiFunction, DecodedParam, decode_abi_values, decode_custom_error, decode_revert_reason,
    function_from_signature, known_function_signature, lookup_function_signature,
    parse_abi_functions,
};
use ethrex_scan_primitives::{
    AccountDiff, Address, CallTrace, format_eth_short, format_token_amount, format_u64_commas,
};
use ethrex_scan_storage::ExplorerStore;
use futures::future::join_all;
use maud::{Markup, html};
use std::collections::{BTreeSet, HashMap};

/// Unknown selectors of one trace that are looked up in the signature database.
const MAX_LOOKUPS: usize = 16;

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

/// Why a transaction failed, and in which contract.
pub struct Failure {
    pub reason: String,
    pub contract: Option<Address>,
}

/// The functions called in a trace, by selector.
#[derive(Default)]
pub struct Functions(HashMap<Selector, AbiFunction>);

impl Functions {
    /// Finds the called functions in verified ABIs, then among well-known signatures, then in
    /// the signature database if third-party lookups are allowed.
    pub async fn resolve(store: &dyn ExplorerStore, trace: &CallTrace) -> Self {
        let mut contracts = BTreeSet::new();
        let mut selectors = BTreeSet::new();
        visit(trace, &mut |frame| {
            if let Some((to, selector)) = called_function(frame) {
                contracts.insert(to);
                selectors.insert(selector);
            }
        });

        // A proxy does not have the function in its own ABI, but the implementation it delegates
        // to is in the trace too, with the same selector.
        let mut found = HashMap::new();
        for address in contracts {
            if let Ok(Some(contract)) = store.get_contract(address).await {
                for function in parse_abi_functions(&contract.abi_json) {
                    if selectors.contains(&function.selector) {
                        found.entry(function.selector).or_insert(function);
                    }
                }
            }
        }
        let mut unknown = Vec::new();
        for selector in selectors {
            if found.contains_key(&selector) {
                continue;
            }
            match known_function_signature(selector).and_then(function_from_signature) {
                Some(function) => {
                    found.insert(selector, function);
                }
                None => unknown.push(selector),
            }
        }
        unknown.truncate(MAX_LOOKUPS);
        let looked_up = join_all(unknown.into_iter().map(lookup_function_signature)).await;
        for function in looked_up
            .into_iter()
            .flatten()
            .filter_map(|signature| function_from_signature(&signature))
        {
            found.insert(function.selector, function);
        }
        Self(found)
    }
}

impl Failure {
    pub async fn find(store: &dyn ExplorerStore, trace: &CallTrace) -> Option<Self> {
        let frame = failing_frame(trace)?;
        let abi = match frame.to {
            Some(to) => store.get_contract(to).await.ok().flatten(),
            None => None,
        };
        let decoded = abi.and_then(|c| decode_custom_error(&frame.output, &c.abi_json));
        let reason = match decoded.or_else(|| decode_revert_reason(&frame.output)) {
            Some(reason) => reason,
            // No return data, for example out of gas.
            None => frame.error.clone()?,
        };
        Some(Self {
            reason,
            contract: frame.to,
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

pub fn call_tree(frame: &CallTrace, functions: &Functions, depth: usize) -> Markup {
    let called = called_function(frame);
    let function = called.and_then(|(_, selector)| functions.0.get(&selector));
    html! {
        div class=(if depth > 0 { "trace-node" } else { "" }) {
            div class="small" style="padding:4px 0;overflow-wrap:anywhere;" {
                span class="pill" style="margin-right:6px;" { (frame.call_type) }
                @match &frame.to {
                    Some(to) => (render_address_link(to, false)),
                    None => span class="muted" { "[not created]" },
                }
                @if let Some(function) = function {
                    " " strong { (function.name) }
                    "(" (arguments(&decode_abi_values(&frame.input[4..], &function.inputs))) ")"
                    @if frame.error.is_none() && !function.outputs.is_empty() {
                        " → " (arguments(&decode_abi_values(&frame.output, &function.outputs)))
                    }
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
            @for call in &frame.calls {
                (call_tree(call, functions, depth + 1))
            }
        }
    }
}

pub fn state_changes(accounts: &[AccountDiff]) -> Markup {
    let changed: Vec<&AccountDiff> = accounts
        .iter()
        .filter(|a| a.nonce.is_some() || a.code_size.is_some() || !a.storage.is_empty())
        .collect();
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
                @for account in changed {
                    div style="padding:8px 0;border-bottom:1px solid var(--border);" {
                        (render_address_link(&account.address, true))
                        @if let Some(nonce) = &account.nonce {
                            div class="small" { span class="muted" { "Nonce: " } (nonce.before) " → " (nonce.after) }
                        }
                        @if let Some(code) = &account.code_size {
                            div class="small" {
                                span class="muted" { "Code: " }
                                (format_u64_commas(code.before as u64)) " → " (format_u64_commas(code.after as u64)) " bytes"
                            }
                        }
                        @for change in &account.storage {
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
