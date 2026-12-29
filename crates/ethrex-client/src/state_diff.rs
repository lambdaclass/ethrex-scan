use crate::{EthrexClient, RpcError, quantity_u64};
use ethrex_scan_primitives::{AccountDiff, Address, Change, H256, Lifecycle, SlotChange};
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
    fn balance(&self) -> Result<Option<H256>, RpcError> {
        self.balance.as_deref().map(word).transpose()
    }

    fn nonce(&self) -> Result<Option<u64>, RpcError> {
        match &self.nonce {
            None => Ok(None),
            Some(RawNonce::Number(n)) => Ok(Some(*n)),
            Some(RawNonce::Hex(s)) => quantity_u64(s).map(Some),
        }
    }

    fn code(&self) -> Result<Option<Vec<u8>>, RpcError> {
        let Some(code) = self.code.as_deref() else {
            return Ok(None);
        };
        hex::decode(code.trim_start_matches("0x"))
            .map(Some)
            .map_err(|_| RpcError::InvalidQuantity("contract code".to_string()))
    }
}

/// Left-pads a hex quantity to 32 bytes.
fn word(hex: &str) -> Result<H256, RpcError> {
    hex.strip_prefix("0x")
        .filter(|digits| !digits.is_empty())
        .and_then(|digits| format!("{digits:0>64}").parse().ok())
        .ok_or_else(|| RpcError::InvalidQuantity(hex.to_string()))
}

/// Combines the two sides of a field. A field that `post` leaves out did not change, unless the
/// whole account is gone.
fn change<T: Default + PartialEq>(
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

impl TryFrom<RawStateDiff> for Vec<AccountDiff> {
    type Error = RpcError;

    fn try_from(raw: RawStateDiff) -> Result<Self, RpcError> {
        let empty = RawAccount::default();
        let addresses: BTreeSet<Address> = raw.pre.keys().chain(raw.post.keys()).copied().collect();
        let mut out = Vec::new();
        for address in addresses {
            let (pre, post) = (raw.pre.get(&address), raw.post.get(&address));
            let lifecycle = match (pre, post) {
                (None, _) => Some(Lifecycle::Created),
                (_, None) => Some(Lifecycle::Destroyed),
                _ => None,
            };
            let destroyed = post.is_none();
            let (pre, post) = (pre.unwrap_or(&empty), post.unwrap_or(&empty));
            let slots: BTreeSet<H256> = pre
                .storage
                .keys()
                .chain(post.storage.keys())
                .copied()
                .collect();
            let diff = AccountDiff {
                address,
                lifecycle,
                balance: change(pre.balance()?, post.balance()?, destroyed),
                nonce: change(pre.nonce()?, post.nonce()?, destroyed),
                // The code itself is compared, because new code can have the same size.
                code_size: change(pre.code()?, post.code()?, destroyed).map(|code| Change {
                    before: code.before.len(),
                    after: code.after.len(),
                }),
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
            };
            if diff.lifecycle.is_some()
                || diff.balance.is_some()
                || diff.nonce.is_some()
                || diff.code_size.is_some()
                || !diff.storage.is_empty()
            {
                out.push(diff);
            }
        }
        Ok(out)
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
        raw.try_into()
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
        let diff: Vec<AccountDiff> = raw.try_into().unwrap();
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
        assert_eq!(changed.storage[0].value.before, word("0x9").unwrap());
        assert_eq!(changed.storage[0].value.after, H256::ZERO);

        assert_eq!(destroyed.lifecycle, Some(Lifecycle::Destroyed));
        assert_eq!(created.lifecycle, Some(Lifecycle::Created));
        assert_eq!(changed.lifecycle, None);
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

    #[test]
    fn code_of_the_same_size_counts_and_unchanged_accounts_do_not() {
        let raw: RawStateDiff = serde_json::from_str(
            r#"{
              "pre": {
                "0x0000000000000000000000000000000000000001": {"balance":"0x5","code":"0xef01"},
                "0x0000000000000000000000000000000000000002": {"balance":"0x5"}
              },
              "post": {
                "0x0000000000000000000000000000000000000001": {"code":"0xef02"},
                "0x0000000000000000000000000000000000000002": {}
              }
            }"#,
        )
        .unwrap();
        let diff: Vec<AccountDiff> = raw.try_into().unwrap();
        assert_eq!(diff.len(), 1);
        assert_eq!(
            diff[0].code_size,
            Some(Change {
                before: 2,
                after: 2
            })
        );
    }

    #[test]
    fn a_malformed_balance_is_an_error() {
        let raw: RawStateDiff = serde_json::from_str(
            r#"{"pre":{"0x0000000000000000000000000000000000000001":{"balance":"0xzz"}},"post":{}}"#,
        )
        .unwrap();
        assert!(Vec::<AccountDiff>::try_from(raw).is_err());
    }
}
