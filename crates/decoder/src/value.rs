//! Recursive ABI value decoding, following the head/tail layout of the Solidity ABI.
//!
//! The input is untrusted: every offset and length is checked, and the output is bounded.

use ethrex_scan_primitives::{Address, format_token_amount};

/// Longest text of one decoded value. The rest is replaced by an ellipsis.
const MAX_VALUE_CHARS: usize = 4096;
/// Deepest nesting of arrays and tuples that is decoded.
const MAX_DEPTH: usize = 16;
/// Work that may still be spent on decoding, in 32-byte words. Values can share offsets, so a
/// small input can stand for a very large output. Everything on one page shares a budget.
#[derive(Debug)]
pub struct DecodeBudget(usize);

impl DecodeBudget {
    pub const fn new(words: usize) -> Self {
        Self(words)
    }

    fn spend(&mut self, words: usize) -> Option<()> {
        self.0 = self.0.checked_sub(words)?;
        Some(())
    }
}

impl Default for DecodeBudget {
    fn default() -> Self {
        Self::new(4096)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AbiType {
    Address,
    Bool,
    /// The number of bits.
    Uint(usize),
    Int(usize),
    FixedBytes(usize),
    Bytes,
    String,
    Array(Box<AbiType>),
    FixedArray(Box<AbiType>, usize),
    Tuple(Vec<AbiType>),
}

impl AbiType {
    /// Parses a canonical type such as `uint256`, `address[]` or `(address,uint24)[2]`.
    pub(crate) fn parse(ty: &str) -> Option<Self> {
        Self::parse_nested(ty.trim(), 0)
    }

    fn parse_nested(ty: &str, depth: usize) -> Option<Self> {
        if depth > MAX_DEPTH {
            return None;
        }
        if let Some(rest) = ty.strip_suffix(']') {
            let open = rest.rfind('[')?;
            let inner = Box::new(Self::parse_nested(&rest[..open], depth + 1)?);
            return match &rest[open + 1..] {
                "" => Some(Self::Array(inner)),
                n => Some(Self::FixedArray(inner, n.parse().ok()?)),
            };
        }
        if let Some(inner) = ty.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
            return split_types(inner)
                .into_iter()
                .map(|t| Self::parse_nested(&t, depth + 1))
                .collect::<Option<Vec<_>>>()
                .map(Self::Tuple);
        }
        let bits = |digits: &str| match digits {
            "" => Some(256),
            _ => digits
                .parse::<usize>()
                .ok()
                .filter(|b| (8..=256).contains(b) && b.is_multiple_of(8)),
        };
        if let Some(digits) = ty.strip_prefix("uint") {
            return bits(digits).map(Self::Uint);
        }
        if let Some(digits) = ty.strip_prefix("int") {
            return bits(digits).map(Self::Int);
        }
        match ty {
            "address" => Some(Self::Address),
            "bool" => Some(Self::Bool),
            "string" => Some(Self::String),
            "bytes" => Some(Self::Bytes),
            // An external function pointer: an address and a selector.
            "function" => Some(Self::FixedBytes(24)),
            _ => match ty.strip_prefix("bytes")?.parse() {
                Ok(n @ 1..=32) => Some(Self::FixedBytes(n)),
                _ => None,
            },
        }
    }

    fn is_dynamic(&self) -> bool {
        match self {
            Self::Bytes | Self::String | Self::Array(_) => true,
            Self::FixedArray(inner, _) => inner.is_dynamic(),
            Self::Tuple(items) => items.iter().any(Self::is_dynamic),
            _ => false,
        }
    }

    /// Bytes this type takes in the head of its enclosing value.
    fn head_size(&self) -> Option<usize> {
        if self.is_dynamic() {
            return Some(32);
        }
        match self {
            Self::FixedArray(inner, n) => inner.head_size()?.checked_mul(*n),
            Self::Tuple(items) => items
                .iter()
                .try_fold(0usize, |sum, t| sum.checked_add(t.head_size()?)),
            _ => Some(32),
        }
    }
}

/// Splits `a,(b,c),d` at the commas that are not inside parentheses.
pub(crate) fn split_types(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(s[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    if !s[start..].trim().is_empty() {
        out.push(s[start..].trim().to_string());
    }
    out
}

/// Decodes the values of `types` from ABI-encoded `data`. An entry is `None` when its type is
/// not known or the data does not contain a valid encoding of it.
pub(crate) fn decode_values(
    data: &[u8],
    types: &[Option<AbiType>],
    budget: &mut DecodeBudget,
) -> Vec<Option<String>> {
    // With an unknown type, the size of the head is not known, so offsets are only checked
    // against the part before it.
    let head_size = types
        .iter()
        .map_while(|ty| ty.as_ref()?.head_size())
        .fold(0usize, usize::saturating_add);
    let mut head = Some(0usize);
    types
        .iter()
        .map(|ty| {
            // After an unknown type, the position of the next value is not known either.
            let (at, Some(ty)) = (head?, ty) else {
                head = None;
                return None;
            };
            head = ty.head_size().and_then(|size| at.checked_add(size));
            decode_at(data, head_size, at, ty, budget).map(truncate)
        })
        .collect()
}

/// Decodes one value whose head is at `at` in `frame`. Offsets are relative to `frame` and point
/// behind its head, which takes `head_size` bytes.
fn decode_at(
    frame: &[u8],
    head_size: usize,
    at: usize,
    ty: &AbiType,
    budget: &mut DecodeBudget,
) -> Option<String> {
    if ty.is_dynamic() {
        let offset = read_usize(frame, at)?;
        if offset < head_size {
            return None;
        }
        decode_body(frame.get(offset..)?, ty, budget)
    } else {
        decode_body(frame.get(at..)?, ty, budget)
    }
}

/// Decodes a value whose encoding starts at the beginning of `body`. Unused bits have to be what
/// the ABI says, because contracts refuse anything else.
fn decode_body(body: &[u8], ty: &AbiType, budget: &mut DecodeBudget) -> Option<String> {
    budget.spend(1)?;
    let word = || body.get(..32);
    let all = |bytes: &[u8], value: u8| bytes.iter().all(|&b| b == value);
    Some(match ty {
        AbiType::Address => {
            let word = word()?;
            if !all(&word[..12], 0) {
                return None;
            }
            Address(word[12..].try_into().ok()?).to_checksum()
        }
        AbiType::Bool => match word()? {
            w if all(&w[..31], 0) && w[31] <= 1 => (w[31] == 1).to_string(),
            _ => return None,
        },
        AbiType::Uint(bits) => {
            let word = word()?;
            if !all(&word[..32 - bits / 8], 0) {
                return None;
            }
            format_token_amount(&hex::encode(word), 0)
        }
        AbiType::Int(bits) => {
            let word = word()?;
            let (padding, value) = word.split_at(32 - bits / 8);
            let negative = value[0] & 0x80 != 0;
            if !all(padding, if negative { 0xff } else { 0 }) {
                return None;
            }
            if negative {
                let magnitude = hex::encode(negate(word));
                format!("-{}", format_token_amount(&magnitude, 0))
            } else {
                format_token_amount(&hex::encode(word), 0)
            }
        }
        AbiType::FixedBytes(n) => {
            let (value, padding) = word()?.split_at(*n);
            if !all(padding, 0) {
                return None;
            }
            format!("0x{}", hex::encode(value))
        }
        AbiType::Bytes | AbiType::String => {
            // Only what can be shown is copied, and it counts against the budget, so many
            // elements that point to one large value stay cheap.
            let bytes = read_bytes(body)?;
            let shown = &bytes[..bytes.len().min(MAX_VALUE_CHARS)];
            budget.spend(shown.len() / 32)?;
            let more = if shown.len() < bytes.len() { "…" } else { "" };
            match ty {
                AbiType::String => format!("{}{more}", String::from_utf8_lossy(shown)),
                _ => format!("0x{}{more}", hex::encode(shown)),
            }
        }
        AbiType::Array(inner) => {
            let len = read_usize(body, 0)?;
            let head_size = inner.head_size()?.checked_mul(len)?;
            let items = std::iter::repeat_n(&**inner, len);
            format!(
                "[{}]",
                decode_list(body.get(32..)?, head_size, items, budget)?
            )
        }
        AbiType::FixedArray(inner, n) => {
            let head_size = inner.head_size()?.checked_mul(*n)?;
            let items = std::iter::repeat_n(&**inner, *n);
            format!("[{}]", decode_list(body, head_size, items, budget)?)
        }
        AbiType::Tuple(types) => {
            let head_size = types
                .iter()
                .try_fold(0usize, |sum, t| sum.checked_add(t.head_size()?))?;
            format!("({})", decode_list(body, head_size, types.iter(), budget)?)
        }
    })
}

fn decode_list<'a>(
    frame: &[u8],
    head_size: usize,
    types: impl Iterator<Item = &'a AbiType>,
    budget: &mut DecodeBudget,
) -> Option<String> {
    let mut at = 0usize;
    let mut items = Vec::new();
    for ty in types {
        let item = decode_at(frame, head_size, at, ty, budget)?;
        items.push(match ty {
            // Quoted, because a text can contain the separator or be empty.
            AbiType::String => format!("{item:?}"),
            _ => item,
        });
        at = at.checked_add(ty.head_size()?)?;
    }
    Some(items.join(", "))
}

fn read_usize(data: &[u8], at: usize) -> Option<usize> {
    let word = data.get(at..at.checked_add(32)?)?;
    if word[..24].iter().any(|&b| b != 0) {
        return None;
    }
    usize::try_from(u64::from_be_bytes(word[24..].try_into().ok()?)).ok()
}

/// Reads a length-prefixed byte string at the beginning of `body`.
pub(crate) fn read_bytes(body: &[u8]) -> Option<&[u8]> {
    let len = read_usize(body, 0)?;
    body.get(32..32usize.checked_add(len)?)
}

/// Follows the offset at `at` to a length-prefixed byte string.
pub(crate) fn read_dynamic_bytes(data: &[u8], at: usize) -> Option<&[u8]> {
    read_bytes(data.get(read_usize(data, at)?..)?)
}

/// The magnitude of a negative two's complement word.
fn negate(word: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut carry = 1u16;
    for (out, byte) in out.iter_mut().zip(word).rev() {
        let sum = u16::from(!byte) + carry;
        *out = sum as u8;
        carry = sum >> 8;
    }
    out
}

fn truncate(mut value: String) -> String {
    if let Some((end, _)) = value.char_indices().nth(MAX_VALUE_CHARS) {
        value.truncate(end);
        value.push('…');
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(types: &[&str], words: &[&str]) -> Vec<Option<String>> {
        let data: Vec<u8> = words
            .iter()
            .flat_map(|w| hex::decode(format!("{w:0>64}")).unwrap())
            .collect();
        let types: Vec<_> = types.iter().map(|t| AbiType::parse(t)).collect();
        decode_values(&data, &types, &mut DecodeBudget::default())
    }

    fn some(values: &[&str]) -> Vec<Option<String>> {
        values.iter().map(|v| Some(v.to_string())).collect()
    }

    #[test]
    fn static_tuples_and_arrays_take_several_words_in_the_head() {
        assert_eq!(
            decode(
                &["(uint256,bool)", "uint8[2]", "uint256"],
                &["7", "1", "2", "3", "9"]
            ),
            some(&["(7, true)", "[2, 3]", "9"])
        );
    }

    #[test]
    fn nested_dynamic_values_use_offsets_of_their_own_frame() {
        // (uint256, string)[] with one element, then a uint256.
        assert_eq!(
            decode(
                &["(uint256,string)[]", "uint256"],
                &[
                    "40",
                    "5",  // head: offset of the array, 5
                    "1",  // length
                    "20", // offset of the first tuple
                    "2a",
                    "40", // tuple head: 42, offset of the string
                    "2",  // string length
                    "6869000000000000000000000000000000000000000000000000000000000000",
                ]
            ),
            some(&["[(42, \"hi\")]", "5"])
        );
    }

    #[test]
    fn texts_in_lists_keep_their_limits() {
        let text = |s: &str| format!("{:0<64}", hex::encode(s));
        let one = |len: &str, s: &str| decode(&["string[]"], &["20", "1", "20", len, &text(s)]);
        assert_eq!(one("0", ""), some(&["[\"\"]"]));
        assert_eq!(one("4", "a, b"), some(&["[\"a, b\"]"]));
        assert_eq!(one("1", "\""), some(&["[\"\\\"\"]"]));
        assert_eq!(decode(&["string[]"], &["20", "0"]), some(&["[]"]));
        assert_eq!(
            decode(&["string"], &["20", "4", &text("a, b")]),
            some(&["a, b"])
        );
    }

    #[test]
    fn negative_integers_are_decimal() {
        assert_eq!(decode(&["int24"], &[&"f".repeat(64)]), some(&["-1"]));
    }

    #[test]
    fn hostile_offsets_and_lengths_are_rejected() {
        let max = "ffffffffffffffff";
        assert_eq!(decode(&["bytes"], &[max]), vec![None]);
        assert_eq!(decode(&["bytes"], &["20", max]), vec![None]);
        assert_eq!(decode(&["uint256[]"], &["20", max]), vec![None]);
        // Every element points back to the array, which would otherwise never end.
        assert_eq!(decode(&["string[][]"], &["0", "0", "0"]), vec![None]);
        assert_eq!(decode(&["()[]"], &["20", max]), vec![None]);
        assert_eq!(decode(&["uint256"], &[]), vec![None]);
    }

    #[test]
    fn values_outside_their_type_are_rejected() {
        let ff = "f".repeat(64);
        for (ty, word) in [
            ("uint8", "100"),
            ("int8", "ff"),
            ("int8", "80"),
            ("bool", "2"),
            ("address", ff.as_str()),
            ("bytes4", "1"),
            // Points at its own head.
            ("string", "0"),
        ] {
            assert_eq!(decode(&[ty], &[word]), vec![None], "{ty}");
        }
        assert_eq!(decode(&["int8"], &[&ff]), some(&["-1"]));
        assert_eq!(
            decode(&["uint8", "int8"], &["ff", "7f"]),
            some(&["255", "127"])
        );
    }

    #[test]
    fn values_share_one_budget() {
        let types = [Some(AbiType::Uint(256)), Some(AbiType::Uint(256))];
        let mut budget = DecodeBudget::new(1);
        assert_eq!(
            decode_values(&[0; 64], &types, &mut budget),
            vec![Some("0".to_string()), None]
        );
    }

    #[test]
    fn values_after_an_unknown_type_are_not_guessed() {
        assert_eq!(decode(&["weird", "uint256"], &["1", "2"]), vec![None, None]);
        assert_eq!(AbiType::parse("uint7"), None);
        assert_eq!(AbiType::parse("bytes33"), None);
    }
}
