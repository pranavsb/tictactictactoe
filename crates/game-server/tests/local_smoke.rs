//! End-to-end check against the local gateway and DynamoDB Local.
//! Run with `scripts/local-test.sh` (it starts both). Ignored by plain `cargo test`.
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn url() -> String {
    std::env::var("GATEWAY_URL").unwrap_or_else(|_| "ws://127.0.0.1:8787".to_string())
}

async fn open() -> Ws {
    connect_async(url()).await.expect("connect to local gateway").0
}

async fn send(ws: &mut Ws, v: Value) {
    ws.send(Message::text(v.to_string())).await.unwrap();
}

async fn recv(ws: &mut Ws) -> Value {
    let msg = tokio::time::timeout(Duration::from_secs(5), ws.next()).await.expect("reply within 5 s").unwrap().unwrap();
    serde_json::from_str(msg.to_text().unwrap()).unwrap()
}

#[tokio::test]
#[ignore]
async fn create_join_and_errors() {
    let mut host = open().await;
    send(&mut host, json!({"action": "ping"})).await;
    assert_eq!(recv(&mut host).await["type"], "pong");

    send(&mut host, json!({"action": "createRoom"})).await;
    let created = recv(&mut host).await;
    assert_eq!(created["type"], "roomCreated");
    let code = created["code"].as_str().unwrap().to_string();
    assert_eq!(code.len(), 6);

    let mut guest = open().await;
    // Lower case works too.
    send(&mut guest, json!({"action": "joinRoom", "code": code.to_lowercase()})).await;
    assert_eq!(recv(&mut guest).await["type"], "joined");
    let g_start = recv(&mut guest).await;
    let h_start = recv(&mut host).await;
    assert_eq!(g_start["type"], "gameStart");
    assert_eq!(h_start["type"], "gameStart");
    assert_ne!(g_start["you"], h_start["you"], "sides must differ");

    let mut third = open().await;
    send(&mut third, json!({"action": "joinRoom", "code": code})).await;
    assert_eq!(recv(&mut third).await["code"], "ROOM_FULL");

    send(&mut third, json!({"action": "joinRoom", "code": "ZZZZZZ"})).await;
    assert_eq!(recv(&mut third).await["code"], "ROOM_NOT_FOUND");

    send(&mut third, json!({"action": "joinRoom", "code": "bad!"})).await;
    assert_eq!(recv(&mut third).await["code"], "BAD_REQUEST");

    third.send(Message::text("not json")).await.unwrap();
    assert_eq!(recv(&mut third).await["code"], "BAD_REQUEST");

    let big = "x".repeat(4096);
    third.send(Message::text(big)).await.unwrap();
    assert_eq!(recv(&mut third).await["message"], "message too large");

    println!("ROOM_CODE={code}");
}
