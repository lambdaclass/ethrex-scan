use ethrex_scan_primitives::external_lookups_enabled;
use parking_lot::RwLock;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

#[derive(Deserialize)]
struct OpenChainResp {
    result: Option<OpenChainResult>,
}

#[derive(Deserialize)]
struct OpenChainResult {
    function: Option<HashMap<String, Vec<SigEntry>>>,
    event: Option<HashMap<String, Vec<SigEntry>>>,
}

#[derive(Deserialize)]
struct SigEntry {
    name: String,
}

static FN_CACHE: OnceLock<RwLock<HashMap<[u8; 4], Option<String>>>> = OnceLock::new();
static EVENT_CACHE: OnceLock<RwLock<HashMap<String, Option<String>>>> = OnceLock::new();
static HTTP: OnceLock<reqwest::Client> = OnceLock::new();

fn http_client() -> &'static reqwest::Client {
    HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(3))
            .build()
            .expect("openchain http client")
    })
}

/// Looks up a 4-byte function selector via OpenChain (`api.openchain.xyz`) with local caching.
pub async fn lookup_function_signature(selector: [u8; 4]) -> Option<String> {
    let cache = FN_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(cached) = cache.read().get(&selector) {
        return cached.clone();
    }
    if !external_lookups_enabled() {
        return None;
    }
    let hex_sel = format!("0x{}", hex::encode(selector));
    let url = format!(
        "https://api.openchain.xyz/signature-database/v1/lookup?function={hex_sel}&filter=true"
    );
    let found = match http_client().get(&url).send().await {
        Ok(resp) if resp.status().is_success() => resp
            .json::<OpenChainResp>()
            .await
            .ok()
            .and_then(|r| r.result)
            .and_then(|r| r.function)
            .and_then(|mut m| m.remove(&hex_sel))
            .and_then(|v| v.into_iter().next())
            .map(|e| e.name),
        // Not cached: the service may answer the next time.
        _ => return None,
    };
    cache.write().insert(selector, found.clone());
    found
}

/// Looks up a 32-byte event topic0 signature via OpenChain with local caching.
pub async fn lookup_event_signature(topic0_hex: &str) -> Option<String> {
    let cache = EVENT_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(cached) = cache.read().get(topic0_hex) {
        return cached.clone();
    }
    if !external_lookups_enabled() {
        return None;
    }
    let url = format!(
        "https://api.openchain.xyz/signature-database/v1/lookup?event={topic0_hex}&filter=true"
    );
    let found = match http_client().get(&url).send().await {
        Ok(resp) if resp.status().is_success() => resp
            .json::<OpenChainResp>()
            .await
            .ok()
            .and_then(|r| r.result)
            .and_then(|r| r.event)
            .and_then(|mut m| m.remove(topic0_hex))
            .and_then(|v| v.into_iter().next())
            .map(|e| e.name),
        // Not cached: the service may answer the next time.
        _ => return None,
    };
    cache.write().insert(topic0_hex.to_string(), found.clone());
    found
}
