//! Local stand-in for API Gateway WebSocket. Runs the same handler as the
//! Lambda, against DynamoDB Local. For development only.
//!
//! Listens on 127.0.0.1:8787 by default (`LOCAL_GATEWAY_ADDR` to change).
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use futures_util::{SinkExt, StreamExt};
use game_server::protocol::ServerMsg;
use game_server::store::Store;
use game_server::{App, Event, Outbox, Route};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

type Conns = Arc<Mutex<HashMap<String, mpsc::UnboundedSender<String>>>>;

#[derive(Clone)]
struct LocalOutbox {
    conns: Conns,
}

impl Outbox for LocalOutbox {
    async fn send(&self, conn: &str, msg: &ServerMsg) -> Result<()> {
        let text = serde_json::to_string(msg)?;
        let tx = self.conns.lock().unwrap().get(conn).cloned();
        // Like API Gateway's GoneException for a closed socket.
        tx.context("gone: connection closed")?.send(text).map_err(|_| anyhow::anyhow!("gone: connection closed"))
    }
}

fn new_conn_id() -> String {
    game_server::new_seat_token()[..16].to_string()
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();
    let addr = std::env::var("LOCAL_GATEWAY_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".to_string());
    let conns: Conns = Arc::default();
    let app = Arc::new(App {
        store: Store::new(game_server::aws::dynamodb_client().await, game_server::aws::table_name()),
        outbox: LocalOutbox { conns: conns.clone() },
        clock: game_server::now_secs,
    });
    let listener = TcpListener::bind(&addr).await.with_context(|| format!("bind {addr}"))?;
    tracing::info!("local gateway on ws://{addr}");

    loop {
        let (tcp, _) = listener.accept().await?;
        let (app, conns) = (app.clone(), conns.clone());
        tokio::spawn(async move {
            let Ok(ws) = tokio_tungstenite::accept_async(tcp).await else { return };
            let id = new_conn_id();
            let (mut sink, mut stream) = ws.split();
            let (tx, mut rx) = mpsc::unbounded_channel::<String>();
            conns.lock().unwrap().insert(id.clone(), tx);
            if let Err(e) = app.handle(Event { route: Route::Connect, conn: &id, body: None }).await {
                tracing::error!("connect: {e:#}");
            }
            let writer = tokio::spawn(async move {
                while let Some(text) = rx.recv().await {
                    if sink.send(Message::text(text)).await.is_err() {
                        break;
                    }
                }
            });
            while let Some(Ok(msg)) = stream.next().await {
                match msg {
                    Message::Text(t) => {
                        if let Err(e) = app.handle(Event { route: Route::Default, conn: &id, body: Some(t.as_str()) }).await {
                            tracing::error!("default: {e:#}");
                        }
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
            conns.lock().unwrap().remove(&id);
            writer.abort();
            if let Err(e) = app.handle(Event { route: Route::Disconnect, conn: &id, body: None }).await {
                tracing::error!("disconnect: {e:#}");
            }
        });
    }
}
