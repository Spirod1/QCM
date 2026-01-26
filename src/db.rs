#![allow(dead_code)]

use crate::error::AppError;
use anyhow::{Context, Result};
use axum::http::StatusCode;
use r2d2::{Pool, PooledConnection};
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::TransactionBehavior;
use rusqlite::{params, Connection};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub type DbPool = Pool<SqliteConnectionManager>;

static SQLITE_PRAGMA_LOGGED: AtomicBool = AtomicBool::new(false);
static IDEMPOTENCY_CLEANED: AtomicBool = AtomicBool::new(false);

pub fn new_pool(cfg: &crate::config::DbConfig) -> Result<DbPool> {
    // r2d2_sqlite requires the init closure to be 'static. Clone cfg to own it inside the closure.
    let cfg_owned = cfg.clone();
    let path = cfg_owned.path.clone();
    let manager =
        SqliteConnectionManager::file(path).with_init(move |conn| init_conn(conn, &cfg_owned));
    let pool = Pool::builder()
        .max_size(16)
        .build(manager)
        .context("create sqlite pool")?;
    Ok(pool)
}

/// Apply the same SQLite PRAGMAs as the server (for CLI tooling / verification).
pub fn init_conn_for_tools(conn: &mut Connection, cfg: &crate::config::DbConfig) -> Result<()> {
    init_conn(conn, cfg).context("init sqlite connection pragmas")?;
    Ok(())
}

fn init_conn(conn: &mut Connection, cfg: &crate::config::DbConfig) -> rusqlite::Result<()> {
    let busy_ms = if cfg.busy_timeout_ms > 0 {
        cfg.busy_timeout_ms
    } else {
        5000
    };

    conn.busy_timeout(std::time::Duration::from_millis(busy_ms))?;
    conn.execute_batch("PRAGMA journal_mode = WAL;")?;
    conn.execute_batch("PRAGMA synchronous = FULL;")?;
    conn.execute_batch("PRAGMA temp_store = MEMORY;")?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    conn.execute_batch(&format!("PRAGMA busy_timeout = {};", busy_ms))?;

    // Verify (fail-fast: no silent degraded durability mode).
    let journal_mode: String = conn.query_row("PRAGMA journal_mode;", [], |r| r.get(0))?;
    let synchronous: i64 = conn.query_row("PRAGMA synchronous;", [], |r| r.get(0))?;
    if journal_mode.to_lowercase() != "wal" {
        panic!("sqlite: journal_mode is {}, expected WAL", journal_mode);
    }
    if synchronous != 2 {
        panic!("sqlite: synchronous is {}, expected FULL (2)", synchronous);
    }

    if !SQLITE_PRAGMA_LOGGED.swap(true, Ordering::SeqCst) {
        tracing::info!(
            "sqlite: journal_mode={} synchronous=FULL temp_store=MEMORY foreign_keys=ON busy_timeout_ms={}",
            journal_mode, busy_ms
        );
    }
    // Idempotency cleanup (best-effort) once per process: keep last 24h.
    if !IDEMPOTENCY_CLEANED.swap(true, Ordering::SeqCst) {
        let cutoff = crate::util::now_ms() - 24 * 60 * 60 * 1000;
        let _ = conn.execute(
            "DELETE FROM idempotency WHERE created_at_ms < ?1",
            params![cutoff],
        );
    }

    Ok(())
}

pub fn conn(pool: &DbPool) -> Result<PooledConnection<SqliteConnectionManager>> {
    pool.get().context("db pool get")
}

pub fn run_migrations(pool: &DbPool, migrations_dir: &Path) -> Result<()> {
    let mut c = conn(pool)?;
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations(
            version TEXT PRIMARY KEY,
            applied_at_ms INTEGER NOT NULL
        );",
    )?;

    let mut applied: std::collections::HashSet<String> = std::collections::HashSet::new();
    {
        let mut stmt = c.prepare("SELECT version FROM schema_migrations")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        for r in rows {
            applied.insert(r?);
        }
    }

    let mut files: Vec<PathBuf> = fs::read_dir(migrations_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();

    for path in files {
        let version = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();
        if applied.contains(&version) {
            continue;
        }
        let sql = fs::read_to_string(&path)
            .with_context(|| format!("read migration: {}", path.display()))?;
        let tx = c.transaction()?;
        tx.execute_batch(&sql)
            .with_context(|| format!("apply migration: {}", version))?;
        let now_ms = crate::util::now_ms();
        tx.execute(
            "INSERT INTO schema_migrations(version, applied_at_ms) VALUES(?,?)",
            params![version, now_ms],
        )?;
        tx.commit()?;
        tracing::info!(migration = %version, "migration applied");
    }

    // Idempotency cleanup (best-effort) once per process: keep last 24h.
    if !IDEMPOTENCY_CLEANED.swap(true, Ordering::SeqCst) {
        let cutoff = crate::util::now_ms() - 24 * 60 * 60 * 1000;
        let _ = c.execute(
            "DELETE FROM idempotency WHERE created_at_ms < ?1",
            params![cutoff],
        );
    }

    Ok(())
}

pub fn get_synchronous(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row("PRAGMA synchronous;", [], |r| {
        let v: i64 = r.get(0)?;
        let s = match v {
            0 => "OFF",
            1 => "NORMAL",
            2 => "FULL",
            3 => "EXTRA",
            _ => "FULL",
        };
        Ok(s.to_string())
    })
}

pub fn set_synchronous(conn: &Connection, mode: &str) -> rusqlite::Result<()> {
    let m = mode.to_uppercase();
    match m.as_str() {
        "FULL" => conn.execute_batch("PRAGMA synchronous = FULL;")?,
        "NORMAL" => conn.execute_batch("PRAGMA synchronous = NORMAL;")?,
        "OFF" => conn.execute_batch("PRAGMA synchronous = OFF;")?,
        "EXTRA" => conn.execute_batch("PRAGMA synchronous = EXTRA;")?,
        _ => conn.execute_batch("PRAGMA synchronous = FULL;")?,
    }
    // Idempotency cleanup (best-effort) once per process: keep last 24h.
    if !IDEMPOTENCY_CLEANED.swap(true, Ordering::SeqCst) {
        let cutoff = crate::util::now_ms() - 24 * 60 * 60 * 1000;
        let _ = conn.execute(
            "DELETE FROM idempotency WHERE created_at_ms < ?1",
            params![cutoff],
        );
    }

    Ok(())
}

/// Durable write transaction: BEGIN IMMEDIATE ... COMMIT, then return.
/// Contract: any ACK must be constructed only after this function returns Ok(...).

/// Durable write transaction: BEGIN IMMEDIATE ... COMMIT, then return.
/// Contract: any ACK must be constructed only after this function returns Ok(...).
///
/// kind: low-cardinality tag for Prometheus metrics (submit|unlock|heartbeat|seal|audit|idempotency).
pub fn tx_durable_kind<T>(
    conn: &mut Connection,
    kind: &'static str,
    f: impl FnOnce(&rusqlite::Transaction) -> Result<T, AppError>,
) -> Result<T, AppError> {
    use std::time::Instant;

    let t0 = Instant::now();

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| {
            crate::metrics::inc_db_tx_total(kind, "err");
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_begin",
                format!("DB begin failed: {}", e),
            )
        })?;

    let out = match f(&tx) {
        Ok(v) => v,
        Err(e) => {
            crate::metrics::inc_db_tx_total(kind, "err");
            crate::metrics::observe_db_tx_duration(kind, t0.elapsed().as_secs_f64());
            return Err(e);
        }
    };

    tx.commit().map_err(|e| {
        crate::metrics::inc_db_tx_total(kind, "err");
        crate::metrics::observe_db_tx_duration(kind, t0.elapsed().as_secs_f64());
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_commit",
            format!("DB commit failed: {}", e),
        )
    })?;

    crate::metrics::inc_db_tx_total(kind, "ok");
    crate::metrics::observe_db_tx_duration(kind, t0.elapsed().as_secs_f64());
    Ok(out)
}

/// Back-compat wrapper (prefer `tx_durable_kind`).
pub fn tx_durable<T>(
    conn: &mut Connection,
    f: impl FnOnce(&rusqlite::Transaction) -> Result<T, AppError>,
) -> Result<T, AppError> {
    tx_durable_kind(conn, "audit", f)
}
