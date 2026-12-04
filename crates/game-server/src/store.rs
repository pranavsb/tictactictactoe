//! DynamoDB access. One table, two item kinds:
//!
//! | pk            | sk     | what                                          |
//! |---------------|--------|-----------------------------------------------|
//! | `ROOM#<code>` | `META` | room: seats, sides, moves, outcome, version   |
//! | `CONN#<id>`   | `META` | which room and seat a socket belongs to       |
//!
//! `expiresAt` is epoch seconds; the table's TTL deletes old items.
//! Every room write checks `version` and bumps it, so two writes can't both land.
use std::collections::HashMap;

use anyhow::{Context, Result};
use aws_sdk_dynamodb::error::SdkError;
use aws_sdk_dynamodb::primitives::Blob;
use aws_sdk_dynamodb::types::AttributeValue as AV;
use aws_sdk_dynamodb::Client;

use crate::protocol::Side;

/// Rooms live 24 h after the last write (requirement N4).
pub const ROOM_TTL_SECS: i64 = 24 * 3600;
/// API Gateway closes a socket after 2 h at most; 3 h leaves margin
/// for TTL deletes that run late.
pub const CONN_TTL_SECS: i64 = 3 * 3600;

#[derive(Clone)]
pub struct Store {
    client: Client,
    table: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seat {
    Host,
    Guest,
}

impl Seat {
    pub fn other(self) -> Seat {
        match self {
            Seat::Host => Seat::Guest,
            Seat::Guest => Seat::Host,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Seat::Host => "host",
            Seat::Guest => "guest",
        }
    }
    /// Attribute names for this seat, e.g. `hostConn`.
    pub fn conn_attr(self) -> &'static str {
        match self {
            Seat::Host => "hostConn",
            Seat::Guest => "guestConn",
        }
    }
    pub fn gone_attr(self) -> &'static str {
        match self {
            Seat::Host => "hostGoneAt",
            Seat::Guest => "guestGoneAt",
        }
    }
    pub fn rematch_attr(self) -> &'static str {
        match self {
            Seat::Host => "rematchHost",
            Seat::Guest => "rematchGuest",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    pub code: String,
    pub host_hash: String,
    pub host_conn: String,
    pub guest_hash: Option<String>,
    pub guest_conn: Option<String>,
    pub host_side: Option<Side>,
    pub version: i64,
    pub moves: Vec<u8>,
    pub outcome: String,
    pub host_gone_at: Option<i64>,
    pub guest_gone_at: Option<i64>,
    pub rematch_host: bool,
    pub rematch_guest: bool,
    /// Epoch seconds. DynamoDB TTL may delete late, so readers check this too.
    pub expires_at: i64,
}

impl Room {
    pub fn conn(&self, seat: Seat) -> Option<&str> {
        match seat {
            Seat::Host => Some(&self.host_conn),
            Seat::Guest => self.guest_conn.as_deref(),
        }
    }
    pub fn gone_at(&self, seat: Seat) -> Option<i64> {
        match seat {
            Seat::Host => self.host_gone_at,
            Seat::Guest => self.guest_gone_at,
        }
    }
    pub fn wants_rematch(&self, seat: Seat) -> bool {
        match seat {
            Seat::Host => self.rematch_host,
            Seat::Guest => self.rematch_guest,
        }
    }
    /// The seat whose current socket is `conn`.
    pub fn seat_of_conn(&self, conn: &str) -> Option<Seat> {
        if self.host_conn == conn {
            Some(Seat::Host)
        } else if self.guest_conn.as_deref() == Some(conn) {
            Some(Seat::Guest)
        } else {
            None
        }
    }
    pub fn side(&self, seat: Seat) -> Option<Side> {
        self.host_side.map(|s| if seat == Seat::Host { s } else { s.other() })
    }
    pub fn started(&self) -> bool {
        self.guest_hash.is_some() && self.host_side.is_some()
    }
}

pub enum CreateResult {
    Created,
    CodeTaken,
}

pub enum JoinResult {
    Joined,
    /// Someone else took the seat first, or the room changed under us.
    Conflict,
}

/// One change to a room item.
pub enum Change {
    Set(&'static str, AV),
    Remove(&'static str),
}

fn room_pk(code: &str) -> String {
    format!("ROOM#{code}")
}
fn conn_pk(id: &str) -> String {
    format!("CONN#{id}")
}
pub fn s(v: &str) -> AV {
    AV::S(v.to_string())
}
pub fn n(v: i64) -> AV {
    AV::N(v.to_string())
}
pub fn b(v: &[u8]) -> AV {
    AV::B(Blob::new(v.to_vec()))
}

fn is_conditional_fail<E: std::fmt::Debug, R>(e: &SdkError<E, R>) -> bool
where
    E: aws_sdk_dynamodb::error::ProvideErrorMetadata,
{
    matches!(e.as_service_error().and_then(|se| se.code()), Some("ConditionalCheckFailedException"))
}

impl Store {
    pub fn new(client: Client, table: impl Into<String>) -> Self {
        Store { client, table: table.into() }
    }

    pub async fn create_room(&self, code: &str, host_hash: &str, host_conn: &str, now: i64) -> Result<CreateResult> {
        let res = self
            .client
            .put_item()
            .table_name(&self.table)
            .item("pk", s(&room_pk(code)))
            .item("sk", s("META"))
            .item("hostHash", s(host_hash))
            .item("hostConn", s(host_conn))
            .item("version", n(1))
            .item("moves", b(&[]))
            .item("outcome", s("ongoing"))
            .item("createdAt", n(now))
            .item("expiresAt", n(now + ROOM_TTL_SECS))
            .condition_expression("attribute_not_exists(pk)")
            .send()
            .await;
        match res {
            Ok(_) => Ok(CreateResult::Created),
            Err(e) if is_conditional_fail(&e) => Ok(CreateResult::CodeTaken),
            Err(e) => Err(e).context("put room"),
        }
    }

    pub async fn get_room(&self, code: &str) -> Result<Option<Room>> {
        let out = self
            .client
            .get_item()
            .table_name(&self.table)
            .key("pk", s(&room_pk(code)))
            .key("sk", s("META"))
            .consistent_read(true)
            .send()
            .await
            .context("get room")?;
        out.item.map(|it| parse_room(code, &it)).transpose()
    }

    /// Fills the guest seat and picks sides, only if the seat is still empty
    /// and nobody else changed the room since we read it.
    pub async fn join_room(&self, room: &Room, guest_hash: &str, guest_conn: &str, host_side: Side, now: i64) -> Result<JoinResult> {
        let ok = self
            .update_room(
                room,
                vec![
                    Change::Set("guestHash", s(guest_hash)),
                    Change::Set("guestConn", s(guest_conn)),
                    Change::Set("hostSide", s(host_side.as_str())),
                ],
                Some("attribute_not_exists(guestHash)"),
                now,
            )
            .await?;
        Ok(if ok { JoinResult::Joined } else { JoinResult::Conflict })
    }

    /// Applies `changes` if the room is still at `room.version` (and `extra`
    /// holds, when given). Bumps the version and the TTL. False on a lost race.
    pub async fn update_room(&self, room: &Room, changes: Vec<Change>, extra: Option<&str>, now: i64) -> Result<bool> {
        let mut sets = vec!["version = :nv".to_string(), "expiresAt = :exp".to_string()];
        let mut removes = Vec::new();
        let mut req = self
            .client
            .update_item()
            .table_name(&self.table)
            .key("pk", s(&room_pk(&room.code)))
            .key("sk", s("META"))
            .expression_attribute_values(":v", n(room.version))
            .expression_attribute_values(":nv", n(room.version + 1))
            .expression_attribute_values(":exp", n(now + ROOM_TTL_SECS));
        for (i, c) in changes.into_iter().enumerate() {
            match c {
                Change::Set(name, value) => {
                    sets.push(format!("#a{i} = :a{i}"));
                    req = req.expression_attribute_names(format!("#a{i}"), name).expression_attribute_values(format!(":a{i}"), value);
                }
                Change::Remove(name) => {
                    removes.push(format!("#a{i}"));
                    req = req.expression_attribute_names(format!("#a{i}"), name);
                }
            }
        }
        let mut expr = format!("SET {}", sets.join(", "));
        if !removes.is_empty() {
            expr.push_str(&format!(" REMOVE {}", removes.join(", ")));
        }
        let cond = match extra {
            Some(e) => format!("version = :v AND {e}"),
            None => "version = :v".to_string(),
        };
        match req.update_expression(expr).condition_expression(cond).send().await {
            Ok(_) => Ok(true),
            Err(e) if is_conditional_fail(&e) => Ok(false),
            Err(e) => Err(e).context("update room"),
        }
    }

    pub async fn put_conn(&self, conn: &str, room: Option<(&str, Seat)>, now: i64) -> Result<()> {
        let mut req = self
            .client
            .put_item()
            .table_name(&self.table)
            .item("pk", s(&conn_pk(conn)))
            .item("sk", s("META"))
            .item("expiresAt", n(now + CONN_TTL_SECS));
        if let Some((code, seat)) = room {
            req = req.item("room", s(code)).item("seat", s(seat.key()));
        }
        req.send().await.context("put conn")?;
        Ok(())
    }

    /// The room code and seat a socket was in, if any.
    pub async fn get_conn(&self, conn: &str) -> Result<Option<(String, Seat)>> {
        let out = self
            .client
            .get_item()
            .table_name(&self.table)
            .key("pk", s(&conn_pk(conn)))
            .key("sk", s("META"))
            .send()
            .await
            .context("get conn")?;
        let Some(it) = out.item else { return Ok(None) };
        let (Some(room), Some(seat)) = (get_s(&it, "room"), get_s(&it, "seat")) else { return Ok(None) };
        let seat = if seat == "guest" { Seat::Guest } else { Seat::Host };
        Ok(Some((room, seat)))
    }

    pub async fn delete_conn(&self, conn: &str) -> Result<()> {
        self.client
            .delete_item()
            .table_name(&self.table)
            .key("pk", s(&conn_pk(conn)))
            .key("sk", s("META"))
            .send()
            .await
            .context("delete conn")?;
        Ok(())
    }
}

fn get_s(it: &HashMap<String, AV>, k: &str) -> Option<String> {
    it.get(k).and_then(|v| v.as_s().ok()).cloned()
}

fn get_n(it: &HashMap<String, AV>, k: &str) -> Option<i64> {
    it.get(k).and_then(|v| v.as_n().ok()).and_then(|v| v.parse().ok())
}

fn get_bool(it: &HashMap<String, AV>, k: &str) -> bool {
    it.get(k).and_then(|v| v.as_bool().ok()).copied().unwrap_or(false)
}

fn parse_room(code: &str, it: &HashMap<String, AV>) -> Result<Room> {
    let host_side = match get_s(it, "hostSide").as_deref() {
        Some("X") => Some(Side::X),
        Some("O") => Some(Side::O),
        _ => None,
    };
    Ok(Room {
        code: code.to_string(),
        host_hash: get_s(it, "hostHash").context("room missing hostHash")?,
        host_conn: get_s(it, "hostConn").context("room missing hostConn")?,
        guest_hash: get_s(it, "guestHash"),
        guest_conn: get_s(it, "guestConn"),
        host_side,
        version: get_n(it, "version").context("room missing version")?,
        moves: it.get("moves").and_then(|v| v.as_b().ok()).map(|b| b.as_ref().to_vec()).unwrap_or_default(),
        outcome: get_s(it, "outcome").unwrap_or_else(|| "ongoing".to_string()),
        host_gone_at: get_n(it, "hostGoneAt"),
        guest_gone_at: get_n(it, "guestGoneAt"),
        rematch_host: get_bool(it, "rematchHost"),
        rematch_guest: get_bool(it, "rematchGuest"),
        expires_at: get_n(it, "expiresAt").unwrap_or(i64::MAX),
    })
}
