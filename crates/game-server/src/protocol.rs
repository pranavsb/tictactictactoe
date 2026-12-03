//! Messages on the WebSocket. JSON, one object per frame.
use serde::{Deserialize, Serialize};

/// Client -> server. API Gateway routes everything to `$default`;
/// the `action` field picks the handler.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum ClientMsg {
    Ping,
    CreateRoom,
    #[serde(rename_all = "camelCase")]
    JoinRoom { code: String },
}

/// Server -> client.
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ServerMsg {
    Pong,
    #[serde(rename_all = "camelCase")]
    RoomCreated { code: String, seat_token: String },
    #[serde(rename_all = "camelCase")]
    Joined { code: String, seat_token: String },
    /// Sent to both players when the second one joins.
    #[serde(rename_all = "camelCase")]
    GameStart { code: String, you: Side },
    #[serde(rename_all = "camelCase")]
    Error { code: ErrorCode, message: String },
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    X,
    O,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::X => Side::O,
            Side::O => Side::X,
        }
    }
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    BadRequest,
    RoomNotFound,
    RoomFull,
    Internal,
}

/// Largest frame we accept. Real messages are under 200 bytes.
pub const MAX_BODY_BYTES: usize = 2048;
