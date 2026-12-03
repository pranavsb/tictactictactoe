//! DynamoDB access. One table, two item kinds:
//!
//! | pk            | sk     | what                                   |
//! |---------------|--------|----------------------------------------|
//! | `ROOM#<code>` | `META` | room: seats, sides, version, expiresAt |
//! | `CONN#<id>`   | `META` | which room and seat a socket belongs to |
//!
//! `expiresAt` is epoch seconds; the table's TTL deletes old items.
use std::collections::HashMap;

use anyhow::{Context, Result};
use aws_sdk_dynamodb::error::SdkError;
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

#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    pub code: String,
    pub host_hash: String,
    pub host_conn: String,
    pub guest_hash: Option<String>,
    pub guest_conn: Option<String>,
    pub host_side: Option<Side>,
    pub version: i64,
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

fn room_pk(code: &str) -> String {
    format!("ROOM#{code}")
}
fn conn_pk(id: &str) -> String {
    format!("CONN#{id}")
}
fn s(v: &str) -> AV {
    AV::S(v.to_string())
}
fn n(v: i64) -> AV {
    AV::N(v.to_string())
}

fn side_str(s: Side) -> &'static str {
    match s {
        Side::X => "X",
        Side::O => "O",
    }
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
        Ok(out.item.map(|it| parse_room(code, &it)).transpose()?)
    }

    /// Fills the guest seat and picks sides, only if the seat is still empty
    /// and nobody else changed the room since we read it.
    pub async fn join_room(&self, room: &Room, guest_hash: &str, guest_conn: &str, host_side: Side, now: i64) -> Result<JoinResult> {
        let res = self
            .client
            .update_item()
            .table_name(&self.table)
            .key("pk", s(&room_pk(&room.code)))
            .key("sk", s("META"))
            .update_expression("SET guestHash = :gh, guestConn = :gc, hostSide = :hs, version = :nv, expiresAt = :exp")
            .condition_expression("attribute_not_exists(guestHash) AND version = :v")
            .expression_attribute_values(":gh", s(guest_hash))
            .expression_attribute_values(":gc", s(guest_conn))
            .expression_attribute_values(":hs", s(side_str(host_side)))
            .expression_attribute_values(":v", n(room.version))
            .expression_attribute_values(":nv", n(room.version + 1))
            .expression_attribute_values(":exp", n(now + ROOM_TTL_SECS))
            .send()
            .await;
        match res {
            Ok(_) => Ok(JoinResult::Joined),
            Err(e) if is_conditional_fail(&e) => Ok(JoinResult::Conflict),
            Err(e) => Err(e).context("join room"),
        }
    }

    pub async fn put_conn(&self, conn: &str, room_code: Option<&str>, now: i64) -> Result<()> {
        let mut req = self
            .client
            .put_item()
            .table_name(&self.table)
            .item("pk", s(&conn_pk(conn)))
            .item("sk", s("META"))
            .item("expiresAt", n(now + CONN_TTL_SECS));
        if let Some(code) = room_code {
            req = req.item("room", s(code));
        }
        req.send().await.context("put conn")?;
        Ok(())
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

fn parse_room(code: &str, it: &HashMap<String, AV>) -> Result<Room> {
    let version = it
        .get("version")
        .and_then(|v| v.as_n().ok())
        .context("room missing version")?
        .parse()
        .context("room version not a number")?;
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
        version,
    })
}
