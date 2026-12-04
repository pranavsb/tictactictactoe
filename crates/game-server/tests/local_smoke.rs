//! End-to-end check against the local gateway and AWS Emulator.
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

/// Reads until a message of `kind` arrives.
async fn until(ws: &mut Ws, kind: &str) -> Value {
    loop {
        let m = recv(ws).await;
        if m["type"] == kind {
            return m;
        }
    }
}

#[tokio::test]
#[ignore]
async fn full_online_flow() {
    let mut host = open().await;
    send(&mut host, json!({"action": "ping"})).await;
    assert_eq!(recv(&mut host).await["type"], "pong");

    send(&mut host, json!({"action": "createRoom"})).await;
    let created = recv(&mut host).await;
    assert_eq!(created["type"], "roomCreated");
    let code = created["code"].as_str().unwrap().to_string();

    let mut guest = open().await;
    // Lower case works too.
    send(&mut guest, json!({"action": "joinRoom", "code": code.to_lowercase()})).await;
    let joined = recv(&mut guest).await;
    assert_eq!(joined["type"], "joined");
    let guest_token = joined["seatToken"].as_str().unwrap().to_string();
    let g_start = until(&mut guest, "gameStart").await;
    let h_start = until(&mut host, "gameStart").await;
    assert_ne!(g_start["you"], h_start["you"], "sides must differ");
    let state = until(&mut host, "state").await;
    let mut version = state["version"].as_i64().unwrap();
    until(&mut guest, "state").await;

    // Status: active for a seated player as soon as both joined; nothing leaks for a wrong key.
    let mut probe = open().await;
    send(&mut probe, json!({"action": "roomStatus", "code": code, "seatToken": guest_token})).await;
    assert_eq!(recv(&mut probe).await, json!({"type": "roomStatus", "code": code, "active": true}));
    send(&mut probe, json!({"action": "roomStatus", "code": code, "seatToken": "nope"})).await;
    assert_eq!(recv(&mut probe).await["active"], false);
    send(&mut probe, json!({"action": "roomStatus", "code": "ZZZZZZ", "seatToken": guest_token})).await;
    assert_eq!(recv(&mut probe).await["active"], false);
    drop(probe);

    // Room full, bad codes, junk.
    let mut third = open().await;
    send(&mut third, json!({"action": "joinRoom", "code": code})).await;
    assert_eq!(recv(&mut third).await["code"], "ROOM_FULL");
    send(&mut third, json!({"action": "joinRoom", "code": "ZZZZZZ"})).await;
    assert_eq!(recv(&mut third).await["code"], "ROOM_NOT_FOUND");
    send(&mut third, json!({"action": "joinRoom", "code": "bad!"})).await;
    assert_eq!(recv(&mut third).await["code"], "BAD_REQUEST");
    third.send(Message::text("not json")).await.unwrap();
    assert_eq!(recv(&mut third).await["code"], "BAD_REQUEST");
    third.send(Message::text("x".repeat(4096))).await.unwrap();
    assert_eq!(recv(&mut third).await["message"], "message too large");
    send(&mut third, json!({"action": "move", "code": code, "mv": 40, "version": version})).await;
    assert_eq!(recv(&mut third).await["code"], "BAD_SEAT");

    let (mut x, mut o) = if h_start["you"] == "X" { (host, guest) } else { (guest, host) };
    let o_is_guest = h_start["you"] == "X";

    // O can't move first.
    send(&mut o, json!({"action": "move", "code": code, "mv": 40, "version": version})).await;
    assert_eq!(recv(&mut o).await["code"], "NOT_YOUR_TURN");
    until(&mut o, "state").await;

    // X moves; both see it.
    send(&mut x, json!({"action": "move", "code": code, "mv": 40, "version": version})).await;
    let sx = until(&mut x, "state").await;
    let so = until(&mut o, "state").await;
    assert_eq!(sx["moves"], json!([40]));
    assert_eq!(so["moves"], json!([40]));
    version = so["version"].as_i64().unwrap();

    // Wrong board is refused.
    send(&mut o, json!({"action": "move", "code": code, "mv": 0, "version": version})).await;
    assert_eq!(recv(&mut o).await["code"], "ILLEGAL_MOVE");
    until(&mut o, "state").await;

    // Two moves sent at once with the same version: exactly one lands.
    send(&mut o, json!({"action": "move", "code": code, "mv": 36, "version": version})).await;
    send(&mut o, json!({"action": "move", "code": code, "mv": 37, "version": version})).await;
    let mut errors = 0;
    let mut last_moves = json!(null);
    for _ in 0..3 {
        let m = recv(&mut o).await;
        if m["type"] == "error" {
            assert_eq!(m["code"], "STALE_VERSION");
            errors += 1;
        } else {
            last_moves = m["moves"].clone();
        }
    }
    assert_eq!(errors, 1);
    assert_eq!(last_moves, json!([40, 36]));
    until(&mut x, "state").await;

    // The guest drops; the host sees it, then the guest comes back by seat key.
    let (mut stay, gone) = if o_is_guest { (x, o) } else { (o, x) };
    drop(gone);
    let s = until(&mut stay, "state").await;
    assert_eq!(s["opponentConnected"], false);
    assert!(s["disconnectedAt"].is_i64());

    // Too early to claim the win.
    send(&mut stay, json!({"action": "claimForfeit", "code": code})).await;
    assert_eq!(recv(&mut stay).await["code"], "TOO_EARLY");
    until(&mut stay, "state").await;

    let mut back = open().await;
    send(&mut back, json!({"action": "rejoin", "code": code, "seatToken": "wrong"})).await;
    assert_eq!(recv(&mut back).await["code"], "BAD_SEAT");
    send(&mut back, json!({"action": "rejoin", "code": code, "seatToken": guest_token})).await;
    let b = until(&mut back, "state").await;
    assert_eq!(b["moves"], json!([40, 36]));
    assert_eq!(b["you"], g_start["you"]);
    let s = until(&mut stay, "state").await;
    assert_eq!(s["opponentConnected"], true);

    println!("ROOM_CODE={code}");
}
