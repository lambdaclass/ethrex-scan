use ethrex_scan_client::EthrexClient;
use ethrex_scan_primitives::Address;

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
}

/// Detects standard EVM proxy patterns (EIP-1167, EIP-1967, Beacon, OZ Legacy).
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
        });
    }

    // 2. EIP-1967 Transparent / UUPS Implementation Slot
    if let Ok(slot_val) = client.get_storage_at(address, SLOT_EIP1967_IMPL).await {
        let addr = slot_val.as_address();
        if !addr.is_zero() {
            return Some(ProxyDetection {
                proxy_type: "EIP-1967 Proxy".to_string(),
                implementation: addr,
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
            });
        }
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
}
