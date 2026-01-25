use crate::models::AuthContext;
use crate::util::{b64_std_encode, now_ms};
use anyhow::Result;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Debug, Serialize)]
struct AuditPayload<'a> {
    ts_ms: i64,
    actor_user_id: Option<i64>,
    actor_role: Option<&'a str>,
    request_id: &'a str,
    action: &'a str,
    entity_type: Option<&'a str>,
    entity_id: Option<&'a str>,
    data_json: &'a str,
}

pub fn append_event(
    conn: &rusqlite::Connection,
    actor: Option<&AuthContext>,
    request_id: &str,
    action: &str,
    entity_type: Option<&str>,
    entity_id: Option<&str>,
    data_json: &str,
) -> Result<String> {
    let now = now_ms();

    let prev: Option<Vec<u8>> = conn
        .query_row(
            "SELECT event_hash FROM audit_log ORDER BY seq DESC LIMIT 1",
            [],
            |r| r.get::<_, Vec<u8>>(0),
        )
        .optional()?;

    let prev_hash = prev.unwrap_or_else(|| vec![0u8; 32]);
    let payload = AuditPayload {
        ts_ms: now,
        actor_user_id: actor.map(|a| a.user_id),
        actor_role: actor.map(|a| a.role.as_str()),
        request_id,
        action,
        entity_type,
        entity_id,
        data_json,
    };
    let payload_bytes = serde_json::to_vec(&payload)?;

    let mut h = Sha256::new();
    h.update(&prev_hash);
    h.update(&payload_bytes);
    let event_hash = h.finalize().to_vec();

    let event_id = format!("audit_{}", Uuid::new_v4());

    conn.execute(
        "INSERT INTO audit_log(event_id, ts_ms, actor_user_id, actor_role, request_id, action, entity_type, entity_id, data_json, prev_hash, event_hash)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            event_id,
            now,
            actor.map(|a| a.user_id),
            actor.map(|a| a.role.as_str()),
            request_id,
            action,
            entity_type,
            entity_id,
            data_json,
            prev_hash,
            event_hash
        ],
    )?;

    // Persist chain head (best-effort, same transaction/connection).
    conn.execute(
        "INSERT INTO audit_chain_state(id, head_hash) VALUES(1, ?1) \
         ON CONFLICT(id) DO UPDATE SET head_hash=excluded.head_hash",
        params![event_hash.clone()],
    )?;

    Ok(b64_std_encode(&event_hash))
}
