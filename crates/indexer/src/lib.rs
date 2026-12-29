use anyhow::{Context, Result, ensure};
use ethrex_scan_client::{EthlambdaClient, EthrexClient, RpcBlock, RpcReceipt, decode_hex_bytes};
use ethrex_scan_decoder::{
    decode_abi_string_or_bytes32, decode_event_name, decode_method_name, extract_token_transfers,
    lookup_function_signature, synthesize_action_summary,
};
use ethrex_scan_primitives::{
    Address, AuthorizationItem, Block, CallTrace, H256, InternalTx, LiveEvent, LogEntry, TokenInfo,
    TokenStandard, Transaction, external_lookups_enabled, parse_hex_u64, parse_hex_u128,
};
use ethrex_scan_storage::ExplorerStore;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use tracing::{debug, info, warn};

pub struct IndexerConfig {
    pub initial_backfill_blocks: u64,
    pub poll_interval: Duration,
    pub concurrency: usize,
}

impl Default for IndexerConfig {
    fn default() -> Self {
        Self {
            initial_backfill_blocks: 20,
            poll_interval: Duration::from_millis(1500),
            concurrency: 8,
        }
    }
}

pub struct Indexer {
    client: Arc<EthrexClient>,
    beacon: Option<Arc<EthlambdaClient>>,
    store: Arc<dyn ExplorerStore>,
    live_tx: broadcast::Sender<LiveEvent>,
    config: IndexerConfig,
}

impl Indexer {
    pub fn new(
        client: Arc<EthrexClient>,
        beacon: Option<Arc<EthlambdaClient>>,
        store: Arc<dyn ExplorerStore>,
        live_tx: broadcast::Sender<LiveEvent>,
        config: IndexerConfig,
    ) -> Self {
        Self {
            client,
            beacon,
            store,
            live_tx,
            config,
        }
    }

    pub async fn run(self: Arc<Self>) {
        info!(
            "Starting ethrex indexer against {}",
            self.client.endpoint_label()
        );
        self.refresh_chain_metadata().await;

        // Background live ETH/USD price poller (every 60s, zero crash if offline)
        let price_store = self.store.clone();
        tokio::spawn(async move {
            let http = reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .build()
                .expect("price http client");
            while external_lookups_enabled() {
                if let Some((price, change)) = fetch_live_eth_price(&http).await
                    && let Ok(mut stats) = price_store.get_stats().await
                {
                    stats.eth_price_usd = Some(price);
                    stats.eth_change_24h_pct = change;
                    let _ = price_store.update_stats(stats).await;
                }
                tokio::time::sleep(Duration::from_secs(60)).await;
            }
        });

        let mut last_indexed: Option<(u64, H256)> = None;

        loop {
            match self.client.block_number().await {
                Ok(head) => {
                    if last_indexed.is_none() {
                        let start = head
                            .saturating_sub(self.config.initial_backfill_blocks.saturating_sub(1));
                        info!("Bootstrapping recent blocks {start}..={head} from ethrex");
                        for num in start..=head {
                            match self.index_block(num, true).await {
                                Ok(Some(block)) => {
                                    last_indexed = Some((block.number, block.hash));
                                }
                                Ok(None) => {}
                                Err(err) => {
                                    warn!("Failed to bootstrap block {num}: {err}");
                                    break;
                                }
                            }
                        }
                    } else if let Some((prev_num, prev_hash)) = last_indexed
                        && head > prev_num
                    {
                        for num in (prev_num + 1)..=head {
                            match self.fetch_and_normalize_block(num).await {
                                Ok(Some((block, txs))) => {
                                    // Reorg check on consecutive block
                                    if num == prev_num + 1 && block.parent_hash != prev_hash {
                                        warn!(
                                            "Reorg detected at block {num} (expected parent {prev_hash}, got {}); rolling back 8 blocks",
                                            block.parent_hash
                                        );
                                        let rollback_to = prev_num.saturating_sub(8);
                                        let _ = self.store.rollback_from_block(rollback_to).await;
                                        last_indexed = None;
                                        break;
                                    }
                                    let latest_txs = txs.iter().take(6).cloned().collect();
                                    let bnum = block.number;
                                    let bhash = block.hash;
                                    if let Err(err) =
                                        self.store.insert_block_with_txs(block.clone(), txs).await
                                    {
                                        warn!("Store insert error at block {bnum}: {err}");
                                        break;
                                    }
                                    last_indexed = Some((bnum, bhash));
                                    let _ = self.live_tx.send(LiveEvent { block, latest_txs });
                                    debug!("Indexed live block #{bnum}");
                                }
                                Ok(None) => break,
                                Err(err) => {
                                    warn!("Failed indexing live block {num}: {err}");
                                    break;
                                }
                            }
                        }
                    }
                    self.refresh_gas_and_stats().await;
                }
                Err(err) => {
                    warn!(
                        "Waiting for ethrex node at {}: {err}",
                        self.client.endpoint_label()
                    );
                }
            }
            tokio::time::sleep(self.config.poll_interval).await;
        }
    }

    async fn refresh_chain_metadata(&self) {
        if let Ok(mut stats) = self.store.get_stats().await {
            if let Ok(cid) = self.client.chain_id().await {
                stats.chain_id = cid;
                stats.network_name = chain_id_to_name(cid).to_string();
            }
            if let Ok(ver) = self.client.client_version().await {
                stats.ethrex_client_version = ver;
            }
            let _ = self.store.update_stats(stats).await;
        }
    }

    async fn refresh_gas_and_stats(&self) {
        if let Ok(mut stats) = self.store.get_stats().await {
            if let Ok(gas_price) = self.client.gas_price().await {
                stats.base_fee_wei = gas_price;
            }
            if let Ok(prio) = self.client.max_priority_fee_per_gas().await {
                stats.priority_fee_wei = prio;
            }
            if let Ok(blob_fee) = self.client.blob_base_fee().await {
                stats.blob_base_fee_wei = blob_fee;
            }
            if let Some(beacon) = &self.beacon
                && let Ok(bstatus) = beacon.fetch_status().await
            {
                stats.ethlambda_client_version = bstatus.client_version;
                stats.beacon_head_slot = bstatus.head_slot;
                stats.beacon_head_epoch = bstatus.head_epoch;
                stats.beacon_finalized_epoch = bstatus.finalized_epoch;
                stats.beacon_justified_epoch = bstatus.justified_epoch;
                stats.beacon_sync_distance = bstatus.sync_distance;
                stats.beacon_connected = bstatus.is_connected;
            } else {
                stats.beacon_connected = false;
            }
            // The node knows which blocks are final. Slots cannot be mapped to blocks by
            // subtraction, because a slot may have no block.
            if let Ok(Some(safe)) = self.client.block_number_by_tag("safe").await {
                stats.safe_block = safe;
            }
            if let Ok(Some(finalized)) = self.client.block_number_by_tag("finalized").await {
                stats.finalized_block = finalized;
                match self.store.promote_finalized_up_to(finalized).await {
                    Ok(0) => {}
                    Ok(promoted) => debug!("Promoted {promoted} blocks up to #{finalized}"),
                    Err(err) => warn!("Finality promotion failed at #{finalized}: {err}"),
                }
            }
            // Compute recent TPS over latest blocks
            if let Ok(recent) = self.store.list_blocks(1, 10).await
                && recent.items.len() >= 2
            {
                let newest = &recent.items[0];
                let oldest = &recent.items[recent.items.len() - 1];
                let dt = newest.timestamp.saturating_sub(oldest.timestamp).max(1);
                let total_txs: u64 = recent.items.iter().map(|b| b.tx_count as u64).sum();
                stats.tps = total_txs as f64 / dt as f64;
                if let Some(bf) = newest.base_fee_per_gas {
                    stats.base_fee_wei = bf;
                }
            }
            let _ = self.store.update_stats(stats).await;
        }
    }

    pub async fn index_block(&self, number: u64, broadcast_live: bool) -> Result<Option<Block>> {
        let Some((block, txs)) = self.fetch_and_normalize_block(number).await? else {
            return Ok(None);
        };
        let latest_txs = txs.iter().take(6).cloned().collect();
        self.store.insert_block_with_txs(block.clone(), txs).await?;
        if broadcast_live {
            let _ = self.live_tx.send(LiveEvent {
                block: block.clone(),
                latest_txs,
            });
        }
        Ok(Some(block))
    }

    pub async fn fetch_and_normalize_block(
        &self,
        number: u64,
    ) -> Result<Option<(Block, Vec<Transaction>)>> {
        let Some(rpc_block) = self.client.get_block_by_number(number).await? else {
            return Ok(None);
        };
        let receipts = fetch_receipts(&self.client, &rpc_block).await?;
        Ok(Some(normalize_block(rpc_block, receipts)))
    }
}

/// The receipts of `block`, one per transaction.
///
/// Status, gas used and logs only exist in receipts, so a block without them is an error and
/// is never indexed with made-up values.
pub async fn fetch_receipts(client: &EthrexClient, block: &RpcBlock) -> Result<Vec<RpcReceipt>> {
    if block.transactions.is_empty() {
        return Ok(Vec::new());
    }
    let number = parse_hex_u64(&block.number);
    let receipts = client
        .get_block_receipts(number)
        .await
        .with_context(|| format!("receipts of block {number}"))?
        .with_context(|| format!("the node has no receipts for block {number}"))?;
    ensure!(
        receipts.len() == block.transactions.len()
            && receipts.iter().all(|r| r.block_hash == block.hash),
        "the receipts of block {number} do not match it (reorg while reading?)"
    );
    Ok(receipts)
}

/// On-demand historical block lookup (falls back directly to ethrex RPC if not yet indexed).
pub async fn fetch_block_on_demand(
    client: &EthrexClient,
    store: &dyn ExplorerStore,
    number: u64,
) -> Result<Option<Block>> {
    if let Some(b) = store.get_block_by_number(number).await? {
        return Ok(Some(b));
    }
    let Some(rpc_block) = client.get_block_by_number(number).await? else {
        return Ok(None);
    };
    let receipts = fetch_receipts(client, &rpc_block).await?;
    let (block, txs) = normalize_block(rpc_block, receipts);
    store.insert_block_with_txs(block.clone(), txs).await?;
    Ok(Some(block))
}

/// On-demand block lookup by hash. Only finds canonical blocks.
pub async fn fetch_block_by_hash_on_demand(
    client: &EthrexClient,
    store: &dyn ExplorerStore,
    hash: H256,
) -> Result<Option<Block>> {
    if let Some(b) = store.get_block_by_hash(hash).await? {
        return Ok(Some(b));
    }
    let Some(rpc_block) = client.get_block_by_hash(hash).await? else {
        return Ok(None);
    };
    let block = fetch_block_on_demand(client, store, parse_hex_u64(&rpc_block.number)).await?;
    Ok(block.filter(|b| b.hash == hash))
}

/// On-demand historical transaction lookup directly from ethrex RPC.
pub async fn fetch_tx_on_demand(
    client: &EthrexClient,
    store: &dyn ExplorerStore,
    hash: H256,
) -> Result<Option<Transaction>> {
    if let Some(tx) = store.get_tx(hash).await? {
        return Ok(Some(tx));
    }
    let Some(rpc_tx) = client.get_transaction_by_hash(hash).await? else {
        return Ok(None);
    };
    if let Some(bnum_hex) = &rpc_tx.block_number {
        let bnum = parse_hex_u64(bnum_hex);
        let _ = fetch_block_on_demand(client, store, bnum).await;
        if let Some(tx) = store.get_tx(hash).await? {
            return Ok(Some(tx));
        }
    }
    Ok(None)
}

/// Fetches live ETH/USD spot price and 24h change from public market APIs.
async fn fetch_live_eth_price(http: &reqwest::Client) -> Option<(f64, Option<f64>)> {
    // Try CoinGecko simple price first
    if let Ok(resp) = http
        .get("https://api.coingecko.com/api/v3/simple/price?ids=ethereum&vs_currencies=usd&include_24hr_change=true")
        .send()
        .await
        && resp.status().is_success()
        && let Ok(val) = resp.json::<serde_json::Value>().await
        && let Some(usd) = val.pointer("/ethereum/usd").and_then(|v| v.as_f64())
    {
        let chg = val
            .pointer("/ethereum/usd_24h_change")
            .and_then(|v| v.as_f64());
        return Some((usd, chg));
    }
    // Fallback: Coinbase spot price
    if let Ok(resp) = http
        .get("https://api.coinbase.com/v2/prices/ETH-USD/spot")
        .send()
        .await
        && resp.status().is_success()
        && let Ok(val) = resp.json::<serde_json::Value>().await
        && let Some(usd_str) = val.pointer("/data/amount").and_then(|v| v.as_str())
        && let Ok(usd) = usd_str.parse::<f64>()
    {
        return Some((usd, None));
    }
    None
}

/// On-chain ERC-20 token metadata enricher (`name()`, `symbol()`, `decimals()`, `totalSupply()`).
pub async fn enrich_token_metadata(
    client: &EthrexClient,
    store: &dyn ExplorerStore,
    token_addr: Address,
) -> Option<TokenInfo> {
    if let Ok(Some(existing)) = store.get_token_info(token_addr).await
        && existing.symbol != "TOKEN"
    {
        return Some(existing);
    }
    let (name_res, sym_res, dec_res, sup_res) = tokio::join!(
        client.eth_call(token_addr, &[0x06, 0xfd, 0xde, 0x03]), // name()
        client.eth_call(token_addr, &[0x95, 0xd8, 0x9b, 0x41]), // symbol()
        client.eth_call(token_addr, &[0x31, 0x3c, 0xe5, 0x67]), // decimals()
        client.eth_call(token_addr, &[0x18, 0x16, 0x0d, 0xdd]), // totalSupply()
    );
    let name = name_res
        .ok()
        .and_then(|b| decode_abi_string_or_bytes32(&b))
        .unwrap_or_else(|| format!("Token {}", token_addr.short()));
    let symbol = sym_res
        .ok()
        .and_then(|b| decode_abi_string_or_bytes32(&b))
        .unwrap_or_else(|| "TOKEN".to_string());
    let decimals = dec_res
        .ok()
        .and_then(|b| if b.len() >= 32 { Some(b[31]) } else { None })
        .unwrap_or(18);
    let total_supply_hex = sup_res
        .ok()
        .filter(|b| b.len() >= 32)
        .map(|b| format!("0x{}", hex::encode(&b[..32])));

    let existing_transfers = store
        .get_token_info(token_addr)
        .await
        .ok()
        .flatten()
        .map(|t| t.transfers_count)
        .unwrap_or(0);

    let info = TokenInfo {
        address: token_addr,
        standard: TokenStandard::Erc20,
        name,
        symbol,
        decimals,
        total_supply_hex,
        transfers_count: existing_transfers,
    };
    let _ = store.upsert_token_info(info.clone()).await;
    Some(info)
}

/// Queries live ERC-20 `balanceOf(address)` for a specific token and holder.
pub async fn fetch_erc20_balance(
    client: &EthrexClient,
    token_addr: Address,
    holder: Address,
) -> Option<String> {
    let mut calldata = [0u8; 36];
    calldata[..4].copy_from_slice(&[0x70, 0xa0, 0x82, 0x31]); // balanceOf(address)
    calldata[16..36].copy_from_slice(&holder.0);
    let ret = client.eth_call(token_addr, &calldata).await.ok()?;
    if ret.len() >= 32 {
        Some(format!("0x{}", hex::encode(&ret[..32])))
    } else {
        None
    }
}

/// Flattens a hierarchical `CallTrace` into Etherscan-style internal transactions.
pub fn flatten_call_trace(
    root: &CallTrace,
    block_number: u64,
    tx_hash: H256,
    timestamp: u64,
) -> Vec<InternalTx> {
    fn walk(
        node: &CallTrace,
        path: &str,
        block_number: u64,
        tx_hash: H256,
        timestamp: u64,
        out: &mut Vec<InternalTx>,
    ) {
        if !path.is_empty() {
            out.push(InternalTx {
                block_number,
                tx_hash,
                trace_id: path.to_string(),
                call_type: node.call_type.clone(),
                from: node.from,
                to: node.to,
                value_wei: node.value_wei,
                gas: node.gas,
                gas_used: node.gas_used,
                is_error: node.error.is_some(),
                error: node.error.clone(),
                timestamp,
            });
        }
        for (idx, child) in node.calls.iter().enumerate() {
            let next = if path.is_empty() {
                format!("{idx}")
            } else {
                format!("{path}_{idx}")
            };
            walk(child, &next, block_number, tx_hash, timestamp, out);
        }
    }
    let mut out = Vec::new();
    walk(root, "", block_number, tx_hash, timestamp, &mut out);
    out
}

/// Enriches unknown 4-byte method names in a transaction via OpenChain.
pub async fn enrich_tx_signatures(tx: &mut Transaction) {
    if let Some(sel) = tx.method_selector
        && tx.method_name.starts_with("0x")
        && let Some(sig) = lookup_function_signature(sel).await
    {
        if let Some(open) = sig.find('(') {
            tx.method_name = sig[..open].to_string();
        } else {
            tx.method_name = sig;
        }
    }
}

pub fn normalize_block(
    rpc_block: RpcBlock,
    receipts: Vec<RpcReceipt>,
) -> (Block, Vec<Transaction>) {
    let number = parse_hex_u64(&rpc_block.number);
    let timestamp = parse_hex_u64(&rpc_block.timestamp);
    let gas_limit = parse_hex_u64(&rpc_block.gas_limit);
    let gas_used = parse_hex_u64(&rpc_block.gas_used);
    let base_fee_per_gas = rpc_block.base_fee_per_gas.as_deref().map(parse_hex_u128);
    let blob_gas_used = rpc_block.blob_gas_used.as_deref().map(parse_hex_u64);
    let excess_blob_gas = rpc_block.excess_blob_gas.as_deref().map(parse_hex_u64);
    let size = rpc_block.size.as_deref().map(parse_hex_u64).unwrap_or(0);
    let extra_data = decode_hex_bytes(&rpc_block.extra_data);
    let withdrawals_count = rpc_block
        .withdrawals
        .as_ref()
        .map(|w| w.len() as u32)
        .unwrap_or(0);

    let receipt_map: HashMap<H256, RpcReceipt> = receipts
        .into_iter()
        .map(|r| (r.transaction_hash, r))
        .collect();

    let mut txs = Vec::with_capacity(rpc_block.transactions.len());
    let mut tx_hashes = Vec::with_capacity(rpc_block.transactions.len());
    let mut total_fees_wei: u128 = 0;

    for (idx, rtx) in rpc_block.transactions.into_iter().enumerate() {
        let tx_hash = rtx.hash;
        tx_hashes.push(tx_hash);
        let receipt = receipt_map.get(&tx_hash);
        let input = decode_hex_bytes(&rtx.input);
        let (method_selector, method_name) = decode_method_name(&input, rtx.to);
        let gas_limit_tx = parse_hex_u64(&rtx.gas);
        let gas_price = rtx.gas_price.as_deref().map(parse_hex_u128).unwrap_or(0);
        let max_fee = rtx.max_fee_per_gas.as_deref().map(parse_hex_u128);
        let max_prio = rtx.max_priority_fee_per_gas.as_deref().map(parse_hex_u128);
        let value_wei = parse_hex_u128(&rtx.value);
        let tx_index = rtx
            .transaction_index
            .as_deref()
            .map(|s| parse_hex_u64(s) as u32)
            .unwrap_or(idx as u32);
        let tx_type = rtx
            .tx_type
            .as_deref()
            .map(|s| parse_hex_u64(s) as u8)
            .unwrap_or(0);

        let (gas_used_tx, effective_gas_price, status, created_contract, logs) =
            if let Some(rcpt) = receipt {
                let gu = parse_hex_u64(&rcpt.gas_used);
                let egp = rcpt
                    .effective_gas_price
                    .as_deref()
                    .map(parse_hex_u128)
                    .unwrap_or(gas_price);
                let ok = rcpt
                    .status
                    .as_deref()
                    .map(|s| parse_hex_u64(s) != 0)
                    .unwrap_or(true);
                let logs = rcpt
                    .logs
                    .iter()
                    .enumerate()
                    .map(|(li, rl)| LogEntry {
                        address: rl.address,
                        topics: rl.topics.clone(),
                        data: decode_hex_bytes(&rl.data),
                        block_number: number,
                        tx_hash,
                        tx_index,
                        log_index: rl
                            .log_index
                            .as_deref()
                            .map(|s| parse_hex_u64(s) as u32)
                            .unwrap_or(li as u32),
                        decoded_name: rl.topics.first().and_then(decode_event_name),
                    })
                    .collect();
                (gu, egp, ok, rcpt.contract_address, logs)
            } else {
                (gas_limit_tx, gas_price, true, None, Vec::new())
            };

        total_fees_wei = total_fees_wei
            .saturating_add((gas_used_tx as u128).saturating_mul(effective_gas_price));

        let token_transfers = extract_token_transfers(&logs, timestamp);
        let blob_versioned_hashes = rtx.blob_versioned_hashes.unwrap_or_default();
        let authorization_list: Vec<AuthorizationItem> = rtx
            .authorization_list
            .unwrap_or_default()
            .into_iter()
            .map(|a| AuthorizationItem {
                chain_id: parse_hex_u64(&a.chain_id),
                address: a.address,
                nonce: parse_hex_u64(&a.nonce),
            })
            .collect();

        let action_summary = if !authorization_list.is_empty() {
            Some(format!(
                "EIP-7702 Set-Code Delegation ({} authorization{})",
                authorization_list.len(),
                if authorization_list.len() == 1 {
                    ""
                } else {
                    "s"
                }
            ))
        } else if !blob_versioned_hashes.is_empty() {
            let submitter = ethrex_scan_primitives::lookup_label_record(&rtx.from)
                .map(|l| l.name_tag)
                .unwrap_or_else(|| rtx.from.short());
            Some(format!(
                "Submit {} EIP-4844 Blob{} ({submitter})",
                blob_versioned_hashes.len(),
                if blob_versioned_hashes.len() == 1 {
                    ""
                } else {
                    "s"
                }
            ))
        } else {
            synthesize_action_summary(rtx.to, value_wei, &method_name, &logs, &token_transfers)
        };

        txs.push(Transaction {
            hash: tx_hash,
            block_number: number,
            block_hash: rpc_block.hash,
            tx_index,
            timestamp,
            tx_type,
            from: rtx.from,
            to: rtx.to,
            created_contract,
            value_wei,
            gas_limit: gas_limit_tx,
            gas_used: gas_used_tx,
            gas_price,
            effective_gas_price,
            max_fee_per_gas: max_fee,
            max_priority_fee_per_gas: max_prio,
            nonce: parse_hex_u64(&rtx.nonce),
            input,
            method_selector,
            method_name,
            action_summary,
            status,
            blob_versioned_hashes,
            authorization_list,
            logs,
            token_transfers,
        });
    }

    let burnt_fees_wei = base_fee_per_gas
        .map(|bf| bf.saturating_mul(gas_used as u128))
        .unwrap_or(0);

    let block = Block {
        number,
        hash: rpc_block.hash,
        parent_hash: rpc_block.parent_hash,
        state_root: rpc_block.state_root,
        timestamp,
        miner: rpc_block.miner,
        gas_limit,
        gas_used,
        base_fee_per_gas,
        blob_gas_used,
        excess_blob_gas,
        size,
        extra_data,
        tx_count: tx_hashes.len() as u32,
        withdrawals_count,
        total_fees_wei,
        burnt_fees_wei,
        tx_hashes,
    };

    (block, txs)
}

pub fn chain_id_to_name(chain_id: u64) -> &'static str {
    match chain_id {
        1 => "Ethereum Mainnet",
        9 => "ethrex Devnet",
        11155111 => "Sepolia Testnet",
        17000 => "Holesky Testnet",
        560048 => "Hoodi Testnet",
        31337 => "Local Devnet",
        31338 => "ethrex Testnet",
        _ => "Ethereum EVM",
    }
}
