use ethrex_scan_client::EthrexClient;
use ethrex_scan_primitives::Address;
use serde_json::Value;
use std::collections::HashSet;

/// EIP-1967 standard implementation slot:
/// bytes32(uint256(keccak256('eip1967.proxy.implementation')) - 1)
const SLOT_EIP1967_IMPL: &str =
    "0x360894a13ba1a3210667c828492db98dca3e2076cc3735a920a3ca505d382bbc";

/// EIP-1967 beacon slot:
/// bytes32(uint256(keccak256('eip1967.proxy.beacon')) - 1)
const SLOT_EIP1967_BEACON: &str =
    "0xa3f0ad74e5423aebfd80d3ef4346578335a9a72aeaee59ff6cb3582b35133d50";

/// OpenZeppelin legacy implementation slot (used by USDC & older OZ proxies):
/// keccak256("org.zeppelinos.proxy.implementation")
const SLOT_OZ_LEGACY_IMPL: &str =
    "0x7050c9e0f4ca769c69bd3a8ef740bc37934f8e2c036e5a723fd8ee048ed3f8c3";

#[derive(Debug, Clone)]
pub struct ProxyDetection {
    pub proxy_type: String,
    pub implementation: Address,
    /// Additional facet addresses for EIP-2535 Diamond proxies.
    pub facets: Vec<Address>,
}

/// Detects standard EVM proxy patterns:
/// - EIP-1167 Minimal Proxy Clones (zero RPC)
/// - EIP-1967 Transparent / UUPS Proxies
/// - EIP-1967 Beacon Proxies
/// - OpenZeppelin Legacy Proxies (e.g. USDC)
/// - Gnosis Safe Proxies (`masterCopy()`)
/// - EIP-2535 Diamond Proxies (`facetAddresses()`)
/// - Generic `implementation()` getter proxies
pub async fn detect_proxy(
    client: &EthrexClient,
    address: Address,
    bytecode: &[u8],
) -> Option<ProxyDetection> {
    // 1. EIP-1167 Minimal Proxy Clone (pure bytecode inspection, zero RPC)
    if let Some(impl_addr) = parse_eip1167(bytecode) {
        return Some(ProxyDetection {
            proxy_type: "EIP-1167 Minimal Proxy".to_string(),
            implementation: impl_addr,
            facets: Vec::new(),
        });
    }

    // 2. EIP-1967 Transparent / UUPS Implementation Slot
    if let Ok(slot_val) = client.get_storage_at(address, SLOT_EIP1967_IMPL).await {
        let addr = slot_val.as_address();
        if !addr.is_zero() {
            return Some(ProxyDetection {
                proxy_type: "EIP-1967 Proxy".to_string(),
                implementation: addr,
                facets: Vec::new(),
            });
        }
    }

    // 3. EIP-1967 Beacon Proxy Slot -> beacon.implementation() (0x5c60da1b)
    if let Ok(slot_val) = client.get_storage_at(address, SLOT_EIP1967_BEACON).await {
        let beacon = slot_val.as_address();
        if !beacon.is_zero()
            && let Ok(ret) = client.eth_call(beacon, &[0x5c, 0x60, 0xda, 0x1b]).await
            && ret.len() >= 32
            && let Ok(impl_addr) = Address::from_slice(&ret[12..32])
            && !impl_addr.is_zero()
        {
            return Some(ProxyDetection {
                proxy_type: "EIP-1967 Beacon Proxy".to_string(),
                implementation: impl_addr,
                facets: Vec::new(),
            });
        }
    }

    // 4. OpenZeppelin Legacy Implementation Slot (e.g. USDC FiatTokenProxy)
    if let Ok(slot_val) = client.get_storage_at(address, SLOT_OZ_LEGACY_IMPL).await {
        let addr = slot_val.as_address();
        if !addr.is_zero() {
            return Some(ProxyDetection {
                proxy_type: "OpenZeppelin Legacy Proxy".to_string(),
                implementation: addr,
                facets: Vec::new(),
            });
        }
    }

    // 5. Gnosis Safe Proxy (`masterCopy()` -> 0xa619486e)
    if let Ok(ret) = client.eth_call(address, &[0xa6, 0x19, 0x48, 0x6e]).await
        && ret.len() >= 32
        && ret[..12].iter().all(|&b| b == 0)
        && let Ok(master) = Address::from_slice(&ret[12..32])
        && !master.is_zero()
        && master != address
    {
        return Some(ProxyDetection {
            proxy_type: "Safe Proxy (masterCopy)".to_string(),
            implementation: master,
            facets: Vec::new(),
        });
    }

    // 6. EIP-2535 Diamond Proxy (`facetAddresses()` -> 0x52ef6b2c)
    if let Ok(ret) = client.eth_call(address, &[0x52, 0xef, 0x6b, 0x2c]).await {
        let facets = decode_abi_address_array(&ret);
        if let Some(&first) = facets.first() {
            return Some(ProxyDetection {
                proxy_type: format!("EIP-2535 Diamond ({} facets)", facets.len()),
                implementation: first,
                facets,
            });
        }
    }

    // 7. Generic `implementation()` getter (0x5c60da1b)
    if let Ok(ret) = client.eth_call(address, &[0x5c, 0x60, 0xda, 0x1b]).await
        && ret.len() == 32
        && ret[..12].iter().all(|&b| b == 0)
        && let Ok(impl_addr) = Address::from_slice(&ret[12..32])
        && !impl_addr.is_zero()
        && impl_addr != address
    {
        return Some(ProxyDetection {
            proxy_type: "Custom Proxy".to_string(),
            implementation: impl_addr,
            facets: Vec::new(),
        });
    }

    None
}

fn parse_eip1167(code: &[u8]) -> Option<Address> {
    // Standard prefix: 363d3d373d3d3d363d73 (10 bytes) + 20-byte addr + 5af43d82803e903d91602b57fd5bf3
    const PREFIX: &[u8] = &[0x36, 0x3d, 0x3d, 0x37, 0x3d, 0x3d, 0x3d, 0x36, 0x3d, 0x73];
    if code.len() >= 45 && code.starts_with(PREFIX) {
        let addr = Address::from_slice(&code[10..30]).ok()?;
        if !addr.is_zero() {
            return Some(addr);
        }
    }
    None
}

/// Decodes ABI-encoded `address[]` returned by EIP-2535 `facetAddresses()`.
pub fn decode_abi_address_array(data: &[u8]) -> Vec<Address> {
    if data.len() < 64 {
        return Vec::new();
    }
    let mut offset_bytes = [0u8; 8];
    offset_bytes.copy_from_slice(&data[24..32]);
    let offset = u64::from_be_bytes(offset_bytes) as usize;
    if offset + 32 > data.len() {
        return Vec::new();
    }
    let mut len_bytes = [0u8; 8];
    len_bytes.copy_from_slice(&data[offset + 24..offset + 32]);
    let len = (u64::from_be_bytes(len_bytes) as usize).min(64);
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let start = offset + 32 + i * 32;
        if start + 32 > data.len() {
            break;
        }
        if data[start..start + 12].iter().all(|&b| b == 0)
            && let Ok(addr) = Address::from_slice(&data[start + 12..start + 32])
            && !addr.is_zero()
        {
            out.push(addr);
        }
    }
    out
}

/// Merges multiple JSON ABI arrays (e.g. EIP-2535 Diamond facets) into a single deduplicated ABI JSON.
pub fn merge_abi_jsons(abis: &[String]) -> String {
    let mut merged = Vec::new();
    let mut seen = HashSet::new();
    for raw in abis {
        if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) {
            for item in items {
                let key = format!(
                    "{}:{}",
                    item.get("type").and_then(|v| v.as_str()).unwrap_or(""),
                    item.get("name").and_then(|v| v.as_str()).unwrap_or("")
                );
                if key == ":" || seen.insert(key) {
                    merged.push(item);
                }
            }
        }
    }
    serde_json::to_string(&merged).unwrap_or_else(|_| "[]".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_eip1167_minimal_proxy_clone() {
        let bytecode = hex::decode(
            "363d3d373d3d3d363d73a0b86991c6218b36c1d19d4a2e9eb0ce3606eb485af43d82803e903d91602b57fd5bf3",
        )
        .unwrap();
        let impl_addr = parse_eip1167(&bytecode).unwrap();
        assert_eq!(
            impl_addr.to_checksum(),
            "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"
        );
    }

    #[test]
    fn decodes_eip2535_diamond_facet_addresses_and_merges_abis() {
        let mut encoded = vec![0u8; 32 * 4];
        encoded[31] = 32; // offset
        encoded[63] = 2; // length = 2
        let a1: Address = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"
            .parse()
            .unwrap();
        let a2: Address = "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"
            .parse()
            .unwrap();
        encoded[64 + 12..96].copy_from_slice(&a1.0);
        encoded[96 + 12..128].copy_from_slice(&a2.0);

        let facets = decode_abi_address_array(&encoded);
        assert_eq!(facets, vec![a1, a2]);

        let merged = merge_abi_jsons(&[
            r#"[{"type":"function","name":"facetA","inputs":[],"outputs":[]}]"#.to_string(),
            r#"[{"type":"function","name":"facetA","inputs":[],"outputs":[]},{"type":"function","name":"facetB","inputs":[],"outputs":[]}]"#.to_string(),
        ]);
        let arr: Vec<Value> = serde_json::from_str(&merged).unwrap();
        assert_eq!(arr.len(), 2);
    }
}
