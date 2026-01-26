use crate::config::Config;
use crate::db::DbPool;
use crate::models::HeartbeatResponse;
use anyhow::{Context, Result};
use base64::Engine;
use dashmap::DashMap;
use ed25519_dalek::{SigningKey, VerifyingKey};
use std::collections::HashMap;
use std::sync::atomic::AtomicI64;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::time::{self, Duration};
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeartbeatDurableMode {
    Immediate,
    Batch,
    None,
}

impl HeartbeatDurableMode {
    pub fn from_cfg(cfg: &Config) -> Self {
        match cfg.cdc.durability.heartbeat_durable_mode.as_str() {
            "batch" => HeartbeatDurableMode::Batch,
            "none" => HeartbeatDurableMode::None,
            _ => HeartbeatDurableMode::Immediate,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HeartbeatRamEntry {
    pub last_seen_ms: i64,
    pub last_ack_seq: i64,
    pub offline_budget_ms: i64,
    pub dirty: bool,
    pub last_flush_ms: i64,
}

#[derive(Debug, Clone)]
pub struct HeartbeatIdemEntry {
    pub stored_at_ms: i64,
    pub resp: HeartbeatResponse,
}

/// Mini-cache idempotency RAM-only for heartbeat responses:
/// key = (attempt_id, seq). TTL enforced by a background GC task.
pub type HeartbeatIdemMap = DashMap<(String, u64), HeartbeatIdemEntry>;

pub type HeartbeatRamMap = DashMap<String, HeartbeatRamEntry>;

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub db: DbPool,
    pub root_secret: Zeroizing<[u8; 32]>,
    pub mfa_enc_key: Zeroizing<[u8; 32]>,
    pub mfa_backup_hmac_key: Zeroizing<[u8; 32]>,
    pub signing_key: SigningKey,
    pub verifying_key: VerifyingKey,
    pub verifying_keyring: Arc<HashMap<String, VerifyingKey>>,
    /// RAM-first heartbeat state (batch/none modes). Shared across clones.
    pub heartbeat_ram: Arc<HeartbeatRamMap>,
    /// Heartbeat idempotency cache in RAM (attempt_id, seq) -> last response (TTL).
    pub heartbeat_idem: Arc<HeartbeatIdemMap>,
    /// Autosave group-commit writer channel (enabled via config). None when disabled.
    pub autosave_tx: Option<mpsc::Sender<crate::autosave_queue::AutosaveJob>>,
    /// Approximate autosave GC queue depth (enqueued - completed), used for metrics.
    pub autosave_gc_queue_depth: Arc<AtomicI64>,
    pub overload: Arc<crate::overload::OverloadController>,
}

impl AppState {
    pub fn new(cfg: Config, db: DbPool) -> Result<Self> {
        let b64 = base64::engine::general_purpose::STANDARD;
        let root = b64
            .decode(cfg.security.root_secret_b64.as_bytes())
            .context("decode root_secret_b64")?;
        if root.len() != 32 {
            anyhow::bail!("root_secret_b64 must decode to 32 bytes");
        }
        let mut root_arr = [0u8; 32];
        root_arr.copy_from_slice(&root);

        // MFA secret encryption key (required).
        // Env: MFA_ENC_KEY (32 bytes, standard base64). Refuse to start if missing/invalid.
        let mfa_enc_b64 = std::env::var("MFA_ENC_KEY")
            .map_err(|_| anyhow::anyhow!("MFA_ENC_KEY is required (32 bytes base64)"))?;
        let mfa_key = b64
            .decode(mfa_enc_b64.as_bytes())
            .context("decode MFA_ENC_KEY")?;
        if mfa_key.len() != 32 {
            anyhow::bail!("MFA_ENC_KEY must decode to 32 bytes");
        }
        let mut mfa_arr = [0u8; 32];
        mfa_arr.copy_from_slice(&mfa_key);

        // Backup codes HMAC key: optional env MFA_BACKUP_HMAC_KEY (32 bytes base64).
        // If absent, derive from root_secret to remain functional without extra secrets.
        let backup_arr: [u8; 32] = match std::env::var("MFA_BACKUP_HMAC_KEY") {
            Ok(v) => {
                let k = b64
                    .decode(v.as_bytes())
                    .context("decode MFA_BACKUP_HMAC_KEY")?;
                if k.len() != 32 {
                    anyhow::bail!("MFA_BACKUP_HMAC_KEY must decode to 32 bytes");
                }
                let mut a = [0u8; 32];
                a.copy_from_slice(&k);
                a
            }
            Err(_) => {
                // Derivation: sha256("mfa_backup" || root_secret)
                let mut msg = Vec::with_capacity(10 + 32);
                msg.extend_from_slice(b"mfa_backup");
                msg.extend_from_slice(&root_arr);
                crate::crypto::sha256_bytes(&msg)
            }
        };

        let seed = b64
            .decode(cfg.security.ed25519_seed_b64.as_bytes())
            .context("decode ed25519_seed_b64")?;
        if seed.len() != 32 {
            anyhow::bail!("ed25519_seed_b64 must decode to 32 bytes");
        }
        let mut seed_arr = [0u8; 32];
        seed_arr.copy_from_slice(&seed);
        let signing_key = SigningKey::from_bytes(&seed_arr);
        let verifying_key = signing_key.verifying_key();
        // Build verifying keyring (active + historical), keyed by KID.
        let mut verifying_keyring: HashMap<String, VerifyingKey> = HashMap::new();
        let active_kid = cfg.security.ed25519_kid.clone();
        verifying_keyring.insert(active_kid.clone(), verifying_key.clone());

        for k in cfg.security.ed25519_verify_keys.iter() {
            if verifying_keyring.contains_key(&k.kid) {
                anyhow::bail!("duplicate ed25519 kid in verify keyring: {}", k.kid);
            }
            let pk = b64.decode(k.public_key_b64.as_bytes()).with_context(|| {
                format!(
                    "decode ed25519_verify_keys public_key_b64 for kid={}",
                    k.kid
                )
            })?;
            if pk.len() != 32 {
                anyhow::bail!(
                    "ed25519_verify_keys.public_key_b64 for kid={} must decode to 32 bytes",
                    k.kid
                );
            }
            let mut pk_arr = [0u8; 32];
            pk_arr.copy_from_slice(&pk);
            let vk = VerifyingKey::from_bytes(&pk_arr)
                .with_context(|| format!("invalid ed25519 public key bytes for kid={}", k.kid))?;
            verifying_keyring.insert(k.kid.clone(), vk);
        }

        let autosave_enabled = cfg.cdc.durability.autosave_group_commit_enabled;
        let autosave_max_queue = cfg.cdc.durability.autosave_group_commit_max_queue.max(1) as usize;

        let (autosave_tx, autosave_rx) = if autosave_enabled {
            let (tx, rx) = mpsc::channel(autosave_max_queue);
            (Some(tx), Some(rx))
        } else {
            (None, None)
        };

        let overload_ctrl = Arc::new(crate::overload::OverloadController::new(&cfg.overload));

        let state = Self {
            cfg: Arc::new(cfg),
            db,
            root_secret: Zeroizing::new(root_arr),
            mfa_enc_key: Zeroizing::new(mfa_arr),
            mfa_backup_hmac_key: Zeroizing::new(backup_arr),
            signing_key,
            verifying_key,
            verifying_keyring: Arc::new(verifying_keyring),
            heartbeat_ram: Arc::new(DashMap::new()),
            heartbeat_idem: Arc::new(DashMap::new()),
            autosave_tx,
            autosave_gc_queue_depth: Arc::new(AtomicI64::new(0)),
            overload: overload_ctrl,
        };

        if let Some(rx) = autosave_rx {
            crate::autosave_queue::spawn_autosave_writer(state.clone(), rx);
        }

        Ok(state)
    }

    pub fn verifying_key_for_kid(&self, kid: &str) -> Option<&VerifyingKey> {
        self.verifying_keyring.get(kid)
    }
}

/// Spawn a lightweight GC task to evict expired heartbeat idempotency entries.
/// TTL is fixed at 30s (sufficient for client retry windows).
pub fn spawn_heartbeat_idem_gc(state: AppState) {
    const TTL_MS: i64 = 30_000;
    // Run GC every 5s (O(N) over recent entries, expected small ~ 2k*30).
    let mut ticker = time::interval(Duration::from_millis(5_000));
    let cache = state.heartbeat_idem.clone();
    tokio::spawn(async move {
        loop {
            ticker.tick().await;
            let now = crate::util::now_ms();
            let mut expired: Vec<(String, u64)> = Vec::new();
            for item in cache.iter() {
                if now.saturating_sub(item.value().stored_at_ms) > TTL_MS {
                    expired.push(item.key().clone());
                }
            }
            for k in expired {
                cache.remove(&k);
            }
        }
    });
}

/// Spawn the heartbeat DB flush loop if `cdc.durability.heartbeat_durable_mode = "batch"`.
///
/// - Does nothing for "immediate" (default) and "none".
/// - Uses spawn_blocking for DB I/O (rusqlite is blocking).
pub fn maybe_spawn_heartbeat_flusher(state: AppState) {
    if HeartbeatDurableMode::from_cfg(&state.cfg) != HeartbeatDurableMode::Batch {
        return;
    }
    let interval_ms = state
        .cfg
        .cdc
        .durability
        .heartbeat_flush_interval_ms
        .max(1_000); // avoid pathological configs
    let mut ticker = time::interval(Duration::from_millis(interval_ms));
    let st = state.clone();
    tokio::spawn(async move {
        loop {
            ticker.tick().await;
            let st2 = st.clone();
            let _ =
                tokio::task::spawn_blocking(move || flush_dirty_heartbeats_blocking(&st2)).await;
        }
    });
}

fn flush_dirty_heartbeats_blocking(state: &AppState) -> Result<usize> {
    use crate::db::conn as db_conn;
    use rusqlite::params;

    let now = crate::util::now_ms();

    // Snapshot dirty entries (cheap clones).
    let mut dirty: Vec<(String, HeartbeatRamEntry)> = Vec::new();
    for item in state.heartbeat_ram.iter() {
        if item.dirty {
            dirty.push((item.key().clone(), item.value().clone()));
        }
    }
    if dirty.is_empty() {
        return Ok(0);
    }

    let mut c = db_conn(&state.db).context("db conn")?;
    // One durable transaction (best effort).
    crate::db::tx_durable_kind(&mut c, "heartbeat_flush", |tx| {
        for (attempt_id, e) in &dirty {
            let _ = tx.execute(
                "UPDATE attempts SET last_seen_ms=?1, last_server_ack_seq=?2, offline_budget_ms=?3 WHERE attempt_id=?4",
                params![e.last_seen_ms, e.last_ack_seq, e.offline_budget_ms, attempt_id],
            );
        }
        Ok(())
    }).map_err(|e| anyhow::anyhow!(e.to_string()))?;

    // Clear dirty only if unchanged since snapshot.
    let mut cleared = 0usize;
    for (attempt_id, e) in dirty {
        if let Some(mut cur) = state.heartbeat_ram.get_mut(&attempt_id) {
            if cur.last_seen_ms == e.last_seen_ms
                && cur.last_ack_seq == e.last_ack_seq
                && cur.offline_budget_ms == e.offline_budget_ms
            {
                cur.dirty = false;
                cur.last_flush_ms = now;
                cleared += 1;
            } else {
                // still dirty; keep as-is
            }
        }
    }

    Ok(cleared)
}
