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
    let mut balances: HashMap<Address, u128> = HashMap::new();
    for (i, transfer) in transfers.enumerate() {
        ensure!(
            i < MAX_TRANSFERS,
            "the token has more than {MAX_TRANSFERS} transfers, too many to rank its holders"
        );
        let digits = transfer.amount_hex.trim_start_matches("0x");
        let amount = u128::from_str_radix(digits, 16)
            .context("the token has amounts that are too large to rank its holders")?;
        if !transfer.from.is_zero() {
            // The holder can have tokens from before the first indexed block.
            let balance = balances.entry(transfer.from).or_default();
            *balance = balance.saturating_sub(amount);
        }
        if !transfer.to.is_zero() {
            let balance = balances.entry(transfer.to).or_default();
            *balance = balance
                .checked_add(amount)
                .context("the balances of the token are too large to rank its holders")?;
        }
    }
    let total: f64 = balances.values().map(|b| *b as f64).sum();
    let mut holders: Vec<TokenHolder> = balances
        .into_iter()
        .filter(|(_, balance)| *balance > 0)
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
