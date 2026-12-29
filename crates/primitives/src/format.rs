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

/// Formats an arbitrary-precision hex uint256 string with `decimals`.
pub fn format_token_amount(hex_val: &str, decimals: u8) -> String {
    let stripped = hex_val
        .strip_prefix("0x")
        .or_else(|| hex_val.strip_prefix("0X"))
        .unwrap_or(hex_val)
        .trim_start_matches('0');
    if stripped.is_empty() {
        return "0".to_string();
    }
    // Convert hex to decimal string via simple base-10 doubling/mul16
    let mut dec_digits: Vec<u8> = vec![0];
    for ch in stripped.chars() {
        let Some(nib) = ch.to_digit(16) else {
            return hex_val.to_string();
        };
        let mut carry = nib;
        for d in &mut dec_digits {
            let val = (*d as u32) * 16 + carry;
            *d = (val % 10) as u8;
            carry = val / 10;
        }
        while carry > 0 {
            dec_digits.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    let dec: String = dec_digits
        .into_iter()
        .rev()
        .map(|d| (b'0' + d) as char)
        .collect();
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
