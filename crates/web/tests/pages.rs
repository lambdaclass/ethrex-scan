//! Requests pages while a mock node serves blocks 1 (one transaction) and 2 (none).

use axum::{Json, Router, body::Body, http::Request, http::StatusCode, routing::post};
use ethrex_scan_client::EthrexClient;
use ethrex_scan_indexer::fetch_block_from_node;
use ethrex_scan_storage::{ExplorerStore, memory::MemoryStore};
use ethrex_scan_verifier::{EnsResolver, SourcifyClient};
use ethrex_scan_web::{WebState, router};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

fn hash(n: u64) -> String {
    format!("0x{n:064x}")
}

const SENDER: &str = "0x00000000000000000000000000000000000000aa";

fn block(number: u64) -> Value {
    let tx = json!({
        "hash": hash(100), "blockNumber": "0x1", "from": SENDER, "to": SENDER, "value": "0x0",
        "gas": "0x1", "gasPrice": "0x1", "nonce": "0x0", "input": "0x",
    });
    json!({
        "number": format!("0x{number:x}"), "hash": hash(number), "parentHash": hash(number - 1),
        "stateRoot": hash(0), "timestamp": "0x1", "miner": SENDER, "gasLimit": "0x1",
        "gasUsed": "0x1", "extraData": "0x",
        "transactions": if number == 1 { vec![tx] } else { vec![] },
    })
}

async fn node(Json(req): Json<Value>) -> Json<Value> {
    let result = match (req["method"].as_str().unwrap(), req["params"][0].as_str()) {
        ("eth_getBlockByNumber", Some("0x1")) => block(1),
        // Like ethrex, which has no pending block of its own.
        ("eth_getBlockByNumber", Some("0x2" | "pending")) => block(2),
        ("eth_blockNumber", _) => json!("0x2"),
        ("eth_getBlockReceipts", _) => json!([{
            "transactionHash": hash(100), "transactionIndex": "0x0", "blockNumber": "0x1",
            "blockHash": hash(1), "gasUsed": "0x1", "status": "0x1", "logs": [],
        }]),
        ("txpool_content", _) => {
            let error = json!({ "code": -32601, "message": "method not found" });
            return Json(json!({ "id": req["id"], "error": error }));
        }
        _ => Value::Null,
    };
    Json(json!({ "id": req["id"], "result": result }))
}

/// An explorer that has indexed the given blocks.
async fn explorer(indexed: &[u64]) -> Router {
    ethrex_scan_primitives::set_external_lookups(false);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().route("/", post(node));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = Arc::new(EthrexClient::from_url_or_ipc(&url));
    let store = Arc::new(MemoryStore::new());
    for &number in indexed {
        let found = fetch_block_from_node(&client, number).await.unwrap();
        let (block, txs) = found.unwrap();
        store.insert_block_with_txs(block, txs).await.unwrap();
    }
    router(WebState {
        store,
        client,
        beacon: None,
        sourcify: Arc::new(SourcifyClient::new()),
        ens: Arc::new(EnsResolver::new()),
    })
}

async fn get(app: &Router, uri: &str) -> (StatusCode, String) {
    let request = Request::get(uri).body(Body::empty()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX).await;
    (status, String::from_utf8(body.unwrap().to_vec()).unwrap())
}

const NOT_INDEXED: &str = "It is not indexed";

#[tokio::test]
async fn an_empty_list_does_not_make_a_block_unindexed() {
    let app = explorer(&[1, 2]).await;
    for uri in [
        "/txs?block=1",
        "/txs?block=2",
        "/txs?block=1&p=2",
        "/txs?block=1&a=0x1111111111111111111111111111111111111111",
    ] {
        let (status, html) = get(&app, uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert!(!html.contains(NOT_INDEXED), "{uri}");
        assert!(html.contains("Indexed transactions: "), "{uri}");
    }
}

#[tokio::test]
async fn blocks_from_the_node_are_not_called_indexed() {
    let app = explorer(&[2]).await;
    let (_, html) = get(&app, "/txs?block=1").await;
    assert!(html.contains("Transactions in this block: 1"));
    assert!(html.contains(NOT_INDEXED));
    let other = "/txs?block=1&a=0x1111111111111111111111111111111111111111";
    let (_, html) = get(&app, other).await;
    assert!(html.contains("Matching transactions in this block: 0"));
    let (status, _) = get(&app, "/txs?block=99").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_replay_of_an_unknown_transaction_is_not_replaced_by_an_example() {
    let app = explorer(&[1]).await;
    let (status, _) = get(&app, &format!("/simulate?tx={}", hash(100))).await;
    assert_eq!(status, StatusCode::OK);
    for tx in [hash(5), "nonsense".to_string()] {
        let (status, _) = get(&app, &format!("/simulate?tx={tx}")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}

#[tokio::test]
async fn mined_transactions_are_not_shown_as_pending() {
    let app = explorer(&[1]).await;
    let (status, html) = get(&app, "/txsPending").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(html.contains("does not offer its mempool"));
}
