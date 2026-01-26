use crate::error::AppError;
use axum::http::StatusCode;
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdempotencyOutcome {
    Applied,
    Replayed,
}

/// Exactly-once logical mutation per (attempt_id, request_id).
/// If already applied (durable commit), returns the cached (status, body) without re-executing.
/// The idempotency row is written in the same transaction as the business writes + audit.
pub fn mutate_idempotent<T>(
    conn: &mut Connection,
    attempt_id: &str,
    request_id: &str,
    method: &str,
    path: &str,
    route_label: &'static str,
    kind: &'static str,
    now_ms: i64,
    f: impl FnOnce(&rusqlite::Transaction) -> Result<(u16, T), AppError>,
) -> Result<(u16, T, IdempotencyOutcome), AppError>
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    // Fast-path replay.
    if let Some((status_i64, response_json)) = conn
        .query_row(
            "SELECT status, response_json FROM idempotency WHERE attempt_id=?1 AND request_id=?2",
            params![attempt_id, request_id],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_read",
                format!("DB read failed: {}", e),
            )
        })?
    {
        crate::metrics::inc_exam_idempotency_hit(route_label);
        let body: T = serde_json::from_str(&response_json).map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "bad_cached_response",
                "Corrupt cached response.",
            )
        })?;
        return Ok((status_i64 as u16, body, IdempotencyOutcome::Replayed));
    }

    // Slow-path: single durable transaction. Re-check inside transaction to avoid races.
    crate::db::tx_durable_kind(conn, kind, |tx| {
        if let Some((status_i64, response_json)) = tx
            .query_row(
                "SELECT status, response_json FROM idempotency WHERE attempt_id=?1 AND request_id=?2",
                params![attempt_id, request_id],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(|e| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "db_read",
                    format!("DB read failed: {}", e),
                )
            })?
        {
            crate::metrics::inc_exam_idempotency_hit(route_label);
            let body: T = serde_json::from_str(&response_json).map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "bad_cached_response",
                    "Corrupt cached response.",
                )
            })?;
            return Ok((status_i64 as u16, body, IdempotencyOutcome::Replayed));
        }

        let (status, body) = f(tx)?;

        let response_json = serde_json::to_string(&body).map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "serialize_response",
                "Failed to serialize response.",
            )
        })?;

        let inserted = tx
            .execute(
                "INSERT INTO idempotency(attempt_id, request_id, created_at_ms, method, path, status, response_json)
                 VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![attempt_id, request_id, now_ms, method, path, status as i64, response_json],
            )
            .map_err(|e| {
                crate::metrics::inc_db_tx_total("idempotency", "err");
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "idempotency_insert",
                    format!("Idempotency insert failed: {}", e),
                )
            })?;

        if inserted != 1 {
            crate::metrics::inc_db_tx_total("idempotency", "err");
            return Err(AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "idempotency_insert",
                "Idempotency insert failed.",
            ));
        }

        crate::metrics::inc_db_tx_total("idempotency", "ok");
        Ok((status, body, IdempotencyOutcome::Applied))
    })
}

/// Step26: read-only idempotency fast-path (no transaction).
///
/// Returns Some(status, body) if the (attempt_id, request_id) was seen before.
pub fn read_cached_conn<T>(
    conn: &Connection,
    attempt_id: &str,
    request_id: &str,
    route_label: &'static str,
) -> Result<Option<(u16, T)>, AppError>
where
    T: serde::de::DeserializeOwned,
{
    if let Some((status_i64, response_json)) = conn
        .query_row(
            "SELECT status, response_json FROM idempotency WHERE attempt_id=?1 AND request_id=?2",
            params![attempt_id, request_id],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_read",
                format!("DB read failed: {}", e),
            )
        })?
    {
        crate::metrics::inc_exam_idempotency_hit(route_label);
        let body: T = serde_json::from_str(&response_json).map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "bad_cached_response",
                "Corrupt cached response.",
            )
        })?;
        return Ok(Some((status_i64 as u16, body)));
    }
    Ok(None)
}

/// Step26: read-only idempotency check inside an existing transaction.
pub fn read_cached_tx<T>(
    tx: &rusqlite::Transaction,
    attempt_id: &str,
    request_id: &str,
    route_label: &'static str,
) -> Result<Option<(u16, T)>, AppError>
where
    T: serde::de::DeserializeOwned,
{
    if let Some((status_i64, response_json)) = tx
        .query_row(
            "SELECT status, response_json FROM idempotency WHERE attempt_id=?1 AND request_id=?2",
            params![attempt_id, request_id],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_read",
                format!("DB read failed: {}", e),
            )
        })?
    {
        crate::metrics::inc_exam_idempotency_hit(route_label);
        let body: T = serde_json::from_str(&response_json).map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "bad_cached_response",
                "Corrupt cached response.",
            )
        })?;
        return Ok(Some((status_i64 as u16, body)));
    }
    Ok(None)
}

/// Step26: insert an idempotency record inside an existing transaction.
///
/// Caller is responsible for ensuring this is done within a durable transaction when needed.
pub fn insert_cached_tx<T>(
    tx: &rusqlite::Transaction,
    attempt_id: &str,
    request_id: &str,
    method: &str,
    path: &str,
    now_ms: i64,
    status: u16,
    body: &T,
) -> Result<(), AppError>
where
    T: serde::Serialize,
{
    let response_json = serde_json::to_string(body).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "serialize_response",
            "Failed to serialize response.",
        )
    })?;

    let inserted = tx
        .execute(
            "INSERT INTO idempotency(attempt_id, request_id, created_at_ms, method, path, status, response_json)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![attempt_id, request_id, now_ms, method, path, status as i64, response_json],
        )
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "idempotency_insert",
                format!("Idempotency insert failed: {}", e),
            )
        })?;

    if inserted != 1 {
        return Err(AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "idempotency_insert",
            "Idempotency insert failed.",
        ));
    }
    Ok(())
}
