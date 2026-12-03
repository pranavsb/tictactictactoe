//! Game server for Ultimate TicTacToe.
//!
//! The same `handle` function runs in two places:
//! - AWS Lambda behind an API Gateway WebSocket API (`bin/lambda.rs`)
//! - a local stand-in for API Gateway (`bin/local_gateway.rs`)
//!
//! Only the outbox (how we send a frame to a socket) differs.

pub mod aws;
pub mod protocol;
pub mod store;

use std::future::Future;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use base64::Engine as _;
use rand::RngExt as _;
use sha2::{Digest, Sha256};

use protocol::{ClientMsg, ErrorCode, ServerMsg, Side, MAX_BODY_BYTES};
use store::{CreateResult, JoinResult, Store};

/// 31 characters: no 0/O, 1/I/L, so codes are easy to read aloud.
/// 31^6 is about 887 million codes.
pub const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
pub const CODE_LEN: usize = 6;
/// A clash needs millions of live rooms; 5 tries is plenty.
const CODE_TRIES: usize = 5;

/// Sends one text frame to one socket.
pub trait Outbox: Send + Sync {
    fn send(&self, conn: &str, msg: &ServerMsg) -> impl Future<Output = Result<()>> + Send;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Connect,
    Disconnect,
    Default,
}

pub struct Event<'a> {
    pub route: Route,
    pub conn: &'a str,
    pub body: Option<&'a str>,
}

pub struct App<O: Outbox> {
    pub store: Store,
    pub outbox: O,
}

pub fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn new_room_code() -> String {
    let mut rng = rand::rng();
    (0..CODE_LEN).map(|_| CODE_ALPHABET[rng.random_range(0..CODE_ALPHABET.len())] as char).collect()
}

/// 32 random bytes, base64url. The client keeps it to reclaim its seat.
pub fn new_seat_token() -> String {
    let bytes: [u8; 32] = rand::rng().random();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Only the hash is stored, so a table read does not leak seats.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn valid_code(code: &str) -> bool {
    code.len() == CODE_LEN && code.bytes().all(|b| CODE_ALPHABET.contains(&b))
}

fn err(code: ErrorCode, message: &str) -> ServerMsg {
    ServerMsg::Error { code, message: message.to_string() }
}

impl<O: Outbox> App<O> {
    pub async fn handle(&self, ev: Event<'_>) -> Result<()> {
        match ev.route {
            Route::Connect => self.store.put_conn(ev.conn, None, now_secs()).await,
            Route::Disconnect => self.store.delete_conn(ev.conn).await,
            Route::Default => {
                let reply = match ev.body {
                    Some(b) if b.len() > MAX_BODY_BYTES => err(ErrorCode::BadRequest, "message too large"),
                    Some(b) => match serde_json::from_str::<ClientMsg>(b) {
                        Ok(msg) => match self.on_msg(ev.conn, msg).await {
                            Ok(Some(r)) => r,
                            Ok(None) => return Ok(()),
                            Err(e) => {
                                tracing::error!(error = %format!("{e:#}"), "handler failed");
                                err(ErrorCode::Internal, "server error")
                            }
                        },
                        Err(_) => err(ErrorCode::BadRequest, "unknown or malformed message"),
                    },
                    None => err(ErrorCode::BadRequest, "empty message"),
                };
                self.outbox.send(ev.conn, &reply).await
            }
        }
    }

    /// Returns the reply for the sender, or `None` if replies were already sent.
    async fn on_msg(&self, conn: &str, msg: ClientMsg) -> Result<Option<ServerMsg>> {
        match msg {
            ClientMsg::Ping => Ok(Some(ServerMsg::Pong)),
            ClientMsg::CreateRoom => {
                let token = new_seat_token();
                let hash = hash_token(&token);
                let now = now_secs();
                for _ in 0..CODE_TRIES {
                    let code = new_room_code();
                    if let CreateResult::Created = self.store.create_room(&code, &hash, conn, now).await? {
                        self.store.put_conn(conn, Some(&code), now).await?;
                        return Ok(Some(ServerMsg::RoomCreated { code, seat_token: token }));
                    }
                }
                anyhow::bail!("no free room code after {CODE_TRIES} tries")
            }
            ClientMsg::JoinRoom { code } => {
                let code = code.trim().to_ascii_uppercase();
                if !valid_code(&code) {
                    return Ok(Some(err(ErrorCode::BadRequest, "bad room code")));
                }
                let Some(room) = self.store.get_room(&code).await? else {
                    return Ok(Some(err(ErrorCode::RoomNotFound, "no such room")));
                };
                if room.guest_hash.is_some() {
                    return Ok(Some(err(ErrorCode::RoomFull, "room is full")));
                }
                let token = new_seat_token();
                let host_side = if rand::rng().random::<bool>() { Side::X } else { Side::O };
                let now = now_secs();
                match self.store.join_room(&room, &hash_token(&token), conn, host_side, now).await? {
                    JoinResult::Conflict => Ok(Some(err(ErrorCode::RoomFull, "room is full"))),
                    JoinResult::Joined => {
                        self.store.put_conn(conn, Some(&code), now).await?;
                        self.outbox.send(conn, &ServerMsg::Joined { code: code.clone(), seat_token: token }).await?;
                        let start = |you| ServerMsg::GameStart { code: code.clone(), you };
                        self.outbox.send(conn, &start(host_side.other())).await?;
                        // The host may have gone; the guest still joined.
                        if let Err(e) = self.outbox.send(&room.host_conn, &start(host_side)).await {
                            tracing::warn!(error = %format!("{e:#}"), "host not reachable");
                        }
                        Ok(None)
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_use_alphabet_and_length() {
        for _ in 0..1000 {
            let c = new_room_code();
            assert!(valid_code(&c), "{c}");
        }
    }

    #[test]
    fn alphabet_has_31_unambiguous_chars() {
        assert_eq!(CODE_ALPHABET.len(), 31);
        for bad in b"01OIL" {
            assert!(!CODE_ALPHABET.contains(bad));
        }
    }

    #[test]
    fn tokens_are_random_and_hash_is_stable() {
        let (a, b) = (new_seat_token(), new_seat_token());
        assert_ne!(a, b);
        assert_eq!(a.len(), 43); // 32 bytes, base64url, no padding
        assert_eq!(hash_token(&a), hash_token(&a));
        assert_ne!(hash_token(&a), a);
    }

    #[test]
    fn parses_client_messages() {
        assert!(matches!(serde_json::from_str::<ClientMsg>(r#"{"action":"ping"}"#).unwrap(), ClientMsg::Ping));
        let j: ClientMsg = serde_json::from_str(r#"{"action":"joinRoom","code":"abc234"}"#).unwrap();
        assert!(matches!(j, ClientMsg::JoinRoom { code } if code == "abc234"));
        assert!(serde_json::from_str::<ClientMsg>(r#"{"action":"nope"}"#).is_err());
    }

    #[test]
    fn server_message_shape() {
        let m = ServerMsg::GameStart { code: "ABC234".into(), you: Side::X };
        assert_eq!(serde_json::to_string(&m).unwrap(), r#"{"type":"gameStart","code":"ABC234","you":"X"}"#);
    }
}
