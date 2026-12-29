use anyhow::{Context, Result, bail, ensure};
use ethrex_scan_client::{
    EthlambdaClient, EthrexClient, RpcBlock, RpcReceipt, decode_hex_bytes, quantity, quantity_u64,
};
use ethrex_scan_decoder::{
    decode_abi_string_or_bytes32, decode_event_name, decode_method_name, extract_token_transfers,
    lookup_function_signature, synthesize_action_summary,
};
use ethrex_scan_primitives::{
    Address, AuthorizationItem, Block, CallTrace, ChainStats, H256, InternalTx, LiveEvent,
    LogEntry, TokenInfo, TokenStandard, Transaction, external_lookups_enabled, set_chain_id,
};
use ethrex_scan_storage::ExplorerStore;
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
        tokio::spawn(poll_eth_price(self.store.clone()));

        // Built-in labels and token data depend on the chain, so nothing is indexed before the
        // node has said which one it is.
        while let Err(err) = self.refresh_chain_metadata().await {
            warn!(
                "Waiting for the node at {}: {err:#}",
                self.client.endpoint_label()
            );
            let error = format!("the node did not say which chain it is on: {err:#}");
            self.update_stats(move |stats| stats.index_error = Some(error))
                .await;
            tokio::time::sleep(self.config.poll_interval).await;
        }

        let mut indexed = IndexedChain::default();
        loop {
            let error = match self.advance(&mut indexed).await {
                Ok(()) => None,
                Err(err) => {
                    warn!("Indexing stopped, will retry: {err:#}");
                    Some(format!("{err:#}"))
                }
            };
            let tip = indexed.tip().map_or(0, |(number, _)| number);
            self.update_stats(move |stats| {
                stats.index_error = error;
                stats.head_block = tip;
            })
            .await;
            self.refresh_gas_and_stats().await;
            tokio::time::sleep(self.config.poll_interval).await;
        }
    }

    async fn update_stats(&self, update: impl FnOnce(&mut ChainStats) + Send + 'static) {
        if let Err(err) = self.store.update_stats(Box::new(update)).await {
            warn!("Statistics were not updated: {err:#}");
        }
    }

    /// Makes the index follow the node: takes back blocks that are no longer canonical, then
    /// indexes the missing ones in order. Every block has to be the child of the one before it,
    /// so the index never has a gap or a mix of two forks.
    async fn advance(&self, indexed: &mut IndexedChain) -> Result<()> {
        let head = self.client.block_number().await?;
        if !indexed.restored {
            self.restore(indexed).await?;
        }
        self.take_back_reorged_blocks(indexed, head).await?;

        let start = match indexed.tip() {
            Some((number, _)) => number + 1,
            None => self.first_block(indexed, head).await,
        };
        for number in start..=head {
            let (block, txs) = fetch_block_from_node(&self.client, number)
                .await?
                .with_context(|| format!("the node does not have block {number}"))?;
            if let Some((_, tip)) = indexed.tip()
                && block.parent_hash != tip
            {
                // A reorg during this pass. The next pass finds the common ancestor.
                return Ok(());
            }
            let latest_txs = txs.iter().take(6).cloned().collect();
            if let Err(err) = self.store.insert_block_with_txs(block.clone(), txs).await {
                // Some of the block may be stored. By the next pass the node can have another
                // block at this height, so what is there has to go first.
                indexed.rollback_from = Some(number);
                return Err(err).with_context(|| format!("storing block {number}"));
            }
            indexed.push(number, block.hash);
            // Catching up can take long, and health shows how far it is.
            self.update_stats(move |stats| {
                stats.index_error = None;
                stats.head_block = number;
            })
            .await;
            let _ = self.live_tx.send(LiveEvent { block, latest_txs });
            debug!("Indexed block #{number}");
        }
        Ok(())
    }

    /// Where a new index starts. The choice is kept until the first block is indexed, so a block
    /// that cannot be read yet is not skipped when the head moves on.
    async fn first_block(&self, indexed: &mut IndexedChain, head: u64) -> u64 {
        // A node that started from a snapshot does not have older receipts.
        let oldest = self.client.oldest_receipts().await.unwrap_or(0).min(head);
        let start = indexed.start.unwrap_or_else(|| {
            let recent = self.config.initial_backfill_blocks.max(1) - 1;
            head.saturating_sub(recent)
        });
        let start = start.min(head).max(oldest);
        if indexed.start != Some(start) {
            info!("Indexing blocks from {start} on");
        }
        indexed.start = Some(start);
        start
    }

    /// Picks up what an earlier run has stored. Deletes nothing: what has to go is only known
    /// once the blocks are compared with the node.
    async fn restore(&self, indexed: &mut IndexedChain) -> Result<()> {
        let tail = self
            .store
            .ledger_tail(IndexedChain::DEPTH)
            .await
            .context("reading the stored blocks")?;
        indexed.restored = true;
        let Some(tail) = tail else {
            return Ok(());
        };
        indexed.durable = true;
        // Two forks can be mixed in a ledger that an older version or a backfill wrote. From the
        // first block that is not the child of the one before it, nothing can be relied on.
        let broken = tail
            .windows(2)
            .find(|w| w[1].number == w[0].number + 1 && w[1].parent_hash != w[0].hash)
            .map(|w| w[1].number);
        if let Some(number) = broken {
            warn!("Stored block {number} is not the child of the one before it");
        }
        indexed.blocks = tail.iter().map(|b| (b.number, b.hash)).collect();
        // The run may have stopped in the middle of the block after the last one. Without any
        // complete block, all there can be is the rest of the first one.
        let unfinished = tail.last().map_or(0, |b| b.number + 1);
        indexed.rollback_from = Some(broken.unwrap_or(unfinished));
        if let Some(tip) = tail.last() {
            info!("The ledger goes up to block {}", tip.number);
        }
        Ok(())
    }

    /// Goes back to the newest indexed block that is still canonical, and deletes everything after
    /// it. Nothing is deleted before such a block is found.
    async fn take_back_reorged_blocks(&self, indexed: &mut IndexedChain, head: u64) -> Result<()> {
        // What has to go anyway says nothing about the chain.
        let trusted = match indexed.rollback_from {
            Some(from) => indexed.blocks.partition_point(|(number, _)| *number < from),
            None => indexed.blocks.len(),
        };
        if let Some(&(tip, _)) = indexed.blocks[..trusted].last()
            && tip > head
        {
            // A node that is starting can report an old head for a moment.
            indexed.passes_behind += 1;
            ensure!(
                !indexed.durable || indexed.passes_behind > IndexedChain::PASSES_BEHIND,
                "the node is at block {head}, behind the index at {tip}"
            );
        } else {
            indexed.passes_behind = 0;
        }

        let mut kept = trusted;
        while let Some(i) = kept.checked_sub(1) {
            let (number, hash) = indexed.blocks[i];
            if number <= head && self.canonical_hash(number).await? == hash {
                // Blocks before a gap can be from another fork than those after it.
                match self.fork_before_gap(&indexed.blocks[..kept]).await? {
                    Some(bad) => {
                        kept = bad;
                        continue;
                    }
                    None => break,
                }
            }
            kept = i;
        }
        let from = match kept.checked_sub(1) {
            Some(i) if kept < trusted => Some(indexed.blocks[i].0 + 1),
            // Nothing was taken back, but there can be an unfinished block.
            _ if kept == trusted => indexed.rollback_from,
            _ => {
                // More likely another chain, or a node that is behind, than such a deep reorg.
                ensure!(
                    !indexed.durable,
                    "none of the {} newest stored blocks is on the chain of the node, whose head \
                     is {head}. If this is intended, use an empty database",
                    indexed.blocks.len()
                );
                Some(0)
            }
        };
        let Some(from) = from else {
            return Ok(());
        };
        // Stays set until the rollback succeeds. An interrupted one has to be repeated, even if
        // the old fork is canonical again by then.
        indexed.rollback_from = Some(from);
        if kept < trusted {
            warn!("Reorg: taking back the indexed blocks from {from} on");
        }
        self.store
            .rollback_from_block(from)
            .await
            .with_context(|| format!("rolling back from block {from}"))?;
        indexed.blocks.truncate(kept);
        indexed.rollback_from = None;
        Ok(())
    }

    /// The index of the first block that is right before a gap in `blocks` and not canonical.
    async fn fork_before_gap(&self, blocks: &[(u64, H256)]) -> Result<Option<usize>> {
        for (i, pair) in blocks.windows(2).enumerate() {
            let ((number, hash), (next, _)) = (pair[0], pair[1]);
            if next != number + 1 && self.canonical_hash(number).await? != hash {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    /// The hash that the node has at a height up to its head. Not having the block says nothing
    /// about whether another one is canonical, so it is an error.
    async fn canonical_hash(&self, number: u64) -> Result<H256> {
        self.client
            .block_hash(number)
            .await?
            .with_context(|| format!("the node does not have the header of block {number}"))
    }

    async fn refresh_chain_metadata(&self) -> Result<()> {
        let chain_id = self.client.chain_id().await?;
        let version = self.client.client_version().await?;
        set_chain_id(chain_id);
        self.update_stats(move |stats| {
            stats.chain_id = chain_id;
            stats.network_name = chain_id_to_name(chain_id).to_string();
            stats.ethrex_client_version = version;
        })
        .await;
        Ok(())
    }

    /// Asks the nodes first and then changes all fields at once, so a slow answer cannot undo
    /// what another task has written in the meantime.
    async fn refresh_gas_and_stats(&self) {
        let beacon_status = async {
            match &self.beacon {
                Some(beacon) => beacon.fetch_status().await.ok(),
                None => None,
            }
        };
        let (gas_price, priority_fee, blob_fee, safe, finalized, beacon, recent) = tokio::join!(
            self.client.gas_price(),
            self.client.max_priority_fee_per_gas(),
            self.client.blob_base_fee(),
            self.client.block_number_by_tag("safe"),
            self.client.block_number_by_tag("finalized"),
            beacon_status,
            self.store.list_blocks(1, 10),
        );
        let finalized = finalized.ok().flatten();
        let recent = recent.map(|page| page.items).unwrap_or_default();
        let base_fee = recent.first().and_then(|b| b.base_fee_per_gas);
        let tps = match (recent.first(), recent.last()) {
            // The transactions of the oldest block came before the measured time.
            (Some(newest), Some(oldest)) if recent.len() >= 2 => {
                let secs = newest.timestamp.saturating_sub(oldest.timestamp).max(1);
                let txs: u64 = recent[..recent.len() - 1]
                    .iter()
                    .map(|b| u64::from(b.tx_count))
                    .sum();
                txs as f64 / secs as f64
            }
            _ => 0.0,
        };

        let safe = safe.ok().flatten();
        self.update_stats(move |stats| {
            if let Some(fee) = base_fee.or(gas_price.ok()) {
                stats.base_fee_wei = fee;
            }
            if let Ok(fee) = priority_fee {
                stats.priority_fee_wei = fee;
            }
            if let Ok(fee) = blob_fee {
                stats.blob_base_fee_wei = fee;
            }
            stats.safe_block = safe;
            stats.finalized_block = finalized;
            stats.tps = tps;
            stats.beacon = beacon;
        })
        .await;
    }
}

/// What the indexer knows about its own progress.
#[derive(Default)]
struct IndexedChain {
    /// Number and hash of the newest indexed blocks, oldest first. Only a backfill leaves gaps.
    blocks: Vec<(u64, H256)>,
    /// Everything from this block on has to be deleted before indexing goes on.
    rollback_from: Option<u64>,
    /// First block of a new index.
    start: Option<u64>,
    /// The state of an earlier run has been read.
    restored: bool,
    /// The index outlives this process.
    durable: bool,
    /// Passes in a row in which the node was behind the index.
    passes_behind: u32,
}

impl IndexedChain {
    /// Blocks to remember, which is also the deepest reorg that can be followed.
    const DEPTH: usize = 1024;

    /// Passes to wait for a node that is behind before its lower head is believed.
    const PASSES_BEHIND: u32 = 10;

    fn tip(&self) -> Option<(u64, H256)> {
        self.blocks.last().copied()
    }

    fn push(&mut self, number: u64, hash: H256) {
        if self.blocks.len() >= 2 * Self::DEPTH {
            self.blocks.drain(..Self::DEPTH);
        }
        self.blocks.push((number, hash));
    }
}

/// Reads the ETH price every minute, if third-party requests are allowed.
async fn poll_eth_price(store: Arc<dyn ExplorerStore>) {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .expect("price http client");
    while external_lookups_enabled() {
        if let Some((price, change)) = fetch_live_eth_price(&http).await {
            let _ = store
                .update_stats(Box::new(move |stats| {
                    stats.eth_price_usd = Some(price);
                    stats.eth_change_24h_pct = change;
                }))
                .await;
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

/// Reads a block with its transactions and receipts from the node.
pub async fn fetch_block_from_node(
    client: &EthrexClient,
    number: u64,
) -> Result<Option<(Block, Vec<Transaction>)>> {
    let Some(rpc_block) = client.get_block_by_number(number).await? else {
        return Ok(None);
    };
    let receipts = if rpc_block.transactions.is_empty() {
        Vec::new()
    } else {
        client
            .get_block_receipts(number)
            .await
            .with_context(|| format!("receipts of block {number}"))?
            .with_context(|| format!("the node has no receipts for block {number}"))?
    };
    ensure!(
        quantity_u64(&rpc_block.number)? == number,
        "the node returned block {} instead of {number}",
        rpc_block.number
    );
    normalize_block(rpc_block, receipts).map(Some)
}

/// A block from the index, or from the node if it is not indexed. Looking at a block does not
/// index it, because the index has to stay without gaps.
pub async fn find_block(
    client: &EthrexClient,
    store: &dyn ExplorerStore,
    number: u64,
) -> Result<Option<Block>> {
    if let Some(block) = store.get_block_by_number(number).await? {
        return Ok(Some(block));
    }
    let found = fetch_block_from_node(client, number).await?;
    Ok(found.map(|(block, _)| block))
}

/// A canonical block by its hash.
pub async fn find_block_by_hash(
    client: &EthrexClient,
    store: &dyn ExplorerStore,
    hash: H256,
) -> Result<Option<Block>> {
    if let Some(block) = store.get_block_by_hash(hash).await? {
        return Ok(Some(block));
    }
    let Some(rpc_block) = client.get_block_by_hash(hash).await? else {
        return Ok(None);
    };
    let block = find_block(client, store, quantity_u64(&rpc_block.number)?).await?;
    Ok(block.filter(|b| b.hash == hash))
}

/// Where a transaction is.
#[derive(Debug)]
pub enum TxLookup {
    Mined(Box<Transaction>),
    /// The node knows it, but no block has it yet.
    Pending,
    Unknown,
}

/// A transaction from the index, or from the node if its block is not indexed.
pub async fn find_tx(
    client: &EthrexClient,
    store: &dyn ExplorerStore,
    hash: H256,
) -> Result<TxLookup> {
    if let Some(tx) = store.get_tx(hash).await? {
        return Ok(TxLookup::Mined(Box::new(tx)));
    }
    let Some(rpc_tx) = client.get_transaction_by_hash(hash).await? else {
        return Ok(TxLookup::Unknown);
    };
    let number = rpc_tx.block_number.as_deref().map(quantity_u64);
    let Some(number) = number.transpose()? else {
        return Ok(TxLookup::Pending);
    };
    let tx = fetch_block_from_node(client, number)
        .await?
        .and_then(|(_, txs)| txs.into_iter().find(|tx| tx.hash == hash))
        .with_context(|| format!("block {number} no longer has this transaction"))?;
    Ok(TxLookup::Mined(Box::new(tx)))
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

/// Reads the answer of `decimals()`, `None` if it is not a number up to 255.
pub fn decode_decimals(answer: &[u8]) -> Option<u8> {
    let word: &[u8; 32] = answer.try_into().ok()?;
    word[..31].iter().all(|&b| b == 0).then_some(word[31])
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
    let decimals = dec_res.ok().and_then(|b| decode_decimals(&b));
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

/// Combines a block with its receipts, which have to match its transactions one to one. Status,
/// gas used and logs only exist in receipts, so nothing is filled in for a missing one.
pub fn normalize_block(
    rpc_block: RpcBlock,
    receipts: Vec<RpcReceipt>,
) -> Result<(Block, Vec<Transaction>)> {
    let number = quantity_u64(&rpc_block.number)?;
    ensure!(
        receipts.len() == rpc_block.transactions.len(),
        "block {number} has {} transactions, but the node returned {} receipts",
        rpc_block.transactions.len(),
        receipts.len()
    );
    let timestamp = quantity_u64(&rpc_block.timestamp)?;
    let gas_limit = quantity_u64(&rpc_block.gas_limit)?;
    let gas_used = quantity_u64(&rpc_block.gas_used)?;
    let base_fee_per_gas = rpc_block
        .base_fee_per_gas
        .as_deref()
        .map(quantity)
        .transpose()?;
    let blob_gas_used = rpc_block
        .blob_gas_used
        .as_deref()
        .map(quantity_u64)
        .transpose()?;
    let excess_blob_gas = rpc_block
        .excess_blob_gas
        .as_deref()
        .map(quantity_u64)
        .transpose()?;
    let size = rpc_block
        .size
        .as_deref()
        .map(quantity_u64)
        .transpose()?
        .unwrap_or(0);
    let extra_data = decode_hex_bytes(&rpc_block.extra_data);
    let withdrawals_count = rpc_block
        .withdrawals
        .as_ref()
        .map(|w| w.len() as u32)
        .unwrap_or(0);

    let mut txs = Vec::with_capacity(rpc_block.transactions.len());
    let mut tx_hashes = Vec::with_capacity(rpc_block.transactions.len());
    let mut total_fees_wei: u128 = 0;
    let mut next_log_index: u32 = 0;

    for (idx, (rtx, receipt)) in rpc_block.transactions.into_iter().zip(receipts).enumerate() {
        let tx_hash = rtx.hash;
        ensure!(
            receipt.transaction_hash == tx_hash
                && receipt.block_hash == rpc_block.hash
                && quantity_u64(&receipt.transaction_index)? == idx as u64,
            "receipt {idx} of block {number} belongs to another transaction or block"
        );
        tx_hashes.push(tx_hash);
        let input = decode_hex_bytes(&rtx.input);
        let (method_selector, method_name) = decode_method_name(&input, rtx.to);
        let gas_limit_tx = quantity_u64(&rtx.gas)?;
        let gas_price = rtx
            .gas_price
            .as_deref()
            .map(quantity)
            .transpose()?
            .unwrap_or(0);
        let max_fee = rtx.max_fee_per_gas.as_deref().map(quantity).transpose()?;
        let max_prio = rtx
            .max_priority_fee_per_gas
            .as_deref()
            .map(quantity)
            .transpose()?;
        let value_wei = quantity(&rtx.value)?;
        let tx_index = idx as u32;
        let tx_type = rtx
            .tx_type
            .as_deref()
            .map(quantity_u64)
            .transpose()?
            .map(u8::try_from)
            .transpose()?
            .unwrap_or(0);

        let gas_used_tx = quantity_u64(&receipt.gas_used)?;
        let effective_gas_price = receipt
            .effective_gas_price
            .as_deref()
            .map(quantity)
            .transpose()?
            .unwrap_or(gas_price);
        let status = match receipt.status.as_deref().map(quantity).transpose()? {
            None => None,
            Some(0) => Some(false),
            Some(1) => Some(true),
            Some(other) => bail!("receipt {idx} of block {number} has the status {other}"),
        };
        let logs: Vec<LogEntry> = receipt
            .logs
            .iter()
            .map(|rl| {
                // Logs are numbered through the whole block, and stores tell them apart by that.
                let log_index = next_log_index;
                next_log_index += 1;
                if let Some(given) = rl.log_index.as_deref() {
                    ensure!(
                        quantity_u64(given)? == u64::from(log_index),
                        "log {log_index} of block {number} has the index {given}"
                    );
                }
                Ok(LogEntry {
                    address: rl.address,
                    topics: rl.topics.clone(),
                    data: decode_hex_bytes(&rl.data),
                    block_number: number,
                    tx_hash,
                    tx_index,
                    log_index,
                    decoded_name: rl.topics.first().and_then(decode_event_name),
                })
            })
            .collect::<Result<_>>()?;

        total_fees_wei = total_fees_wei
            .saturating_add((gas_used_tx as u128).saturating_mul(effective_gas_price));

        let token_transfers = extract_token_transfers(&logs, timestamp);
        let blob_versioned_hashes = rtx.blob_versioned_hashes.unwrap_or_default();
        let authorization_list: Vec<AuthorizationItem> = rtx
            .authorization_list
            .unwrap_or_default()
            .into_iter()
            .map(|a| AuthorizationItem {
                // Anyone can sign an authorization with any number, which only makes it invalid.
                chain_id: quantity_u64(&a.chain_id).unwrap_or(u64::MAX),
                address: a.address,
                nonce: quantity_u64(&a.nonce).unwrap_or(u64::MAX),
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
            created_contract: receipt.contract_address,
            value_wei,
            gas_limit: gas_limit_tx,
            gas_used: gas_used_tx,
            gas_price,
            effective_gas_price,
            max_fee_per_gas: max_fee,
            max_priority_fee_per_gas: max_prio,
            nonce: quantity_u64(&rtx.nonce)?,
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

    Ok((block, txs))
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

#[cfg(test)]
mod tests;
