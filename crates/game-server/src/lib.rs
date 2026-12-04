//! Game server for Ultimate TicTacToe.
//!
//! The same `handle` function runs in two places:
//! - AWS Lambda behind an API Gateway WebSocket API (`bin/game-server.rs`)
//! - a local stand-in for API Gateway (`bin/local-gateway.rs`)
//!
//! Only the outbox (how we send a frame to a socket) differs.

pub mod aws;
pub mod protocol;
pub mod store;

use std::future::Future;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use base64::Engine as _;
use engine::{Board, Outcome, Player};
use rand::RngExt as _;
use sha2::{Digest, Sha256};

use protocol::{ClientMsg, ErrorCode, ServerMsg, Side, MAX_BODY_BYTES};
use store::{b, n, s, Change, CreateResult, JoinResult, Room, Seat, Store};

/// 31 characters: no 0/O, 1/I/L, so codes are easy to read aloud.
/// 31^6 is about 887 million codes.
pub const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
pub const CODE_LEN: usize = 6;
/// A clash needs millions of live rooms; 5 tries is plenty.
const CODE_TRIES: usize = 5;
/// A dropped player has this long to come back before the opponent may
/// claim the win (F8). Covers a refresh or a short signal loss.
pub const REJOIN_SECS: i64 = 300;
/// Reads that lose a write race are retried this many times. Only two
/// players share a room, so a third loss in a row means something is wrong.
const RACE_TRIES: usize = 3;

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
    /// Epoch seconds. A field, so tests can move time.
    pub clock: fn() -> i64,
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

fn outcome_str(o: Outcome) -> &'static str {
    match o {
        Outcome::Ongoing => "ongoing",
        Outcome::Win(Player::X) => "X",
        Outcome::Win(Player::O) => "O",
        Outcome::Draw => "draw",
    }
}

/// The game from one seat's view.
pub fn state_for(room: &Room, seat: Seat) -> ServerMsg {
    let other = seat.other();
    let other_present = room.conn(other).is_some();
    ServerMsg::State {
        code: room.code.clone(),
        moves: room.moves.clone(),
        version: room.version,
        outcome: room.outcome.clone(),
        you: if room.started() { room.side(seat) } else { None },
        opponent_connected: other_present && room.gone_at(other).is_none(),
        disconnected_at: room.gone_at(other),
        rematch_you: room.wants_rematch(seat),
        rematch_them: room.wants_rematch(other),
    }
}

impl<O: Outbox> App<O> {
    pub async fn handle(&self, ev: Event<'_>) -> Result<()> {
        match ev.route {
            Route::Connect => self.store.put_conn(ev.conn, None, (self.clock)()).await,
            Route::Disconnect => {
                if let Err(e) = self.on_disconnect(ev.conn).await {
                    tracing::warn!(error = %format!("{e:#}"), "disconnect bookkeeping failed");
                }
                self.store.delete_conn(ev.conn).await
            }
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

    /// Sends a frame, logging (not failing) if that socket is gone.
    async fn send_quiet(&self, conn: &str, msg: &ServerMsg) {
        if let Err(e) = self.outbox.send(conn, msg).await {
            tracing::info!(error = %format!("{e:#}"), conn, "send skipped");
        }
    }

    /// Sends each connected seat its own view of the room.
    async fn broadcast(&self, room: &Room) {
        for seat in [Seat::Host, Seat::Guest] {
            if let Some(c) = room.conn(seat) {
                if room.gone_at(seat).is_none() {
                    self.send_quiet(c, &state_for(room, seat)).await;
                }
            }
        }
    }

    /// An error for the sender, then the true state so their screen catches up.
    async fn reject(&self, conn: &str, room: &Room, seat: Seat, code: ErrorCode, msg: &str) -> Result<Option<ServerMsg>> {
        self.outbox.send(conn, &err(code, msg)).await?;
        self.outbox.send(conn, &state_for(room, seat)).await?;
        Ok(None)
    }

    async fn room(&self, code: &str) -> Result<std::result::Result<Room, ServerMsg>> {
        let code = code.trim().to_ascii_uppercase();
        if !valid_code(&code) {
            return Ok(Err(err(ErrorCode::BadRequest, "bad room code")));
        }
        Ok(self.store.get_room(&code).await?.ok_or_else(|| err(ErrorCode::RoomNotFound, "no such room")))
    }

    /// Room plus the sender's seat, or the error to send.
    async fn seated(&self, code: &str, conn: &str) -> Result<std::result::Result<(Room, Seat), ServerMsg>> {
        Ok(match self.room(code).await? {
            Err(e) => Err(e),
            Ok(room) => match room.seat_of_conn(conn) {
                Some(seat) => Ok((room, seat)),
                None => Err(err(ErrorCode::BadSeat, "this connection has no seat in that room")),
            },
        })
    }

    /// Returns the reply for the sender, or `None` if replies were already sent.
    async fn on_msg(&self, conn: &str, msg: ClientMsg) -> Result<Option<ServerMsg>> {
        match msg {
            ClientMsg::Ping => Ok(Some(ServerMsg::Pong)),
            ClientMsg::CreateRoom => self.create(conn).await,
            ClientMsg::JoinRoom { code } => self.join(conn, &code).await,
            ClientMsg::Rejoin { code, seat_token } => self.rejoin(conn, &code, &seat_token).await,
            ClientMsg::Move { code, mv, version } => self.play(conn, &code, mv, version).await,
            ClientMsg::ClaimForfeit { code } => self.claim_forfeit(conn, &code).await,
            ClientMsg::Rematch { code } => self.rematch(conn, &code).await,
            ClientMsg::RoomStatus { code, seat_token } => self.room_status(&code, &seat_token).await,
        }
    }

    /// Whether this seat's game is still on. The server alone decides how long
    /// a room lives (`ROOM_TTL_SECS`), so clients never hard-code it.
    async fn room_status(&self, code: &str, token: &str) -> Result<Option<ServerMsg>> {
        let code = code.trim().to_ascii_uppercase();
        let room = if valid_code(&code) { self.store.get_room(&code).await? } else { None };
        let hash = hash_token(token);
        let active = room.is_some_and(|r| {
            let seated = r.host_hash == hash || r.guest_hash.as_deref() == Some(hash.as_str());
            seated && r.started() && r.outcome == "ongoing" && (self.clock)() < r.expires_at
        });
        Ok(Some(ServerMsg::RoomStatus { code, active }))
    }

    async fn create(&self, conn: &str) -> Result<Option<ServerMsg>> {
        let token = new_seat_token();
        let hash = hash_token(&token);
        let now = (self.clock)();
        for _ in 0..CODE_TRIES {
            let code = new_room_code();
            if let CreateResult::Created = self.store.create_room(&code, &hash, conn, now).await? {
                self.store.put_conn(conn, Some((&code, Seat::Host)), now).await?;
                return Ok(Some(ServerMsg::RoomCreated { code, seat_token: token }));
            }
        }
        anyhow::bail!("no free room code after {CODE_TRIES} tries")
    }

    async fn join(&self, conn: &str, code: &str) -> Result<Option<ServerMsg>> {
        let room = match self.room(code).await? {
            Ok(r) => r,
            Err(e) => return Ok(Some(e)),
        };
        if room.guest_hash.is_some() {
            return Ok(Some(err(ErrorCode::RoomFull, "room is full")));
        }
        let token = new_seat_token();
        let host_side = if rand::rng().random::<bool>() { Side::X } else { Side::O };
        let now = (self.clock)();
        let code = room.code.clone();
        match self.store.join_room(&room, &hash_token(&token), conn, host_side, now).await? {
            JoinResult::Conflict => Ok(Some(err(ErrorCode::RoomFull, "room is full"))),
            JoinResult::Joined => {
                self.store.put_conn(conn, Some((&code, Seat::Guest)), now).await?;
                self.outbox.send(conn, &ServerMsg::Joined { code: code.clone(), seat_token: token.clone() }).await?;
                let fresh = Room {
                    guest_hash: Some(hash_token(&token)),
                    guest_conn: Some(conn.to_string()),
                    host_side: Some(host_side),
                    version: room.version + 1,
                    ..room
                };
                self.outbox.send(conn, &ServerMsg::GameStart { code: code.clone(), you: host_side.other() }).await?;
                // The host may have gone; the guest still joined.
                self.send_quiet(&fresh.host_conn, &ServerMsg::GameStart { code, you: host_side }).await;
                self.broadcast(&fresh).await;
                Ok(None)
            }
        }
    }

    async fn rejoin(&self, conn: &str, code: &str, token: &str) -> Result<Option<ServerMsg>> {
        let hash = hash_token(token);
        for _ in 0..RACE_TRIES {
            let room = match self.room(code).await? {
                Ok(r) => r,
                Err(e) => return Ok(Some(e)),
            };
            let seat = if room.host_hash == hash {
                Seat::Host
            } else if room.guest_hash.as_deref() == Some(hash.as_str()) {
                Seat::Guest
            } else {
                return Ok(Some(err(ErrorCode::BadSeat, "this device doesn't hold a seat in that room")));
            };
            let now = (self.clock)();
            let changes = vec![Change::Set(seat.conn_attr(), s(conn)), Change::Remove(seat.gone_attr())];
            if !self.store.update_room(&room, changes, None, now).await? {
                continue;
            }
            self.store.put_conn(conn, Some((&room.code, seat)), now).await?;
            let mut fresh = room;
            fresh.version += 1;
            match seat {
                Seat::Host => {
                    fresh.host_conn = conn.to_string();
                    fresh.host_gone_at = None;
                }
                Seat::Guest => {
                    fresh.guest_conn = Some(conn.to_string());
                    fresh.guest_gone_at = None;
                }
            }
            self.broadcast(&fresh).await;
            return Ok(None);
        }
        anyhow::bail!("rejoin lost {RACE_TRIES} races in a row")
    }

    async fn play(&self, conn: &str, code: &str, mv: u8, version: i64) -> Result<Option<ServerMsg>> {
        let (room, seat) = match self.seated(code, conn).await? {
            Ok(x) => x,
            Err(e) => return Ok(Some(e)),
        };
        if !room.started() {
            return self.reject(conn, &room, seat, ErrorCode::BadRequest, "the game hasn't started").await;
        }
        if room.outcome != "ongoing" {
            return self.reject(conn, &room, seat, ErrorCode::IllegalMove, "the game is over").await;
        }
        if version != room.version {
            return self.reject(conn, &room, seat, ErrorCode::StaleVersion, "the board changed").await;
        }
        let to_move = if room.moves.len() % 2 == 0 { Side::X } else { Side::O };
        if room.side(seat) != Some(to_move) {
            return self.reject(conn, &room, seat, ErrorCode::NotYourTurn, "not your turn").await;
        }
        let mut board = Board::from_moves(&room.moves).map_err(|(i, e)| anyhow::anyhow!("stored move {i} is bad: {e:?}"))?;
        if board.play(mv).is_err() {
            return self.reject(conn, &room, seat, ErrorCode::IllegalMove, "that move isn't allowed").await;
        }
        let mut moves = room.moves.clone();
        moves.push(mv);
        let outcome = outcome_str(board.outcome());
        let changes = vec![Change::Set("moves", b(&moves)), Change::Set("outcome", s(outcome))];
        if !self.store.update_room(&room, changes, None, (self.clock)()).await? {
            // Someone else wrote first: show the sender the room as it is now.
            let now = self.store.get_room(&room.code).await?.context("room vanished")?;
            return self.reject(conn, &now, seat, ErrorCode::StaleVersion, "the board changed").await;
        }
        let fresh = Room { moves, outcome: outcome.to_string(), version: room.version + 1, ..room };
        self.broadcast(&fresh).await;
        Ok(None)
    }

    async fn claim_forfeit(&self, conn: &str, code: &str) -> Result<Option<ServerMsg>> {
        let (room, seat) = match self.seated(code, conn).await? {
            Ok(x) => x,
            Err(e) => return Ok(Some(e)),
        };
        if !room.started() || room.outcome != "ongoing" {
            return self.reject(conn, &room, seat, ErrorCode::BadRequest, "no game to claim").await;
        }
        let other = seat.other();
        let now = (self.clock)();
        let Some(gone) = room.gone_at(other) else {
            return self.reject(conn, &room, seat, ErrorCode::TooEarly, "your opponent is connected").await;
        };
        if now - gone < REJOIN_SECS {
            return self.reject(conn, &room, seat, ErrorCode::TooEarly, "your opponent still has time to come back").await;
        }
        let loser = room.side(other).context("started room has sides")?;
        let outcome = format!("forfeit{}", loser.as_str());
        // Only if they still haven't come back.
        let extra = format!("attribute_exists({})", other.gone_attr());
        if !self.store.update_room(&room, vec![Change::Set("outcome", s(&outcome))], Some(&extra), now).await? {
            let latest = self.store.get_room(&room.code).await?.context("room vanished")?;
            return self.reject(conn, &latest, seat, ErrorCode::StaleVersion, "the room changed").await;
        }
        let fresh = Room { outcome, version: room.version + 1, ..room };
        self.broadcast(&fresh).await;
        Ok(None)
    }

    async fn rematch(&self, conn: &str, code: &str) -> Result<Option<ServerMsg>> {
        for _ in 0..RACE_TRIES {
            let (room, seat) = match self.seated(code, conn).await? {
                Ok(x) => x,
                Err(e) => return Ok(Some(e)),
            };
            if !room.started() || room.outcome == "ongoing" {
                return self.reject(conn, &room, seat, ErrorCode::BadRequest, "the game isn't over").await;
            }
            let now = (self.clock)();
            if room.wants_rematch(seat.other()) {
                // Both agreed: fresh board, sides swapped (F9).
                let side = room.host_side.context("started room has sides")?.other();
                let changes = vec![
                    Change::Set("moves", b(&[])),
                    Change::Set("outcome", s("ongoing")),
                    Change::Set("hostSide", s(side.as_str())),
                    Change::Set("rematchHost", AvBool::f()),
                    Change::Set("rematchGuest", AvBool::f()),
                ];
                if !self.store.update_room(&room, changes, None, now).await? {
                    continue;
                }
                let fresh = Room {
                    moves: vec![],
                    outcome: "ongoing".into(),
                    host_side: Some(side),
                    rematch_host: false,
                    rematch_guest: false,
                    version: room.version + 1,
                    ..room
                };
                for st in [Seat::Host, Seat::Guest] {
                    if let (Some(c), Some(you)) = (fresh.conn(st), fresh.side(st)) {
                        self.send_quiet(c, &ServerMsg::GameStart { code: fresh.code.clone(), you }).await;
                    }
                }
                self.broadcast(&fresh).await;
            } else {
                if !self.store.update_room(&room, vec![Change::Set(seat.rematch_attr(), AvBool::t())], None, now).await? {
                    continue;
                }
                let mut fresh = room;
                fresh.version += 1;
                match seat {
                    Seat::Host => fresh.rematch_host = true,
                    Seat::Guest => fresh.rematch_guest = true,
                }
                self.broadcast(&fresh).await;
            }
            return Ok(None);
        }
        anyhow::bail!("rematch lost {RACE_TRIES} races in a row")
    }

    /// Marks the seat as gone (starting its 5-minute window) and tells the opponent.
    async fn on_disconnect(&self, conn: &str) -> Result<()> {
        let Some((code, seat)) = self.store.get_conn(conn).await? else { return Ok(()) };
        for _ in 0..RACE_TRIES {
            let Some(room) = self.store.get_room(&code).await? else { return Ok(()) };
            // A newer socket already took the seat: nothing to do.
            if room.conn(seat) != Some(conn) || room.gone_at(seat).is_some() {
                return Ok(());
            }
            let now = (self.clock)();
            if !self.store.update_room(&room, vec![Change::Set(seat.gone_attr(), n(now))], None, now).await? {
                continue;
            }
            let mut fresh = room;
            fresh.version += 1;
            match seat {
                Seat::Host => fresh.host_gone_at = Some(now),
                Seat::Guest => fresh.guest_gone_at = Some(now),
            }
            self.broadcast(&fresh).await;
            return Ok(());
        }
        anyhow::bail!("disconnect lost {RACE_TRIES} races in a row")
    }
}

/// DynamoDB booleans.
struct AvBool;
impl AvBool {
    fn t() -> aws_sdk_dynamodb::types::AttributeValue {
        aws_sdk_dynamodb::types::AttributeValue::Bool(true)
    }
    fn f() -> aws_sdk_dynamodb::types::AttributeValue {
        aws_sdk_dynamodb::types::AttributeValue::Bool(false)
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
        let m: ClientMsg = serde_json::from_str(r#"{"action":"move","code":"ABC234","mv":40,"version":3}"#).unwrap();
        assert!(matches!(m, ClientMsg::Move { mv: 40, version: 3, .. }));
        assert!(serde_json::from_str::<ClientMsg>(r#"{"action":"move","code":"A","mv":300,"version":1}"#).is_err());
        assert!(serde_json::from_str::<ClientMsg>(r#"{"action":"nope"}"#).is_err());
    }

    #[test]
    fn server_message_shape() {
        let m = ServerMsg::GameStart { code: "ABC234".into(), you: Side::X };
        assert_eq!(serde_json::to_string(&m).unwrap(), r#"{"type":"gameStart","code":"ABC234","you":"X"}"#);
    }

    #[test]
    fn state_hides_sides_until_both_join() {
        let room = Room {
            code: "ABC234".into(),
            host_hash: "h".into(),
            host_conn: "c1".into(),
            guest_hash: None,
            guest_conn: None,
            host_side: None,
            version: 1,
            moves: vec![],
            outcome: "ongoing".into(),
            host_gone_at: None,
            guest_gone_at: None,
            rematch_host: false,
            rematch_guest: false,
            expires_at: i64::MAX,
        };
        let j = serde_json::to_value(state_for(&room, Seat::Host)).unwrap();
        assert!(j.get("you").is_none());
        assert_eq!(j["opponentConnected"], false);
        let started = Room { guest_hash: Some("g".into()), guest_conn: Some("c2".into()), host_side: Some(Side::O), guest_gone_at: Some(99), ..room };
        let j = serde_json::to_value(state_for(&started, Seat::Host)).unwrap();
        assert_eq!(j["you"], "O");
        assert_eq!(j["opponentConnected"], false);
        assert_eq!(j["disconnectedAt"], 99);
        let j = serde_json::to_value(state_for(&started, Seat::Guest)).unwrap();
        assert_eq!(j["you"], "X");
        assert_eq!(j["opponentConnected"], true);
    }
}
