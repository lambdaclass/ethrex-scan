use ethrex_scan_client::EthrexClient;
use ethrex_scan_decoder::decode_abi_string_or_bytes32;
use ethrex_scan_primitives::Address;
use parking_lot::RwLock;
use std::collections::HashMap;
use tiny_keccak::{Hasher, Keccak};

/// Ethereum Mainnet ENS Registry with Fallback
const ENS_REGISTRY_HEX: &str = "0x00000000000C2E074eC69A0dFb2997BA6C7d2e1e";

pub struct EnsResolver {
    forward_cache: RwLock<HashMap<String, Option<Address>>>,
    reverse_cache: RwLock<HashMap<Address, Option<String>>>,
}

impl Default for EnsResolver {
    fn default() -> Self {
        Self {
            forward_cache: RwLock::new(HashMap::new()),
            reverse_cache: RwLock::new(HashMap::new()),
        }
    }
}

/// Computes EIP-137 ENS namehash for a domain like `vitalik.eth`.
pub fn ens_namehash(name: &str) -> [u8; 32] {
    let mut node = [0u8; 32];
    let normalized = name.trim().trim_end_matches('.').to_lowercase();
    if normalized.is_empty() {
        return node;
    }
    for label in normalized.rsplit('.') {
        let mut label_hash = [0u8; 32];
        let mut k = Keccak::v256();
        k.update(label.as_bytes());
        k.finalize(&mut label_hash);

        let mut next = [0u8; 32];
        let mut k2 = Keccak::v256();
        k2.update(&node);
        k2.update(&label_hash);
        k2.finalize(&mut next);
        node = next;
    }
    node
}

impl EnsResolver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves an `.eth` name to an Ethereum address via pure on-chain `eth_call`.
    pub async fn resolve_name(&self, client: &EthrexClient, name: &str) -> Option<Address> {
        let key = name.trim().to_lowercase();
        if let Some(cached) = self.forward_cache.read().get(&key) {
            return *cached;
        }
        let registry: Address = ENS_REGISTRY_HEX.parse().ok()?;
        let node = ens_namehash(&key);

        // 1. registry.resolver(bytes32 node) -> selector 0x0178b8bf
        let mut call1 = Vec::with_capacity(36);
        call1.extend_from_slice(&[0x01, 0x78, 0xb8, 0xbf]);
        call1.extend_from_slice(&node);
        let resolver_ret = client.eth_call(registry, &call1).await.ok()?;
        if resolver_ret.len() < 32 {
            self.forward_cache.write().insert(key, None);
            return None;
        }
        let resolver = Address::from_slice(&resolver_ret[12..32]).ok()?;
        if resolver.is_zero() {
            self.forward_cache.write().insert(key, None);
            return None;
        }

        // 2. resolver.addr(bytes32 node) -> selector 0x3b3b57de
        let mut call2 = Vec::with_capacity(36);
        call2.extend_from_slice(&[0x3b, 0x3b, 0x57, 0xde]);
        call2.extend_from_slice(&node);
        let addr_ret = client.eth_call(resolver, &call2).await.ok()?;
        let resolved = if addr_ret.len() >= 32 {
            Address::from_slice(&addr_ret[12..32])
                .ok()
                .filter(|a| !a.is_zero())
        } else {
            None
        };
        self.forward_cache.write().insert(key, resolved);
        resolved
    }

    /// Reverse-resolves an Ethereum address to its primary `.eth` name via `addr.reverse`.
    pub async fn reverse_resolve(&self, client: &EthrexClient, addr: Address) -> Option<String> {
        if let Some(cached) = self.reverse_cache.read().get(&addr) {
            return cached.clone();
        }
        let registry: Address = ENS_REGISTRY_HEX.parse().ok()?;
        let rev_name = format!("{}.addr.reverse", hex::encode(addr.0));
        let node = ens_namehash(&rev_name);

        let mut call1 = Vec::with_capacity(36);
        call1.extend_from_slice(&[0x01, 0x78, 0xb8, 0xbf]);
        call1.extend_from_slice(&node);
        let resolver_ret = client.eth_call(registry, &call1).await.ok()?;
        if resolver_ret.len() < 32 {
            self.reverse_cache.write().insert(addr, None);
            return None;
        }
        let resolver = Address::from_slice(&resolver_ret[12..32]).ok()?;
        if resolver.is_zero() {
            self.reverse_cache.write().insert(addr, None);
            return None;
        }

        // resolver.name(bytes32 node) -> selector 0x691f3431
        let mut call2 = Vec::with_capacity(36);
        call2.extend_from_slice(&[0x69, 0x1f, 0x34, 0x31]);
        call2.extend_from_slice(&node);
        let name_ret = client.eth_call(resolver, &call2).await.ok()?;
        let resolved = decode_abi_string_or_bytes32(&name_ret);
        self.reverse_cache.write().insert(addr, resolved.clone());
        resolved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eip137_namehash_matches_official_test_vectors() {
        assert_eq!(
            hex::encode(ens_namehash("eth")),
            "93cdeb708b7545dc668eb9280176169d1c33cfd8ed6f04690a0bcc88a93fc4ae"
        );
        assert_eq!(
            hex::encode(ens_namehash("foo.eth")),
            "de9b09fd7c5f901e23a3f19fecc54828e9c848539801e86591bd9801b019f84f"
        );
    }
}
