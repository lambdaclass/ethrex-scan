//! Follows a mock node whose chain the tests change.

use super::*;
use axum::{Json, Router, extract::State, routing::post};
use ethrex_scan_storage::memory::MemoryStore;
use parking_lot::Mutex;
use serde_json::{Value, json};

#[derive(Default)]
struct Node {
    /// Block `i` has number `i`. The fork is part of its hash.
    blocks: Vec<Value>,
    /// Heights whose receipts the node refuses to return.
    no_receipts: Vec<usize>,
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
        .map(|s| parse_hex_u64(s) as usize)
        .unwrap_or(0);
    let result = match req["method"].as_str().unwrap() {
        "eth_blockNumber" => json!(format!("0x{:x}", node.blocks.len() - 1)),
        "eth_getBlockByNumber" => {
            if let Some((_, new)) = node.reorg_when_read.take_if(|(at, _)| *at == number) {
                node.blocks = new;
            }
            node.blocks.get(number).cloned().unwrap_or(Value::Null)
        }
        "eth_getBlockReceipts" if node.no_receipts.contains(&number) => Value::Null,
        "eth_getBlockReceipts" => match &node.receipts {
            Some((at, receipts)) if *at == number => receipts.clone(),
            _ => node.blocks.get(number).map_or(Value::Null, receipts),
        },
        _ => Value::Null,
    };
    Json(json!({ "jsonrpc": "2.0", "id": req["id"], "result": result }))
}

struct Setup {
    node: Arc<Mutex<Node>>,
    store: Arc<MemoryStore>,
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
        let store = Arc::new(MemoryStore::new());
        let indexer = Indexer::new(
            Arc::new(EthrexClient::from_url_or_ipc(&url)),
            None,
            store.clone(),
            broadcast::channel(16).0,
            IndexerConfig {
                initial_backfill_blocks: backfill,
                ..Default::default()
            },
        );
        Self {
            node,
            store,
            indexer,
            indexed: IndexedChain::default(),
        }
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
        assert_eq!(stats.indexed_token_transfers as usize, transfers);
        let token = format!("0x{:040x}", 7).parse().unwrap();
        let holders = self.store.list_token_holders(token, 10).await.unwrap();
        assert_eq!(holders[0].balance_raw, transfers as u128);
        let info = self.store.get_token_info(token).await.unwrap().unwrap();
        assert_eq!(info.transfers_count as usize, transfers);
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
async fn follows_a_node_that_went_back() {
    let mut s = Setup::new(chain(4, NO_FORK), 100).await;
    s.advance().await.unwrap();
    s.node.lock().blocks = chain(1, NO_FORK);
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
