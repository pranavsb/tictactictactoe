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
    #[serde(rename_all = "camelCase")]
    Rejoin { code: String, seat_token: String },
    /// `version` is the room version the client last saw.
    #[serde(rename_all = "camelCase")]
    Move { code: String, mv: u8, version: i64 },
    #[serde(rename_all = "camelCase")]
    ClaimForfeit { code: String },
    #[serde(rename_all = "camelCase")]
    Rematch { code: String },
    /// "Is my game in this room still on?" Answered with `roomStatus`.
    #[serde(rename_all = "camelCase")]
    RoomStatus { code: String, seat_token: String },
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
    /// Sent to both players when a game starts (first join, or rematch).
    #[serde(rename_all = "camelCase")]
    GameStart { code: String, you: Side },
    /// The whole game, from one player's view.
    #[serde(rename_all = "camelCase")]
    State {
        code: String,
        moves: Vec<u8>,
        version: i64,
        /// `ongoing`, `X`, `O`, `draw`, or `forfeitX` / `forfeitO` (that side forfeited).
        outcome: String,
        /// Absent until a second player joins and sides are picked.
        #[serde(skip_serializing_if = "Option::is_none")]
        you: Option<Side>,
        opponent_connected: bool,
        /// Epoch seconds when the opponent dropped, if they did.
        #[serde(skip_serializing_if = "Option::is_none")]
        disconnected_at: Option<i64>,
        rematch_you: bool,
        rematch_them: bool,
    },
    /// True while both players are seated and the game is not over or expired.
    /// False for an unknown room or a seat key that doesn't match (no detail leaked).
    #[serde(rename_all = "camelCase")]
    RoomStatus { code: String, active: bool },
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
    pub fn as_str(self) -> &'static str {
        match self {
            Side::X => "X",
            Side::O => "O",
        }
    }
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    BadRequest,
    RoomNotFound,
    RoomFull,
    NotYourTurn,
    IllegalMove,
    StaleVersion,
    BadSeat,
    TooEarly,
    Internal,
}

/// Largest frame we accept. Real messages are under 200 bytes.
pub const MAX_BODY_BYTES: usize = 2048;
