use anyhow::{Context, Result};
use ethrex_scan_primitives::{Address, ContractInfo, ContractSourceFile, H256};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::process::Stdio;
use std::time::Duration;
use tiny_keccak::{Hasher, Keccak};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BytecodeMatch {
    /// Full runtime bytecode matches byte-for-byte (including CBOR metadata hash).
    Exact,
    /// Runtime bytecode matches after stripping CBOR metadata and/or masking Solidity immutables.
    Partial,
    /// Bytecode does not match.
    Mismatch,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct ImmutableRange {
    pub start: usize,
    pub length: usize,
}

#[derive(Debug, Clone)]
pub struct SolcVerifyRequest {
    pub address: Address,
    pub source_code: String,
    pub contract_name: String,
    pub code_format: String,
    pub compiler_version: String,
    pub optimizer_enabled: bool,
    pub optimizer_runs: u32,
    pub evm_version: Option<String>,
}

/// Strips the trailing Solidity/Vyper CBOR metadata block (RFC 8949 + 2-byte big-endian length suffix)
/// from deployed EVM runtime bytecode, if present and well-formed.
pub fn strip_cbor_metadata(bytecode: &[u8]) -> &[u8] {
    if bytecode.len() < 4 {
        return bytecode;
    }
    let meta_len =
        u16::from_be_bytes([bytecode[bytecode.len() - 2], bytecode[bytecode.len() - 1]]) as usize;
    let total_suffix = meta_len + 2;
    if meta_len < 4 || total_suffix >= bytecode.len() {
        return bytecode;
    }
    let cbor_start = bytecode.len() - total_suffix;
    let first = bytecode[cbor_start];
    // Solidity CBOR metadata is always a CBOR map (major type 5: 0xa1..=0xbf)
    if (0xa1..=0xbf).contains(&first) {
        let cbor_slice = &bytecode[cbor_start..bytecode.len() - 2];
        // Verify well-known Solidity metadata keys ("ipfs", "bzzr0", "bzzr1", "solc")
        if contains_subslice(cbor_slice, b"ipfs")
            || contains_subslice(cbor_slice, b"bzzr")
            || contains_subslice(cbor_slice, b"solc")
        {
            return &bytecode[..cbor_start];
        }
    }
    bytecode
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Computes the Keccak-256 hash of CBOR-stripped runtime bytecode for Similar Contracts matching.
pub fn compute_normalized_code_hash(bytecode: &[u8]) -> H256 {
    let stripped = strip_cbor_metadata(bytecode);
    let mut keccak = Keccak::v256();
    let mut out = [0u8; 32];
    keccak.update(stripped);
    keccak.finalize(&mut out);
    H256(out)
}

/// Compares locally compiled `deployedBytecode` against on-chain `eth_getCode` bytecode,
/// supporting CBOR metadata stripping and Solidity `immutableReferences` masking.
pub fn compare_deployed_bytecode(
    compiled: &[u8],
    onchain: &[u8],
    immutables: &[ImmutableRange],
) -> BytecodeMatch {
    if compiled.is_empty() || onchain.is_empty() {
        return BytecodeMatch::Mismatch;
    }
    if compiled == onchain {
        return BytecodeMatch::Exact;
    }

    let c_stripped = strip_cbor_metadata(compiled);
    let o_stripped = strip_cbor_metadata(onchain);
    if c_stripped == o_stripped {
        return BytecodeMatch::Partial;
    }

    if !immutables.is_empty() && c_stripped.len() == o_stripped.len() {
        let mut c_masked = c_stripped.to_vec();
        let mut o_masked = o_stripped.to_vec();
        for range in immutables {
            let end = range.start.saturating_add(range.length);
            if end <= c_masked.len() {
                c_masked[range.start..end].fill(0);
                o_masked[range.start..end].fill(0);
            }
        }
        if c_masked == o_masked {
            return BytecodeMatch::Partial;
        }
    }

    BytecodeMatch::Mismatch
}

/// Builds a `solc --standard-json` input payload from either single-file Solidity or
/// Etherscan/Foundry `solidity-standard-json-input` (including `{{...}}` double-braced JSON).
pub fn build_standard_json_input(
    req: &SolcVerifyRequest,
) -> Result<(Value, Vec<ContractSourceFile>)> {
    let trimmed = req.source_code.trim();
    let is_std_json = req
        .code_format
        .eq_ignore_ascii_case("solidity-standard-json-input")
        || trimmed.starts_with("{{")
        || (trimmed.starts_with('{') && trimmed.contains("\"sources\""));

    if is_std_json {
        // Etherscan wraps standard-json-input in double braces `{{ ... }}`
        let unwrapped = if trimmed.starts_with("{{") && trimmed.ends_with("}}") {
            &trimmed[1..trimmed.len() - 1]
        } else {
            trimmed
        };
        let mut val: Value =
            serde_json::from_str(unwrapped).context("invalid solidity-standard-json-input JSON")?;

        // Ensure `settings.outputSelection` requests ABI + deployedBytecode + immutableReferences
        let settings = val
            .as_object_mut()
            .context("standard-json-input must be a JSON object")?
            .entry("settings")
            .or_insert_with(|| json!({}));
        if let Some(s_obj) = settings.as_object_mut() {
            s_obj.insert(
                "outputSelection".to_string(),
                json!({
                    "*": {
                        "*": [
                            "abi",
                            "evm.deployedBytecode.object",
                            "evm.deployedBytecode.immutableReferences"
                        ]
                    }
                }),
            );
        }

        let mut files = Vec::new();
        if let Some(sources) = val.get("sources").and_then(|s| s.as_object()) {
            for (path, entry) in sources {
                if let Some(content) = entry.get("content").and_then(|c| c.as_str()) {
                    files.push(ContractSourceFile {
                        path: path.clone(),
                        content: content.to_string(),
                    });
                }
            }
        }
        return Ok((val, files));
    }

    // Single-file Solidity source
    let file_name = if req.contract_name.ends_with(".sol") {
        req.contract_name.clone()
    } else {
        let base = req.contract_name.rsplit(':').next().unwrap_or("Contract");
        format!("{base}.sol")
    };

    let mut settings = serde_json::Map::new();
    settings.insert(
        "optimizer".to_string(),
        json!({
            "enabled": req.optimizer_enabled,
            "runs": req.optimizer_runs,
        }),
    );
    if let Some(evm) = req
        .evm_version
        .as_deref()
        .filter(|e| !e.is_empty() && !e.eq_ignore_ascii_case("default"))
    {
        settings.insert("evmVersion".to_string(), json!(evm));
    }
    settings.insert(
        "outputSelection".to_string(),
        json!({
            "*": {
                "*": [
                    "abi",
                    "evm.deployedBytecode.object",
                    "evm.deployedBytecode.immutableReferences"
                ]
            }
        }),
    );

    let input = json!({
        "language": "Solidity",
        "sources": {
            &file_name: {
                "content": req.source_code,
            }
        },
        "settings": settings,
    });
    let files = vec![ContractSourceFile {
        path: file_name,
        content: req.source_code.clone(),
    }];
    Ok((input, files))
}

/// Checks whether a local `solc` binary is available and returns its version string.
pub async fn detect_solc_version() -> Option<String> {
    let bin = std::env::var("SOLC_BIN").unwrap_or_else(|_| "solc".to_string());
    let output = Command::new(&bin)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .find(|l| l.starts_with("Version:"))
        .map(|l| l.trim_start_matches("Version:").trim().to_string())
}

/// Compiles submitted Solidity source locally via `solc --standard-json` (sandboxed: no filesystem
/// import paths, strict 15-second timeout) and verifies compiled runtime bytecode against `onchain_bytecode`.
pub async fn verify_with_solc(
    req: &SolcVerifyRequest,
    onchain_bytecode: &[u8],
) -> Result<ContractInfo> {
    if onchain_bytecode.is_empty() {
        anyhow::bail!("no contract bytecode deployed at {}", req.address);
    }

    let (std_input, source_files) = build_standard_json_input(req)?;
    let input_bytes = serde_json::to_vec(&std_input)?;

    let bin = std::env::var("SOLC_BIN").unwrap_or_else(|_| "solc".to_string());
    let mut child = Command::new(&bin)
        .arg("--standard-json")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| {
            format!(
                "local solc binary '{bin}' not found (install solc or set SOLC_BIN for local compilation)"
            )
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&input_bytes).await?;
    }

    let output = tokio::time::timeout(Duration::from_secs(15), child.wait_with_output())
        .await
        .context("solc compilation timed out after 15s")??;

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let parsed: Value = serde_json::from_str(&stdout_str).with_context(|| {
        let stderr_str = String::from_utf8_lossy(&output.stderr);
        format!("solc produced invalid JSON output (stderr: {stderr_str})")
    })?;

    // Check fatal compiler errors
    if let Some(errors) = parsed.get("errors").and_then(|e| e.as_array()) {
        let fatal: Vec<String> = errors
            .iter()
            .filter(|e| e.get("severity").and_then(|s| s.as_str()) == Some("error"))
            .filter_map(|e| {
                e.get("formattedMessage")
                    .or_else(|| e.get("message"))
                    .and_then(|m| m.as_str())
                    .map(|s| s.to_string())
            })
            .collect();
        if !fatal.is_empty() {
            anyhow::bail!("Solidity compilation error: {}", fatal.join("; "));
        }
    }

    let contracts = parsed
        .get("contracts")
        .and_then(|c| c.as_object())
        .context("solc output missing 'contracts' map")?;

    // Target name may be "ContractName" or "src/Foo.sol:ContractName"
    let (wanted_file, wanted_contract) = match req.contract_name.rsplit_once(':') {
        Some((f, c)) => (Some(f), c),
        None => (None, req.contract_name.as_str()),
    };

    let mut best_match: Option<(String, String, BytecodeMatch)> = None;
    let mut compiled_candidates = 0usize;

    for (file_path, file_contracts) in contracts {
        let Some(cmap) = file_contracts.as_object() else {
            continue;
        };
        for (cname, cval) in cmap {
            if let Some(wf) = wanted_file
                && !file_path.ends_with(wf)
            {
                continue;
            }
            let hex_obj = cval
                .pointer("/evm/deployedBytecode/object")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .trim_start_matches("0x");
            if hex_obj.is_empty() {
                continue;
            }
            compiled_candidates += 1;

            let Ok(compiled_bytes) = hex::decode(hex_obj) else {
                continue;
            };
            let immutables = extract_immutables(cval);
            let m = compare_deployed_bytecode(&compiled_bytes, onchain_bytecode, &immutables);
            if m != BytecodeMatch::Mismatch {
                let abi_json = cval
                    .get("abi")
                    .map(|a| serde_json::to_string(a).unwrap_or_else(|_| "[]".to_string()))
                    .unwrap_or_else(|| "[]".to_string());
                let is_exact_name = wanted_contract.is_empty() || cname == wanted_contract;
                if is_exact_name || best_match.is_none() {
                    best_match = Some((cname.clone(), abi_json, m));
                    if is_exact_name && m == BytecodeMatch::Exact {
                        break;
                    }
                }
            }
        }
    }

    let Some((matched_name, abi_json, match_kind)) = best_match else {
        anyhow::bail!(
            "Bytecode mismatch: compiled {compiled_candidates} contract(s) with solc, none matched on-chain runtime bytecode ({} bytes). Check compiler version, optimizer settings, and EVM version.",
            onchain_bytecode.len()
        );
    };

    let detected_ver = detect_solc_version()
        .await
        .unwrap_or_else(|| req.compiler_version.clone());
    let match_type = match match_kind {
        BytecodeMatch::Exact => "exact_match",
        BytecodeMatch::Partial => "partial_match",
        BytecodeMatch::Mismatch => unreachable!(),
    };
    let primary_source = source_files
        .first()
        .map(|f| f.content.clone())
        .unwrap_or_else(|| req.source_code.clone());

    Ok(ContractInfo {
        address: req.address,
        code_hash: Some(compute_normalized_code_hash(onchain_bytecode)),
        name: matched_name,
        compiler_version: detected_ver,
        evm_version: req.evm_version.clone(),
        optimizer_enabled: req.optimizer_enabled,
        optimizer_runs: req.optimizer_runs,
        abi_json,
        source_code: primary_source,
        source_files,
        match_type: match_type.to_string(),
        verified: true,
        proxy_type: None,
        proxy_implementation: None,
    })
}

fn extract_immutables(contract_val: &Value) -> Vec<ImmutableRange> {
    let mut out = Vec::new();
    let Some(map) = contract_val
        .pointer("/evm/deployedBytecode/immutableReferences")
        .and_then(|v| v.as_object())
    else {
        return out;
    };
    for ranges in map.values() {
        if let Some(arr) = ranges.as_array() {
            for item in arr {
                if let (Some(start), Some(length)) = (
                    item.get("start").and_then(|v| v.as_u64()),
                    item.get("length").and_then(|v| v.as_u64()),
                ) {
                    out.push(ImmutableRange {
                        start: start as usize,
                        length: length as usize,
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_solidity_cbor_ipfs_metadata() {
        let code = vec![0x60, 0x80, 0x60, 0x40, 0x52, 0x00];
        let mut with_meta = code.clone();
        // Minimal CBOR map containing "ipfs" + 2-byte length
        let cbor = b"\xa2\x64ipfs\x58\x04\x01\x02\x03\x04\x64solc\x43\x00\x08\x1e";
        with_meta.extend_from_slice(cbor);
        with_meta.extend_from_slice(&(cbor.len() as u16).to_be_bytes());

        assert_eq!(strip_cbor_metadata(&with_meta), code.as_slice());
        assert_eq!(
            compute_normalized_code_hash(&with_meta),
            compute_normalized_code_hash(&code)
        );
    }

    #[test]
    fn matches_exact_partial_and_immutable_masked_bytecodes() {
        let mut compiled = vec![0x60, 0x80, 0x7f, 0x00, 0x00, 0x00, 0x00, 0x60, 0x00, 0xf3];
        let mut onchain = vec![0x60, 0x80, 0x7f, 0xde, 0xad, 0xbe, 0xef, 0x60, 0x00, 0xf3];

        // Exact match when identical
        assert_eq!(
            compare_deployed_bytecode(&compiled, &compiled, &[]),
            BytecodeMatch::Exact
        );

        // Mismatch without immutable range
        assert_eq!(
            compare_deployed_bytecode(&compiled, &onchain, &[]),
            BytecodeMatch::Mismatch
        );

        // Partial match with immutable range masking bytes 3..7
        assert_eq!(
            compare_deployed_bytecode(
                &compiled,
                &onchain,
                &[ImmutableRange {
                    start: 3,
                    length: 4,
                }],
            ),
            BytecodeMatch::Partial
        );

        // Also partial match when differing only in CBOR metadata hash
        let cbor_a = b"\xa1\x64ipfs\x44aaaa";
        let cbor_b = b"\xa1\x64ipfs\x44bbbb";
        compiled.extend_from_slice(cbor_a);
        compiled.extend_from_slice(&(cbor_a.len() as u16).to_be_bytes());
        onchain = compiled[..10].to_vec();
        onchain.extend_from_slice(cbor_b);
        onchain.extend_from_slice(&(cbor_b.len() as u16).to_be_bytes());
        assert_eq!(
            compare_deployed_bytecode(&compiled, &onchain, &[]),
            BytecodeMatch::Partial
        );
    }

    #[test]
    fn unwraps_etherscan_double_braced_standard_json() {
        let req = SolcVerifyRequest {
            address: Address::ZERO,
            source_code: r#"{{"language":"Solidity","sources":{"Token.sol":{"content":"pragma solidity ^0.8.0; contract Token {}"}}}}"#.to_string(),
            contract_name: "Token.sol:Token".to_string(),
            code_format: "solidity-standard-json-input".to_string(),
            compiler_version: "0.8.28".to_string(),
            optimizer_enabled: true,
            optimizer_runs: 200,
            evm_version: None,
        };
        let (input, files) = build_standard_json_input(&req).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "Token.sol");
        assert!(input.pointer("/settings/outputSelection/*/*").is_some());
    }
}
