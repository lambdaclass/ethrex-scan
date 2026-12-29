use anyhow::{Context, Result, ensure};
use ethrex_scan_primitives::{Address, TokenHolder, TokenTransfer};
use std::collections::HashMap;

/// Transfers of one token that are added up to rank its holders.
pub(crate) const MAX_TRANSFERS: usize = 10_000;

/// Ranks the holders of a token by its indexed transfers. An error if they cannot be added up.
pub(crate) fn rank<'a>(
    transfers: impl Iterator<Item = &'a TokenTransfer>,
    limit: usize,
) -> Result<Vec<TokenHolder>> {
    let mut balances: HashMap<Address, i128> = HashMap::new();
    for (i, transfer) in transfers.enumerate() {
        ensure!(
            i < MAX_TRANSFERS,
            "the token has more than {MAX_TRANSFERS} transfers, too many to rank its holders"
        );
        let digits = transfer.amount_hex.trim_start_matches("0x");
        let amount = i128::from_str_radix(digits, 16)
            .context("the token has amounts that are too large to rank its holders")?;
        // Nets out first, so a transfer to oneself changes nothing.
        for (account, change) in [(transfer.from, -amount), (transfer.to, amount)] {
            if !account.is_zero() {
                let balance = balances.entry(account).or_default();
                *balance = balance
                    .checked_add(change)
                    .context("the balances of the token are too large to rank its holders")?;
            }
        }
    }
    // Below zero are accounts that spent tokens from before the first indexed block.
    let holders = balances.into_iter().filter_map(|(address, balance)| {
        let balance = u128::try_from(balance).ok().filter(|b| *b > 0)?;
        Some((address, balance))
    });
    let holders: Vec<(Address, u128)> = holders.collect();
    let total: f64 = holders.iter().map(|(_, b)| *b as f64).sum();
    let mut holders: Vec<TokenHolder> = holders
        .into_iter()
        .map(|(address, balance_raw)| TokenHolder {
            address,
            balance_raw,
            share_pct: balance_raw as f64 / total * 100.0,
        })
        .collect();
    holders.sort_by_key(|h| std::cmp::Reverse(h.balance_raw));
    holders.truncate(limit);
    Ok(holders)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ethrex_scan_primitives::{H256, TokenStandard};

    #[test]
    fn transfers_net_out() {
        let transfer = |from: u8, to: u8, amount: u8| TokenTransfer {
            standard: TokenStandard::Erc20,
            token_address: Address([7; 20]),
            from: Address([from; 20]),
            to: Address([to; 20]),
            amount_hex: format!("0x{amount:x}"),
            token_id_hex: None,
            block_number: 1,
            tx_hash: H256::ZERO,
            log_index: 0,
            timestamp: 0,
        };
        // 1 sends to itself, 2 had tokens before the index starts, 4 gives everything back.
        let transfers = [
            transfer(1, 1, 5),
            transfer(2, 3, 9),
            transfer(0, 4, 2),
            transfer(4, 3, 2),
        ];
        let holders = rank(transfers.iter(), 10).unwrap();
        let shown: Vec<_> = holders
            .iter()
            .map(|h| (h.address.0[0], h.balance_raw))
            .collect();
        assert_eq!(shown, [(3, 11)]);
    }
}
