//! Follows a mock node whose chain the tests change.

use super::*;
use axum::{Json, Router, extract::State, routing::post};
use ethrex_scan_primitives::{ContractInfo, TokenHolder, TokenTransfer};
use ethrex_scan_storage::memory::MemoryStore;
use ethrex_scan_storage::{LedgerRange, PageResult, StatsUpdate, StoredBlock};
use parking_lot::Mutex;
use serde_json::{Value, json};

#[derive(Default)]
struct Node {
    /// Block `i` has number `i`. The fork is part of its hash.
    blocks: Vec<Value>,
    decimals: Option<u8>,
    /// Heights whose receipts the node refuses to return.
    no_receipts: Vec<usize>,
    /// Heights whose blocks the node does not find, though its head is higher.
    no_headers: Vec<usize>,
    /// Replaces the receipts of a height.
    receipts: Option<(usize, Value)>,
    /// Swaps the chain for this one when the block at the height is read.
    reorg_when_read: Option<(usize, Vec<Value>)>,
}

fn hash(fork: u8, number: usize) -> String {
    format!("0x{fork:02x}{number:062x}")
}

/// Two token transfers per block, from address 0x…01 to 0x…02, one token each.
fn block(fork: u8, number: usize, parent_fork: u8) -> Value {
    let txs: Vec<Value> = (0..2)
        .map(|i| {
            json!({
                "hash": format!("0x{fork:02x}{:062x}", number * 16 + i + 1),
                "from": format!("0x{:040x}", 1), "to": format!("0x{:040x}", 9),
                "value": "0x0", "gas": "0x9999", "gasPrice": "0x1", "nonce": "0x0", "input": "0x",
            })
        })
        .collect();
    json!({
        "number": format!("0x{number:x}"),
        "hash": hash(fork, number),
        "parentHash": hash(parent_fork, number.saturating_sub(1)),
        "stateRoot": hash(0, 0),
        "timestamp": format!("0x{:x}", 1_700_000_000 + number),
        "miner": format!("0x{:040x}", 0),
        "gasLimit": "0x1", "gasUsed": "0x1", "extraData": "0x",
        "transactions": txs,
    })
}

/// Blocks `0..=head`, on fork 2 from height `fork_at` on.
fn chain(head: usize, fork_at: usize) -> Vec<Value> {
    let fork = |n: usize| if n >= fork_at { 2 } else { 1 };
    (0..=head)
        .map(|n| block(fork(n), n, fork(n.saturating_sub(1))))
        .collect()
}

fn receipts(block: &Value) -> Value {
    let list = block["transactions"].as_array().unwrap();
    let topic = |n: u8| format!("0x{n:064x}");
    list.iter()
        .enumerate()
        .map(|(i, tx)| {
            json!({
                "transactionHash": tx["hash"], "transactionIndex": format!("0x{i:x}"),
                "blockNumber": block["number"], "blockHash": block["hash"],
                "gasUsed": "0x5208", "status": "0x1",
                "logs": [{
                    "address": format!("0x{:040x}", 7),
                    "topics": [ethrex_scan_decoder::TOPIC_TRANSFER, topic(1), topic(2)],
                    "data": topic(1),
                }],
            })
        })
        .collect()
}

async fn answer(State(node): State<Arc<Mutex<Node>>>, Json(req): Json<Value>) -> Json<Value> {
    let mut node = node.lock();
    let number = req["params"][0]
        .as_str()
        .map(|s| quantity_u64(s).unwrap() as usize)
        .unwrap_or(0);
    let result = match req["method"].as_str().unwrap() {
        "eth_blockNumber" => json!(format!("0x{:x}", node.blocks.len() - 1)),
        "eth_getBlockByNumber" => {
            if let Some((_, new)) = node.reorg_when_read.take_if(|(at, _)| *at == number) {
                node.blocks = new;
            }
            if node.no_headers.contains(&number) {
                Value::Null
            } else {
                node.blocks.get(number).cloned().unwrap_or(Value::Null)
            }
        }
        "eth_getBlockReceipts" if node.no_receipts.contains(&number) => Value::Null,
        "eth_getBlockReceipts" => match &node.receipts {
            Some((at, receipts)) if *at == number => receipts.clone(),
            _ => node.blocks.get(number).map_or(Value::Null, receipts),
        },
        // Every contract answers `decimals()`, and nothing else.
        "eth_call" => match (node.decimals, req["params"][0]["data"].as_str()) {
            (Some(decimals), Some("0x313ce567")) => json!(format!("0x{decimals:064x}")),
            _ => Value::Null,
        },
        _ => Value::Null,
    };
    Json(json!({ "jsonrpc": "2.0", "id": req["id"], "result": result }))
}

struct Setup {
    node: Arc<Mutex<Node>>,
    store: Arc<Disk>,
    indexer: Indexer,
    indexed: IndexedChain,
}

impl Setup {
    async fn new(blocks: Vec<Value>, backfill: u64) -> Self {
        let node = Arc::new(Mutex::new(Node {
            blocks,
            ..Default::default()
        }));
        let app = Router::new()
            .route("/", post(answer))
            .with_state(node.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let store = Arc::new(Disk::default());
        let client = Arc::new(EthrexClient::from_url_or_ipc(&url));
        let indexer = Self::indexer(client, store.clone(), backfill);
        Self {
            node,
            store,
            indexer,
            indexed: IndexedChain::default(),
        }
    }

    fn indexer(client: Arc<EthrexClient>, store: Arc<Disk>, backfill: u64) -> Indexer {
        let config = IndexerConfig {
            initial_backfill_blocks: backfill,
            ..Default::default()
        };
        Indexer::new(client, None, store, broadcast::channel(16).0, config)
    }

    /// Forgets everything but the store.
    fn restart(&mut self) {
        self.indexed = IndexedChain::default();
        self.indexer = Self::indexer(self.indexer.client.clone(), self.store.clone(), 1);
    }

    /// Stores blocks of the node without the indexer, like a backfill.
    async fn store_directly(&self, numbers: std::ops::RangeInclusive<u64>) {
        for number in numbers {
            let found = fetch_block_from_node(&self.indexer.client, number).await;
            let (block, txs) = found.unwrap().unwrap();
            self.store.insert_block_with_txs(block, txs).await.unwrap();
        }
    }

    fn numbers(&self) -> Vec<u64> {
        self.indexed.blocks.iter().map(|b| b.0).collect()
    }

    async fn advance(&mut self) -> Result<()> {
        self.indexer.advance(&mut self.indexed).await
    }

    /// Checks that the store has exactly the chain of the node, and nothing of another fork.
    async fn assert_follows_node(&self) {
        let blocks = self.node.lock().blocks.clone();
        let stored = self.store.list_blocks(1, 100).await.unwrap().items;
        let stored: Vec<String> = stored.iter().rev().map(|b| b.hash.to_hex()).collect();
        let expected: Vec<&str> = blocks.iter().map(|b| b["hash"].as_str().unwrap()).collect();
        assert_eq!(stored, expected);

        let transfers = 2 * blocks.len();
        let stats = self.store.get_stats().await.unwrap();
        assert_eq!(stats.head_block as usize, blocks.len() - 1);
        assert_eq!(stats.indexed_txs as usize, transfers);
        assert_eq!(stats.indexed_token_transfers, Some(transfers as u64));
        let token = format!("0x{:040x}", 7).parse().unwrap();
        let holders = self.store.list_token_holders(token, 10).await.unwrap();
        assert_eq!(holders[0].balance_raw, transfers as u128);
        let info = self.store.get_token_info(token).await.unwrap().unwrap();
        assert_eq!(info.transfers_count as usize, transfers);
    }
}

/// A durable ledger that can fail halfway through a write or a rollback.
#[derive(Default)]
struct Disk {
    memory: MemoryStore,
    /// Stores the next block, but reports an error and does not count it as complete.
    interrupt_insert: Mutex<bool>,
    /// Stores the next block completely, but reports an error.
    lose_answer: Mutex<bool>,
    /// Reports an error without deleting anything.
    interrupt_rollback: Mutex<bool>,
    incomplete: Mutex<Option<u64>>,
}

#[async_trait::async_trait]
impl ExplorerStore for Disk {
    async fn insert_block_with_txs(&self, block: Block, txs: Vec<Transaction>) -> Result<()> {
        let number = block.number;
        self.memory.insert_block_with_txs(block, txs).await?;
        if std::mem::take(&mut *self.interrupt_insert.lock()) {
            *self.incomplete.lock() = Some(number);
            bail!("disk full");
        }
        if std::mem::take(&mut *self.lose_answer.lock()) {
            bail!("connection lost");
        }
        Ok(())
    }
    async fn rollback_from_block(&self, number: u64) -> Result<()> {
        if std::mem::take(&mut *self.interrupt_rollback.lock()) {
            bail!("connection lost");
        }
        self.incomplete.lock().take_if(|n| *n >= number);
        self.memory.rollback_from_block(number).await
    }
    async fn check_ledger(&self) -> Result<Option<LedgerRange>> {
        let tail = self.ledger_tail(1000).await?.unwrap();
        for pair in tail.windows(2) {
            ensure!(pair[1].parent_hash == pair[0].hash, "not one chain");
        }
        Ok(tail.first().map(|&first| LedgerRange {
            first,
            last: *tail.last().unwrap(),
        }))
    }
    async fn ledger_tail(&self, limit: usize) -> Result<Option<Vec<StoredBlock>>> {
        let incomplete = *self.incomplete.lock();
        let page = self.memory.list_blocks(1, limit).await?;
        let complete = page
            .items
            .iter()
            .rev()
            .filter(|b| Some(b.number) != incomplete);
        let stored = complete.map(|b| StoredBlock {
            number: b.number,
            hash: b.hash,
            parent_hash: b.parent_hash,
        });
        Ok(Some(stored.collect()))
    }
    async fn get_block_by_number(&self, number: u64) -> Result<Option<Block>> {
        self.memory.get_block_by_number(number).await
    }
    async fn get_block_by_hash(&self, hash: H256) -> Result<Option<Block>> {
        self.memory.get_block_by_hash(hash).await
    }
    async fn list_blocks(&self, page: usize, size: usize) -> Result<PageResult<Block>> {
        self.memory.list_blocks(page, size).await
    }
    async fn get_tx(&self, hash: H256) -> Result<Option<Transaction>> {
        self.memory.get_tx(hash).await
    }
    async fn list_txs(
        &self,
        block: Option<u64>,
        address: Option<Address>,
        page: usize,
        size: usize,
    ) -> Result<PageResult<Transaction>> {
        self.memory.list_txs(block, address, page, size).await
    }
    async fn list_token_transfers(
        &self,
        token: Option<Address>,
        address: Option<Address>,
        standard: Option<TokenStandard>,
        page: usize,
        size: usize,
    ) -> Result<PageResult<TokenTransfer>> {
        self.memory
            .list_token_transfers(token, address, standard, page, size)
            .await
    }
    async fn insert_internal_txs(&self, txs: Vec<InternalTx>) -> Result<()> {
        self.memory.insert_internal_txs(txs).await
    }
    async fn list_internal_txs(
        &self,
        tx: Option<H256>,
        address: Option<Address>,
        page: usize,
        size: usize,
    ) -> Result<PageResult<InternalTx>> {
        self.memory.list_internal_txs(tx, address, page, size).await
    }
    async fn list_token_holders(&self, token: Address, limit: usize) -> Result<Vec<TokenHolder>> {
        self.memory.list_token_holders(token, limit).await
    }
    async fn list_logs(
        &self,
        address: Option<Address>,
        topic0: Option<H256>,
        limit: usize,
    ) -> Result<Vec<LogEntry>> {
        self.memory.list_logs(address, topic0, limit).await
    }
    async fn get_token_info(&self, address: Address) -> Result<Option<TokenInfo>> {
        self.memory.get_token_info(address).await
    }
    async fn upsert_token_info(&self, info: TokenInfo) -> Result<()> {
        self.memory.upsert_token_info(info).await
    }
    async fn list_tokens(&self, limit: usize) -> Result<Vec<TokenInfo>> {
        self.memory.list_tokens(limit).await
    }
    async fn get_contract(&self, address: Address) -> Result<Option<ContractInfo>> {
        self.memory.get_contract(address).await
    }
    async fn upsert_contract(&self, info: ContractInfo) -> Result<()> {
        self.memory.upsert_contract(info).await
    }
    async fn list_verified_contracts(&self, limit: usize) -> Result<Vec<ContractInfo>> {
        self.memory.list_verified_contracts(limit).await
    }
    async fn get_stats(&self) -> Result<ChainStats> {
        self.memory.get_stats().await
    }
    async fn update_stats(&self, update: StatsUpdate) -> Result<()> {
        self.memory.update_stats(update).await
    }
}

const NO_FORK: usize = usize::MAX;

#[tokio::test]
async fn follows_a_growing_chain() {
    let mut s = Setup::new(chain(3, NO_FORK), 100).await;
    s.advance().await.unwrap();
    s.assert_follows_node().await;
    s.node.lock().blocks = chain(6, NO_FORK);
    s.advance().await.unwrap();
    s.assert_follows_node().await;
}

#[tokio::test]
async fn follows_reorgs_to_a_higher_equal_and_lower_head() {
    for head in [8, 6, 4] {
        let mut s = Setup::new(chain(6, NO_FORK), 100).await;
        s.advance().await.unwrap();
        s.node.lock().blocks = chain(head, 3);
        s.advance().await.unwrap();
        s.assert_follows_node().await;
    }
}

#[tokio::test]
async fn a_node_that_is_behind_deletes_nothing() {
    for restart in [false, true] {
        let mut s = Setup::new(chain(30, NO_FORK), 100).await;
        s.advance().await.unwrap();
        if restart {
            s.restart();
        }
        for head in 0..30 {
            s.node.lock().blocks = chain(head, NO_FORK);
            let err = s.advance().await.unwrap_err();
            assert!(format!("{err:#}").contains("behind the index at 30"));
        }
        s.node.lock().blocks = chain(31, NO_FORK);
        s.advance().await.unwrap();
        s.assert_follows_node().await;
    }
}

#[tokio::test]
async fn a_node_that_was_rewound_is_followed_once_it_diverges() {
    let mut s = Setup::new(chain(6, NO_FORK), 100).await;
    s.advance().await.unwrap();
    s.node.lock().blocks = chain(2, NO_FORK);
    assert!(s.advance().await.is_err());
    s.node.lock().blocks = chain(3, 3);
    s.advance().await.unwrap();
    s.assert_follows_node().await;
}

#[tokio::test]
async fn a_reorg_during_catch_up_leaves_no_mixed_chain() {
    let mut s = Setup::new(chain(6, NO_FORK), 100).await;
    s.node.lock().reorg_when_read = Some((4, chain(6, 2)));
    s.advance().await.unwrap();
    // Block 4 of the new fork is not a child of the indexed block 3.
    assert_eq!(s.indexed.tip().unwrap().0, 3);
    s.advance().await.unwrap();
    s.assert_follows_node().await;
}

#[tokio::test]
async fn missing_receipts_stop_the_index_until_they_are_back() {
    let mut s = Setup::new(chain(5, NO_FORK), 100).await;
    s.node.lock().no_receipts = vec![3];
    let err = s.advance().await.unwrap_err();
    assert!(format!("{err:#}").contains("no receipts for block 3"));

    // Looking at a later block does not hide the gap.
    find_block(&s.indexer.client, &*s.store, 5).await.unwrap();
    assert_eq!(s.store.get_stats().await.unwrap().head_block, 2);

    s.node.lock().no_receipts.clear();
    s.advance().await.unwrap();
    s.assert_follows_node().await;
}

#[tokio::test]
async fn receipts_of_other_transactions_are_refused() {
    let mut s = Setup::new(chain(2, NO_FORK), 100).await;
    let good = receipts(&s.node.lock().blocks[1]);
    let duplicated = json!([good[0], good[0]]);
    let short = json!([good[0]]);
    for bad in [duplicated, short] {
        s.node.lock().receipts = Some((1, bad));
        assert!(s.advance().await.is_err());
        assert_eq!(s.indexed.tip().unwrap().0, 0);
    }
}

#[tokio::test]
async fn a_status_that_is_not_known_is_not_success() {
    let s = Setup::new(chain(1, NO_FORK), 100).await;
    let mut old = receipts(&s.node.lock().blocks[1]);
    old[0].as_object_mut().unwrap().remove("status");
    s.node.lock().receipts = Some((1, old));
    let (_, txs) = fetch_block_from_node(&s.indexer.client, 1)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(txs[0].status, None);
    assert_eq!(txs[1].status, Some(true));
}

#[tokio::test]
async fn the_first_block_is_not_skipped_when_the_head_moves_on() {
    let mut s = Setup::new(chain(5, NO_FORK), 3).await;
    s.node.lock().no_receipts = vec![3];
    assert!(s.advance().await.is_err());
    s.node.lock().blocks = chain(9, NO_FORK);
    assert!(s.advance().await.is_err());
    s.node.lock().no_receipts.clear();
    s.advance().await.unwrap();
    assert_eq!(s.numbers(), (3..=9).collect::<Vec<_>>());
}

#[tokio::test]
async fn a_missing_header_does_not_delete_anything() {
    let mut s = Setup::new(chain(5, NO_FORK), 100).await;
    s.advance().await.unwrap();
    s.node.lock().no_headers = (0..=5).collect();
    assert!(s.advance().await.is_err());
    s.assert_follows_node().await;
}

#[tokio::test]
async fn an_interrupted_write_does_not_mix_forks() {
    let mut s = Setup::new(chain(4, NO_FORK), 100).await;
    s.advance().await.unwrap();
    s.node.lock().blocks = chain(5, NO_FORK);
    *s.store.interrupt_insert.lock() = true;
    assert!(s.advance().await.is_err());
    // The parent stays the same, only the interrupted block is replaced.
    s.node.lock().blocks = chain(5, 5);
    s.advance().await.unwrap();
    s.assert_follows_node().await;
}

#[tokio::test]
async fn an_interrupted_rollback_is_finished_even_if_the_old_fork_returns() {
    let mut s = Setup::new(chain(5, NO_FORK), 100).await;
    s.advance().await.unwrap();
    s.node.lock().blocks = chain(5, 3);
    *s.store.interrupt_rollback.lock() = true;
    assert!(s.advance().await.is_err());
    s.node.lock().blocks = chain(5, NO_FORK);
    s.advance().await.unwrap();
    assert_eq!(s.indexed.rollback_from, None);
    s.assert_follows_node().await;
}

#[tokio::test]
async fn a_block_that_was_stored_despite_an_error_is_kept() {
    let mut s = Setup::new(chain(6, NO_FORK), 1).await;
    *s.store.lose_answer.lock() = true;
    assert!(s.advance().await.is_err());
    // The node restarts with an older head.
    s.node.lock().blocks = chain(4, NO_FORK);
    assert!(s.advance().await.is_err());
    assert_eq!(s.store.get_stats().await.unwrap().indexed_blocks, 1);
    s.node.lock().blocks = chain(7, NO_FORK);
    s.advance().await.unwrap();
    assert_eq!(s.numbers(), [6, 7]);
}

#[tokio::test]
async fn a_reorg_below_the_first_block_finds_what_a_backfill_has_added() {
    for lose_answer in [true, false] {
        let mut s = Setup::new(chain(6, NO_FORK), 1).await;
        *s.store.lose_answer.lock() = lose_answer;
        assert_eq!(s.advance().await.is_err(), lose_answer);
        s.store_directly(2..=5).await;
        s.node.lock().blocks = chain(6, 5);
        s.advance().await.unwrap();
        assert_eq!(s.numbers(), [2, 3, 4, 5, 6]);
        s.store.check_ledger().await.unwrap();
    }
}

#[tokio::test]
async fn a_restart_goes_on_from_the_common_ancestor() {
    // The chain while the explorer was off: grown, or forked to a higher or lower head.
    for new in [chain(9, NO_FORK), chain(7, 4), chain(4, 3)] {
        let mut s = Setup::new(chain(5, NO_FORK), 100).await;
        s.advance().await.unwrap();
        s.node.lock().blocks = new;
        s.restart();
        s.advance().await.unwrap();
        s.assert_follows_node().await;
    }
}

#[tokio::test]
async fn a_restart_removes_a_block_that_was_not_finished() {
    let mut s = Setup::new(chain(4, NO_FORK), 100).await;
    s.advance().await.unwrap();
    s.node.lock().blocks = chain(5, NO_FORK);
    *s.store.interrupt_insert.lock() = true;
    assert!(s.advance().await.is_err());
    s.node.lock().blocks = chain(5, 5);
    s.restart();
    s.advance().await.unwrap();
    s.assert_follows_node().await;
}

#[tokio::test]
async fn stored_blocks_of_another_chain_are_not_deleted() {
    let mut s = Setup::new(chain(5, NO_FORK), 100).await;
    s.advance().await.unwrap();
    s.node.lock().blocks = chain(5, 0);
    s.restart();
    for _ in 0..2 {
        let err = s.advance().await.unwrap_err();
        assert!(format!("{err:#}").contains("use an empty database"));
    }
    assert_eq!(s.store.get_stats().await.unwrap().indexed_blocks, 6);
}

#[tokio::test]
async fn a_ledger_that_is_not_one_chain_is_refused() {
    // A gap, and a block that is not the child of the one before it.
    for (then, numbers) in [(chain(6, NO_FORK), 5..=6), (chain(6, 2), 3..=6)] {
        let mut s = Setup::new(chain(2, NO_FORK), 100).await;
        s.store_directly(0..=2).await;
        s.node.lock().blocks = then;
        s.store_directly(numbers).await;
        let before = s.store.get_stats().await.unwrap().indexed_blocks;
        for _ in 0..2 {
            let err = s.advance().await.unwrap_err();
            assert!(format!("{err:#}").contains("not one chain"));
        }
        assert_eq!(s.store.get_stats().await.unwrap().indexed_blocks, before);
    }
}

#[tokio::test]
async fn a_block_without_its_list_of_transactions_is_refused() {
    let mut s = Setup::new(chain(2, NO_FORK), 100).await;
    let removed = s.node.lock().blocks[1]
        .as_object_mut()
        .unwrap()
        .remove("transactions");
    assert!(removed.is_some());
    assert!(s.advance().await.is_err());
    assert_eq!(s.numbers(), [0]);
}

#[tokio::test]
async fn logs_are_numbered_through_the_block() {
    let s = Setup::new(chain(1, NO_FORK), 100).await;
    let indices = async || {
        let found = fetch_block_from_node(&s.indexer.client, 1).await?;
        let (_, txs) = found.unwrap();
        let logs = txs.iter().flat_map(|t| &t.logs);
        Ok::<_, anyhow::Error>(logs.map(|l| l.log_index).collect::<Vec<_>>())
    };
    assert_eq!(indices().await.unwrap(), [0, 1]);
    let mut wrong = receipts(&s.node.lock().blocks[1]);
    wrong[1]["logs"][0]["logIndex"] = json!("0x0");
    s.node.lock().receipts = Some((1, wrong));
    assert!(indices().await.is_err());
}

#[tokio::test]
async fn amounts_above_64_bits_survive_json() {
    let mut blocks = chain(1, NO_FORK);
    // 20 ETH.
    blocks[1]["transactions"][0]["value"] = json!("0x1158e460913d00000");
    let s = Setup::new(blocks, 100).await;
    let found = fetch_block_from_node(&s.indexer.client, 1).await.unwrap();
    let value = serde_json::to_value(found.unwrap().1).unwrap();
    assert_eq!(value[0]["value_wei"], "20000000000000000000");
    let back: Vec<Transaction> = serde_json::from_value(value).unwrap();
    assert_eq!(back[0].value_wei, 20_000_000_000_000_000_000);
}

#[tokio::test]
async fn token_units_are_those_of_now_and_not_remembered_ones() {
    let s = Setup::new(chain(1, NO_FORK), 100).await;
    let token = Address([7; 20]);
    let decimals = async || {
        let info = enrich_token_metadata(&s.indexer.client, &*s.store, token).await;
        info.unwrap().decimals
    };
    s.node.lock().decimals = Some(6);
    assert_eq!(decimals().await, Some(6));
    // The contract was upgraded.
    s.node.lock().decimals = Some(18);
    assert_eq!(decimals().await, Some(18));
    s.node.lock().decimals = None;
    assert_eq!(decimals().await, None);
    let remembered = s.store.get_token_info(token).await.unwrap().unwrap();
    assert_eq!(remembered.decimals, Some(18));
}

#[tokio::test]
async fn a_backfill_that_finishes_after_a_failed_pass_is_seen() {
    let mut s = Setup::new(chain(6, NO_FORK), 1).await;
    s.advance().await.unwrap();
    let old = chain(6, NO_FORK);
    let new = chain(6, 5);
    s.node.lock().blocks = new.clone();
    assert!(s.advance().await.is_err());
    s.node.lock().blocks = old;
    s.store_directly(2..=5).await;
    s.node.lock().blocks = new;
    s.advance().await.unwrap();
    assert_eq!(s.numbers(), [2, 3, 4, 5, 6]);
}

#[tokio::test]
async fn nothing_is_written_while_the_ledger_fails_its_check() {
    let mut s = Setup::new(chain(6, NO_FORK), 1).await;
    s.advance().await.unwrap();
    // Leaves a gap.
    s.store_directly(2..=3).await;
    s.node.lock().blocks = chain(6, 5);
    assert!(s.advance().await.is_err());
    s.node.lock().blocks = chain(7, NO_FORK);
    let err = s.advance().await.unwrap_err();
    assert!(format!("{err:#}").contains("not one chain"));
    assert_eq!(s.store.get_stats().await.unwrap().indexed_blocks, 3);
}

#[tokio::test]
async fn metadata_does_not_change_the_number_of_transfers() {
    let mut s = Setup::new(chain(1, NO_FORK), 100).await;
    s.advance().await.unwrap();
    let token = Address([0; 20]);
    let token = Address({
        let mut bytes = token.0;
        bytes[19] = 7;
        bytes
    });
    // Read before more transfers are indexed, and written after.
    let stale = s.store.get_token_info(token).await.unwrap().unwrap();
    s.node.lock().blocks = chain(3, NO_FORK);
    s.advance().await.unwrap();
    s.store.upsert_token_info(stale).await.unwrap();
    let info = s.store.get_token_info(token).await.unwrap().unwrap();
    assert_eq!(info.transfers_count, 8);
}
