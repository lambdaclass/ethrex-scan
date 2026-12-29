use ethrex_scan_primitives::Address;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tiny_keccak::{Hasher, Keccak};

use crate::value::{AbiType, DecodeBudget, decode_values, read_dynamic_bytes, split_types};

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

/// The canonical type of an ABI JSON parameter, with the members of a tuple spelled out as
/// selectors need them: `tuple[]` becomes `(address,uint256)[]`.
fn canonical_type(param: &Value) -> String {
    let ty = param.get("type").and_then(Value::as_str).unwrap_or("");
    let Some(suffix) = ty.strip_prefix("tuple") else {
        return ty.to_string();
    };
    let members: Vec<String> = param
        .get("components")
        .and_then(Value::as_array)
        .map(|items| items.iter().map(canonical_type).collect())
        .unwrap_or_default();
    format!("({}){suffix}", members.join(","))
}

fn parse_params(params: Option<&Value>) -> Vec<AbiParam> {
    params
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .enumerate()
                .map(|(idx, p)| AbiParam {
                    name: p
                        .get("name")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map_or_else(|| format!("arg{idx}"), str::to_string),
                    ty: canonical_type(p),
                })
                .collect()
        })
        .unwrap_or_default()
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

        let parse_params = |key: &str| parse_params(item.get(key));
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
    let func = function_from_signature(signature)?;
    decode_calldata_with_params(input, &func.name, signature, &func.inputs)
}

/// Builds a function from a signature like `transfer(address,uint256)`. Its parameters get
/// numbered names, and its outputs are not known.
pub fn function_from_signature(signature: &str) -> Option<AbiFunction> {
    let (name, rest) = signature.split_once('(')?;
    let types = rest.trim_end().strip_suffix(')')?;
    Some(AbiFunction {
        name: name.trim().to_string(),
        inputs: split_types(types)
            .into_iter()
            .enumerate()
            .map(|(i, ty)| AbiParam {
                name: format!("param{i}"),
                ty,
            })
            .collect(),
        outputs: Vec::new(),
        state_mutability: "nonpayable".to_string(),
        selector: function_selector(signature),
        signature: signature.to_string(),
    })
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

/// Decodes the ABI-encoded `data` of `params`. A value that cannot be decoded says so.
pub fn decode_abi_values(data: &[u8], params: &[AbiParam]) -> Vec<DecodedParam> {
    decode_abi_values_within(data, params, &mut DecodeBudget::default())
}

/// Like [`decode_abi_values`], for many values that together may not take more than `budget`.
pub fn decode_abi_values_within(
    data: &[u8],
    params: &[AbiParam],
    budget: &mut DecodeBudget,
) -> Vec<DecodedParam> {
    let types: Vec<_> = params.iter().map(|p| AbiType::parse(&p.ty)).collect();
    decode_values(data, &types, budget)
        .into_iter()
        .zip(params)
        .enumerate()
        .map(|(index, (value, param))| DecodedParam {
            index,
            name: param.name.clone(),
            ty: param.ty.clone(),
            value: value.unwrap_or_else(|| "<not decodable>".to_string()),
        })
        .collect()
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
        } else if ty.ends_with(']') || ty.starts_with('(') {
            return Err(format!(
                "{}: input type '{ty}' is not supported yet",
                param.name
            ));
        } else if ty == "address" {
            let addr: Address = trimmed
                .parse()
                .map_err(|e| format!("invalid address for {}: {e}", param.name))?;
            let mut word = [0u8; 32];
            word[12..32].copy_from_slice(&addr.0);
            head.extend_from_slice(&word);
        } else if ty == "bool" {
            let mut word = [0u8; 32];
            word[31] = match trimmed.to_ascii_lowercase().as_str() {
                "true" | "1" => 1,
                "false" | "0" => 0,
                _ => return Err(format!("invalid bool for {}: '{trimmed}'", param.name)),
            };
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

/// Decodes the revert data of a custom error with the errors of a contract's ABI.
pub fn decode_custom_error(data: &[u8], abi_json: &str) -> Option<String> {
    let selector: [u8; 4] = data.get(..4)?.try_into().ok()?;
    let items: Vec<Value> = serde_json::from_str(abi_json).ok()?;
    items.iter().find_map(|item| {
        if item.get("type").and_then(Value::as_str) != Some("error") {
            return None;
        }
        let name = item.get("name").and_then(Value::as_str)?;
        let params = parse_params(item.get("inputs"));
        let types: Vec<&str> = params.iter().map(|p| p.ty.as_str()).collect();
        if function_selector(&format!("{name}({})", types.join(","))) != selector {
            return None;
        }
        let args: Vec<String> = decode_abi_values(&data[4..], &params)
            .into_iter()
            .map(|p| format!("{}: {}", p.name, p.value))
            .collect();
        Some(format!("{name}({})", args.join(", ")))
    })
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
        && let Some(msg_bytes) = read_dynamic_bytes(&data[4..], 0)
    {
        return Some(format!("Error: {}", String::from_utf8_lossy(msg_bytes)));
    }
    // Panic(uint256) = 0x4e487b71
    if sel == [0x4e, 0x48, 0x7b, 0x71] && data.len() == 36 {
        let desc = match (data[4..35].iter().all(|&b| b == 0), data[35]) {
            (true, 0x01) => "Assertion violated",
            (true, 0x11) => "Arithmetic overflow or underflow",
            (true, 0x12) => "Division or modulo by zero",
            (true, 0x21) => "Invalid enum conversion",
            (true, 0x22) => "Corrupted storage byte array",
            (true, 0x31) => "Pop on empty array",
            (true, 0x32) => "Array index out of bounds",
            (true, 0x41) => "Out of memory",
            (true, 0x51) => "Zero-initialized function pointer call",
            _ => "Unknown panic code",
        };
        let hex = hex::encode(&data[4..]);
        let code = hex.trim_start_matches('0');
        return Some(format!("Panic(0x{code:0>2}): {desc}"));
    }
    Some(format!("CustomError(0x{})", hex::encode(sel)))
}

/// Decodes ABI-encoded string or legacy bytes32 string (e.g. MKR / old ERC-20 `name()`/`symbol()`).
pub fn decode_abi_string_or_bytes32(data: &[u8]) -> Option<String> {
    if data.len() >= 64
        && let Some(bytes) = read_dynamic_bytes(data, 0)
    {
        let s = String::from_utf8_lossy(bytes)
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
        panic_data[34] = 1;
        assert_eq!(
            decode_revert_reason(&panic_data).as_deref(),
            Some("Panic(0x111): Unknown panic code")
        );
    }
    #[test]
    fn struct_parameters_have_their_real_selector() {
        // Uniswap V3 SwapRouter.exactInputSingle, selector 0x414bf389.
        let abi = r#"[{"type":"function","name":"exactInputSingle","inputs":[{"name":"params","type":"tuple","components":[{"name":"tokenIn","type":"address"},{"name":"tokenOut","type":"address"},{"name":"fee","type":"uint24"},{"name":"recipient","type":"address"},{"name":"deadline","type":"uint256"},{"name":"amountIn","type":"uint256"},{"name":"amountOutMinimum","type":"uint256"},{"name":"sqrtPriceLimitX96","type":"uint160"}]}],"outputs":[]}]"#;
        let funcs = parse_abi_functions(abi);
        assert_eq!(funcs[0].selector, [0x41, 0x4b, 0xf3, 0x89]);
    }

    #[test]
    fn custom_errors_are_decoded_with_the_abi() {
        let abi = r#"[{"type":"error","name":"InsufficientAllowance","inputs":[{"name":"available","type":"uint256"},{"name":"required","type":"uint256"}]}]"#;
        let mut data = hex::decode("2a1b2dd8").unwrap();
        data.extend_from_slice(&[0u8; 63]);
        data.push(1);
        assert_eq!(
            decode_custom_error(&data, abi).as_deref(),
            Some("InsufficientAllowance(available: 0, required: 1)")
        );
    }

    #[test]
    fn arrays_are_refused_instead_of_encoded_as_one_word() {
        let func = AbiFunction {
            name: "f".into(),
            inputs: vec![AbiParam {
                name: "xs".into(),
                ty: "uint256[]".into(),
            }],
            outputs: vec![],
            state_mutability: "nonpayable".into(),
            selector: [0; 4],
            signature: "f(uint256[])".into(),
        };
        assert!(encode_function_call(&func, &["1".to_string()]).is_err());
    }
}
