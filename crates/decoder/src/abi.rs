use ethrex_scan_primitives::{Address, format_token_amount};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tiny_keccak::{Hasher, Keccak};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbiParam {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbiFunction {
    pub name: String,
    pub inputs: Vec<AbiParam>,
    pub outputs: Vec<AbiParam>,
    pub state_mutability: String,
    pub selector: [u8; 4],
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecodedParam {
    pub index: usize,
    pub name: String,
    pub ty: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecodedCalldata {
    pub function_name: String,
    pub signature: String,
    pub selector: String,
    pub params: Vec<DecodedParam>,
}

pub fn keccak256(data: &[u8]) -> [u8; 32] {
    let mut k = Keccak::v256();
    let mut out = [0u8; 32];
    k.update(data);
    k.finalize(&mut out);
    out
}

pub fn function_selector(signature: &str) -> [u8; 4] {
    let hash = keccak256(signature.as_bytes());
    [hash[0], hash[1], hash[2], hash[3]]
}

/// Parses an ABI JSON string into read & write functions.
pub fn parse_abi_functions(abi_json: &str) -> Vec<AbiFunction> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(abi_json) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        if item.get("type").and_then(|v| v.as_str()) != Some("function") {
            continue;
        }
        let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let state_mutability = item
            .get("stateMutability")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| {
                if item.get("constant").and_then(|v| v.as_bool()) == Some(true) {
                    "view"
                } else {
                    "nonpayable"
                }
            })
            .to_string();

        let parse_params = |key: &str| -> Vec<AbiParam> {
            item.get(key)
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .enumerate()
                        .map(|(idx, p)| AbiParam {
                            name: p
                                .get("name")
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.is_empty())
                                .map(|s| s.to_string())
                                .unwrap_or_else(|| format!("arg{idx}")),
                            ty: p
                                .get("type")
                                .and_then(|v| v.as_str())
                                .unwrap_or("bytes32")
                                .to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default()
        };

        let inputs = parse_params("inputs");
        let outputs = parse_params("outputs");
        let input_types: Vec<&str> = inputs.iter().map(|p| p.ty.as_str()).collect();
        let signature = format!("{name}({})", input_types.join(","));
        let selector = function_selector(&signature);
        out.push(AbiFunction {
            name: name.to_string(),
            inputs,
            outputs,
            state_mutability,
            selector,
            signature,
        });
    }
    out
}

/// Decodes calldata given a full Solidity signature like `transfer(address,uint256)`
/// or named ABI parameters.
pub fn decode_calldata_with_signature(input: &[u8], signature: &str) -> Option<DecodedCalldata> {
    if input.len() < 4 {
        return None;
    }
    let open = signature.find('(')?;
    let close = signature.rfind(')')?;
    let fn_name = signature[..open].trim().to_string();
    let types_str = signature[open + 1..close].trim();
    let params: Vec<AbiParam> = if types_str.is_empty() {
        Vec::new()
    } else {
        split_top_level_types(types_str)
            .into_iter()
            .enumerate()
            .map(|(i, ty)| AbiParam {
                name: format!("param{i}"),
                ty,
            })
            .collect()
    };
    decode_calldata_with_params(input, &fn_name, signature, &params)
}

pub fn decode_calldata_with_abi(input: &[u8], abi_json: &str) -> Option<DecodedCalldata> {
    if input.len() < 4 {
        return None;
    }
    let sel = [input[0], input[1], input[2], input[3]];
    let funcs = parse_abi_functions(abi_json);
    let func = funcs.into_iter().find(|f| f.selector == sel)?;
    decode_calldata_with_params(input, &func.name, &func.signature, &func.inputs)
}

fn decode_calldata_with_params(
    input: &[u8],
    fn_name: &str,
    signature: &str,
    params: &[AbiParam],
) -> Option<DecodedCalldata> {
    let data = &input[4..];
    let decoded = decode_abi_values(data, params);
    Some(DecodedCalldata {
        function_name: fn_name.to_string(),
        signature: signature.to_string(),
        selector: format!("0x{}", hex::encode(&input[..4])),
        params: decoded,
    })
}

pub fn decode_abi_values(data: &[u8], params: &[AbiParam]) -> Vec<DecodedParam> {
    let mut out = Vec::with_capacity(params.len());
    for (idx, param) in params.iter().enumerate() {
        let word_start = idx * 32;
        let val = if word_start + 32 <= data.len() {
            let word = &data[word_start..word_start + 32];
            decode_single_param(data, word, &param.ty)
        } else {
            "<truncated>".to_string()
        };
        out.push(DecodedParam {
            index: idx,
            name: param.name.clone(),
            ty: param.ty.clone(),
            value: val,
        });
    }
    out
}

fn decode_single_param(full_data: &[u8], word: &[u8], ty: &str) -> String {
    match ty {
        "address" => {
            let mut bytes = [0u8; 20];
            bytes.copy_from_slice(&word[12..32]);
            Address(bytes).to_checksum()
        }
        "bool" => {
            if word.iter().any(|&b| b != 0) {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        "string" => decode_dynamic_bytes(full_data, word)
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .unwrap_or_else(|| format!("0x{}", hex::encode(word))),
        "bytes" => decode_dynamic_bytes(full_data, word)
            .map(|b| format!("0x{}", hex::encode(b)))
            .unwrap_or_else(|| format!("0x{}", hex::encode(word))),
        t if t.starts_with("uint") => {
            let hx = hex::encode(word);
            format_token_amount(&hx, 0)
        }
        t if t.starts_with("int") => {
            if word[0] & 0x80 != 0 {
                // Negative two's complement display (hex + signed hint)
                format!("-0x{}", hex::encode(twos_complement(word)))
            } else {
                let hx = hex::encode(word);
                format_token_amount(&hx, 0)
            }
        }
        t if t.starts_with("bytes") => format!("0x{}", hex::encode(word)),
        _ => format!("0x{}", hex::encode(word)),
    }
}

fn twos_complement(word: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut carry = 1u16;
    for i in (0..32).rev() {
        let inv = (!word[i]) as u16 + carry;
        out[i] = (inv & 0xff) as u8;
        carry = inv >> 8;
    }
    out
}

fn decode_dynamic_bytes(full_data: &[u8], offset_word: &[u8]) -> Option<Vec<u8>> {
    let offset = word_to_usize(offset_word)?;
    if offset + 32 > full_data.len() {
        return None;
    }
    let len = word_to_usize(&full_data[offset..offset + 32])?;
    let start = offset + 32;
    if start + len > full_data.len() {
        return None;
    }
    Some(full_data[start..start + len].to_vec())
}

fn word_to_usize(word: &[u8]) -> Option<usize> {
    if word.len() != 32 || word[..24].iter().any(|&b| b != 0) {
        return None;
    }
    let mut arr = [0u8; 8];
    arr.copy_from_slice(&word[24..32]);
    Some(u64::from_be_bytes(arr) as usize)
}

/// Encodes calldata for interactive Read / Write Contract calls.
pub fn encode_function_call(func: &AbiFunction, raw_args: &[String]) -> Result<Vec<u8>, String> {
    if raw_args.len() != func.inputs.len() {
        return Err(format!(
            "expected {} argument(s), got {}",
            func.inputs.len(),
            raw_args.len()
        ));
    }
    let mut head = Vec::with_capacity(func.inputs.len() * 32);
    let mut tail = Vec::new();
    let head_len = func.inputs.len() * 32;

    for (param, raw) in func.inputs.iter().zip(raw_args.iter()) {
        let trimmed = raw.trim();
        let ty = param.ty.as_str();
        if ty == "string" || ty == "bytes" {
            let offset = head_len + tail.len();
            head.extend_from_slice(&u64_to_word(offset as u64));
            let bytes = if ty == "string" {
                trimmed.as_bytes().to_vec()
            } else {
                let s = trimmed
                    .strip_prefix("0x")
                    .or_else(|| trimmed.strip_prefix("0X"))
                    .unwrap_or(trimmed);
                hex::decode(s).map_err(|e| format!("invalid hex for {}: {e}", param.name))?
            };
            tail.extend_from_slice(&u64_to_word(bytes.len() as u64));
            tail.extend_from_slice(&bytes);
            let rem = bytes.len() % 32;
            if rem != 0 {
                tail.extend(std::iter::repeat_n(0u8, 32 - rem));
            }
        } else if ty == "address" {
            let addr: Address = trimmed
                .parse()
                .map_err(|e| format!("invalid address for {}: {e}", param.name))?;
            let mut word = [0u8; 32];
            word[12..32].copy_from_slice(&addr.0);
            head.extend_from_slice(&word);
        } else if ty == "bool" {
            let mut word = [0u8; 32];
            if trimmed.eq_ignore_ascii_case("true") || trimmed == "1" {
                word[31] = 1;
            }
            head.extend_from_slice(&word);
        } else if ty.starts_with("uint") || ty.starts_with("int") {
            let word = decimal_or_hex_to_word(trimmed)
                .map_err(|e| format!("invalid integer for {}: {e}", param.name))?;
            head.extend_from_slice(&word);
        } else if ty.starts_with("bytes") {
            let s = trimmed
                .strip_prefix("0x")
                .or_else(|| trimmed.strip_prefix("0X"))
                .unwrap_or(trimmed);
            let bytes =
                hex::decode(s).map_err(|e| format!("invalid bytes for {}: {e}", param.name))?;
            if bytes.len() > 32 {
                return Err(format!("value too long for {ty}"));
            }
            let mut word = [0u8; 32];
            word[..bytes.len()].copy_from_slice(&bytes);
            head.extend_from_slice(&word);
        } else {
            return Err(format!("unsupported input type '{ty}' in quick encoder"));
        }
    }

    let mut out = Vec::with_capacity(4 + head.len() + tail.len());
    out.extend_from_slice(&func.selector);
    out.extend_from_slice(&head);
    out.extend_from_slice(&tail);
    Ok(out)
}

fn u64_to_word(v: u64) -> [u8; 32] {
    let mut word = [0u8; 32];
    word[24..32].copy_from_slice(&v.to_be_bytes());
    word
}

fn decimal_or_hex_to_word(s: &str) -> Result<[u8; 32], String> {
    if let Some(hx) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        let padded = if hx.len() % 2 == 1 {
            format!("0{hx}")
        } else {
            hx.to_string()
        };
        let bytes = hex::decode(padded).map_err(|e| e.to_string())?;
        if bytes.len() > 32 {
            return Err("exceeds 32 bytes".to_string());
        }
        let mut word = [0u8; 32];
        word[32 - bytes.len()..].copy_from_slice(&bytes);
        return Ok(word);
    }
    // Arbitrary-precision decimal string -> 32-byte big-endian uint256
    let mut word = [0u8; 32];
    for ch in s.chars() {
        let Some(digit) = ch.to_digit(10) else {
            return Err(format!("invalid decimal character '{ch}'"));
        };
        let mut carry = digit;
        for b in word.iter_mut().rev() {
            let val = (*b as u32) * 10 + carry;
            *b = (val & 0xff) as u8;
            carry = val >> 8;
        }
        if carry != 0 {
            return Err("integer overflow (> uint256)".to_string());
        }
    }
    Ok(word)
}

/// Decodes EVM revert data (`Error(string)`, `Panic(uint256)`, or raw custom error).
pub fn decode_revert_reason(data: &[u8]) -> Option<String> {
    if data.len() < 4 {
        return None;
    }
    let sel = &data[..4];
    // Error(string) = 0x08c379a0
    if sel == [0x08, 0xc3, 0x79, 0xa0]
        && data.len() >= 68
        && let Some(msg_bytes) = decode_dynamic_bytes(&data[4..], &data[4..36])
    {
        return Some(format!("Error: {}", String::from_utf8_lossy(&msg_bytes)));
    }
    // Panic(uint256) = 0x4e487b71
    if sel == [0x4e, 0x48, 0x7b, 0x71] && data.len() >= 36 {
        let code = data[35];
        let desc = match code {
            0x01 => "Assertion violated",
            0x11 => "Arithmetic overflow or underflow",
            0x12 => "Division or modulo by zero",
            0x21 => "Invalid enum conversion",
            0x22 => "Corrupted storage byte array",
            0x31 => "Pop on empty array",
            0x32 => "Array index out of bounds",
            0x41 => "Out of memory",
            0x51 => "Zero-initialized function pointer call",
            _ => "Unknown panic code",
        };
        return Some(format!("Panic(0x{code:02x}): {desc}"));
    }
    Some(format!("CustomError(0x{})", hex::encode(sel)))
}

/// Decodes ABI-encoded string or legacy bytes32 string (e.g. MKR / old ERC-20 `name()`/`symbol()`).
pub fn decode_abi_string_or_bytes32(data: &[u8]) -> Option<String> {
    if data.len() >= 64
        && let Some(bytes) = decode_dynamic_bytes(data, &data[..32])
    {
        let s = String::from_utf8_lossy(&bytes)
            .trim_matches('\0')
            .trim()
            .to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    if data.len() == 32 {
        let s = String::from_utf8_lossy(data)
            .trim_matches('\0')
            .trim()
            .to_string();
        if !s.is_empty() && s.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
            return Some(s);
        }
    }
    None
}

fn split_top_level_types(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(s[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    let tail = s[start..].trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_decodes_erc20_transfer() {
        let abi = r#"[{"type":"function","name":"transfer","stateMutability":"nonpayable","inputs":[{"name":"to","type":"address"},{"name":"amount","type":"uint256"}],"outputs":[{"name":"","type":"bool"}]}]"#;
        let funcs = parse_abi_functions(abi);
        assert_eq!(funcs.len(), 1);
        assert_eq!(funcs[0].selector, [0xa9, 0x05, 0x9c, 0xbb]);

        let encoded = encode_function_call(
            &funcs[0],
            &[
                "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045".to_string(),
                "1000000".to_string(),
            ],
        )
        .unwrap();
        let decoded = decode_calldata_with_abi(&encoded, abi).unwrap();
        assert_eq!(decoded.function_name, "transfer");
        assert_eq!(
            decoded.params[0].value,
            "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"
        );
        assert_eq!(decoded.params[1].value, "1,000,000");
    }

    #[test]
    fn decodes_solidity_panic_and_error() {
        let mut panic_data = vec![0x4e, 0x48, 0x7b, 0x71];
        panic_data.extend_from_slice(&[0u8; 31]);
        panic_data.push(0x11);
        assert_eq!(
            decode_revert_reason(&panic_data).as_deref(),
            Some("Panic(0x11): Arithmetic overflow or underflow")
        );
    }
}
