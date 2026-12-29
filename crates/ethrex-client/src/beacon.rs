use ethrex_scan_primitives::BeaconInfo;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BeaconError {
    #[error("HTTP error contacting ethlambda beacon API: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Beacon API returned status {0}")]
    Status(u16),
    #[error("Beacon API returned an invalid number: {0}")]
    InvalidNumber(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsensusBlockInfo {
    pub slot: u64,
    pub epoch: u64,
    pub proposer_index: u64,
    pub block_root: String,
    pub parent_root: String,
    pub state_root: String,
    pub graffiti: String,
    pub attestations_count: usize,
    pub blob_kzg_commitments: Vec<String>,
}

/// Async client for LambdaClass's `ethlambda` Consensus Layer Beacon API (port 5052).
#[derive(Debug)]
pub struct EthlambdaClient {
    base_url: String,
    http: reqwest::Client,
}

#[derive(Deserialize)]
struct VersionEnvelope {
    data: VersionData,
}
#[derive(Deserialize)]
struct VersionData {
    version: String,
}

#[derive(Deserialize)]
struct SyncingEnvelope {
    data: SyncingData,
}
#[derive(Deserialize)]
struct SyncingData {
    head_slot: String,
    sync_distance: String,
}

#[derive(Deserialize)]
struct FinalityEnvelope {
    data: FinalityData,
}
#[derive(Deserialize)]
struct FinalityData {
    current_justified: Checkpoint,
    finalized: Checkpoint,
}
#[derive(Deserialize)]
struct Checkpoint {
    epoch: String,
}

#[derive(Deserialize)]
struct HeaderEnvelope {
    data: HeaderData,
}
#[derive(Deserialize)]
struct HeaderData {
    root: String,
    header: SignedHeader,
}
#[derive(Deserialize)]
struct SignedHeader {
    message: HeaderMessage,
}
#[derive(Deserialize)]
struct HeaderMessage {
    slot: String,
    proposer_index: String,
    parent_root: String,
    state_root: String,
}

fn number(text: &str) -> Result<u64, BeaconError> {
    text.parse()
        .map_err(|_| BeaconError::InvalidNumber(text.to_string()))
}

impl EthlambdaClient {
    pub fn new(base_url: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("failed to build ethlambda HTTP client");
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            http,
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(&self, path: &str) -> Result<T, BeaconError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            return Err(BeaconError::Status(resp.status().as_u16()));
        }
        Ok(resp.json().await?)
    }

    pub async fn fetch_status(&self) -> Result<BeaconInfo, BeaconError> {
        let syncing: SyncingEnvelope = self.get_json("/eth/v1/node/syncing").await?;
        let version: VersionEnvelope = self.get_json("/eth/v1/node/version").await?;
        let finality: FinalityEnvelope = self
            .get_json("/eth/v1/beacon/states/head/finality_checkpoints")
            .await?;
        let head_slot = number(&syncing.data.head_slot)?;
        Ok(BeaconInfo {
            client_version: version.data.version,
            head_slot,
            head_epoch: head_slot / 32,
            finalized_epoch: number(&finality.data.finalized.epoch)?,
            justified_epoch: number(&finality.data.current_justified.epoch)?,
            sync_distance: number(&syncing.data.sync_distance)?,
        })
    }

    pub async fn fetch_head_header(&self) -> Result<ConsensusBlockInfo, BeaconError> {
        let env: HeaderEnvelope = self.get_json("/eth/v1/beacon/headers/head").await?;
        let slot: u64 = number(&env.data.header.message.slot)?;
        let proposer_index: u64 = number(&env.data.header.message.proposer_index)?;
        Ok(ConsensusBlockInfo {
            slot,
            epoch: slot / 32,
            proposer_index,
            block_root: env.data.root,
            parent_root: env.data.header.message.parent_root,
            state_root: env.data.header.message.state_root,
            graffiti: String::new(),
            attestations_count: 0,
            blob_kzg_commitments: Vec::new(),
        })
    }
}
