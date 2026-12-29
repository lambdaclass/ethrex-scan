use chrono::{DateTime, Utc};

pub const WEI_PER_GWEI: u128 = 1_000_000_000;
pub const WEI_PER_ETH: u128 = 1_000_000_000_000_000_000;

pub fn format_eth(wei: u128) -> String {
    if wei == 0 {
        return "0".to_string();
    }
    let whole = wei / WEI_PER_ETH;
    let frac = wei % WEI_PER_ETH;
    if frac == 0 {
        return format_u64_commas(whole as u64);
    }
    let frac_str = format!("{frac:018}");
    let trimmed = frac_str.trim_end_matches('0');
    let capped = if trimmed.len() > 8 {
        &trimmed[..8]
    } else {
        trimmed
    };
    let capped = capped.trim_end_matches('0');
    if capped.is_empty() {
        if whole == 0 {
            "<0.00000001".to_string()
        } else {
            format_u64_commas(whole as u64)
        }
    } else {
        format!("{}.{}", format_u64_commas(whole as u64), capped)
    }
}

pub fn format_eth_short(wei: u128) -> String {
    if wei == 0 {
        return "0".to_string();
    }
    let whole = wei / WEI_PER_ETH;
    let frac = wei % WEI_PER_ETH;
    let frac_str = format!("{frac:018}");
    let capped = frac_str[..5].trim_end_matches('0');
    if capped.is_empty() {
        if whole == 0 {
            "<0.00001".to_string()
        } else {
            format_u64_commas(whole as u64)
        }
    } else {
        format!("{}.{}", format_u64_commas(whole as u64), capped)
    }
}

pub fn format_gwei(wei: u128) -> String {
    let gwei = wei as f64 / WEI_PER_GWEI as f64;
    if gwei >= 100.0 {
        format!("{gwei:.1}")
    } else if gwei >= 1.0 {
        format!("{gwei:.2}")
    } else if gwei == 0.0 {
        "0".to_string()
    } else if gwei >= 0.001 {
        format!("{gwei:.4}")
    } else {
        // Quiet networks have fees of a few wei.
        format_units_plain(wei, 9)
    }
}

/// An exact decimal amount without digit grouping, for files and APIs.
pub fn format_units_plain(amount: u128, decimals: usize) -> String {
    let digits = format!("{amount:0>width$}", width = decimals + 1);
    let (whole, fraction) = digits.split_at(digits.len() - decimals);
    match fraction.trim_end_matches('0') {
        "" => whole.to_string(),
        fraction => format!("{whole}.{fraction}"),
    }
}

/// A field of a CSV file. Quotes it if needed, and keeps spreadsheets from running text from a
/// contract as a formula.
pub fn csv_field(text: &str) -> String {
    let text = match text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        true => format!("'{text}"),
        false => text.to_string(),
    };
    match text.contains([',', '"', '\n', '\r']) {
        true => format!("\"{}\"", text.replace('"', "\"\"")),
        false => text,
    }
}

pub fn format_price_usd(price: f64) -> String {
    let whole = price.trunc().abs() as u64;
    let cents = ((price.fract().abs()) * 100.0).round() as u64;
    let (whole, cents) = if cents >= 100 {
        (whole + 1, 0)
    } else {
        (whole, cents)
    };
    format!("${}.{:02}", format_u64_commas(whole), cents)
}

/// Formats a wei amount in dollars, or `None` when no ETH price is known.
pub fn format_usd(wei: u128, eth_price_usd: Option<f64>) -> Option<String> {
    let eth_price_usd = eth_price_usd?;
    let eth = wei as f64 / WEI_PER_ETH as f64;
    let usd = eth * eth_price_usd;
    Some(if usd >= 1000.0 {
        let whole = usd.trunc() as u64;
        let cents = ((usd.fract().abs()) * 100.0).round() as u64;
        format!("${}.{:02}", format_u64_commas(whole), cents.min(99))
    } else if usd >= 0.01 || usd == 0.0 {
        format!("${usd:.2}")
    } else {
        "<$0.01".to_string()
    })
}

pub fn format_u64_commas(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

/// The decimal digits of an arbitrary-precision hex number, `None` if it is malformed.
fn decimal_digits(hex_val: &str) -> Option<String> {
    let digits = hex_val
        .strip_prefix("0x")
        .or_else(|| hex_val.strip_prefix("0X"))
        .unwrap_or(hex_val);
    // Least significant digit first.
    let mut decimal: Vec<u8> = vec![0];
    for ch in digits.trim_start_matches('0').chars() {
        let mut carry = ch.to_digit(16)?;
        for d in &mut decimal {
            let val = u32::from(*d) * 16 + carry;
            *d = (val % 10) as u8;
            carry = val / 10;
        }
        while carry > 0 {
            decimal.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    Some(decimal.iter().rev().map(|d| char::from(b'0' + d)).collect())
}

/// Formats an arbitrary-precision hex uint256 string with `decimals`, without rounding.
pub fn format_units_exact(hex_val: &str, decimals: u8) -> String {
    let Some(digits) = decimal_digits(hex_val) else {
        return hex_val.to_string();
    };
    let decimals = usize::from(decimals);
    let padded = format!("{digits:0>width$}", width = decimals + 1);
    let (whole, fraction) = padded.split_at(padded.len() - decimals);
    match fraction.trim_end_matches('0') {
        "" => insert_commas(whole),
        fraction => format!("{}.{fraction}", insert_commas(whole)),
    }
}

/// Formats a token amount exactly. Without known decimals, it is in the smallest unit and says so.
pub fn format_token_units(hex_val: &str, decimals: Option<u8>) -> String {
    match decimals {
        Some(decimals) => format_units_exact(hex_val, decimals),
        None => format!("{} smallest units of", format_units_exact(hex_val, 0)),
    }
}

/// Formats an arbitrary-precision hex uint256 string with `decimals`. Cuts long fractions, so it
/// is only for places where an approximate amount is enough.
pub fn format_token_amount(hex_val: &str, decimals: u8) -> String {
    let Some(dec) = decimal_digits(hex_val) else {
        return hex_val.to_string();
    };
    if dec == "0" {
        return dec;
    }
    let d = decimals as usize;
    if d == 0 {
        return insert_commas(&dec);
    }
    if dec.len() <= d {
        let zeros = "0".repeat(d - dec.len());
        let frac = format!("{zeros}{dec}");
        let capped = &frac[..frac.len().min(6)];
        let trimmed = capped.trim_end_matches('0');
        if trimmed.is_empty() {
            "<0.000001".to_string()
        } else {
            format!("0.{trimmed}")
        }
    } else {
        let (whole, frac) = dec.split_at(dec.len() - d);
        let capped = &frac[..frac.len().min(4)];
        let trimmed = capped.trim_end_matches('0');
        if trimmed.is_empty() {
            insert_commas(whole)
        } else {
            format!("{}.{trimmed}", insert_commas(whole))
        }
    }
}

fn insert_commas(digits: &str) -> String {
    let bytes = digits.as_bytes();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

pub fn format_age(timestamp: u64) -> String {
    let now = Utc::now().timestamp().max(0) as u64;
    let diff = now.saturating_sub(timestamp);
    if diff < 60 {
        format!("{diff} secs ago")
    } else if diff < 3600 {
        let mins = diff / 60;
        if mins == 1 {
            "1 min ago".to_string()
        } else {
            format!("{mins} mins ago")
        }
    } else if diff < 86400 {
        let hrs = diff / 3600;
        let mins = (diff % 3600) / 60;
        if mins == 0 {
            format!("{hrs} hrs ago")
        } else {
            format!("{hrs} hrs {mins} mins ago")
        }
    } else {
        let days = diff / 86400;
        let hrs = (diff % 86400) / 3600;
        format!("{days} days {hrs} hrs ago")
    }
}

/// The UTC calendar day of a timestamp, as `YYYY-MM-DD`.
pub fn format_utc_date(timestamp: u64) -> String {
    let dt = DateTime::<Utc>::from_timestamp(timestamp as i64, 0).unwrap_or_default();
    dt.format("%Y-%m-%d").to_string()
}

pub fn format_utc(timestamp: u64) -> String {
    DateTime::<Utc>::from_timestamp(timestamp as i64, 0)
        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
        .unwrap_or_else(|| timestamp.to_string())
}

pub fn format_utc_long(timestamp: u64) -> String {
    DateTime::<Utc>::from_timestamp(timestamp as i64, 0)
        .map(|dt| dt.format("%b-%d-%Y %I:%M:%S %p +UTC").to_string())
        .unwrap_or_else(|| timestamp.to_string())
}

pub fn parse_hex_u64(s: &str) -> u64 {
    let stripped = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    u64::from_str_radix(stripped, 16).unwrap_or(0)
}

pub fn parse_hex_u128(s: &str) -> u128 {
    let stripped = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    u128::from_str_radix(stripped, 16).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_amounts_keep_every_digit() {
        // 1,000,001 with six decimals.
        assert_eq!(format_units_exact("0xf4241", 6), "1.000001");
        assert_eq!(format_units_exact("0x1", 18), "0.000000000000000001");
        assert_eq!(format_units_exact("0x0", 18), "0");
        assert_eq!(format_units_exact("0xde0b6b3a7640000", 18), "1");
        assert_eq!(format_units_exact("0x1000", 0), "4,096");
        assert_eq!(format_token_units("0x7", None), "7 smallest units of");
        let max = format!("0x{}", "f".repeat(64));
        assert!(format_units_exact(&max, 18).ends_with(".584007913129639935"));
    }

    #[test]
    fn small_fees_are_not_shown_as_zero() {
        assert_eq!(format_gwei(8), "0.000000008");
        assert_eq!(format_gwei(0), "0");
        assert_eq!(format_gwei(21_100_000), "0.0211");
        assert_eq!(format_gwei(1_500_000_000), "1.50");
    }

    #[test]
    fn csv_values_stay_in_their_column() {
        assert_eq!(
            format_units_plain(1_000 * WEI_PER_ETH + 1, 18),
            "1000.000000000000000001"
        );
        assert_eq!(format_units_plain(0, 18), "0");
        assert_eq!(csv_field("a,\"b\""), "\"a,\"\"b\"\"\"");
        assert_eq!(csv_field("=1+1"), "'=1+1");
        assert_eq!(csv_field("transfer"), "transfer");
    }

    #[test]
    fn formats_eth_and_token_amounts() {
        assert_eq!(format_eth(1_500_000_000_000_000_000), "1.5");
        assert_eq!(format_eth(0), "0");
        assert_eq!(format_u64_commas(21_450_123), "21,450,123");
        // 1000 USDC = 1000 * 10^6 = 0x3b9aca00
        assert_eq!(format_token_amount("0x3b9aca00", 6), "1,000");
    }
}
