use crate::{EthrexClient, RpcError, decode_hex_bytes};
use ethrex_scan_primitives::{AccountDiff, Address, Change, H256, SlotChange, parse_hex_u64};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// Answer of the `prestateTracer` in `diffMode`.
///
/// `pre` has the previous values of every changed account. `post` has only what changed. An
/// account missing from `post` was destroyed, one missing from `pre` was created, and a slot
/// missing from either side is zero there.
#[derive(Debug, Deserialize)]
struct RawStateDiff {
    pre: BTreeMap<Address, RawAccount>,
    post: BTreeMap<Address, RawAccount>,
}

#[derive(Debug, Default, Deserialize)]
struct RawAccount {
    balance: Option<String>,
    nonce: Option<RawNonce>,
    code: Option<String>,
    #[serde(default)]
    storage: BTreeMap<H256, H256>,
}

/// Nodes send the nonce as a number or as a hex string.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum RawNonce {
    Number(u64),
    Hex(String),
}

impl RawAccount {
    fn balance(&self) -> Option<H256> {
        self.balance.as_deref().map(word)
    }

    fn nonce(&self) -> Option<u64> {
        self.nonce.as_ref().map(|n| match n {
            RawNonce::Number(n) => *n,
            RawNonce::Hex(s) => parse_hex_u64(s),
        })
    }

    fn code_size(&self) -> Option<usize> {
        self.code.as_deref().map(|c| decode_hex_bytes(c).len())
    }
}

/// Left-pads a hex quantity to 32 bytes.
fn word(hex: &str) -> H256 {
    let digits = hex.trim_start_matches("0x");
    format!("{digits:0>64}").parse().unwrap_or_default()
}

/// Combines the two sides of a field. A field that `post` leaves out did not change, unless the
/// whole account is gone.
fn change<T: Copy + Default + PartialEq>(
    before: Option<T>,
    after: Option<T>,
    destroyed: bool,
) -> Option<Change<T>> {
    let before = before.unwrap_or_default();
    let after = match after {
        Some(after) => after,
        None if destroyed => T::default(),
        None => return None,
    };
    (before != after).then_some(Change { before, after })
}

impl From<RawStateDiff> for Vec<AccountDiff> {
    fn from(raw: RawStateDiff) -> Self {
        let empty = RawAccount::default();
        let addresses: BTreeSet<Address> = raw.pre.keys().chain(raw.post.keys()).copied().collect();
        addresses
            .into_iter()
            .map(|address| {
                let pre = raw.pre.get(&address).unwrap_or(&empty);
                let post = raw.post.get(&address);
                let destroyed = post.is_none();
                let post = post.unwrap_or(&empty);
                let slots: BTreeSet<H256> = pre
                    .storage
                    .keys()
                    .chain(post.storage.keys())
                    .copied()
                    .collect();
                AccountDiff {
                    address,
                    balance: change(pre.balance(), post.balance(), destroyed),
                    nonce: change(pre.nonce(), post.nonce(), destroyed),
                    code_size: change(pre.code_size(), post.code_size(), destroyed),
                    storage: slots
                        .into_iter()
                        .map(|slot| SlotChange {
                            slot,
                            value: Change {
                                before: pre.storage.get(&slot).copied().unwrap_or_default(),
                                after: post.storage.get(&slot).copied().unwrap_or_default(),
                            },
                        })
                        .filter(|s| s.value.before != s.value.after)
                        .collect(),
                }
            })
            .collect()
    }
}

impl EthrexClient {
    /// What a transaction changed, account by account. The node re-executes it with LEVM.
    pub async fn debug_state_diff(&self, hash: H256) -> Result<Vec<AccountDiff>, RpcError> {
        let raw: RawStateDiff = self
            .call(
                "debug_traceTransaction",
                json!([hash.to_hex(), {
                    "tracer": "prestateTracer",
                    "tracerConfig": { "diffMode": true }
                }]),
            )
            .await?;
        Ok(raw.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combines_changed_created_and_destroyed_accounts() {
        let raw: RawStateDiff = serde_json::from_str(
            r#"{
              "pre": {
                "0x0000000000000000000000000000000000000001": {"balance":"0x5","nonce":7,"storage":{
                  "0x0000000000000000000000000000000000000000000000000000000000000001":
                  "0x0000000000000000000000000000000000000000000000000000000000000009"}},
                "0x0000000000000000000000000000000000000002": {"balance":"0x3","code":"0x6000"}
              },
              "post": {
                "0x0000000000000000000000000000000000000001": {"nonce":8},
                "0x0000000000000000000000000000000000000003": {"balance":"0x3","nonce":"0x1"}
              }
            }"#,
        )
        .unwrap();
        let diff: Vec<AccountDiff> = raw.into();
        let [changed, destroyed, created] = &diff[..] else {
            panic!("expected three accounts: {diff:?}");
        };

        assert_eq!(changed.balance, None);
        assert_eq!(
            changed.nonce,
            Some(Change {
                before: 7,
                after: 8
            })
        );
        assert_eq!(changed.storage.len(), 1);
        assert_eq!(changed.storage[0].value.before, word("0x9"));
        assert_eq!(changed.storage[0].value.after, H256::ZERO);

        assert_eq!(destroyed.balance.unwrap().after, H256::ZERO);
        assert_eq!(
            destroyed.code_size,
            Some(Change {
                before: 2,
                after: 0
            })
        );

        assert_eq!(created.balance.unwrap().before, H256::ZERO);
        assert_eq!(
            created.nonce,
            Some(Change {
                before: 0,
                after: 1
            })
        );
    }
}
