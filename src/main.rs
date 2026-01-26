#![allow(dead_code)]

// Use native code modules from library to get proper linkage
use qcm_server::alerting;
use qcm_server::crypto;
use qcm_server::native;
use qcm_server::qrcode;
use qcm_server::randomize;

mod access_links;
mod accommodations;
mod admin;
mod admin_alerts;
mod analytics;
mod audit;
mod auth;
mod autosave_queue;
mod config;
mod db;
mod error;
mod exam;
mod exam_schedule;
mod exam_state;
mod grader;
mod http;
mod media;
mod metrics;
mod mfa;
mod middleware;
mod models;
mod ops;
mod overload;
mod pack;
mod runs;
mod srs;
mod sso;
mod training;
mod util;

use crate::util::{b64_std_decode, b64_std_encode};
use anyhow::{Context, Result};
use axum::extract::DefaultBodyLimit;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::Router;
use clap::{Parser, Subcommand};
use ed25519_dalek::{SigningKey, VerifyingKey};
use rand_core::{OsRng, RngCore};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;
use time::macros::format_description;
use time::OffsetDateTime;
use tokio::signal;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Parser, Debug)]
#[command(name = "qcm_server", version)]
struct Cli {
    /// Path to config.toml
    #[arg(long, default_value = "config/config.toml")]
    config: PathBuf,

    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Run the HTTP(S) server
    Serve {
        /// Override freeze gate (DANGER). Use only for controlled maintenance or restore drills.
        #[arg(long, default_value_t = false)]
        override_freeze: bool,
    },

    /// Initialize DB + create accounts (+ optional sample content)
    Init {
        #[arg(long)]
        admin_user: Option<String>,
        #[arg(long)]
        admin_pass: Option<String>,

        #[arg(long)]
        grader_user: Option<String>,
        #[arg(long)]
        grader_pass: Option<String>,

        #[arg(long)]
        student_user: Option<String>,
        #[arg(long)]
        student_pass: Option<String>,

        /// Seed one example exam + one public training deck
        #[arg(long, default_value_t = false)]
        with_examples: bool,
    },

    /// Admin operations (freeze / backup / verify)
    Admin {
        #[command(subcommand)]
        cmd: AdminCommand,
    },

    /// Generate a self-signed TLS cert (optional)
    GenCert {
        #[arg(long, default_value = "certs/server.crt.pem")]
        cert: PathBuf,
        #[arg(long, default_value = "certs/server.key.pem")]
        key: PathBuf,
        #[arg(long, default_value = "localhost")]
        host: String,
    },
}

#[derive(Subcommand, Debug)]
enum AdminCommand {
    /// Freeze gating (prevent involuntary restart during exams)
    Freeze {
        #[command(subcommand)]
        cmd: FreezeCommand,
    },

    /// Create a durable primary backup (SQLite WAL safe)
    Backup {
        #[arg(long)]
        out: PathBuf,
        /// Force backup even if active attempts exist (DANGER)
        #[arg(long, default_value_t = false)]
        force: bool,
    },

    /// Verify DB consistency (cheap checks)
    VerifyDb {
        /// Optional DB path override (default: cfg.db.path)
        #[arg(long)]
        db: Option<PathBuf>,
        /// Optional sha256 file to verify DB checksum (format: "<hex>  <filename>")
        #[arg(long)]
        sha256: Option<PathBuf>,
    },

    /// Key operations (Ed25519 rotation / keyring)
    Keys {
        #[command(subcommand)]
        cmd: KeysCommand,
    },

    /// RGPD operations (export / pseudonymize / delete / purge)
    Rgpd {
        #[command(subcommand)]
        cmd: RgpdCommand,
    },

    /// MFA operations (CLI only)
    Mfa {
        #[command(subcommand)]
        cmd: MfaCommand,
    },
}

#[derive(Subcommand, Debug)]
enum RgpdCommand {
    /// Export minimal user data (no secrets)
    ExportUser {
        #[arg(long)]
        user_id: i64,
        #[arg(long)]
        out: PathBuf,
    },
    /// Pseudonymize user (disable + anonymize identifiers, keep academic history)
    PseudonymizeUser {
        #[arg(long)]
        user_id: i64,
    },
    /// HARD DELETE user (only if explicitly enabled in config; student-only)
    DeleteUser {
        #[arg(long)]
        user_id: i64,
    },
    /// Purge attempts according to retention policy (audit log remains append-only in v1)
    PurgeRetention {
        #[arg(long, default_value_t = false)]
        dry_run: bool,
    },
}

#[derive(Subcommand, Debug)]
enum FreezeCommand {
    On,
    Off,
    Status,
}

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info,tower_http=warn".to_string()),
        )
        .init();

    let cli = Cli::parse();
    let cfg = config::Config::load(&cli.config)?;

    match cli.cmd {
        Command::Serve { override_freeze } => serve(cfg, override_freeze).await,
        Command::Init {
            admin_user,
            admin_pass,
            grader_user,
            grader_pass,
            student_user,
            student_pass,
            with_examples,
        } => {
            init_cmd(
                cfg,
                admin_user.as_deref(),
                admin_pass.as_deref(),
                grader_user.as_deref(),
                grader_pass.as_deref(),
                student_user.as_deref(),
                student_pass.as_deref(),
                with_examples,
            )
            .await
        }
        Command::Admin { cmd } => admin_cmd(cfg, cmd).await,
        Command::GenCert { cert, key, host } => gen_cert(&cert, &key, &host).await,
    }
}

async fn serve(cfg: config::Config, override_freeze: bool) -> Result<()> {
    // Freeze ON gating (anti-redémarrage involontaire pendant examen)
    if cfg.server.freeze_file_path.exists() && !override_freeze {
        tracing::error!(
            "freeze ON: refusing to start (use --override-freeze for controlled maintenance) path={}",
            cfg.server.freeze_file_path.display()
        );
        std::process::exit(78);
    }

    // Ensure dirs
    if let Some(parent) = cfg.db.path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    std::fs::create_dir_all(&cfg.server.data_dir).ok();
    std::fs::create_dir_all(&cfg.server.public_dir).ok();

    let pool = db::new_pool(&cfg.db)?;
    db::run_migrations(&pool, Path::new("db/migrations"))?;
    let state = crate::state::AppState::new(cfg, pool)?;

    // Step24c: optional heartbeat DB flusher (batch mode).
    crate::state::maybe_spawn_heartbeat_flusher(state.clone());

    // Step24e: heartbeat idempotency RAM-cache GC (TTL 30s).
    crate::state::spawn_heartbeat_idem_gc(state.clone());

    // Start exam runs scheduler (auto-open/auto-close)
    let scheduler_state = state.clone();
    tokio::spawn(async move {
        runs::start_run_scheduler(scheduler_state).await;
    });

    // Step27: Start alerting system
    if let Some(alert_cfg) = &state.cfg.alerting {
        if alert_cfg.enabled {
            // Send system startup alert
            let startup_cfg = alert_cfg.clone();
            tokio::spawn(async move {
                let _ =
                    alerting::send_alert(alerting::AlertType::SystemStartup, &startup_cfg).await;
            });

            // Start background metrics watcher
            let watcher_state = state.clone();
            let watcher_cfg = alert_cfg.clone();
            tokio::spawn(async move {
                start_metrics_watcher(watcher_state, watcher_cfg).await;
            });
        }
    }

    crate::native::log_native_config();

    // Build router
    let static_service = ServeDir::new(&state.cfg.server.public_dir);

    let app = Router::new()
        // setup endpoints (no auth required)
        .route("/setup/status", get(auth::check_setup_status))
        .route("/setup/admin", post(auth::setup_first_admin))
        // auth - unified login (auto-detects role)
        .route("/login", post(auth::post_unified_login))
        // deprecated role-specific logins (kept for backward compatibility)
        .route("/admin/login", post(auth::post_login_admin))
        .route("/grader/login", post(auth::post_login_grader))
        .route("/logout", post(auth::post_logout))
        .route("/me", get(auth::get_me))
        .route("/healthz", get(ops::get_healthz))
        .route("/readyz", get(ops::get_readyz))
        .route("/metrics", get(metrics::get_metrics))
        // feature routers
        .merge(mfa::router())
        .merge(access_links::router())
        .merge(sso::router())
        .merge(exam::router())
        .merge(training::router())
        .merge(exam_schedule::router())
        .merge(admin_alerts::router())
        .merge(srs::router())
        .merge(
            runs::router().route_layer(axum::middleware::from_fn_with_state(
                state.clone(),
                auth::csrf_check,
            )),
        )
        .merge(
            media::router()
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    auth::require_grader,
                ))
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    auth::csrf_check,
                )),
        )
        .merge(
            admin::router()
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    auth::require_admin,
                ))
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    auth::csrf_check,
                )),
        )
        .merge(
            analytics::router()
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    auth::require_admin,
                ))
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    auth::csrf_check,
                )),
        )
        .merge(
            accommodations::router()
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    auth::require_admin,
                ))
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    auth::csrf_check,
                )),
        )
        .merge(
            grader::router()
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    auth::require_grader,
                ))
                .route_layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    auth::csrf_check,
                )),
        )
        // static
        .fallback_service(static_service)
        // layers (order: request_id -> auth -> origin -> headers -> trace)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth::auth_middleware,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::origin_check,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            http::overload_mw::overload_middleware,
        ))
        .layer(DefaultBodyLimit::max(
            state.cfg.limits.max_request_body_bytes,
        ))
        .layer(axum::middleware::from_fn(
            http::metrics_mw::http_metrics_middleware,
        ))
        .layer(TraceLayer::new_for_http())
        .layer(axum::middleware::from_fn_with_state(
            state.cfg.clone(),
            http::security_headers::security_headers_middleware,
        ))
        .layer(axum::middleware::from_fn(
            middleware::request_id::with_request_id,
        ))
        .with_state(state.clone());

    // Watchdog: offline lock (best-effort)
    spawn_watchdog(state.clone());

    // Bind
    let addr: SocketAddr = state
        .cfg
        .server
        .listen
        .parse()
        .context("parse server.listen")?;

    let handle = axum_server::Handle::new();
    let shutdown_handle = handle.clone();
    let shutdown_alert_state = state.clone();
    tokio::spawn(async move {
        shutdown_signal().await;

        // Send shutdown alert before graceful shutdown
        if let Some(alert_cfg) = &shutdown_alert_state.cfg.alerting {
            if alert_cfg.enabled {
                let _ = alerting::send_alert(alerting::AlertType::SystemShutdown, alert_cfg).await;
            }
        }

        shutdown_handle.graceful_shutdown(Some(std::time::Duration::from_secs(10)));
    });

    if let Some(tls) = &state.cfg.tls {
        if tls.enable {
            info!(
                listen = %addr,
                cert = %tls.cert_path.display(),
                key = %tls.key_path.display(),
                "starting HTTPS"
            );
            let rustls_config =
                axum_server::tls_rustls::RustlsConfig::from_pem_file(&tls.cert_path, &tls.key_path)
                    .await
                    .context("load rustls pem files")?;
            axum_server::bind_rustls(addr, rustls_config)
                .handle(handle.clone())
                .serve(app.into_make_service())
                .await
                .context("serve https")?;
            return Ok(());
        }
    }

    info!(listen = %addr, "starting HTTP");
    axum_server::bind(addr)
        .handle(handle.clone())
        .serve(app.into_make_service())
        .await
        .context("serve http")?;

    Ok(())
}

async fn init_cmd(
    cfg: config::Config,
    admin_user: Option<&str>,
    admin_pass: Option<&str>,
    grader_user: Option<&str>,
    grader_pass: Option<&str>,
    student_user: Option<&str>,
    student_pass: Option<&str>,
    with_examples: bool,
) -> Result<()> {
    if let Some(parent) = cfg.db.path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    std::fs::create_dir_all(&cfg.server.data_dir).ok();
    std::fs::create_dir_all(&cfg.training.public_decks_dir).ok();
    let pool = db::new_pool(&cfg.db)?;
    db::run_migrations(&pool, Path::new("db/migrations"))?;

    let mut conn = db::conn(&pool)?;

    // Only create users if credentials are provided
    let mut admin_id = None;
    if let (Some(user), Some(pass)) = (admin_user, admin_pass) {
        admin_id = Some(upsert_user(&mut conn, user, "admin", pass)?);
    }
    if let (Some(user), Some(pass)) = (grader_user, grader_pass) {
        upsert_user(&mut conn, user, "grader", pass)?;
    }
    if let (Some(user), Some(pass)) = (student_user, student_pass) {
        upsert_user(&mut conn, user, "student", pass)?;
    }

    if with_examples {
        seed_training_deck(&cfg)?;
        if let Some(aid) = admin_id {
            seed_example_exam(&cfg, &mut conn, aid)?;
        }
    }

    println!("✅ Init terminé.");

    if admin_user.is_some() {
        println!(
            "Comptes créés:\n  admin:   {} / {}\n  grader:  {} / {}\n  student: {} / {}",
            admin_user.unwrap_or("N/A"),
            admin_pass.unwrap_or("N/A"),
            grader_user.unwrap_or("N/A"),
            grader_pass.unwrap_or("N/A"),
            student_user.unwrap_or("N/A"),
            student_pass.unwrap_or("N/A")
        );
    } else {
        println!(
            "Aucun compte créé. Utilisez l'interface web pour créer le premier administrateur."
        );
    }

    Ok(())
}

fn upsert_user(
    conn: &mut rusqlite::Connection,
    username: &str,
    role: &str,
    password: &str,
) -> Result<i64> {
    let now = util::now_ms();
    let hash = auth::hash_password(password).context("hash password")?;
    let ns = random_ns();

    let existing: Option<i64> = conn
        .query_row(
            "SELECT user_id FROM users WHERE username=?1",
            params![username],
            |r| r.get(0),
        )
        .optional()
        .context("select user")?;

    if let Some(uid) = existing {
        conn.execute(
            "UPDATE users SET pw_hash=?1, role=?2, user_storage_ns=?3, updated_at_ms=?4 WHERE user_id=?5",
            params![hash, role, ns, now, uid],
        )
        .context("update user")?;
        Ok(uid)
    } else {
        conn.execute(
            "INSERT INTO users(username, role, pw_hash, user_storage_ns, created_at_ms, updated_at_ms) VALUES(?1,?2,?3,?4,?5,?6)",
            params![username, role, hash, ns, now, now],
        )
        .context("insert user")?;
        Ok(conn.last_insert_rowid())
    }
}

fn random_ns() -> String {
    let mut b = [0u8; 16];
    {
        let mut rng = OsRng;
        rng.fill_bytes(&mut b);
    }
    util::b64url_encode(&b)
}

fn seed_training_deck(cfg: &config::Config) -> Result<()> {
    let deck_path = cfg
        .training
        .public_decks_dir
        .join("deck_exemple_qcm_v1.json");
    if deck_path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&cfg.training.public_decks_dir).ok();
    std::fs::write(
        &deck_path,
        include_str!("../data/examples/training_deck_example.json"),
    )?;
    Ok(())
}

fn seed_example_exam(
    cfg: &config::Config,
    conn: &mut rusqlite::Connection,
    admin_user_id: i64,
) -> Result<()> {
    // Insert draft if missing
    let draft_raw = include_str!("../data/examples/exam_example_draft.json");
    let draft: models::ExamDraftV1 =
        serde_json::from_str(draft_raw).context("parse example exam draft")?;

    // Create exam
    let exam_id = "exam_example_v1".to_string();
    let now = util::now_ms();
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM exams WHERE exam_id=?1",
            params![exam_id],
            |r| r.get(0),
        )
        .optional()
        .context("check exam exists")?;
    if exists.is_none() {
        conn.execute(
            "INSERT INTO exams(exam_id, title, duration_ms, question_order_random, draft_json, created_at_ms, updated_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                exam_id,
                draft.title,
                draft.duration_ms,
                if draft.question_order_random { 1 } else { 0 },
                serde_json::to_string(&draft)?,
                now,
                now
            ],
        )?;
    }

    // Publish if no versions yet
    let versions: i64 = conn.query_row(
        "SELECT COUNT(1) FROM exam_versions WHERE exam_id=?1",
        params![exam_id],
        |r| r.get(0),
    )?;
    if versions > 0 {
        return Ok(());
    }

    let exam_version_id = format!("ev_demo_{}", Uuid::new_v4());
    let version_num = 1i64;

    let tx = conn.transaction()?;
    tx.execute(
        r#"INSERT INTO exam_versions(exam_version_id, exam_id, version_num, state, incident_mode, title, duration_ms, question_order_random, window_size, score_visible_to_student, created_at_ms, published_by_user_id)
           VALUES(?1,?2,?3,'PREOPEN',0,?4,?5,?6,?7,?8,?9,?10)"#,
        params![
            exam_version_id,
            exam_id,
            version_num,
            draft.title,
            draft.duration_ms,
            if draft.question_order_random { 1 } else { 0 },
            cfg.exam.window_size as i64,
            if draft.score_visible_to_student { 1 } else { 0 },
            now,
            admin_user_id
        ],
    )?;

    for (pos, q) in draft.questions.iter().enumerate() {
        // Reuse logic from admin module (copy minimal)
        let question_id = format!("q_demo_{}", Uuid::new_v4());
        let qtype = q.qtype.clone();
        let stem = q.stem.clone();
        let weight = q.weight_milli.unwrap_or(10_000);
        let mut choices: Vec<Value> = Vec::new();
        for ch in q.choices.iter() {
            let cid = format!("c_demo_{}", Uuid::new_v4());
            choices.push(json!({"id": cid, "label": ch.text}));
        }
        let answer_key = match qtype.as_str() {
            "SCQ" => {
                let idx = q
                    .answer
                    .get("scq_index")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let cid = choices
                    .get(idx as usize)
                    .and_then(|c| c.get("id"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                json!({"scq_choice_id": cid})
            }
            "TF" => {
                let val = q
                    .answer
                    .get("tf_value")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let idx = if val { 0 } else { 1 };
                let cid = choices
                    .get(idx)
                    .and_then(|c| c.get("id"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                json!({"tf_choice_id": cid})
            }
            "MCQ" => {
                let arr = q
                    .answer
                    .get("mcq_indices")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                let mut ids: Vec<String> = Vec::new();
                for v in arr {
                    if let Some(idx) = v.as_i64() {
                        if let Some(cid) = choices
                            .get(idx as usize)
                            .and_then(|c| c.get("id"))
                            .and_then(|v| v.as_str())
                        {
                            ids.push(cid.to_string());
                        }
                    }
                }
                ids.sort();
                ids.dedup();
                json!({"mcq_choice_ids": ids})
            }
            _ => json!({}),
        };
        tx.execute(
            r#"INSERT INTO questions(question_id, exam_version_id, qtype, stem, choices_json, answer_json, explanation, tags_json, weight_milli, position)
               VALUES(?1,?2,?3,?4,?5,?6,NULL,?7,?8,?9)"#,
            params![
                question_id,
                exam_version_id,
                qtype,
                stem,
                serde_json::to_string(&choices)?,
                serde_json::to_string(&answer_key)?,
                serde_json::to_string(&q.tags).unwrap_or("[]".to_string()),
                weight,
                pos as i64
            ],
        )?;
    }

    tx.commit()?;
    println!("✅ Exemple exam publié: {}", exam_version_id);
    Ok(())
}

async fn gen_cert(cert_path: &Path, key_path: &Path, host: &str) -> Result<()> {
    std::fs::create_dir_all(cert_path.parent().unwrap_or(Path::new("certs"))).ok();
    let subject_alt_names = vec![host.to_string(), "localhost".to_string()];
    let cert = rcgen::generate_simple_self_signed(subject_alt_names).context("generate cert")?;
    let cert_pem = cert.cert.pem();
    let key_pem = cert.key_pair.serialize_pem();

    std::fs::write(cert_path, cert_pem).context("write cert")?;
    std::fs::write(key_path, key_pem).context("write key")?;

    println!("✅ Certificat généré:");
    println!("  cert: {}", cert_path.display());
    println!("  key : {}", key_path.display());
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };
    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    warn!("shutdown signal received");
}

fn spawn_watchdog(state: crate::state::AppState) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(1000)).await;

            let st = state.clone();
            let _ = tokio::task::spawn_blocking(move || {
                let conn = match crate::db::conn(&st.db) {
                    Ok(c) => c,
                    Err(_) => return,
                };
                let now = crate::util::now_ms();
                let timeout = st.cfg.exam.hb_timeout_ms as i64;

                // RAM-first: in batch/none modes the DB may be stale between flushes.
                // Fallback to DB when RAM has no entry (e.g., after reboot).
                let mut stmt = match conn.prepare(
                    "SELECT attempt_id, exam_version_id, user_id, last_seen_ms, state \
                     FROM attempts WHERE state IN ('ACTIVE','LOCKDOWN')",
                ) {
                    Ok(s) => s,
                    Err(_) => return,
                };

                let rows = match stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                }) {
                    Ok(r) => r,
                    Err(_) => return,
                };

                for row in rows {
                    if let Ok((attempt_id, exam_version_id, _uid, last_seen_db, astate)) = row {
                        let mut last = last_seen_db.unwrap_or(0);

                        if let Some(e) = st.heartbeat_ram.get(&attempt_id) {
                            if e.last_seen_ms > 0 {
                                last = e.last_seen_ms;
                            }
                        }

                        if last <= 0 {
                            continue;
                        }

                        if now - last > timeout {
                            // lock down (idempotent)
                            let _ = conn.execute(
                                "UPDATE attempts SET state='LOCKDOWN' WHERE attempt_id=?1 AND state='ACTIVE'",
                                params![attempt_id],
                            );
                            // Note: audit of lockdown can be added here (best-effort)
                            let _ = exam_version_id;
                            let _ = astate;
                        } else {
                            // restore to ACTIVE if within timeout (idempotent)
                            let _ = conn.execute(
                                "UPDATE attempts SET state='ACTIVE' WHERE attempt_id=?1 AND state='LOCKDOWN'",
                                params![attempt_id],
                            );
                            let _ = exam_version_id;
                            let _ = astate;
                        }
                    }
                }
            })
            .await;
        }
    });
}

// state module after main, to avoid circular mod order
pub mod state;

async fn admin_cmd(cfg: config::Config, cmd: AdminCommand) -> Result<()> {
    // Ensure db dir exists
    if let Some(parent) = cfg.db.path.parent() {
        std::fs::create_dir_all(parent).ok();
    }

    match cmd {
        AdminCommand::Freeze { cmd } => admin_freeze(cfg, cmd).await,
        AdminCommand::Backup { out, force } => admin_backup(cfg, &out, force).await,
        AdminCommand::VerifyDb { db, sha256 } => {
            admin_verify_db(cfg, db.as_deref(), sha256.as_deref()).await
        }
        AdminCommand::Keys { cmd } => admin_keys(cfg, cmd).await,
        AdminCommand::Rgpd { cmd } => admin_rgpd(cfg, cmd).await,
        AdminCommand::Mfa { cmd } => admin_mfa(cfg, cmd).await,
    }
}

#[derive(Subcommand, Debug)]
enum KeysCommand {
    /// Show active + historical Ed25519 public keys (no secrets)
    ShowPublic,

    /// Generate a rotation proposal (prints TOML snippet; does not modify config)
    RotateEd25519 {
        /// Optional output file (if omitted, prints to stdout)
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

async fn admin_keys(cfg: config::Config, cmd: KeysCommand) -> Result<()> {
    // Build keyring from config (active seed + historical public keys).
    let seed = b64_std_decode(&cfg.security.ed25519_seed_b64).context("decode ed25519_seed_b64")?;
    if seed.len() != 32 {
        anyhow::bail!("ed25519_seed_b64 must decode to 32 bytes");
    }
    let mut seed_arr = [0u8; 32];
    seed_arr.copy_from_slice(&seed);
    let signing = SigningKey::from_bytes(&seed_arr);
    let active_vk: VerifyingKey = signing.verifying_key();
    let active_kid = cfg.security.ed25519_kid.clone();
    let active_pk_b64 = b64_std_encode(active_vk.as_bytes());

    // Historical keys from config
    let mut hist: Vec<(String, String)> = Vec::new();
    for k in cfg.security.ed25519_verify_keys.iter() {
        let pk = b64_std_decode(&k.public_key_b64).with_context(|| {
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
        hist.push((k.kid.clone(), k.public_key_b64.clone()));
    }
    hist.sort_by(|a, b| a.0.cmp(&b.0));

    match cmd {
        KeysCommand::ShowPublic => {
            println!("active_kid = {}", active_kid);
            println!("active_public_key_b64 = {}", active_pk_b64);
            if hist.is_empty() {
                println!("historical_keys = []");
            } else {
                println!("historical_keys:");
                for (kid, pk) in hist.iter() {
                    println!("  - kid = {}", kid);
                    println!("    public_key_b64 = {}", pk);
                }
            }
            Ok(())
        }
        KeysCommand::RotateEd25519 { out } => {
            // Generate new seed + kid (proposal only).
            let mut new_seed = [0u8; 32];
            OsRng.fill_bytes(&mut new_seed);
            let new_signing = SigningKey::from_bytes(&new_seed);
            let new_vk = new_signing.verifying_key();

            let mut suffix = [0u8; 4];
            OsRng.fill_bytes(&mut suffix);
            let suffix_hex = {
                let mut s = String::with_capacity(8);
                for b in suffix.iter() {
                    s.push_str(&format!("{:02x}", b));
                }
                s
            };

            let date = {
                let now = OffsetDateTime::now_utc();
                let fmt = format_description!("[year][month][day]");
                now.format(&fmt).unwrap_or_else(|_| "unknown".to_string())
            };
            let new_kid = format!("k{}_{}", date, suffix_hex);

            let new_seed_b64 = b64_std_encode(&new_seed);
            let new_pk_b64 = b64_std_encode(new_vk.as_bytes());

            // Proposed verify keyring: include previous active key + existing historical keys.
            let mut proposed: Vec<(String, String)> = Vec::new();
            proposed.push((active_kid.clone(), active_pk_b64.clone()));
            for (kid, pk) in hist.iter() {
                if kid == &active_kid {
                    continue;
                }
                proposed.push((kid.clone(), pk.clone()));
            }
            proposed.sort_by(|a, b| a.0.cmp(&b.0));

            let mut out_txt = String::new();
            out_txt.push_str("# qcm_server admin keys rotate-ed25519 (proposal only)\n");
            out_txt.push_str("# Paste into [security] section of config/config.toml\n\n");
            out_txt.push_str(&format!("ed25519_kid = \"{}\"\n", new_kid));
            out_txt.push_str(&format!("ed25519_seed_b64 = \"{}\"\n", new_seed_b64));
            out_txt.push_str(&format!(
                "# ed25519_public_key_b64 = \"{}\"\n\n",
                new_pk_b64
            ));
            out_txt.push_str("# Keep these to verify older receipts/tokens after rotation\n");
            for (kid, pk) in proposed.iter() {
                out_txt.push_str("\n[[security.ed25519_verify_keys]]\n");
                out_txt.push_str(&format!("kid = \"{}\"\n", kid));
                out_txt.push_str(&format!("public_key_b64 = \"{}\"\n", pk));
            }
            out_txt.push_str("\n");

            if let Some(path) = out {
                std::fs::write(&path, out_txt.as_bytes())
                    .with_context(|| format!("write {}", path.display()))?;
                println!("wrote {}", path.display());
            } else {
                print!("{}", out_txt);
            }
            Ok(())
        }
    }
}

#[derive(Subcommand, Debug)]
enum MfaCommand {
    /// Reset MFA enrollment (CLI only). WARNING: admin/grader will be locked until re-enrolled.
    Reset {
        #[arg(long)]
        user_id: i64,

        /// Required when security.mfa_allow_disable=false for admin/grader accounts.
        #[arg(long, default_value_t = false)]
        force: bool,
    },
}

async fn admin_rgpd(cfg: config::Config, cmd: RgpdCommand) -> Result<()> {
    let pool = db::new_pool(&cfg.db)?;
    db::run_migrations(&pool, Path::new("db/migrations"))?;
    let mut conn = db::conn(&pool)?;
    let rid = uuid::Uuid::new_v4().to_string();

    match cmd {
        RgpdCommand::ExportUser { user_id, out } => {
            rgpd_export_user(&cfg, &mut conn, &rid, user_id, &out)
        }
        RgpdCommand::PseudonymizeUser { user_id } => {
            rgpd_pseudonymize_user(&cfg, &mut conn, &rid, user_id)
        }
        RgpdCommand::DeleteUser { user_id } => rgpd_delete_user(&cfg, &mut conn, &rid, user_id),
        RgpdCommand::PurgeRetention { dry_run } => {
            rgpd_purge_retention(&cfg, &mut conn, &rid, dry_run)
        }
    }?;

    Ok(())
}

async fn admin_mfa(cfg: config::Config, cmd: MfaCommand) -> Result<()> {
    let pool = db::new_pool(&cfg.db)?;
    db::run_migrations(&pool, Path::new("db/migrations"))?;
    let mut conn = db::conn(&pool)?;
    let rid = uuid::Uuid::new_v4().to_string();

    match cmd {
        MfaCommand::Reset { user_id, force } => mfa_reset(&cfg, &mut conn, &rid, user_id, force),
    }?;

    Ok(())
}

fn mfa_reset(
    cfg: &config::Config,
    conn: &mut rusqlite::Connection,
    request_id: &str,
    user_id: i64,
    force: bool,
) -> Result<()> {
    use axum::http::StatusCode;

    crate::db::tx_durable_kind(conn, "audit", |tx| {
        let row: Option<(String, i64)> = tx
            .query_row(
                "SELECT role, mfa_enabled FROM users WHERE user_id=?1",
                params![user_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(|e| crate::error::AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_read", e.to_string()))?;

        let (role_s, _mfa_enabled) = match row {
            Some(r) => r,
            None => {
                return Err(crate::error::AppError::new(
                    StatusCode::NOT_FOUND,
                    "not_found",
                    "User not found.",
                ));
            }
        };

        let role = role_s.as_str();
        let is_privileged = role == "admin" || role == "grader";
        if is_privileged && !cfg.security.mfa_allow_disable && !force {
            return Err(crate::error::AppError::new(
                StatusCode::FORBIDDEN,
                "mfa_reset_forbidden",
                "Refused: security.mfa_allow_disable=false. Use --force for a controlled reset.",
            ));
        }

        let n_sessions = tx
            .execute("DELETE FROM sessions WHERE user_id=?1", params![user_id])
            .map_err(|e| crate::error::AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_write", e.to_string()))?;
        let n_pre = tx
            .execute("DELETE FROM pre_mfa_sessions WHERE user_id=?1", params![user_id])
            .map_err(|e| crate::error::AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_write", e.to_string()))?;

        tx.execute(
            "UPDATE users SET mfa_enabled=0, mfa_secret_enc=NULL, mfa_backup_codes_hash=NULL, mfa_enrolled_at_ms=NULL, mfa_last_used_at_ms=NULL WHERE user_id=?1",
            params![user_id],
        )
        .map_err(|e| crate::error::AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_write", e.to_string()))?;

        let audit_json = json!({
            "user_id": user_id,
            "role": role,
            "force": force,
            "deleted_sessions": n_sessions,
            "deleted_pre_mfa_sessions": n_pre,
        })
        .to_string();

        crate::audit::append_event(
            &*tx,
            None,
            request_id,
            "mfa_reset",
            Some("user"),
            Some(&user_id.to_string()),
            &audit_json,
        )
        .map(|_| ())
        .map_err(|e| crate::error::AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "audit_append", e.to_string()))
    })
    .map_err(|e| anyhow::anyhow!("admin mfa reset failed: {} ({})", e.code, e.message))?;

    Ok(())
}

fn rgpd_export_user(
    cfg: &config::Config,
    conn: &mut rusqlite::Connection,
    request_id: &str,
    user_id: i64,
    out: &Path,
) -> Result<()> {
    // Read data (no secrets) before writing audit entry.
    let now_ms = crate::util::now_ms();
    let user_row = conn.query_row(
        "SELECT user_id, username, role, created_at_ms, anonymized_at_ms, pseudonym, disabled, is_disabled              FROM users WHERE user_id = ?1",
        params![user_id],
        |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
            ))
        },
    ).optional()?;

    let Some((
        uid,
        username,
        role,
        created_at_ms,
        anonymized_at_ms,
        pseudonym,
        disabled,
        is_disabled,
    )) = user_row
    else {
        anyhow::bail!("rgpd export-user: user_id {} introuvable", user_id);
    };

    // Attempts (minimal)
    let mut attempts: Vec<serde_json::Value> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT attempt_id, exam_version_id, state, created_at_ms, started_at_ms, sealed_at_ms, sealed_reason                  FROM attempts WHERE user_id = ?1 ORDER BY created_at_ms DESC"
        )?;
        let rows = stmt.query_map(params![uid], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })?;
        for row in rows {
            let (
                attempt_id,
                exam_version_id,
                state,
                a_created,
                started_at,
                sealed_at,
                sealed_reason,
            ) = row?;
            // Grades
            let mut grades: Vec<serde_json::Value> = Vec::new();
            {
                let mut gs = conn.prepare(
                    "SELECT revision_id, score_total_milli, score_max_milli, percent_x10, computed_at_ms, algo_version                          FROM attempt_grades WHERE attempt_id = ?1 ORDER BY revision_id ASC"
                )?;
                let g_rows = gs.query_map(params![&attempt_id], |gr| {
                    Ok(json!({
                        "revision_id": gr.get::<_, i64>(0)?,
                        "score_total_milli": gr.get::<_, i64>(1)?,
                        "score_max_milli": gr.get::<_, i64>(2)?,
                        "percent_x10": gr.get::<_, i64>(3)?,
                        "computed_at_ms": gr.get::<_, i64>(4)?,
                        "algo_version": gr.get::<_, String>(5)?,
                    }))
                })?;
                for g in g_rows {
                    grades.push(g?);
                }
            }

            // Seal receipt (proof) — optional by config
            let seal_receipt = if cfg.rgpd.export_include_seal_receipts {
                conn.query_row(
                    "SELECT receipt_v, kid, payload_b64, sig_b64, created_at_ms                          FROM attempt_seal_receipts WHERE attempt_id = ?1",
                    params![&attempt_id],
                    |sr| {
                        Ok(json!({
                            "receipt_v": sr.get::<_, i64>(0)?,
                            "kid": sr.get::<_, String>(1)?,
                            "payload_b64": sr.get::<_, String>(2)?,
                            "sig_b64": sr.get::<_, String>(3)?,
                            "created_at_ms": sr.get::<_, i64>(4)?,
                        }))
                    },
                ).optional()?
            } else {
                None
            };

            // Attempt events (minimized: no payload_json, to avoid leaking secrets)
            let attempt_events = if cfg.rgpd.export_include_attempt_events {
                let mut evs: Vec<serde_json::Value> = Vec::new();
                let mut es = conn.prepare(
                    "SELECT event_id, ts_ms, kind FROM attempt_events WHERE attempt_id = ?1 ORDER BY ts_ms ASC"
                )?;
                let e_rows = es.query_map(params![&attempt_id], |er| {
                    Ok(json!({
                        "event_id": er.get::<_, String>(0)?,
                        "ts_ms": er.get::<_, i64>(1)?,
                        "kind": er.get::<_, String>(2)?,
                    }))
                })?;
                for e in e_rows {
                    evs.push(e?);
                }
                Some(serde_json::Value::Array(evs))
            } else {
                None
            };

            let mut obj = json!({
                "attempt_id": attempt_id,
                "exam_version_id": exam_version_id,
                "state": state,
                "created_at_ms": a_created,
                "started_at_ms": started_at,
                "sealed_at_ms": sealed_at,
                "sealed_reason": sealed_reason,
                "grades": grades,
            });
            if let Some(sr) = seal_receipt {
                obj["seal_receipt"] = sr;
            }
            if let Some(evs) = attempt_events {
                obj["attempt_events"] = evs;
            }
            attempts.push(obj);
        }
    }

    let export = json!({
        "meta": {
            "exported_at_ms": now_ms,
            "server_version": env!("CARGO_PKG_VERSION"),
            "request_id": request_id,
        },
        "user": {
            "user_id": uid,
            "username": username,
            "role": role,
            "created_at_ms": created_at_ms,
            "anonymized_at_ms": anonymized_at_ms,
            "pseudonym": pseudonym,
            // compat: v1 uses users.disabled; RGPD adds users.is_disabled
            "is_disabled": (disabled != 0) || (is_disabled != 0),
        },
        "attempts": attempts,
    });

    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    std::fs::write(out, serde_json::to_string_pretty(&export)?)?;

    // Durable audit entry (does not embed exported data).
    let audit_json = json!({
        "user_id": uid,
        "out": out.display().to_string(),
        "attempts": attempts.len(),
        "include_attempt_events": cfg.rgpd.export_include_attempt_events,
        "include_seal_receipts": cfg.rgpd.export_include_seal_receipts,
    })
    .to_string();

    crate::db::tx_durable_kind(conn, "audit", |tx| {
        crate::audit::append_event(
            &*tx,
            None,
            request_id,
            "rgpd_export_user",
            Some("user"),
            Some(&uid.to_string()),
            &audit_json,
        )
        .map(|_| ())
        .map_err(|e| {
            crate::error::AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "rgpd_audit",
                e.to_string(),
            )
        })
    })
    .map_err(|e| anyhow::anyhow!("rgpd export-user audit failed: {} ({})", e.code, e.message))?;

    println!("RGPD export écrit: {}", out.display());
    Ok(())
}

fn rgpd_pseudonymize_user(
    cfg: &config::Config,
    conn: &mut rusqlite::Connection,
    request_id: &str,
    user_id: i64,
) -> Result<()> {
    if !cfg.rgpd.allow_pseudonymization {
        anyhow::bail!("rgpd pseudonymize-user refusé: cfg.rgpd.allow_pseudonymization=false");
    }

    // Generate a short suffix for uniqueness.
    let mut buf = [0u8; 4];
    rand_core::OsRng.fill_bytes(&mut buf);
    let suffix = data_encoding::HEXLOWER.encode(&buf);
    let new_username = format!("anon_u{}_{}", user_id, suffix);
    let pseudonym = format!("anon_{}", suffix);
    let now_ms = crate::util::now_ms();
    let uid_s = user_id.to_string();

    crate::db::tx_durable_kind(conn, "rgpd", |tx| {
        // Ensure user exists
        let role: Option<String> = tx.query_row(
            "SELECT role FROM users WHERE user_id=?1",
            params![user_id],
            |r| r.get(0),
        ).optional().map_err(|e| crate::error::AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "rgpd_db", e.to_string()))?;

        if role.is_none() {
            return Err(crate::error::AppError::new(StatusCode::NOT_FOUND, "rgpd_user_not_found", format!("user_id {} introuvable", user_id)));
        }

        // Update identifiers + disable user (maintain compat with users.disabled).
        tx.execute(
            "UPDATE users SET username=?1, pseudonym=?2, anonymized_at_ms=?3, is_disabled=1, disabled=1 WHERE user_id=?4",
            params![new_username, pseudonym, now_ms, user_id],
        ).map_err(|e| crate::error::AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "rgpd_db", e.to_string()))?;

        // Invalidate sessions best-effort.
        let _ = tx.execute("DELETE FROM sessions WHERE user_id=?1", params![user_id]);

        let audit_json = json!({
            "user_id": user_id,
            "new_username": new_username,
            "disabled": true,
        }).to_string();

        crate::audit::append_event(&*tx, None, request_id, "rgpd_pseudonymize_user", Some("user"), Some(&uid_s), &audit_json)
            .map(|_| ())
            .map_err(|e| crate::error::AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "rgpd_audit", e.to_string()))
    }).map_err(|e| anyhow::anyhow!("rgpd pseudonymize-user failed: {} ({})", e.code, e.message))?;

    println!(
        "RGPD pseudonymisation OK: user_id={} => {}",
        user_id, new_username
    );
    Ok(())
}

fn rgpd_delete_user(
    cfg: &config::Config,
    conn: &mut rusqlite::Connection,
    request_id: &str,
    user_id: i64,
) -> Result<()> {
    if !cfg.rgpd.hard_delete_enabled {
        anyhow::bail!("rgpd delete-user refusé: cfg.rgpd.hard_delete_enabled=false (utiliser pseudonymize-user)");
    }

    let uid_s = user_id.to_string();

    crate::db::tx_durable_kind(conn, "rgpd", |tx| {
        let row: Option<(String,)> = tx
            .query_row(
                "SELECT role FROM users WHERE user_id=?1",
                params![user_id],
                |r| Ok((r.get::<_, String>(0)?,)),
            )
            .optional()
            .map_err(|e| {
                crate::error::AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "rgpd_db",
                    e.to_string(),
                )
            })?;

        let Some((role,)) = row else {
            return Err(crate::error::AppError::new(
                StatusCode::NOT_FOUND,
                "rgpd_user_not_found",
                format!("user_id {} introuvable", user_id),
            ));
        };

        if role != "student" {
            return Err(crate::error::AppError::new(
                StatusCode::FORBIDDEN,
                "rgpd_delete_forbidden",
                "hard delete autorisé seulement pour role=student (par défaut)",
            ));
        }

        // Refuse if referenced by RESTRICT entities (publisher/admin actions)
        let restrict_checks = [
            (
                "exam_versions.published_by_user_id",
                "SELECT COUNT(1) FROM exam_versions WHERE published_by_user_id=?1",
            ),
            (
                "exam_access_links.created_by_user_id",
                "SELECT COUNT(1) FROM exam_access_links WHERE created_by_user_id=?1",
            ),
            (
                "cohorts.created_by_user_id",
                "SELECT COUNT(1) FROM cohorts WHERE created_by_user_id=?1",
            ),
            (
                "regrade_runs.started_by_user_id",
                "SELECT COUNT(1) FROM regrade_runs WHERE started_by_user_id=?1",
            ),
        ];
        for (label, sql) in restrict_checks {
            let n: i64 = tx
                .query_row(sql, params![user_id], |r| r.get(0))
                .map_err(|e| {
                    crate::error::AppError::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "rgpd_db",
                        e.to_string(),
                    )
                })?;
            if n > 0 {
                return Err(crate::error::AppError::new(
                    StatusCode::CONFLICT,
                    "rgpd_delete_fk_block",
                    format!(
                        "hard delete impossible: références existantes via {}",
                        label
                    ),
                ));
            }
        }

        // Counts for audit
        let attempts_n: i64 = tx
            .query_row(
                "SELECT COUNT(1) FROM attempts WHERE user_id=?1",
                params![user_id],
                |r| r.get(0),
            )
            .map_err(|e| {
                crate::error::AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "rgpd_db",
                    e.to_string(),
                )
            })?;

        // Delete dependents that block FK
        let _ = tx.execute(
            "DELETE FROM exam_access_link_uses WHERE user_id=?1",
            params![user_id],
        );
        let _ = tx.execute(
            "DELETE FROM cohort_members WHERE user_id=?1",
            params![user_id],
        );

        // Training data (server-side) - best-effort
        let _ = tx.execute(
            "DELETE FROM training_mistakes WHERE user_id=?1",
            params![user_id],
        );
        let _ = tx.execute(
            "DELETE FROM training_sessions WHERE user_id=?1",
            params![user_id],
        );

        // Attempts (cascade removes answers/events/grades/receipts)
        let _ = tx.execute("DELETE FROM attempts WHERE user_id=?1", params![user_id]);

        // Sessions (cascade on user delete, but delete early for clarity)
        let _ = tx.execute("DELETE FROM sessions WHERE user_id=?1", params![user_id]);
        let _ = tx.execute(
            "DELETE FROM pre_mfa_sessions WHERE user_id=?1",
            params![user_id],
        );

        // Finally user
        let del_u = tx
            .execute("DELETE FROM users WHERE user_id=?1", params![user_id])
            .map_err(|e| {
                crate::error::AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "rgpd_db",
                    e.to_string(),
                )
            })?;
        if del_u != 1 {
            return Err(crate::error::AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "rgpd_delete_failed",
                "suppression user inattendue",
            ));
        }

        let audit_json = json!({
            "user_id": user_id,
            "deleted_attempts": attempts_n,
        })
        .to_string();

        crate::audit::append_event(
            &*tx,
            None,
            request_id,
            "rgpd_delete_user",
            Some("user"),
            Some(&uid_s),
            &audit_json,
        )
        .map(|_| ())
        .map_err(|e| {
            crate::error::AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "rgpd_audit",
                e.to_string(),
            )
        })
    })
    .map_err(|e| anyhow::anyhow!("rgpd delete-user failed: {} ({})", e.code, e.message))?;

    println!("RGPD hard delete OK: user_id={}", user_id);
    Ok(())
}

fn rgpd_purge_retention(
    cfg: &config::Config,
    conn: &mut rusqlite::Connection,
    request_id: &str,
    dry_run: bool,
) -> Result<()> {
    let now_ms = crate::util::now_ms();
    let cutoff_ms: i64 = now_ms - (cfg.rgpd.retention_attempts_days as i64) * 24 * 60 * 60 * 1000;

    let state_filter = if cfg.rgpd.purge_only_sealed_attempts {
        "AND state IN ('SEALED','AUTO_SEALED')"
    } else {
        ""
    };

    crate::db::tx_durable_kind(conn, "rgpd", |tx| {
        let sql_count = format!(
            "SELECT COUNT(1) FROM attempts WHERE COALESCE(sealed_at_ms, created_at_ms) < ?1 {}",
            state_filter
        );
        let to_del: i64 = tx
            .query_row(&sql_count, params![cutoff_ms], |r| r.get(0))
            .map_err(|e| {
                crate::error::AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "rgpd_db",
                    e.to_string(),
                )
            })?;

        let mut deleted_attempts: i64 = 0;
        if !dry_run {
            let sql_del = format!(
                "DELETE FROM attempts WHERE COALESCE(sealed_at_ms, created_at_ms) < ?1 {}",
                state_filter
            );
            deleted_attempts = tx.execute(&sql_del, params![cutoff_ms]).map_err(|e| {
                crate::error::AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "rgpd_db",
                    e.to_string(),
                )
            })? as i64;
        }

        // v1: audit_log is append-only chained; deleting rows would break chain verification.
        let deleted_audit_rows: i64 = 0;

        let audit_json = json!({
            "dry_run": dry_run,
            "cutoff_ms": cutoff_ms,
            "retention_attempts_days": cfg.rgpd.retention_attempts_days,
            "purge_only_sealed_attempts": cfg.rgpd.purge_only_sealed_attempts,
            "would_delete_attempts": to_del,
            "deleted_attempts": deleted_attempts,
            "retention_audit_days": cfg.rgpd.retention_audit_days,
            "deleted_audit_rows": deleted_audit_rows,
        })
        .to_string();

        crate::audit::append_event(
            &*tx,
            None,
            request_id,
            "rgpd_purge_retention",
            Some("ops"),
            None,
            &audit_json,
        )
        .map(|_| ())
        .map_err(|e| {
            crate::error::AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "rgpd_audit",
                e.to_string(),
            )
        })
    })
    .map_err(|e| anyhow::anyhow!("rgpd purge-retention failed: {} ({})", e.code, e.message))?;

    if dry_run {
        println!(
            "RGPD purge-retention (dry-run) OK: cutoff_ms={} (attempts only)",
            cutoff_ms
        );
    } else {
        println!(
            "RGPD purge-retention OK: cutoff_ms={} (attempts only)",
            cutoff_ms
        );
    }
    Ok(())
}

async fn admin_freeze(cfg: config::Config, cmd: FreezeCommand) -> Result<()> {
    use std::fs::{self, OpenOptions};
    use std::io::Write;

    let path = cfg.server.freeze_file_path.clone();
    let rid = uuid::Uuid::new_v4().to_string();
    let pool = db::new_pool(&cfg.db)?;
    let mut conn = db::conn(&pool)?;

    match cmd {
        FreezeCommand::On => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).ok();
            }
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut f) => {
                    let payload =
                        serde_json::json!({"ts_ms": crate::util::now_ms(), "request_id": rid})
                            .to_string();
                    let _ = f.write_all(payload.as_bytes());
                    let _ = f.sync_all();
                }
                Err(e) => {
                    tracing::warn!("freeze on: cannot create {}: {}", path.display(), e);
                }
            }

            let _ = crate::audit::append_event(
                &mut *conn,
                None,
                &rid,
                "freeze_on",
                Some("ops"),
                None,
                &serde_json::json!({"path": path.display().to_string()}).to_string(),
            )?;
            println!("freeze: ON ({})", path.display());
        }
        FreezeCommand::Off => {
            let _ = fs::remove_file(&path);
            let _ = crate::audit::append_event(
                &mut *conn,
                None,
                &rid,
                "freeze_off",
                Some("ops"),
                None,
                &serde_json::json!({"path": path.display().to_string()}).to_string(),
            )?;
            println!("freeze: OFF ({})", path.display());
        }
        FreezeCommand::Status => {
            let on = path.exists();
            let _ = crate::audit::append_event(
                &mut *conn,
                None,
                &rid,
                "freeze_status",
                Some("ops"),
                None,
                &serde_json::json!({"path": path.display().to_string(), "on": on}).to_string(),
            )?;
            println!(
                "freeze: {} ({})",
                if on { "ON" } else { "OFF" },
                path.display()
            );
        }
    }
    Ok(())
}

async fn admin_backup(cfg: config::Config, out: &std::path::Path, force: bool) -> Result<()> {
    use anyhow::bail;
    use std::fs;

    let pool = db::new_pool(&cfg.db)?;
    let mut conn = db::conn(&pool)?;

    // Refuse if active attempts exist (unless forced)
    let active: i64 = conn.query_row(
        "SELECT COUNT(*) FROM attempts WHERE state IN ('PREOPEN','ACTIVE','LOCKDOWN')",
        [],
        |r| r.get(0),
    )?;
    if active > 0 && !force {
        bail!(
            "refuse backup: {} active attempts (use --force to override)",
            active
        );
    }

    let out_tmp = std::path::PathBuf::from(format!("{}.tmp", out.display()));
    let out_sha = std::path::PathBuf::from(format!("{}.sha256", out.display()));

    // Retry on SQLITE_BUSY / checkpoint contention.
    let mut backoff_ms = 50u64;
    let mut ok = false;
    for attempt in 1..=10 {
        let res: rusqlite::Result<()> = (|| {
            conn.execute_batch("PRAGMA wal_checkpoint(FULL);")?;

            // VACUUM INTO cannot use bound parameters reliably; escape path.
            let p = out_tmp.to_string_lossy().replace('\'', "''");
            let sql = format!("VACUUM INTO '{}';", p);
            conn.execute_batch(&sql)?;
            Ok(())
        })();

        match res {
            Ok(()) => {
                ok = true;
                break;
            }
            Err(e) => {
                let msg = e.to_string();
                if msg.contains("SQLITE_BUSY") || msg.contains("database is locked") {
                    tracing::warn!("backup: SQLITE_BUSY (attempt {}/10), retrying...", attempt);
                    std::thread::sleep(std::time::Duration::from_millis(backoff_ms));
                    backoff_ms = std::cmp::min(500, backoff_ms.saturating_mul(2));
                    continue;
                }
                return Err(anyhow::anyhow!(e));
            }
        }
    }

    if !ok {
        anyhow::bail!("backup: failed after retries (SQLITE_BUSY)");
    }

    // Atomic-ish replace: on Windows, rename won't replace existing.
    if out.exists() {
        let _ = fs::remove_file(out);
    }
    fs::rename(&out_tmp, out)?;

    // sha256
    let bytes = fs::read(out)?;
    let hex = crate::crypto::sha256_hex(&bytes);
    fs::write(
        &out_sha,
        format!("{}  {}\n", hex, out.file_name().unwrap().to_string_lossy()),
    )?;

    let rid = uuid::Uuid::new_v4().to_string();
    let _ = crate::audit::append_event(
        &mut *conn,
        None,
        &rid,
        "backup_primary",
        Some("ops"),
        None,
        &serde_json::json!({"out": out.display().to_string(), "sha256": hex, "forced": force})
            .to_string(),
    )?;

    println!(
        "backup: OK {} (sha256 -> {})",
        out.display(),
        out_sha.display()
    );
    Ok(())
}

async fn admin_verify_db(
    cfg: config::Config,
    db_override: Option<&std::path::Path>,
    sha256_file: Option<&std::path::Path>,
) -> Result<()> {
    use anyhow::{bail, Context};
    use rusqlite::{Connection, OptionalExtension};

    let db_path = db_override.unwrap_or(&cfg.db.path);
    if !db_path.exists() {
        bail!("verify-db: missing db {}", db_path.display());
    }

    // Optional checksum verification (backup integrity).
    if let Some(sha_path) = sha256_file {
        let raw = std::fs::read_to_string(sha_path).context("read sha256 file")?;
        let want = raw.split_whitespace().next().unwrap_or("").to_string();
        if want.len() != 64 {
            bail!("verify-db: invalid sha256 file format");
        }
        let bytes = std::fs::read(db_path).context("read db for sha256")?;
        let got = crate::crypto::sha256_hex(&bytes);
        if got != want {
            bail!("verify-db: checksum mismatch (got {}, want {})", got, want);
        }
    }

    let mut conn = Connection::open(db_path).context("open db")?;
    // Ensure the same durability PRAGMAs are applied for verification.
    crate::db::init_conn_for_tools(&mut conn, &cfg.db).context("init pragmas")?;

    // Tables critical
    let _: i64 = conn
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .context("users table")?;
    let _: i64 = conn
        .query_row("SELECT COUNT(*) FROM exams", [], |r| r.get(0))
        .context("exams table")?;
    let _: i64 = conn
        .query_row("SELECT COUNT(*) FROM attempts", [], |r| r.get(0))
        .context("attempts table")?;
    let _: i64 = conn
        .query_row("SELECT COUNT(*) FROM audit_log", [], |r| r.get(0))
        .context("audit_log table")?;

    // Audit chain head readable
    let head: Option<String> = conn
        .query_row(
            "SELECT head_hash FROM audit_chain_state WHERE id=1",
            [],
            |r| r.get(0),
        )
        .optional()
        .context("audit_chain_state")?;
    if head.is_none() {
        bail!("verify-db: missing audit_chain_state head_hash");
    }

    println!("verify-db: OK (db={})", db_path.display());
    Ok(())
}

// ========================
// Alerting Metrics Watcher
// ========================

async fn start_metrics_watcher(state: state::AppState, config: alerting::AlertConfig) {
    if !config.enabled {
        info!("Alert metrics watcher disabled");
        return;
    }

    info!("Starting alert metrics watcher");
    let mut interval = tokio::time::interval(Duration::from_secs(30));

    loop {
        interval.tick().await;
        check_alert_thresholds(&state, &config).await;
    }
}

async fn check_alert_thresholds(state: &state::AppState, config: &alerting::AlertConfig) {
    // Check active attempts
    if let Ok(conn) = db::conn(&state.db) {
        match conn.query_row::<i64, _, _>(
            "SELECT COUNT(*) FROM attempts WHERE state IN ('preopen', 'ready', 'in_progress')",
            [],
            |row| row.get(0),
        ) {
            Ok(count) => {
                if count > config.thresholds.active_attempts_max {
                    let _ = alerting::send_alert(
                        alerting::AlertType::Overload {
                            active_attempts: count,
                            max: config.thresholds.active_attempts_max,
                        },
                        config,
                    )
                    .await;
                }
            }
            Err(e) => {
                warn!("Failed to check active attempts: {}", e);
            }
        }
    }

    // Check disk usage (if available)
    if let Ok(disk_usage) = check_disk_usage(&state.cfg.db.path) {
        if disk_usage > config.thresholds.disk_usage_percent {
            let _ = alerting::send_alert(
                alerting::AlertType::DiskSpaceLow {
                    usage_percent: disk_usage,
                    threshold: config.thresholds.disk_usage_percent,
                },
                config,
            )
            .await;
        }
    }

    // Note: Error rate and latency checks would require integration with metrics module
    // Memory usage check would require system metrics
}

#[cfg(target_os = "linux")]
fn check_disk_usage(db_path: &std::path::Path) -> Result<f64> {
    let stat = nix::sys::statvfs::statvfs(db_path)?;
    let total = stat.blocks() * stat.fragment_size();
    let free = stat.blocks_free() * stat.fragment_size();
    let used = total - free;
    Ok((used as f64 / total as f64) * 100.0)
}

#[cfg(not(target_os = "linux"))]
fn check_disk_usage(_db_path: &std::path::Path) -> Result<f64> {
    // Fallback: return a low value to avoid false positives
    Ok(0.0)
}
