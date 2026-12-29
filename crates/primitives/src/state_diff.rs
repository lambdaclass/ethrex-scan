use crate::{Address, H256};
use serde::{Deserialize, Serialize};

/// A value before and after a transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change<T> {
    pub before: T,
    pub after: T,
}

impl Change<H256> {
    /// Whether the value grew, and by how much, as unsigned 256-bit numbers.
    pub fn delta(&self) -> (bool, H256) {
        let grew = self.after.0 >= self.before.0;
        let (high, low) = if grew {
            (self.after.0, self.before.0)
        } else {
            (self.before.0, self.after.0)
        };
        let mut out = [0u8; 32];
        let mut borrow = false;
        for i in (0..32).rev() {
            let (byte, under) = high[i].overflowing_sub(low[i]);
            let (byte, under_borrow) = byte.overflowing_sub(u8::from(borrow));
            out[i] = byte;
            borrow = under || under_borrow;
        }
        (grew, H256(out))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotChange {
    pub slot: H256,
    #[serde(flatten)]
    pub value: Change<H256>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lifecycle {
    Created,
    Destroyed,
}

/// What a transaction changed in one account. Unchanged fields are `None`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountDiff {
    pub address: Address,
    pub lifecycle: Option<Lifecycle>,
    pub balance: Option<Change<H256>>,
    pub nonce: Option<Change<u64>>,
    /// Size of the code in bytes, if the code changed. New code can have the same size.
    pub code_size: Option<Change<usize>>,
    pub storage: Vec<SlotChange>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delta_borrows_across_bytes() {
        let word = |n: u128| {
            let mut w = [0u8; 32];
            w[16..].copy_from_slice(&n.to_be_bytes());
            H256(w)
        };
        let up = Change {
            before: word(0x01ff),
            after: word(0x0300),
        };
        assert_eq!(up.delta(), (true, word(0x0101)));
        let down = Change {
            before: up.after,
            after: up.before,
        };
        assert_eq!(down.delta(), (false, word(0x0101)));
    }
}
