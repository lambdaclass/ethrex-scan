use serde::{Deserialize, Serialize};
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BeaconError {
    #[error("HTTP error contacting ethlambda beacon API: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Beacon API returned status {0}")]
    Status(u16),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BeaconStatus {
    pub client_version: String,
    pub head_slot: u64,
    pub head_epoch: u64,
    pub sync_distance: u64,
    pub finalized_epoch: u64,
    pub justified_epoch: u64,
    pub is_connected: bool,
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

impl EthlambdaClient {
    pub fn new(base_url: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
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

    pub async fn fetch_status(&self) -> Result<BeaconStatus, BeaconError> {
        let syncing: SyncingEnvelope = self.get_json("/eth/v1/node/syncing").await?;
        let head_slot: u64 = syncing.data.head_slot.parse().unwrap_or(0);
        let sync_distance: u64 = syncing.data.sync_distance.parse().unwrap_or(0);

        let version = self
            .get_json::<VersionEnvelope>("/eth/v1/node/version")
            .await
            .map(|v| v.data.version)
            .unwrap_or_else(|_| "ethlambda".to_string());

        let (justified_epoch, finalized_epoch) = self
            .get_json::<FinalityEnvelope>("/eth/v1/beacon/states/head/finality_checkpoints")
            .await
            .map(|f| {
                (
                    f.data.current_justified.epoch.parse().unwrap_or(0),
                    f.data.finalized.epoch.parse().unwrap_or(0),
                )
            })
            .unwrap_or((head_slot / 32, (head_slot / 32).saturating_sub(2)));

        Ok(BeaconStatus {
            client_version: version,
            head_slot,
            head_epoch: head_slot / 32,
            sync_distance,
            finalized_epoch,
            justified_epoch,
            is_connected: true,
        })
    }

    pub async fn fetch_head_header(&self) -> Result<ConsensusBlockInfo, BeaconError> {
        let env: HeaderEnvelope = self.get_json("/eth/v1/beacon/headers/head").await?;
        let slot: u64 = env.data.header.message.slot.parse().unwrap_or(0);
        let proposer_index: u64 = env.data.header.message.proposer_index.parse().unwrap_or(0);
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
