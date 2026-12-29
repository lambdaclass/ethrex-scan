use ethrex_scan_primitives::{Address, ContractInfo, ContractSourceFile, external_lookups_enabled};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum VerificationStatus {
    Pending,
    Pass,
    Fail(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationJob {
    pub guid: String,
    pub address: Address,
    pub status: VerificationStatus,
}

/// Live Sourcify v2 + v1 client and verification job coordinator.
pub struct SourcifyClient {
    http: reqwest::Client,
    negative_cache: RwLock<HashMap<(u64, Address), bool>>,
    jobs: RwLock<HashMap<String, VerificationJob>>,
}

impl Default for SourcifyClient {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Deserialize)]
struct SourcifyV1Resp {
    status: Option<String>,
    files: Vec<SourcifyV1File>,
}

#[derive(Deserialize)]
struct SourcifyV1File {
    name: String,
    path: Option<String>,
    content: String,
}

impl SourcifyClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .build()
            .expect("failed to build Sourcify HTTP client");
        Self {
            http,
            negative_cache: RwLock::new(HashMap::new()),
            jobs: RwLock::new(HashMap::new()),
        }
    }

    /// Fetches verified contract metadata, ABI, and multi-file source code from Sourcify v2 (with v1 fallback).
    pub async fn fetch_verified_contract(
        &self,
        chain_id: u64,
        address: Address,
    ) -> Option<ContractInfo> {
        // Development chain IDs are shared by every private network, so nothing published for
        // them can describe this one.
        if !external_lookups_enabled() || matches!(chain_id, 9 | 1337 | 31337 | 31338) {
            return None;
        }
        if self
            .negative_cache
            .read()
            .contains_key(&(chain_id, address))
        {
            return None;
        }
        if let Some(info) = self.fetch_v2(chain_id, address).await {
            return Some(info);
        }
        if let Some(info) = self.fetch_v1(chain_id, address).await {
            return Some(info);
        }
        self.negative_cache
            .write()
            .insert((chain_id, address), true);
        None
    }

    async fn fetch_v2(&self, chain_id: u64, address: Address) -> Option<ContractInfo> {
        let url = format!(
            "https://sourcify.dev/server/v2/contract/{}/{}?fields=all",
            chain_id,
            address.to_checksum()
        );
        let resp = self.http.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let val: Value = resp.json().await.ok()?;
        let match_type = val
            .get("match")
            .and_then(|v| v.as_str())
            .unwrap_or("partial")
            .to_string();
        let abi_val = val.get("abi")?;
        let abi_json = serde_json::to_string_pretty(abi_val).ok()?;

        let compilation = val.get("compilation");
        let name = compilation
            .and_then(|c| c.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("VerifiedContract")
            .to_string();
        let compiler_version = compilation
            .and_then(|c| c.get("compilerVersion"))
            .and_then(|v| v.as_str())
            .unwrap_or("solc")
            .to_string();
        let evm_version = compilation
            .and_then(|c| c.get("compilerSettings"))
            .and_then(|s| s.get("evmVersion"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let optimizer_enabled = compilation
            .and_then(|c| c.get("compilerSettings"))
            .and_then(|s| s.get("optimizer"))
            .and_then(|o| o.get("enabled"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let optimizer_runs = compilation
            .and_then(|c| c.get("compilerSettings"))
            .and_then(|s| s.get("optimizer"))
            .and_then(|o| o.get("runs"))
            .and_then(|v| v.as_u64())
            .unwrap_or(200) as u32;

        let mut source_files = Vec::new();
        if let Some(sources) = val.get("sources").and_then(|s| s.as_object()) {
            for (path, obj) in sources {
                if let Some(content) = obj.get("content").and_then(|v| v.as_str()) {
                    source_files.push(ContractSourceFile {
                        path: path.clone(),
                        content: content.to_string(),
                    });
                }
            }
        }
        source_files.sort_by(|a, b| a.path.cmp(&b.path));
        let combined = source_files
            .iter()
            .map(|f| format!("// ===== File: {} =====\n{}", f.path, f.content))
            .collect::<Vec<_>>()
            .join("\n\n");

        Some(ContractInfo {
            address,
            code_hash: None,
            name,
            compiler_version,
            evm_version,
            optimizer_enabled,
            optimizer_runs,
            abi_json,
            source_code: combined,
            source_files,
            match_type,
            verified: true,
            proxy_type: None,
            proxy_implementation: None,
        })
    }

    async fn fetch_v1(&self, chain_id: u64, address: Address) -> Option<ContractInfo> {
        let url = format!(
            "https://sourcify.dev/server/files/any/{}/{}",
            chain_id,
            address.to_checksum()
        );
        let resp = self.http.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body: SourcifyV1Resp = resp.json().await.ok()?;
        let match_type = body.status.unwrap_or_else(|| "partial".to_string());

        let mut abi_json = "[]".to_string();
        let mut name = "VerifiedContract".to_string();
        let mut compiler_version = "solc".to_string();
        let mut evm_version = None;
        let mut optimizer_enabled = false;
        let mut optimizer_runs = 200;
        let mut source_files = Vec::new();

        for file in body.files {
            if file.name == "metadata.json" {
                if let Ok(meta) = serde_json::from_str::<Value>(&file.content) {
                    if let Some(abi) = meta.pointer("/output/abi") {
                        abi_json =
                            serde_json::to_string_pretty(abi).unwrap_or_else(|_| "[]".into());
                    }
                    if let Some(cv) = meta.pointer("/compiler/version").and_then(|v| v.as_str()) {
                        compiler_version = cv.to_string();
                    }
                    if let Some(ct) = meta
                        .pointer("/settings/compilationTarget")
                        .and_then(|v| v.as_object())
                        && let Some((_, cname)) = ct.iter().next()
                        && let Some(s) = cname.as_str()
                    {
                        name = s.to_string();
                    }
                    evm_version = meta
                        .pointer("/settings/evmVersion")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    optimizer_enabled = meta
                        .pointer("/settings/optimizer/enabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    optimizer_runs = meta
                        .pointer("/settings/optimizer/runs")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(200) as u32;
                }
            } else {
                source_files.push(ContractSourceFile {
                    path: file.path.unwrap_or(file.name),
                    content: file.content,
                });
            }
        }
        source_files.sort_by(|a, b| a.path.cmp(&b.path));
        let combined = source_files
            .iter()
            .map(|f| format!("// ===== File: {} =====\n{}", f.path, f.content))
            .collect::<Vec<_>>()
            .join("\n\n");

        Some(ContractInfo {
            address,
            code_hash: None,
            name,
            compiler_version,
            evm_version,
            optimizer_enabled,
            optimizer_runs,
            abi_json,
            source_code: combined,
            source_files,
            match_type,
            verified: true,
            proxy_type: None,
            proxy_implementation: None,
        })
    }

    pub fn record_job(&self, job: VerificationJob) {
        self.jobs.write().insert(job.guid.clone(), job);
    }

    pub fn get_job(&self, guid: &str) -> Option<VerificationJob> {
        self.jobs.read().get(guid).cloned()
    }
}
