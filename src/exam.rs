#![allow(dead_code)]

use crate::error::AppError;
use crate::exam_state::{require_state, AttemptState};
use crate::models::*;
use crate::state::AppState;
use crate::util::{b64_std_decode, b64_std_encode, b64url_encode, now_ms};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use rand_core::{OsRng, RngCore};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

fn status_locked() -> StatusCode {
    StatusCode::from_u16(423).expect("valid status code")
}

pub fn router() -> axum::Router<crate::state::AppState> {
    use axum::routing::{get, post};

    axum::Router::new()
        .route("/public/exams", get(get_public_exams))
        .route("/public/keys", get(get_public_keys))
        .route("/packs/:attempt_id", get(get_pack))
        .route("/exam/:exam_version_id/preopen", post(post_preopen))
        .route("/exam/:exam_version_id/ready", post(post_ready))
        .route("/exam/:exam_version_id/status", get(get_status))
        .route("/exam/:exam_version_id/resume", post(post_resume))
        .route(
            "/exam/:exam_version_id/unlock_window",
            post(post_unlock_window),
        )
        .route("/exam/:exam_version_id/item", get(get_exam_item))
        .route("/exam/:exam_version_id/heartbeat", post(post_heartbeat))
        .route("/exam/:exam_version_id/autosave", post(post_autosave))
        .route("/exam/:exam_version_id/event", post(post_event))
        // TODO: Fix post_seal handler compilation issue
        // .route("/exam/:exam_version_id/seal", post(post_seal))
        .route("/exam/:exam_version_id/ws", get(ws_upgrade))
}

pub async fn get_public_keys(
    State(state): State<crate::state::AppState>,
) -> Result<Json<PublicKeysResponse>, AppError> {
    let mut ring: Vec<Ed25519PublicKeyEntry> = state
        .verifying_keyring
        .iter()
        .map(
            |(kid, vk): (&String, &ed25519_dalek::VerifyingKey)| Ed25519PublicKeyEntry {
                kid: kid.clone(),
                public_key_b64: b64_std_encode(vk.as_bytes()),
            },
        )
        .collect();
    ring.sort_by(|a, b| a.kid.cmp(&b.kid));

    Ok(Json(PublicKeysResponse {
        ed25519_kid: state.cfg.security.ed25519_kid.clone(),
        ed25519_public_key_b64: b64_std_encode(state.verifying_key.as_bytes()),
        ed25519_keyring: Some(ring),
    }))
}

pub async fn get_public_exams(
    State(state): State<crate::state::AppState>,
) -> Result<Json<Vec<ExamVersionSummary>>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let mut stmt = conn
        .prepare(
            r#"SELECT ev.exam_version_id, ev.title, ev.state, ev.duration_ms, ev.incident_mode, ev.score_visible_to_student,
                      (SELECT COUNT(1) FROM questions q WHERE q.exam_version_id = ev.exam_version_id) AS qcount
               FROM exam_versions ev
               ORDER BY ev.created_at_ms DESC"#,
        )
        .map_err(internal_err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(ExamVersionSummary {
                exam_version_id: r.get(0)?,
                title: r.get(1)?,
                state: r.get(2)?,
                duration_ms: r.get(3)?,
                incident_mode: r.get::<_, i64>(4)? != 0,
                question_count: r.get(6)?,
            })
        })
        .map_err(internal_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(internal_err)?);
    }
    Ok(Json(out))
}

#[derive(serde::Deserialize)]
pub struct StatusQuery {
    pub attempt_id: String,
}

pub async fn get_status(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Query(q): Query<StatusQuery>,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
) -> Result<Json<StatusResponse>, AppError> {
    let ctx = require_student_ctx(ctx_opt)?;
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let row = conn
        .query_row(
            r#"SELECT attempt_id, state, started_at_ms, sealed_at_ms, sealed_reason, max_progress, last_server_ack_seq, violations
               FROM attempts
               WHERE attempt_id=?1 AND exam_version_id=?2 AND user_id=?3"#,
            params![q.attempt_id, exam_version_id, ctx.user_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;

    let (
        attempt_id,
        state_s,
        started_at_ms,
        sealed_at_ms,
        sealed_reason,
        max_progress,
        last_server_ack_seq,
        violations,
    ) =
        row.ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found."))?;

    let now = now_ms();
    let duration_ms = exam_duration_ms(&mut conn, &exam_version_id).map_err(internal_err)?;
    let remaining_ms = match started_at_ms {
        Some(started) => {
            let elapsed = now.saturating_sub(started);
            let rem = duration_ms.saturating_sub(elapsed);
            rem
        }
        None => duration_ms,
    };

    Ok(Json(StatusResponse {
        attempt_id,
        state: state_s,
        server_now_ms: now,
        started_at_ms,
        duration_ms,
        remaining_ms,
        max_progress,
        last_server_ack_seq,
        violations,
        sealed_at_ms,
        sealed_reason,
    }))
}

pub async fn get_pack(
    State(state): State<crate::state::AppState>,
    Path(attempt_id): Path<String>,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
) -> Result<Response, AppError> {
    let ctx = require_student_ctx(ctx_opt)?;
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let row = conn
        .query_row(
            "SELECT pack_path FROM attempts WHERE attempt_id=?1 AND user_id=?2",
            params![attempt_id, ctx.user_id],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()
        .map_err(internal_err)?;

    let pack_path = row
        .flatten()
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Pack not found."))?;

    let bytes = fs::read(&pack_path).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Cannot read pack file.",
        )
    })?;

    Ok((
        StatusCode::OK,
        [
            ("content-type", "application/octet-stream"),
            ("cache-control", "private, max-age=0"),
            ("pragma", "no-cache"),
        ],
        bytes,
    )
        .into_response())
}

pub async fn post_preopen(
    State(state): State<crate::state::AppState>,
    headers: axum::http::HeaderMap,
    Path(exam_version_id): Path<String>,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
) -> Result<Json<PreopenResponse>, AppError> {
    let ctx = require_student_ctx(ctx_opt)?;
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Gate: exam must be ARMED or RUNNING (PREOPEN blocks; CLOSED blocks)
    let (_state_s, _incident_mode, duration_ms, score_visible_to_student) =
        exam_gate_for_preopen(&mut conn, &exam_version_id)?;

    let existing = conn
        .query_row(
            r#"SELECT attempt_id, pack_path, attempt_seed_b64, question_order_json, choice_order_json
               FROM attempts
               WHERE exam_version_id=?1 AND user_id=?2 AND state IN ('PREOPEN','ACTIVE','LOCKDOWN')
               LIMIT 1"#,
            params![exam_version_id, ctx.user_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;

    let (attempt_id, pack_path_opt, seed_b64, q_order_json, choice_order_json) = if let Some(v) =
        existing
    {
        v
    } else {
        let attempt_id = format!("att_{}", Uuid::new_v4());
        let attempt_seed = generate_seed_b64();
        let (q_order_json, choice_order_json) = build_attempt_orders(
            &mut conn,
            &exam_version_id,
            &attempt_seed,
            state.cfg.exam.randomize_questions_default,
            state.cfg.exam.max_run_per_tag,
            state.cfg.exam.intelligent_spacing,
            state.cfg.exam.min_tag_spacing,
        )?;
        conn.execute(
            r#"INSERT INTO attempts(attempt_id, exam_version_id, user_id, state, created_at_ms, attempt_seed_b64, question_order_json, choice_order_json)
               VALUES(?1,?2,?3,'PREOPEN',?4,?5,?6,?7)"#,
            params![attempt_id, exam_version_id, ctx.user_id, now_ms(), attempt_seed, q_order_json, choice_order_json],
        )
        .map_err(internal_err)?;
        (
            attempt_id,
            None,
            attempt_seed,
            q_order_json,
            choice_order_json,
        )
    };

    // Ensure pack exists
    let pack_path = if let Some(p) = pack_path_opt {
        p
    } else {
        let pack_path = state
            .cfg
            .data_dir()
            .join("packs")
            .join(format!("{}.expk", attempt_id))
            .to_string_lossy()
            .to_string();
        // build pack
        let seed_bytes = decode_seed_b64(&seed_b64)?;
        let pack_sha_b64 = crate::pack::build_attempt_pack(
            &state,
            &exam_version_id,
            &attempt_id,
            &seed_bytes,
            &q_order_json,
            &choice_order_json,
            &PathBuf::from(&pack_path),
        )?;
        conn.execute(
            "UPDATE attempts SET pack_path=?1, pack_sha256_b64=?2 WHERE attempt_id=?3",
            params![pack_path, pack_sha_b64, attempt_id],
        )
        .map_err(internal_err)?;
        pack_path
    };

    let _ = pack_path; // stored

    if let Some(link_id) = crate::access_links::consume_if_present(
        &state,
        &mut conn,
        &headers,
        &exam_version_id,
        crate::access_links::Audience::Student,
        ctx.user_id,
    )? {
        tracing::info!(%link_id, exam_version_id = %exam_version_id, user_id = %ctx.user_id, "exam access link consumed (student)");
    }

    Ok(Json(PreopenResponse {
        exam_version_id,
        attempt_id: attempt_id.clone(),
        pack_url: format!("/packs/{}", attempt_id),
        window_size: state.cfg.exam.window_size,
        duration_ms,
        score_visible_to_student,
    }))
}

pub async fn post_ready(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
    Json(body): Json<ReadyRequest>,
) -> Result<Json<ReadyResponse>, AppError> {
    let ctx = require_student_ctx(ctx_opt)?;
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Gate: exam must be RUNNING and not in incident mode.
    let (_ev_state, incident_mode, duration_ms, _score_visible_to_student) =
        exam_gate_for_ready(&mut conn, &exam_version_id)?;
    if incident_mode {
        return Err(AppError::new(
            status_locked(),
            "incident_mode",
            "Exam is temporarily locked.",
        )
        .with_retry_after_ms(5000));
    }

    let row = conn
        .query_row(
            r#"SELECT attempt_id, state, started_at_ms, max_progress, writer_token, heartbeat_secret_b64, last_server_ack_seq, last_seen_ms
               FROM attempts WHERE attempt_id=?1 AND exam_version_id=?2 AND user_id=?3"#,
            params![body.attempt_id, exam_version_id, ctx.user_id],
            |r| Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, Option<i64>>(7)?,
            )),
        )
        .optional()
        .map_err(internal_err)?;

    let (
        attempt_id,
        astate,
        started_at_opt,
        max_progress,
        writer_token_db,
        hb_secret_db,
        _last_ack_seq,
        last_seen_ms_db,
    ) =
        row.ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found."))?;
    let current_state = AttemptState::parse(&astate).ok_or_else(|| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "bad_state",
            format!("Invalid attempt state in DB: {}", astate),
        )
    })?;
    if current_state == AttemptState::Sealed {
        return Err(AppError::new(
            status_locked(),
            "sealed",
            "Attempt already sealed.",
        ));
    }
    // READY is allowed only on PREOPEN -> ACTIVE, and is idempotent when already ACTIVE.
    require_state(
        current_state,
        &[AttemptState::Preopen, AttemptState::Active],
    )?;

    // CDC: server-driven runtime config for client (heartbeat/offline budgets).
    // Step16: this is a pure config+contract exposure (no behavior change by default).
    let client_runtime = crate::models::ClientRuntimeConfig {
        heartbeat_interval_ms: state.cfg.cdc.runtime.heartbeat_interval_ms,
        offline_grace_ms: state.cfg.cdc.runtime.offline_grace_ms,
        max_request_body_bytes: state
            .cfg
            .cdc
            .runtime
            .max_request_body_bytes
            .unwrap_or(state.cfg.server.request_body_max_bytes as u64),
        environment: state.cfg.cdc.environment.clone(),
    };

    if current_state == AttemptState::Active {
        let now = now_ms();
        let server_time_offset_ms = now - body.client_now_ms;

        let writer_token = writer_token_db
            .clone()
            .unwrap_or_else(generate_writer_token);
        let heartbeat_secret_b64 = hb_secret_db
            .clone()
            .unwrap_or_else(generate_heartbeat_secret_b64);

        // Backfill legacy rows without restarting chrono.
        if writer_token_db.is_none()
            || hb_secret_db.is_none()
            || started_at_opt.is_none()
            || last_seen_ms_db.is_none()
        {
            conn.execute(
                r#"UPDATE attempts
               SET writer_token=COALESCE(writer_token, ?1),
                   heartbeat_secret_b64=COALESCE(heartbeat_secret_b64, ?2),
                   started_at_ms=COALESCE(started_at_ms, ?3),
                   last_seen_ms=COALESCE(last_seen_ms, ?4),
                   last_heartbeat_at_ms=COALESCE(last_heartbeat_at_ms, ?4)
               WHERE attempt_id=?5"#,
                params![
                    writer_token,
                    heartbeat_secret_b64,
                    started_at_opt.unwrap_or(now),
                    now,
                    attempt_id
                ],
            )
            .map_err(internal_err)?;
        }

        let started_at_ms = started_at_opt.unwrap_or(now);
        let unlock = make_unlock_token(&state, &exam_version_id, &attempt_id, 0, max_progress)?;
        return Ok(Json(ReadyResponse {
            attempt_id,
            writer_token,
            heartbeat_secret_b64,
            server_now_ms: now,
            started_at_ms,
            duration_ms,
            server_time_offset_ms,
            window_size: state.cfg.exam.window_size,
            max_progress,
            initial_unlock_token: unlock,
            public_keys: PublicKeysResponse {
                ed25519_kid: state.cfg.security.ed25519_kid.clone(),
                ed25519_public_key_b64: b64_std_encode(state.verifying_key.as_bytes()),
                ed25519_keyring: Some({
                    let mut ring: Vec<Ed25519PublicKeyEntry> = state
                        .verifying_keyring
                        .iter()
                        .map(|(kid, vk): (&String, &ed25519_dalek::VerifyingKey)| {
                            Ed25519PublicKeyEntry {
                                kid: kid.clone(),
                                public_key_b64: b64_std_encode(vk.as_bytes()),
                            }
                        })
                        .collect();
                    ring.sort_by(|a, b| a.kid.cmp(&b.kid));
                    ring
                }),
            },
            client_runtime: Some(client_runtime.clone()),
        }));
    }

    let now = now_ms();
    let server_time_offset_ms = now - body.client_now_ms;
    let started_at_ms = started_at_opt.unwrap_or(now);

    // writer_token (single-writer)
    let writer_token = generate_writer_token();

    // heartbeat secret (RAM-only client)
    let heartbeat_secret_b64 = generate_heartbeat_secret_b64();

    // Unlock initial window if never unlocked
    let mut new_max_progress = max_progress;
    // Ensure the first window is fully available at READY (progressive unlock starts from window 0).
    let qcount = question_count(&mut conn, &exam_version_id).map_err(internal_err)? as i64;
    let initial = (state.cfg.exam.window_size as i64) - 1;
    let initial_max = std::cmp::min(initial, qcount.saturating_sub(1));
    if new_max_progress < initial_max {
        new_max_progress = initial_max;
    }

    // Find active run_id (exam session) if any.
    let run_id_opt: Option<String> = conn
        .query_row(
            "SELECT run_id FROM exam_runs WHERE exam_version_id=?1 AND closed_at_ms IS NULL ORDER BY started_at_ms DESC LIMIT 1",
            params![exam_version_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal_err)?;

    // Update attempt
    conn.execute(
        r#"UPDATE attempts
           SET state='ACTIVE',
               started_at_ms=COALESCE(started_at_ms, ?1),
               writer_token=?2,
               writer_token_issued_at_ms=?3,
               last_heartbeat_at_ms=?3,
               last_seen_ms=?3,
               heartbeat_secret_b64=?6,
               max_progress=?4,
               run_id=COALESCE(run_id, ?7)
           WHERE attempt_id=?5"#,
        params![
            started_at_ms,
            writer_token,
            now,
            new_max_progress,
            attempt_id,
            heartbeat_secret_b64,
            run_id_opt
        ],
    )
    .map_err(internal_err)?;

    // Build initial unlock token for window 0
    let unlock = make_unlock_token(&state, &exam_version_id, &attempt_id, 0, new_max_progress)?;

    // Audit
    let request_id = crate::middleware::request_id::get_current_request_id()
        .unwrap_or_else(|| "req_unknown".to_string());
    crate::audit::append_event(
        &mut conn,
        Some(&ctx),
        &request_id,
        "attempt.ready",
        Some("attempt"),
        Some(&attempt_id),
        &json!({"exam_version_id": exam_version_id, "max_progress": new_max_progress}).to_string(),
    )
    .map_err(internal_err)?;

    Ok(Json(ReadyResponse {
        attempt_id,
        writer_token,
        heartbeat_secret_b64,
        server_now_ms: now,
        started_at_ms,
        duration_ms,
        server_time_offset_ms,
        window_size: state.cfg.exam.window_size,
        max_progress: new_max_progress,
        initial_unlock_token: unlock,
        public_keys: PublicKeysResponse {
            ed25519_kid: state.cfg.security.ed25519_kid.clone(),
            ed25519_public_key_b64: b64_std_encode(state.verifying_key.as_bytes()),
            ed25519_keyring: Some({
                let mut ring: Vec<Ed25519PublicKeyEntry> = state
                    .verifying_keyring
                    .iter()
                    .map(|(kid, vk): (&String, &ed25519_dalek::VerifyingKey)| {
                        Ed25519PublicKeyEntry {
                            kid: kid.clone(),
                            public_key_b64: b64_std_encode(vk.as_bytes()),
                        }
                    })
                    .collect();
                ring.sort_by(|a, b| a.kid.cmp(&b.kid));
                ring
            }),
        },
        client_runtime: Some(client_runtime.clone()),
    }))
}

#[derive(serde::Deserialize)]
struct ResumeRequest {
    attempt_id: String,
}

#[derive(serde::Serialize)]
struct ResumeResponse {
    ok: bool,
    state: String,
    server_now_ms: i64,
    max_progress: i64,
}

async fn post_resume(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    _headers: HeaderMap,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
    Json(body): Json<ResumeRequest>,
) -> Result<Json<ResumeResponse>, AppError> {
    let ctx = require_student_ctx(ctx_opt)?;
    let now = crate::util::now_ms();

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let row: Option<(String, i64, Option<String>, Option<i64>)> = conn
        .query_row(
            "SELECT state, max_progress, lockdown_reason, lockdown_at_ms
             FROM attempts
             WHERE attempt_id=?1 AND exam_version_id=?2 AND user_id=?3",
            rusqlite::params![body.attempt_id, exam_version_id, ctx.user_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(internal_err)?;

    let (st, max_progress, reason, at_ms) = row.ok_or_else(|| {
        AppError::new(
            StatusCode::NOT_FOUND,
            "attempt_not_found",
            "Attempt not found.",
        )
    })?;

    if st == "LOCKDOWN" {
        return Err(locked_down_error(
            &body.attempt_id,
            reason.as_deref().unwrap_or("unknown"),
            at_ms.unwrap_or(0),
        ));
    }

    Ok(Json(ResumeResponse {
        ok: true,
        state: st,
        server_now_ms: now,
        max_progress,
    }))
}
pub async fn post_unlock_window(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    headers: HeaderMap,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
    Json(body): Json<UnlockWindowRequest>,
) -> Result<Json<UnlockWindowResponse>, AppError> {
    use axum::http::StatusCode;
    use rusqlite::{params, OptionalExtension};

    let ctx = require_student_ctx(ctx_opt)?;
    let writer = require_writer_token(&headers)?;
    let req_id = require_request_id(&headers)?;

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let now = crate::util::now_ms();

    enforce_liveness_or_lockdown(&mut conn, &body.attempt_id, now, &state, true)?;

    let path = format!("/exam/{}/unlock_window", exam_version_id);

    let (_status, resp, _idem) = crate::http::idempotency::mutate_idempotent::<UnlockWindowResponse>(
        &mut conn,
        &body.attempt_id,
        &req_id,
        "POST",
        &path,
        "/exam/unlock_window",
        "unlock",
        now,
        |tx| {
            let row_opt: Option<(String, String, i64, i64, i64, i64, String, Option<String>)> = tx
                .query_row(
                    "SELECT state, exam_version_id, user_id, max_progress_idx, current_idx, window_n, attempt_seed_b64, writer_token
                     FROM attempts WHERE attempt_id=?1",
                    params![&body.attempt_id],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, i64>(2)?,
                            r.get::<_, i64>(3)?,
                            r.get::<_, i64>(4)?,
                            r.get::<_, i64>(5)?,
                            r.get::<_, String>(6)?,
                            r.get::<_, Option<String>>(7)?,
                        ))
                    },
                )
                .optional()
                .map_err(internal_err)?;
            let (
                state_s,
                ev_id,
                user_id,
                max_progress_idx0,
                _current_idx0,
                window_n0,
                seed_b64,
                writer_db,
            ) = row_opt.ok_or_else(|| {
                AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found.")
            })?;

            if ev_id != exam_version_id {
                return Err(AppError::new(
                    StatusCode::FORBIDDEN,
                    "forbidden",
                    "Attempt does not belong to this exam.",
                ));
            }
            if user_id != ctx.user_id as i64 {
                return Err(AppError::new(
                    StatusCode::FORBIDDEN,
                    "forbidden",
                    "Attempt does not belong to this user.",
                ));
            }

            if writer_db.as_deref() != Some(&writer) {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "writer_conflict",
                    "Single-writer token invalid.",
                ));
            }

            maybe_flush_heartbeat_ram_best_effort(tx, &body.attempt_id, &state, now);

            let st = crate::exam_state::AttemptState::parse(&state_s).ok_or_else(|| {
                AppError::new(
                    StatusCode::CONFLICT,
                    "state_conflict",
                    "Invalid attempt state.",
                )
            })?;
            if st == crate::exam_state::AttemptState::Sealed {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "state_conflict",
                    "Attempt is sealed.",
                ));
            }
            if st == crate::exam_state::AttemptState::Lockdown {
                let reason: String = tx
                    .query_row(
                        "SELECT COALESCE(lockdown_reason,'unknown') FROM attempts WHERE attempt_id=?1",
                        params![&body.attempt_id],
                        |r| r.get(0),
                    )
                    .unwrap_or_else(|_| "unknown".to_string());
                let at_ms: i64 = tx
                    .query_row(
                        "SELECT COALESCE(lockdown_at_ms,0) FROM attempts WHERE attempt_id=?1",
                        params![&body.attempt_id],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                return Err(locked_down_error(&body.attempt_id, &reason, at_ms));
            }

            let total_questions: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM questions WHERE exam_version_id=?1",
                    params![&exam_version_id],
                    |r| r.get(0),
                )
                .map_err(internal_err)?;

            if body.want_idx < 0 || body.want_idx >= total_questions {
                return Err(AppError::new(
                    StatusCode::BAD_REQUEST,
                    "bad_request",
                    "want_idx out of range.",
                ));
            }

            if body.want_idx > max_progress_idx0 + 1 {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "state_conflict",
                    "Skip not allowed.",
                ));
            }

            let mut window_n = window_n0;
            if window_n <= 0 {
                window_n = state.cfg.exam.window_size as i64;
            }

            let current_idx = body.want_idx;
            let max_progress_idx = std::cmp::max(max_progress_idx0, current_idx);

            let unlocked_to_idx = max_progress_idx;
            let unlocked_from_idx = std::cmp::max(0, unlocked_to_idx - (window_n - 1));

            tx.execute(
                "UPDATE attempts
                 SET current_idx=?1, max_progress_idx=?2, window_n=?3, unlocked_from_idx=?4, unlocked_to_idx=?5
                 WHERE attempt_id=?6",
                params![
                    current_idx,
                    max_progress_idx,
                    window_n,
                    unlocked_from_idx,
                    unlocked_to_idx,
                    &body.attempt_id
                ],
            )
            .map_err(internal_err)?;

            let grant_id = uuid::Uuid::new_v4().to_string();
            let data = serde_json::json!({
                "want_idx": current_idx,
                "from": unlocked_from_idx,
                "to": unlocked_to_idx,
                "grant_id": grant_id
            })
            .to_string();

            let _ = crate::audit::append_event(
                tx,
                Some(&ctx),
                &req_id,
                "unlock_window_granted",
                Some("attempt"),
                Some(&body.attempt_id),
                &data,
            )
            .map_err(internal_err)?;

            // Derive per-item keys for the allowed window. Never more than N.
            let seed = crate::util::b64_std_decode(&seed_b64).map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Seed decode failed.",
                )
            })?;
            if seed.len() != 32 {
                return Err(AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Bad seed size.",
                ));
            }
            let mut seed32 = [0u8; 32];
            seed32.copy_from_slice(&seed[..32]);
            let exam_version_key =
                crate::crypto::derive_exam_version_key(&state.root_secret, &exam_version_id)
                    .map_err(|_| {
                        AppError::new(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "internal",
                            "Key derive failed.",
                        )
                    })?;
            let attempt_key =
                crate::crypto::derive_attempt_key(&exam_version_key, &body.attempt_id, &seed32)
                    .map_err(|_| {
                        AppError::new(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "internal",
                            "Key derive failed.",
                        )
                    })?;

            let mut items = Vec::new();
            for idx in unlocked_from_idx..=unlocked_to_idx {
                let wk = crate::crypto::derive_window_key(&attempt_key, idx).map_err(|_| {
                    AppError::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "internal",
                        "Key derive failed.",
                    )
                })?;
                items.push(UnlockGrantItem {
                    idx,
                    key_material_b64: crate::util::b64_std_encode(&wk),
                });
            }

            Ok((
                200,
                UnlockWindowResponse {
                    attempt_id: body.attempt_id.clone(),
                    current_idx,
                    max_progress_idx,
                    window: WindowRange {
                        from_idx: unlocked_from_idx,
                        to_idx: unlocked_to_idx,
                        n: window_n,
                    },
                    unlock: UnlockGrant {
                        grant_id,
                        expires_at_ms: now + state.cfg.exam.unlock_token_ttl_ms as i64,
                        items,
                    },
                },
            ))
        },
    )?;

    if _status == 200 {
        crate::metrics::inc_exam_unlock_grant();
    }

    Ok(Json(resp))
}

#[derive(Debug, serde::Deserialize)]
struct ItemQuery {
    idx: i64,
}

async fn get_exam_item(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Query(q): Query<ItemQuery>,
    headers: HeaderMap,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
) -> Result<Json<ExamItemResponse>, AppError> {
    use axum::http::StatusCode;
    use rusqlite::{params, OptionalExtension};

    let ctx = require_student_ctx(ctx_opt)?;
    let writer = require_writer_token(&headers)?;
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let now = crate::util::now_ms();

    // Find the single active attempt for this user+exam (CDC invariant).
    let row_opt: Option<(String, String, String, i64, i64, i64, Option<String>, Option<String>, Option<i64>)> = conn
        .query_row(
            "SELECT attempt_id, state, pack_path, unlocked_from_idx, unlocked_to_idx, window_n, writer_token, lockdown_reason, lockdown_at_ms
             FROM attempts
             WHERE exam_version_id=?1 AND user_id=?2 AND state IN ('ACTIVE','LOCKDOWN')
             ORDER BY created_at_ms DESC LIMIT 1",
            params![&exam_version_id, ctx.user_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, Option<i64>>(8)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;

    let (
        attempt_id,
        state_s,
        pack_path,
        from_idx,
        to_idx,
        _n,
        writer_db,
        lockdown_reason,
        lockdown_at_ms,
    ) = row_opt
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found."))?;

    if writer_db.as_deref() != Some(&writer) {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "writer_conflict",
            "Single-writer token invalid.",
        ));
    }

    let st = crate::exam_state::AttemptState::parse(&state_s).ok_or_else(|| {
        AppError::new(
            StatusCode::CONFLICT,
            "state_conflict",
            "Invalid attempt state.",
        )
    })?;

    if st == crate::exam_state::AttemptState::Lockdown {
        return Err(locked_down_error(
            &attempt_id,
            lockdown_reason.as_deref().unwrap_or("unknown"),
            lockdown_at_ms.unwrap_or(0),
        ));
    }

    // Bounds check against server-authorized window.
    if q.idx < from_idx || q.idx > to_idx {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Item outside authorized window.",
        ));
    }

    // Load pack and extract the requested block (idx == block_index).
    let bytes = std::fs::read(&pack_path).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Cannot read pack.",
        )
    })?;

    // Parse EXPK v1 + extract block via native hot-path (C) in normal builds.
    // Access control/window logic remains in Rust (CDC invariant).
    if q.idx < 0 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "idx out of range.",
        ));
    }

    let idx_u32 = q.idx as u32;
    let blk = match crate::native::expk_extract_block(&bytes, idx_u32) {
        Ok(b) => b,
        Err(e) => {
            return match e.kind {
                crate::native::ExpkErrorKind::OutOfRange => Err(AppError::new(
                    StatusCode::BAD_REQUEST,
                    "bad_request",
                    "idx out of range.",
                )),
                crate::native::ExpkErrorKind::BadMagic
                | crate::native::ExpkErrorKind::BadLen
                | crate::native::ExpkErrorKind::Malformed
                | crate::native::ExpkErrorKind::NativeFailed => Err(AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Bad pack.",
                )),
            };
        }
    };

    let ct_end = blk.ct_off + blk.ct_len;
    if ct_end > bytes.len() {
        return Err(AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Bad pack.",
        ));
    }
    let ct = &bytes[blk.ct_off..ct_end];

    Ok(Json(ExamItemResponse {
        idx: q.idx,
        nonce_b64: crate::util::b64_std_encode(&blk.nonce),
        ciphertext_b64: crate::util::b64_std_encode(ct),
        aad_id: "question_block_v1".to_string(),
        server_now_ms: now,
    }))
}
pub async fn post_heartbeat(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    headers: HeaderMap,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
    Json(body): Json<HeartbeatRequest>,
) -> Result<Json<HeartbeatResponse>, AppError> {
    use axum::http::StatusCode;
    use rusqlite::{params, OptionalExtension};

    let ctx = require_student_ctx(ctx_opt)?;
    let writer = require_writer_token(&headers)?;
    let _req_id = require_request_id(&headers)?; // keep header requirement (CDC auditability), even if not used for heartbeat DB-idempotency

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let now = crate::util::now_ms();

    // Liveness gate (may lock down). In batch/none, avoid DB writes on the steady path.
    let hb_mode = crate::state::HeartbeatDurableMode::from_cfg(&state.cfg);
    let allow_db = hb_mode == crate::state::HeartbeatDurableMode::Immediate;
    enforce_liveness_or_lockdown(&mut conn, &body.attempt_id, now, &state, allow_db)?;

    // Load attempt row (read-only).
    let row = conn
        .query_row(
            r#"SELECT state, writer_token, last_server_ack_seq, heartbeat_secret_b64, last_visible_idx
               FROM attempts WHERE attempt_id=?1 AND exam_version_id=?2 AND user_id=?3"#,
            params![body.attempt_id, exam_version_id, ctx.user_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;

    let (astate, writer_db, last_ack_i64, hb_secret_b64_opt, last_visible_idx_db) =
        row.ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found."))?;

    let current_state = AttemptState::parse(&astate).ok_or_else(|| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "bad_state",
            format!("Invalid attempt state in DB: {}", astate),
        )
    })?;
    if current_state == AttemptState::Sealed {
        return Err(AppError::new(status_locked(), "sealed", "Attempt sealed."));
    }
    require_state(
        current_state,
        &[AttemptState::Active, AttemptState::Lockdown],
    )?;

    if writer_db.as_deref() != Some(&writer) {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "writer_conflict",
            "Single-writer token invalid.",
        ));
    }

    // Compute authoritative last_ack (DB may be stale in batch/none).
    let last_ack_db = last_ack_i64.max(0) as u64;
    let last_ack_mem = state
        .heartbeat_ram
        .get(&body.attempt_id)
        .map(|e| e.last_ack_seq.max(0) as u64)
        .unwrap_or(0);
    let last_ack = last_ack_db.max(last_ack_mem);

    // Reject true replays/out-of-order seq (strict anti-replay).
    if body.seq < last_ack {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "replay_or_out_of_order",
            "Out-of-order seq.",
        ));
    }

    // Heartbeat secret required.
    let hb_secret_b64 = hb_secret_b64_opt.ok_or_else(|| {
        AppError::new(
            StatusCode::CONFLICT,
            "missing_heartbeat_secret",
            "Attempt not ready (missing heartbeat secret).",
        )
    })?;
    let hb_secret = crate::native::b64_decode_32(&hb_secret_b64).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "bad_heartbeat_secret",
            "Invalid heartbeat secret in DB.",
        )
    })?;

    // Signature: attempt_id|seq|client_now_ms|visible_q_index|window_index|payload_hash_b64
    let msg = format!(
        "{}|{}|{}|{}|{}|{}",
        body.attempt_id,
        body.seq,
        body.client_now_ms,
        body.visible_q_index,
        body.window_index,
        body.payload_hash_b64
    );
    let provided = crate::native::b64_decode_32(&body.hmac_b64).map_err(|_| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "bad_hmac_b64",
            "Invalid hmac_b64 encoding.",
        )
    })?;
    let expected = crate::crypto::hmac_sha256(&hb_secret, msg.as_bytes());
    if !crate::native::ct_eq_32(&expected, &provided) {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "bad_hmac",
            "Invalid heartbeat signature.",
        ));
    }

    // Heartbeat idempotency in RAM (TTL 30s) keyed by (attempt_id, seq).
    // If seq == last_ack, return the cached response (client retry) without DB idempotency rows.
    if body.seq == last_ack && last_ack > 0 {
        let key = (body.attempt_id.clone(), body.seq);
        if let Some(entry) = state.heartbeat_idem.get(&key) {
            if now.saturating_sub(entry.stored_at_ms) <= 30_000 {
                return Ok(Json(entry.resp.clone()));
            }
        }
        // Cache miss/expired: return a safe duplicate ACK (shape unchanged).
        let resp = HeartbeatResponse {
            ok: true,
            server_now_ms: now,
            last_server_ack_seq: last_ack,
            server_lockdown: false,
            reason: None,
        };
        state.heartbeat_idem.insert(
            key,
            crate::state::HeartbeatIdemEntry {
                stored_at_ms: now,
                resp: resp.clone(),
            },
        );
        return Ok(Json(resp));
    }

    // Normal monotone progress: seq must advance.
    if body.seq <= last_ack {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "replay_or_out_of_order",
            "Out-of-order seq.",
        ));
    }

    // Analytics: per-question navigation tracking (best-effort; must not fail heartbeat).
    if body.visible_q_index != last_visible_idx_db {
        let mut to_idx = body.visible_q_index;
        if to_idx < 0 {
            to_idx = 0;
        }
        // Clamp only on change (avoid extra queries on steady heartbeats).
        let max_q: i64 = conn
            .query_row(
                "SELECT COUNT(1) FROM questions WHERE exam_version_id=?1",
                params![exam_version_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let max_idx = if max_q > 0 { max_q - 1 } else { 0 };
        if to_idx > max_idx {
            to_idx = max_idx;
        }

        let _ = conn.execute(
            "INSERT OR IGNORE INTO attempt_qnav(attempt_id, seq, ts_ms, from_idx, to_idx) VALUES(?1,?2,?3,?4,?5)",
            params![&body.attempt_id, body.seq as i64, now, last_visible_idx_db, to_idx],
        );
        let _ = conn.execute(
            "UPDATE attempts SET last_visible_idx=?1, last_visible_change_ms=?2 WHERE attempt_id=?3",
            params![to_idx, now, &body.attempt_id],
        );
    }

    // RAM-first heartbeat state: always update in-memory view.
    state
        .heartbeat_ram
        .entry(body.attempt_id.clone())
        .and_modify(|e| {
            e.last_seen_ms = now;
            e.last_ack_seq = body.seq as i64;
            if hb_mode == crate::state::HeartbeatDurableMode::Immediate {
                e.dirty = false;
                e.last_flush_ms = now;
            } else {
                e.dirty = true;
            }
        })
        .or_insert(crate::state::HeartbeatRamEntry {
            last_seen_ms: now,
            last_ack_seq: body.seq as i64,
            offline_budget_ms: 0,
            dirty: hb_mode != crate::state::HeartbeatDurableMode::Immediate,
            last_flush_ms: if hb_mode == crate::state::HeartbeatDurableMode::Immediate {
                now
            } else {
                0
            },
        });

    // Durable write on each tick only in "immediate" mode (default, backward compatible).
    if hb_mode == crate::state::HeartbeatDurableMode::Immediate {
        crate::db::tx_durable_kind(&mut conn, "heartbeat", |tx| {
            tx.execute(
                "UPDATE attempts SET last_server_ack_seq=?1, last_seen_ms=?2 WHERE attempt_id=?3",
                params![body.seq as i64, now, &body.attempt_id],
            )
            .map_err(internal_err)?;
            Ok(())
        })?;
    }

    let resp = HeartbeatResponse {
        ok: true,
        server_now_ms: now,
        last_server_ack_seq: body.seq,
        server_lockdown: false,
        reason: None,
    };

    state.heartbeat_idem.insert(
        (body.attempt_id.clone(), body.seq),
        crate::state::HeartbeatIdemEntry {
            stored_at_ms: now,
            resp: resp.clone(),
        },
    );

    Ok(Json(resp))
}
pub async fn post_autosave(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    headers: HeaderMap,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
    Json(body): Json<AutosaveRequest>,
) -> Result<Json<AutosaveResponse>, AppError> {
    use axum::http::StatusCode;
    use rusqlite::{params, OptionalExtension};

    let t0 = std::time::Instant::now();

    let ctx = require_student_ctx(ctx_opt)?;
    let writer = require_writer_token(&headers)?;
    let req_id = require_request_id(&headers)?;
    crate::middleware::rate_limit::check_exam_autosave(&headers, &body.attempt_id)?;

    // Product limit: bound autosave delta size to protect RAM/IO under overload.
    if body.answers.len() > state.cfg.limits.max_autosave_items {
        return Err(AppError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "autosave_too_large",
            format!(
                "Too many autosave items: {} > {}",
                body.answers.len(),
                state.cfg.limits.max_autosave_items
            ),
        ));
    }

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let now = crate::util::now_ms();

    // Authoritative liveness gate (may lock down).
    enforce_liveness_or_lockdown(&mut conn, &body.attempt_id, now, &state, true)?;

    let path = format!("/exam/{}/autosave", exam_version_id);

    // Step26: optional group-commit autosave (batched durable tx) to reduce I/O under load.
    if state.cfg.cdc.durability.autosave_group_commit_enabled {
        // Fast-path replay (DB idempotency is still the source of truth).
        if let Some((_status, cached)) = crate::http::idempotency::read_cached_conn::<
            AutosaveResponse,
        >(
            &conn, &body.attempt_id, &req_id, "/exam/autosave"
        )? {
            let total_ms = t0.elapsed().as_millis() as u64;
            crate::metrics::observe_endpoint_ms("autosave", total_ms);
            return Ok(Json(cached));
        }

        let tx = state.autosave_tx.as_ref().ok_or_else(|| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "autosave_queue_missing",
                "Autosave queue not initialized.",
            )
        })?;

        let (respond_to, resp_rx) = tokio::sync::oneshot::channel();
        let job = crate::autosave_queue::AutosaveJob {
            attempt_id: body.attempt_id.clone(),
            exam_version_id: exam_version_id.clone(),
            ctx: ctx.clone(),
            writer_token: writer.clone(),
            request_id: req_id.clone(),
            body: body.clone(),
            respond_to,
        };

        match tx.try_send(job) {
            Ok(()) => {
                crate::metrics::inc_autosave_gc("enqueued_total");
                let new = state
                    .autosave_gc_queue_depth
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                    + 1;
                crate::metrics::set_autosave_gc_gauge("queue_depth", new);
            }
            Err(tokio::sync::mpsc::error::TrySendError::Full(_)) => {
                crate::metrics::inc_autosave_gc("rejected_full_total");
                return Err(AppError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "server_busy",
                    "Server busy, retry autosave.",
                )
                .with_retry_after_ms(250));
            }
            Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => {
                return Err(AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "autosave_queue_closed",
                    "Autosave queue closed.",
                ));
            }
        }

        let resp = resp_rx.await.map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "autosave_writer_dropped",
                "Autosave writer dropped.",
            )
        })??;

        let total_ms = t0.elapsed().as_millis() as u64;
        crate::metrics::observe_endpoint_ms("autosave", total_ms);
        return Ok(Json(resp));
    }

    let (_status, resp, _idem) = match crate::http::idempotency::mutate_idempotent::<AutosaveResponse>(
        &mut conn,
        &body.attempt_id,
        &req_id,
        "POST",
        &path,
        "/exam/autosave",
        "autosave",
        now,
        |tx| {
            // Validate attempt + writer
            let row = tx
                .query_row(
                    r#"SELECT state, writer_token, last_client_seq, heartbeat_secret_b64
                       FROM attempts WHERE attempt_id=?1 AND exam_version_id=?2 AND user_id=?3"#,
                    params![body.attempt_id, exam_version_id, ctx.user_id],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, Option<String>>(1)?,
                            r.get::<_, i64>(2)?,
                            r.get::<_, Option<String>>(3)?,
                        ))
                    },
                )
                .optional()
                .map_err(internal_err)?;

            let (astate, writer_db, last_client_seq_i64, hb_secret_b64) = row.ok_or_else(|| {
                AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found.")
            })?;

            let current_state = AttemptState::parse(&astate).ok_or_else(|| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "bad_state",
                    format!("Invalid attempt state in DB: {}", astate),
                )
            })?;
            if current_state == AttemptState::Sealed {
                return Err(AppError::new(status_locked(), "sealed", "Attempt sealed."));
            }
            require_state(
                current_state,
                &[AttemptState::Active, AttemptState::Lockdown],
            )?;
            maybe_flush_heartbeat_ram_best_effort(tx, &body.attempt_id, &state, now);

            if writer_db.as_deref() != Some(&writer) {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "writer_conflict",
                    "Single-writer token invalid.",
                ));
            }

            if body.answers.len() > 10 {
                return Err(AppError::new(
                    StatusCode::BAD_REQUEST,
                    "too_many_answers",
                    "Max 10 answers per batch.",
                ));
            }

            let last_client_seq = last_client_seq_i64.max(0) as u64;
            if body.client_seq <= last_client_seq {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "replay_or_out_of_order",
                    "Out-of-order seq.",
                ));
            }

            let hb_secret_b64 = hb_secret_b64.ok_or_else(|| {
                AppError::new(
                    StatusCode::CONFLICT,
                    "missing_heartbeat_secret",
                    "Attempt not ready (missing heartbeat secret).",
                )
            })?;
            let hb_secret = crate::native::b64_decode_32(&hb_secret_b64).map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "bad_heartbeat_secret",
                    "Invalid heartbeat secret in DB.",
                )
            })?;

            // Signature: attempt_id|client_seq|client_now_ms|answers_len
            let msg = format!(
                "{}|{}|{}|{}",
                body.attempt_id,
                body.client_seq,
                body.client_now_ms,
                body.answers.len()
            );
            let provided = crate::native::b64_decode_32(&body.hmac_b64).map_err(|_| {
                AppError::new(
                    StatusCode::BAD_REQUEST,
                    "bad_hmac_b64",
                    "Invalid hmac_b64 encoding.",
                )
            })?;
            let expected = crate::crypto::hmac_sha256(&hb_secret, msg.as_bytes());
            if !crate::native::ct_eq_32(&expected, &provided) {
                return Err(AppError::new(
                    StatusCode::FORBIDDEN,
                    "bad_hmac",
                    "Invalid autosave signature.",
                ));
            }

            // Persist answers (no correction).
            for a in body.answers.iter() {
                tx.execute(
                    r#"INSERT INTO attempt_answers(attempt_id, question_index, answer_json, updated_at_ms)
                       VALUES(?1,?2,?3,?4)
                       ON CONFLICT(attempt_id, question_index)
                       DO UPDATE SET answer_json=excluded.answer_json, updated_at_ms=excluded.updated_at_ms"#,
                    params![body.attempt_id, a.question_index, a.answer.to_string(), now],
                )
                .map_err(internal_err)?;
            }

            tx.execute(
                "UPDATE attempts SET last_client_seq=?1, last_server_ack_seq=?1 WHERE attempt_id=?2",
                params![body.client_seq as i64, body.attempt_id],
            )
            .map_err(internal_err)?;

            // Audit (same transaction). Never store answers in audit payload.
            let _ = crate::audit::append_event(
                tx,
                Some(&ctx),
                &req_id,
                "autosave",
                Some("attempt"),
                Some(&body.attempt_id),
                &serde_json::json!({"exam_version_id": exam_version_id, "answers_len": body.answers.len()}).to_string(),
            )
            .map_err(internal_err)?;

            Ok((
                200,
                AutosaveResponse {
                    attempt_id: body.attempt_id.clone(),
                    last_server_ack_seq: body.client_seq,
                    server_now_ms: now,
                    request_id: req_id.clone(),
                },
            ))
        },
    ) {
        Ok(v) => v,
        Err(e) => {
            return Err(e);
        }
    };

    let total_ms = t0.elapsed().as_millis() as u64;
    crate::metrics::observe_endpoint_ms("autosave", total_ms);

    Ok(Json(resp))
}

async fn post_event(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    headers: HeaderMap,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
    Json(body): Json<EventRequest>,
) -> Result<Json<EventResponse>, AppError> {
    let ctx = require_student_ctx(ctx_opt)?;
    let writer = require_writer_token(&headers)?;
    crate::middleware::rate_limit::check_exam_event(&headers, &body.attempt_id)?;

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let now = crate::util::now_ms();
    enforce_liveness_or_lockdown(&mut conn, &body.attempt_id, now, &state, true)?;

    // Validate type early (strict allowlist)
    let allowed = matches!(
        body.event_type.as_str(),
        "focus_lost"
            | "fullscreen_exit"
            | "copy_attempt"
            | "paste_attempt"
            | "context_menu"
            | "multi_tab"
            | "devtools_suspected"
    );
    if !allowed {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "event_type_invalid",
            "Invalid event_type.",
        ));
    }

    // meta limits (best-effort)
    let meta_json = body.meta.to_string();
    if meta_json.len() > 4000 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "meta_too_large",
            "meta too large.",
        ));
    }

    let row = conn
        .query_row(
            r#"SELECT state, writer_token, heartbeat_secret_b64, last_client_seq, violations
               FROM attempts WHERE attempt_id=?1 AND exam_version_id=?2 AND user_id=?3"#,
            params![body.attempt_id, exam_version_id, ctx.user_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;

    let (astate, writer_db, hb_secret_b64_opt, last_seq_i64, violations_i64) =
        row.ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found."))?;

    let current_state = AttemptState::parse(&astate).ok_or_else(|| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "bad_state",
            format!("Invalid attempt state in DB: {}", astate),
        )
    })?;
    if current_state == AttemptState::Sealed {
        return Err(AppError::new(status_locked(), "sealed", "Attempt sealed."));
    }
    require_state(
        current_state,
        &[AttemptState::Active, AttemptState::Lockdown],
    )?;

    if writer_db.as_deref() != Some(&writer) {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "writer_token_invalid",
            "Single-writer token invalid.",
        ));
    }

    // Anti-replay / monotone sequencing shared for signed client requests
    let last_seq: u64 = last_seq_i64.try_into().map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "bad_last_seq",
            "Invalid last_client_seq.",
        )
    })?;
    if body.seq <= last_seq {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "replay_or_out_of_order",
            "Replay or out-of-order event.",
        ));
    }

    // HMAC verification: attempt_id|seq|event_type|event_ts_ms
    let hb_secret_b64 = hb_secret_b64_opt.ok_or_else(|| {
        AppError::new(
            StatusCode::CONFLICT,
            "heartbeat_secret_missing",
            "Heartbeat secret missing; call /ready.",
        )
    })?;
    let hb_secret = crate::native::b64_decode_32(&hb_secret_b64).map_err(|_| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "bad_heartbeat_secret",
            "Invalid heartbeat secret encoding.",
        )
    })?;
    let msg = format!(
        "{}|{}|{}|{}",
        body.attempt_id, body.seq, body.event_type, body.event_ts_ms
    );
    let ok = crate::crypto::verify_hmac_sha256_b64(&hb_secret, msg.as_bytes(), &body.hmac_b64)
        .map_err(|_| {
            AppError::new(
                StatusCode::BAD_REQUEST,
                "bad_hmac_b64",
                "Invalid hmac_b64 encoding.",
            )
        })?;
    if !ok {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "invalid_hmac",
            "Invalid signature.",
        ));
    }

    let now = crate::util::now_ms();

    // Persist event (append-only per attempt, seq as PK)
    let inserted = conn
        .execute(
            "INSERT INTO attempt_events(attempt_id, seq, ts_ms, type, meta_json) VALUES(?1,?2,?3,?4,?5)",
            params![body.attempt_id, body.seq as i64, now, body.event_type, meta_json],
        )
        .map_err(|e| {
            // PK conflict => replay detected under race
            if let rusqlite::Error::SqliteFailure(ref err, _) = e {
                if err.code == rusqlite::ErrorCode::ConstraintViolation
                                    {
                    return AppError::new(StatusCode::CONFLICT, "replay_or_out_of_order", "Replay or out-of-order event.");
                }
            }
            internal_err(e)
        })?;
    let _ = inserted;

    // Apply policy: increment server-side violations, then optionally auto-seal.
    let new_v = violations_i64.saturating_add(1);
    conn.execute(
        "UPDATE attempts SET violations=?1, last_client_seq=?2 WHERE attempt_id=?3",
        params![new_v, body.seq as i64, body.attempt_id],
    )
    .map_err(internal_err)?;

    // Send security violation alert if configured
    if let Some(alert_cfg) = &state.cfg.alerting {
        if alert_cfg.enabled && new_v > 0 {
            let attempt_id_clone = body.attempt_id.clone();
            let violation_type = body.event_type.clone();
            let alert_cfg_clone = alert_cfg.clone();
            tokio::spawn(async move {
                let _ = crate::alerting::send_alert(
                    crate::alerting::AlertType::SecurityViolation {
                        attempt_id: attempt_id_clone,
                        violation_type,
                        count: new_v as i32,
                    },
                    &alert_cfg_clone,
                )
                .await;
            });
        }
    }

    let warn1 = state.cfg.exam.warn_threshold_1 as i64;
    let warn2 = state.cfg.exam.warn_threshold_2 as i64;
    let autosell = if state.cfg.exam.autosell_threshold != 0 {
        state.cfg.exam.autosell_threshold as i64
    } else {
        state.cfg.exam.auto_seal_violations_max as i64
    };

    // warnings are UX only; enforcement is server-side
    let warning = if warn2 != 0 && new_v >= warn2 {
        Some("warn_threshold_2".to_string())
    } else if warn1 != 0 && new_v >= warn1 {
        Some("warn_threshold_1".to_string())
    } else {
        None
    };

    if autosell != 0 && new_v >= autosell {
        // Auto-seal irreversibly via the same receipt/signature pipeline.
        let _seal = do_seal_attempt(
            &mut conn,
            &state,
            &ctx,
            &exam_version_id,
            &body.attempt_id,
            "auto_violation_threshold",
            "auto_seal",
            body.seq,
        )
        .await?;

        // Send exam sealed alert if configured
        if let Some(alert_cfg) = &state.cfg.alerting {
            if alert_cfg.enabled {
                let attempt_id_clone = body.attempt_id.clone();
                let alert_cfg_clone = alert_cfg.clone();
                tokio::spawn(async move {
                    let _ = crate::alerting::send_alert(
                        crate::alerting::AlertType::ExamSealed {
                            attempt_id: attempt_id_clone,
                            reason: "auto_violation_threshold".to_string(),
                        },
                        &alert_cfg_clone,
                    )
                    .await;
                });
            }
        }

        return Ok(Json(EventResponse {
            ok: true,
            server_now_ms: now,
            violations: new_v,
            warning: None,
            sealed: true,
            state: "SEALED".to_string(),
            request_id: crate::middleware::request_id::get_current_request_id()
                .unwrap_or_else(|| "req_unknown".to_string()),
        }));
    }

    Ok(Json(EventResponse {
        ok: true,
        server_now_ms: now,
        violations: new_v,
        warning,
        sealed: false,
        state: astate,
        request_id: crate::middleware::request_id::get_current_request_id()
            .unwrap_or_else(|| "req_unknown".to_string()),
    }))
}

pub async fn do_seal_attempt(
    conn: &mut rusqlite::Connection,
    state: &crate::state::AppState,
    ctx: &AuthContext,
    exam_version_id: &str,
    attempt_id: &str,
    reason: &str,
    audit_action: &str,
    client_seq: u64,
) -> Result<SealResponse, AppError> {
    use crate::util::{b64_std_decode, b64_std_encode, now_ms};
    use rusqlite::OptionalExtension;
    use std::fs;

    let request_id = crate::middleware::request_id::get_current_request_id()
        .unwrap_or_else(|| "req_unknown".to_string());

    // Strong idempotence: if already sealed, return stored receipt (same payload+sig).
    let existing_receipt = conn
        .query_row(
            "SELECT receipt_v, kid, payload_b64, sig_b64, created_at_ms FROM attempt_seal_receipts WHERE attempt_id=?1",
            params![attempt_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;

    if let Some((_rv, kid, payload_b64, sig_b64, _created_at_ms)) = existing_receipt {
        // Ensure attempt belongs to the caller.
        let _ = conn
            .query_row(
                "SELECT 1 FROM attempts WHERE attempt_id=?1 AND user_id=?2 AND exam_version_id=?3",
                params![attempt_id, ctx.user_id, exam_version_id],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .map_err(internal_err)?
            .ok_or_else(|| {
                AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found.")
            })?;

        let receipt_bytes = b64_std_decode(&payload_b64).map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "bad_receipt_payload",
                "Invalid stored receipt payload.",
            )
        })?;
        let receipt_json = String::from_utf8(receipt_bytes).map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "bad_receipt_payload",
                "Invalid stored receipt payload.",
            )
        })?;

        let score_milli = maybe_student_score_milli(conn, exam_version_id, attempt_id)?;
        let score_visible = score_milli.is_some();

        return Ok(SealResponse {
            receipt_json,
            receipt_sig_b64: sig_b64,
            kid,
            score_visible,
            score_milli,
            request_id,
        });
    }

    let t0 = std::time::Instant::now();

    // Load attempt (pack metadata + seed)
    let row = conn
        .query_row(
            r#"SELECT state, pack_path, pack_sha256_b64, attempt_seed_b64
               FROM attempts WHERE attempt_id=?1 AND exam_version_id=?2 AND user_id=?3"#,
            params![attempt_id, exam_version_id, ctx.user_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;
    let (astate, pack_path_opt, mut pack_sha_b64_opt, seed_b64) =
        row.ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found."))?;

    let current_state = AttemptState::parse(&astate).ok_or_else(|| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "bad_state",
            format!("Invalid attempt state in DB: {}", astate),
        )
    })?;
    if current_state == AttemptState::Sealed {
        return Err(AppError::new(status_locked(), "sealed", "Attempt sealed."));
    }
    require_state(
        current_state,
        &[AttemptState::Active, AttemptState::Lockdown],
    )?;

    // Ensure we have pack sha (best-effort). If missing, compute from pack file.
    if pack_sha_b64_opt.is_none() {
        if let Some(pack_path) = pack_path_opt.as_deref() {
            if let Ok(bytes) = fs::read(pack_path) {
                pack_sha_b64_opt = Some(crate::crypto::sha256_b64(&bytes));
            }
        }
    }
    let pack_sha256_b64 = pack_sha_b64_opt.unwrap_or_else(|| "unknown".to_string());

    // Deterministic seed commitment
    let seed_bytes = b64_std_decode(&seed_b64).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "bad_seed",
            "Invalid attempt seed.",
        )
    })?;
    let random_seed_commitment = crate::crypto::sha256_b64(&seed_bytes);

    let now = now_ms();
    let resp = crate::db::tx_durable(conn, |tx| {
        // Server-side scoring (no details returned). Stored server-side; no per-question details returned.
        let current_rev: i64 = tx
            .query_row(
                "SELECT current_grade_revision FROM attempts WHERE attempt_id=?1",
                params![attempt_id],
                |r| r.get::<_, i64>(0),
            )
            .map_err(internal_err)?;
        let next_rev = current_rev.saturating_add(1);
        let (score_total_milli, _score_max_milli) =
            compute_and_store_grade(&tx, exam_version_id, attempt_id, next_rev, "seal_v1")?;
        tx.execute(
            "UPDATE attempts SET current_grade_revision=?1 WHERE attempt_id=?2",
            params![next_rev, attempt_id],
        )
        .map_err(internal_err)?;

        let score_milli_for_student = if score_visible_to_student(&tx, exam_version_id)? {
            Some(score_total_milli)
        } else {
            None
        };

        // Seal state transition (ACTIVE/LOCKDOWN -> SEALED).
        let updated = tx
        .execute(
            "UPDATE attempts SET state='SEALED', sealed_at_ms=?1, sealed_reason=?2, last_client_seq=?3, pack_sha256_b64=COALESCE(pack_sha256_b64, ?4) WHERE attempt_id=?5 AND state IN ('ACTIVE','LOCKDOWN')",
            params![now, reason, client_seq as i64, pack_sha256_b64, attempt_id],
        )
        .map_err(internal_err)?;
        if updated != 1 {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "seal_failed",
                "Seal failed (state conflict).",
            ));
        }

        // Audit
        let audit_chain_head = crate::audit::append_event(
            &tx,
            Some(ctx),
            &request_id,
            audit_action,
            Some("attempt"),
            Some(attempt_id),
            &serde_json::json!({"exam_version_id": exam_version_id, "reason": reason}).to_string(),
        )
        .map_err(internal_err)?;

        let receipt = ReceiptV1 {
            schema: "receipt_v1".to_string(),
            attempt_id: attempt_id.to_string(),
            exam_version_id: exam_version_id.to_string(),
            user_id: ctx.user_id,
            sealed_at_ms: now,
            score_milli: score_milli_for_student,
            pack_sha256_b64: pack_sha256_b64.clone(),
            random_seed_commitment,
            audit_chain_head,
        };
        let receipt_bytes = serde_json::to_vec(&receipt).map_err(internal_err)?;
        let receipt_json = String::from_utf8(receipt_bytes.clone()).map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "bad_receipt",
                "Invalid receipt encoding.",
            )
        })?;

        let payload_b64 = b64_std_encode(&receipt_bytes);
        let sig_b64 = crate::crypto::sign_ed25519_b64(&state.signing_key, &receipt_bytes);

        tx.execute(
        "INSERT INTO attempt_seal_receipts(attempt_id, receipt_v, kid, payload_b64, sig_b64, created_at_ms) VALUES(?1,1,?2,?3,?4,?5)",
        params![attempt_id, state.cfg.security.ed25519_kid, payload_b64, sig_b64, now],
    )
    .map_err(internal_err)?;

        Ok(SealResponse {
            receipt_json,
            receipt_sig_b64: sig_b64,
            kid: state.cfg.security.ed25519_kid.clone(),
            score_visible: score_milli_for_student.is_some(),
            score_milli: score_milli_for_student,
            request_id,
        })
    })?;

    let total_ms = t0.elapsed().as_millis() as u64;
    crate::metrics::observe_endpoint_ms("seal", total_ms);

    Ok(resp)
}

pub async fn post_seal(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    headers: HeaderMap,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
    Json(body): Json<SealRequest>,
) -> Result<Json<SealResponse>, AppError> {
    let ctx = require_student_ctx(ctx_opt)?;
    let writer = require_writer_token(&headers)?;
    let req_id = require_request_id(&headers)?;

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let now = crate::util::now_ms();

    enforce_liveness_or_lockdown(&mut conn, &body.attempt_id, now, &state, true)?;

    let path = format!("/exam/{}/seal", exam_version_id);

    let (_status, resp, _idem) = crate::http::idempotency::mutate_idempotent::<SealResponse>(
        &mut conn,
        &body.attempt_id,
        &req_id,
        "POST",
        &path,
        "/exam/seal",
        "seal",
        now,
        |tx| {
            use crate::util::{b64_std_decode, b64_std_encode};

            // Strong attempt-level idempotence: if already sealed, return stored receipt.
            let existing_receipt = tx
                .query_row(
                    "SELECT receipt_v, kid, payload_b64, sig_b64, created_at_ms FROM attempt_seal_receipts WHERE attempt_id=?1",
                    params![&body.attempt_id],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, String>(3)?,
                            r.get::<_, i64>(4)?,
                        ))
                    },
                )
                .optional()
                .map_err(internal_err)?;

            if let Some((_rv, kid, payload_b64, sig_b64, _created_at_ms)) = existing_receipt {
                // Ensure attempt belongs to caller.
                let _ = tx
                    .query_row(
                        "SELECT 1 FROM attempts WHERE attempt_id=?1 AND user_id=?2 AND exam_version_id=?3",
                        params![&body.attempt_id, ctx.user_id, &exam_version_id],
                        |r| r.get::<_, i64>(0),
                    )
                    .optional()
                    .map_err(internal_err)?
                    .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found."))?;

                let receipt_bytes = b64_std_decode(&payload_b64).map_err(|_| {
                    AppError::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "bad_receipt_payload",
                        "Invalid stored receipt payload.",
                    )
                })?;
                let receipt_json = String::from_utf8(receipt_bytes).map_err(|_| {
                    AppError::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "bad_receipt_payload",
                        "Invalid stored receipt payload.",
                    )
                })?;

                let score_milli =
                    maybe_student_score_milli(tx, &exam_version_id, &body.attempt_id)?;
                let score_visible = score_milli.is_some();

                return Ok((
                    200,
                    SealResponse {
                        receipt_json,
                        receipt_sig_b64: sig_b64,
                        kid,
                        score_visible,
                        score_milli,
                        request_id: req_id.clone(),
                    },
                ));
            }

            // Load attempt + verify ownership/state/writer + get secrets.
            let row = tx
                .query_row(
                    r#"SELECT state, writer_token, pack_sha256_b64, attempt_seed_b64, heartbeat_secret_b64
                       FROM attempts WHERE attempt_id=?1 AND exam_version_id=?2 AND user_id=?3"#,
                    params![&body.attempt_id, &exam_version_id, ctx.user_id],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, Option<String>>(1)?,
                            r.get::<_, Option<String>>(2)?,
                            r.get::<_, String>(3)?,
                            r.get::<_, Option<String>>(4)?,
                        ))
                    },
                )
                .optional()
                .map_err(internal_err)?;

            let (astate, writer_db, pack_sha_b64_opt, seed_b64, hb_secret_b64) =
                row.ok_or_else(|| {
                    AppError::new(StatusCode::NOT_FOUND, "not_found", "Attempt not found.")
                })?;

            let current_state = AttemptState::parse(&astate).ok_or_else(|| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "bad_state",
                    format!("Invalid attempt state in DB: {}", astate),
                )
            })?;
            if current_state == AttemptState::Sealed {
                return Err(AppError::new(status_locked(), "sealed", "Attempt sealed."));
            }
            require_state(
                current_state,
                &[AttemptState::Active, AttemptState::Lockdown],
            )?;
            maybe_flush_heartbeat_ram_best_effort(tx, &body.attempt_id, &state, now);

            if writer_db.as_deref() != Some(&writer) {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "writer_conflict",
                    "Single-writer token invalid.",
                ));
            }

            let hb_secret_b64 = hb_secret_b64.ok_or_else(|| {
                AppError::new(
                    StatusCode::CONFLICT,
                    "missing_heartbeat_secret",
                    "Attempt not ready (missing heartbeat secret).",
                )
            })?;
            let hb_secret = crate::native::b64_decode_32(&hb_secret_b64).map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "bad_heartbeat_secret",
                    "Invalid heartbeat secret in DB.",
                )
            })?;

            // HMAC: attempt_id|client_seq|reason
            let msg = format!("{}|{}|{}", body.attempt_id, body.client_seq, body.reason);
            let ok =
                crate::crypto::verify_hmac_sha256_b64(&hb_secret, msg.as_bytes(), &body.hmac_b64)
                    .map_err(|_| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "bad_hmac_b64",
                        "Invalid hmac_b64 encoding.",
                    )
                })?;
            if !ok {
                return Err(AppError::new(
                    StatusCode::FORBIDDEN,
                    "bad_hmac",
                    "Invalid seal signature.",
                ));
            }

            let pack_sha256_b64 = pack_sha_b64_opt.unwrap_or_else(|| "unknown".to_string());

            // Deterministic seed commitment.
            let seed_bytes = b64_std_decode(&seed_b64).map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "bad_seed",
                    "Invalid attempt seed.",
                )
            })?;
            let random_seed_commitment = crate::crypto::sha256_b64(&seed_bytes);

            // Server-side scoring (no details returned). Stored server-side.
            let current_rev: i64 = tx
                .query_row(
                    "SELECT current_grade_revision FROM attempts WHERE attempt_id=?1",
                    params![&body.attempt_id],
                    |r| r.get::<_, i64>(0),
                )
                .map_err(internal_err)?;
            let next_rev = current_rev.saturating_add(1);
            let (score_total_milli, _score_max_milli) = compute_and_store_grade(
                tx,
                &exam_version_id,
                &body.attempt_id,
                next_rev,
                "seal_v1",
            )?;
            tx.execute(
                "UPDATE attempts SET current_grade_revision=?1 WHERE attempt_id=?2",
                params![next_rev, &body.attempt_id],
            )
            .map_err(internal_err)?;

            let score_milli_for_student = if score_visible_to_student(tx, &exam_version_id)? {
                Some(score_total_milli)
            } else {
                None
            };

            // Seal state transition (ACTIVE/LOCKDOWN -> SEALED).
            let updated = tx
                .execute(
                    "UPDATE attempts SET state='SEALED', sealed_at_ms=?1, sealed_reason=?2, last_client_seq=?3, last_server_ack_seq=?3, pack_sha256_b64=COALESCE(pack_sha256_b64, ?4) WHERE attempt_id=?5 AND state IN ('ACTIVE','LOCKDOWN')",
                    params![now, &body.reason, body.client_seq as i64, &pack_sha256_b64, &body.attempt_id],
                )
                .map_err(internal_err)?;
            if updated != 1 {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "seal_failed",
                    "Seal failed (state conflict).",
                ));
            }

            // Audit (same transaction)
            let audit_chain_head = crate::audit::append_event(
                tx,
                Some(&ctx),
                &req_id,
                "seal",
                Some("attempt"),
                Some(&body.attempt_id),
                &serde_json::json!({"exam_version_id": exam_version_id, "reason": body.reason})
                    .to_string(),
            )
            .map_err(internal_err)?;

            let receipt = ReceiptV1 {
                schema: "receipt_v1".to_string(),
                attempt_id: body.attempt_id.clone(),
                exam_version_id: exam_version_id.clone(),
                user_id: ctx.user_id,
                sealed_at_ms: now,
                score_milli: score_milli_for_student,
                pack_sha256_b64: pack_sha256_b64.clone(),
                random_seed_commitment,
                audit_chain_head,
            };
            let receipt_bytes = serde_json::to_vec(&receipt).map_err(internal_err)?;
            let receipt_json = String::from_utf8(receipt_bytes.clone()).map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "bad_receipt",
                    "Invalid receipt encoding.",
                )
            })?;

            let payload_b64 = b64_std_encode(&receipt_bytes);
            let sig_b64 = crate::crypto::sign_ed25519_b64(&state.signing_key, &receipt_bytes);

            tx.execute(
                "INSERT INTO attempt_seal_receipts(attempt_id, receipt_v, kid, payload_b64, sig_b64, created_at_ms) VALUES(?1,1,?2,?3,?4,?5)",
                params![&body.attempt_id, state.cfg.security.ed25519_kid, payload_b64, sig_b64, now],
            )
            .map_err(internal_err)?;

            Ok((
                200,
                SealResponse {
                    receipt_json,
                    receipt_sig_b64: sig_b64,
                    kid: state.cfg.security.ed25519_kid.clone(),
                    score_visible: score_milli_for_student.is_some(),
                    score_milli: score_milli_for_student,
                    request_id: req_id.clone(),
                },
            ))
        },
    )?;

    Ok(Json(resp))
}

// --- WebSocket for heartbeat/unlock (optional perf-first) ---

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};

async fn ws_upgrade(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    ws: WebSocketUpgrade,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
) -> Result<Response, AppError> {
    let ctx = require_student_ctx(ctx_opt)?;
    Ok(ws.on_upgrade(move |socket| ws_session(state, ctx, exam_version_id, socket)))
}

async fn ws_session(
    state: crate::state::AppState,
    ctx: AuthContext,
    exam_version_id: String,
    mut socket: WebSocket,
) {
    // protocol: first msg {"type":"auth","data":{"attempt_id":"..","writer_token":"..","seq":1}}
    let first = match socket.recv().await {
        Some(Ok(Message::Text(t))) => t,
        _ => return,
    };
    let msg: WsClientMsg = match serde_json::from_str(&first) {
        Ok(m) => m,
        Err(_) => return,
    };
    if msg.typ != "auth" {
        let _ = socket.send(Message::Close(None)).await;
        return;
    }
    let attempt_id = msg
        .data
        .get("attempt_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let writer_token = msg
        .data
        .get("writer_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut last_seq = msg.data.get("seq").and_then(|v| v.as_i64()).unwrap_or(0);

    // verify writer token
    {
        let conn = match crate::db::conn(&state.db) {
            Ok(c) => c,
            Err(_) => return,
        };
        let row = conn
            .query_row(
                "SELECT writer_token FROM attempts WHERE attempt_id=?1 AND exam_version_id=?2 AND user_id=?3",
                params![attempt_id, exam_version_id, ctx.user_id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional();
        match row {
            Ok(Some(Some(wt))) if wt == writer_token => {}
            _ => {
                let _ = socket.send(Message::Close(None)).await;
                return;
            }
        }
    }

    loop {
        let incoming = match socket.recv().await {
            Some(Ok(m)) => m,
            _ => break,
        };
        let text = match incoming {
            Message::Text(t) => t,
            Message::Binary(b) => String::from_utf8_lossy(&b).to_string(),
            Message::Close(_) => break,
            _ => continue,
        };
        let msg: WsClientMsg = match serde_json::from_str(&text) {
            Ok(m) => m,
            Err(_) => continue,
        };
        match msg.typ.as_str() {
            "heartbeat" => {
                let seq = msg.data.get("seq").and_then(|v| v.as_i64()).unwrap_or(0);
                if seq <= last_seq {
                    continue;
                }
                last_seq = seq;
                let now = now_ms();
                let conn = match crate::db::conn(&state.db) {
                    Ok(c) => c,
                    Err(_) => continue,
                };
                let _ = conn.execute(
                    "UPDATE attempts SET last_client_seq=?1, last_heartbeat_at_ms=?2 WHERE attempt_id=?3",
                    params![seq, now, attempt_id],
                );
                let out = WsServerMsg {
                    typ: "hb_ack".to_string(),
                    data: json!({"server_now_ms": now}),
                };
                let _ = socket
                    .send(Message::Text(serde_json::to_string(&out).unwrap()))
                    .await;
            }
            "unlock" => {
                let seq = msg.data.get("seq").and_then(|v| v.as_i64()).unwrap_or(0);
                let w = msg
                    .data
                    .get("window_index")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                if seq <= last_seq {
                    continue;
                }
                last_seq = seq;
                let conn = match crate::db::conn(&state.db) {
                    Ok(c) => c,
                    Err(_) => continue,
                };
                // read max_progress
                let max_progress = conn
                    .query_row(
                        "SELECT max_progress FROM attempts WHERE attempt_id=?1",
                        params![attempt_id],
                        |r| r.get::<_, i64>(0),
                    )
                    .unwrap_or(-1);
                let token =
                    match make_unlock_token(&state, &exam_version_id, &attempt_id, w, max_progress)
                    {
                        Ok(t) => t,
                        Err(_) => continue,
                    };
                let out = WsServerMsg {
                    typ: "unlock_ok".to_string(),
                    data: serde_json::to_value(token).unwrap_or(json!({})),
                };
                let _ = socket
                    .send(Message::Text(serde_json::to_string(&out).unwrap()))
                    .await;
            }
            "violation" => {
                let kind = msg
                    .data
                    .get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");
                let now = now_ms();
                let mut conn = match crate::db::conn(&state.db) {
                    Ok(c) => c,
                    Err(_) => continue,
                };
                let _ = record_violation(
                    &state,
                    &mut conn,
                    &exam_version_id,
                    &attempt_id,
                    &ctx,
                    kind,
                    &msg.data,
                );
                let out = WsServerMsg {
                    typ: "violation_ack".to_string(),
                    data: json!({"ok":true,"ts_ms":now}),
                };
                let _ = socket
                    .send(Message::Text(serde_json::to_string(&out).unwrap()))
                    .await;
            }
            _ => {}
        }
    }
}

// --- helpers ---

fn require_student_ctx(
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
) -> Result<AuthContext, AppError> {
    let ctx = ctx_opt
        .map(|e| e.0)
        .ok_or_else(|| AppError::new(StatusCode::UNAUTHORIZED, "unauthorized", "Unauthorized."))?;
    if ctx.role != Role::Student {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Forbidden.",
        ));
    }
    Ok(ctx)
}

fn require_writer_token(headers: &HeaderMap) -> Result<String, AppError> {
    headers
        .get("x-writer-token")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .ok_or_else(|| {
            AppError::new(
                StatusCode::UNAUTHORIZED,
                "missing_writer_token",
                "Missing X-Writer-Token.",
            )
        })
}

fn require_request_id(headers: &HeaderMap) -> Result<String, AppError> {
    let v = headers
        .get("x-request-id")
        .or_else(|| headers.get("X-Request-Id"))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .ok_or_else(|| {
            AppError::new(
                StatusCode::BAD_REQUEST,
                "bad_request",
                "Missing X-Request-Id.",
            )
        })?;

    // Strict: must be UUIDv4
    let u = uuid::Uuid::parse_str(&v).map_err(|_| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "Invalid X-Request-Id (uuid_v4 required).",
        )
    })?;
    if u.get_version_num() != 4 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "Invalid X-Request-Id (uuid_v4 required).",
        ));
    }
    Ok(v)
}

fn generate_writer_token() -> String {
    let mut b = [0u8; 32];
    {
        let mut rng = OsRng;
        rng.fill_bytes(&mut b);
    }
    b64url_encode(&b)
}

fn locked_down_error(attempt_id: &str, reason: &str, at_ms: i64) -> AppError {
    AppError::new(
        StatusCode::LOCKED,
        "locked_down",
        "Attempt locked (liveness lost).",
    )
    .with_details(serde_json::json!({
        "attempt_id": attempt_id,
        "lockdown_reason": reason,
        "lockdown_at_ms": at_ms
    }))
    .with_retry_after_ms(3000)
}

/// Server-authoritative liveness enforcement.
/// Must be called at the beginning of every mutating exam endpoint (after writer_token).
// Enforced at the beginning of every mutating exam endpoint (after writer_token).
fn enforce_liveness_or_lockdown(
    conn: &mut rusqlite::Connection,
    attempt_id: &str,
    now_ms: i64,
    state: &crate::state::AppState,
    allow_db_write: bool,
) -> Result<(), AppError> {
    use rusqlite::{params, OptionalExtension};

    let cfg: &crate::config::Config = &state.cfg;

    let row: Option<(String, i64, i64, Option<String>, Option<i64>)> = conn
        .query_row(
            "SELECT state, last_seen_ms, offline_budget_ms, lockdown_reason, lockdown_at_ms FROM attempts WHERE attempt_id=?1",
            params![attempt_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;

    let (state_s, last_seen_db, offline_budget_db, lockdown_reason, lockdown_at_ms) = row
        .ok_or_else(|| {
            AppError::new(
                StatusCode::NOT_FOUND,
                "attempt_not_found",
                "Attempt not found.",
            )
        })?;

    if state_s == "SEALED" || state_s == "AUTO_SEALED" {
        return Ok(());
    }
    if state_s == "LOCKDOWN" {
        return Err(locked_down_error(
            attempt_id,
            lockdown_reason.as_deref().unwrap_or("unknown"),
            lockdown_at_ms.unwrap_or(0),
        ));
    }

    // Prefer RAM heartbeat/liveness state when present (batch/none modes),
    // to keep lockdown detection precise without durable DB writes per tick.
    let mut last_seen_ms = last_seen_db;
    let mut offline_budget_ms = offline_budget_db;
    if let Some(e) = state.heartbeat_ram.get(attempt_id) {
        if e.last_seen_ms > 0 {
            last_seen_ms = e.last_seen_ms;
        }
        if e.offline_budget_ms >= 0 {
            offline_budget_ms = e.offline_budget_ms;
        }
    }

    // First liveness touch: initialize and allow.
    if last_seen_ms == 0 {
        state
            .heartbeat_ram
            .entry(attempt_id.to_string())
            .and_modify(|e| {
                e.last_seen_ms = now_ms;
                e.offline_budget_ms = 0;
                if allow_db_write {
                    e.dirty = false;
                    e.last_flush_ms = now_ms;
                } else {
                    e.dirty = true;
                }
            })
            .or_insert(crate::state::HeartbeatRamEntry {
                last_seen_ms: now_ms,
                last_ack_seq: 0,
                offline_budget_ms: 0,
                dirty: !allow_db_write,
                last_flush_ms: if allow_db_write { now_ms } else { 0 },
            });

        if allow_db_write {
            crate::db::tx_durable_kind(conn, "audit", |tx| {
                tx.execute(
                    "UPDATE attempts SET last_seen_ms=?1, offline_budget_ms=0 WHERE attempt_id=?2",
                    params![now_ms, attempt_id],
                )
                .map_err(internal_err)?;
                Ok(())
            })?;
        }
        return Ok(());
    }

    let mut gap = now_ms.saturating_sub(last_seen_ms);
    if gap < 0 {
        gap = 0;
    }

    // Budget counts only *excess* time beyond expected liveness interval (heartbeat cadence),
    // not the nominal time between valid heartbeats.
    let expected_ms = cfg.exam.heartbeat_interval_ms as i64;
    let hole_ms = (gap - expected_ms).max(0);

    // Sliding-window-ish budget without extra columns: decay by elapsed time, add new hole.
    let mut budget = offline_budget_ms.saturating_sub(gap).max(0) + hole_ms;
    let window_cap = cfg.exam.liveness_budget_window_ms as i64;
    if budget > window_cap {
        budget = window_cap;
    }

    let continuous_threshold = cfg.exam.liveness_offline_continuous_ms as i64;
    let budget_threshold = cfg.exam.liveness_offline_budget_ms as i64;

    if gap > continuous_threshold || budget > budget_threshold {
        let reason: &'static str = if gap > continuous_threshold {
            "offline_continuous"
        } else {
            "offline_budget"
        };

        // Lockdown must be durable (security invariant).
        crate::db::tx_durable_kind(conn, "audit", |tx| {
            tx.execute(
                "UPDATE attempts
                 SET state='LOCKDOWN',
                     last_seen_ms=?1,
                     offline_budget_ms=?2,
                     lockdown_reason=?3,
                     lockdown_at_ms=?1
                 WHERE attempt_id=?4 AND state NOT IN ('SEALED','AUTO_SEALED')",
                params![now_ms, budget, reason, attempt_id],
            )
            .map_err(internal_err)?;

            let request_id = crate::middleware::request_id::get_current_request_id()
                .unwrap_or_else(|| "req_unknown".to_string());
            let _audit_chain_head = crate::audit::append_event(
                tx,
                None,
                &request_id,
                "attempt_lockdown",
                Some("attempt"),
                Some(attempt_id),
                &serde_json::json!({
                    "reason": reason,
                    "gap_ms": gap,
                    "hole_ms": hole_ms,
                    "offline_budget_ms": budget,
                    "thresholds": {
                        "continuous_ms": continuous_threshold,
                        "budget_ms": budget_threshold,
                        "budget_window_ms": window_cap
                    }
                })
                .to_string(),
            )
            .map_err(internal_err)?;

            Ok(())
        })?;

        state
            .heartbeat_ram
            .entry(attempt_id.to_string())
            .and_modify(|e| {
                e.last_seen_ms = now_ms;
                e.offline_budget_ms = budget;
                e.dirty = false;
                e.last_flush_ms = now_ms;
            })
            .or_insert(crate::state::HeartbeatRamEntry {
                last_seen_ms: now_ms,
                last_ack_seq: 0,
                offline_budget_ms: budget,
                dirty: false,
                last_flush_ms: now_ms,
            });

        crate::metrics::inc_exam_lockdown(reason);
        return Err(locked_down_error(attempt_id, reason, now_ms));
    }

    // Not locked: update RAM liveness now.
    state
        .heartbeat_ram
        .entry(attempt_id.to_string())
        .and_modify(|e| {
            e.last_seen_ms = now_ms;
            e.offline_budget_ms = budget;
            if allow_db_write {
                e.dirty = false;
                e.last_flush_ms = now_ms;
            } else {
                e.dirty = true;
            }
        })
        .or_insert(crate::state::HeartbeatRamEntry {
            last_seen_ms: now_ms,
            last_ack_seq: 0,
            offline_budget_ms: budget,
            dirty: !allow_db_write,
            last_flush_ms: if allow_db_write { now_ms } else { 0 },
        });

    // Persist liveness counters only when allowed (e.g., key points or immediate mode).
    if allow_db_write {
        crate::db::tx_durable_kind(conn, "audit", |tx| {
            tx.execute(
                "UPDATE attempts SET last_seen_ms=?1, offline_budget_ms=?2 WHERE attempt_id=?3",
                params![now_ms, budget, attempt_id],
            )
            .map_err(internal_err)?;
            Ok(())
        })?;
    }

    Ok(())
}

fn maybe_flush_heartbeat_ram_best_effort(
    tx: &rusqlite::Transaction,
    attempt_id: &str,
    state: &crate::state::AppState,
    now_ms: i64,
) {
    use rusqlite::params;

    let mode = crate::state::HeartbeatDurableMode::from_cfg(&state.cfg);
    if mode == crate::state::HeartbeatDurableMode::Immediate {
        return;
    }

    let snap = state.heartbeat_ram.get(attempt_id).map(|g| g.clone());
    let Some(s) = snap else {
        return;
    };
    if !s.dirty {
        return;
    }

    // Best-effort: do not fail key endpoints on heartbeat flush alone.
    if tx
        .execute(
            "UPDATE attempts SET last_seen_ms=?1, last_server_ack_seq=?2, offline_budget_ms=?3 WHERE attempt_id=?4",
            params![s.last_seen_ms, s.last_ack_seq, s.offline_budget_ms, attempt_id],
        )
        .is_err()
    {
        return;
    }

    if let Some(mut cur) = state.heartbeat_ram.get_mut(attempt_id) {
        if cur.last_seen_ms == s.last_seen_ms
            && cur.last_ack_seq == s.last_ack_seq
            && cur.offline_budget_ms == s.offline_budget_ms
        {
            cur.dirty = false;
            cur.last_flush_ms = now_ms;
        }
    }
}

fn generate_heartbeat_secret_b64() -> String {
    let mut b = [0u8; 32];
    {
        let mut rng = OsRng;
        rng.fill_bytes(&mut b);
    }
    crate::util::b64_std_encode(&b)
}

fn generate_seed_b64() -> String {
    let mut b = [0u8; 32];
    {
        let mut rng = OsRng;
        rng.fill_bytes(&mut b);
    }
    b64_std_encode(&b)
}

fn decode_seed_b64(seed_b64: &str) -> Result<[u8; 32], AppError> {
    let raw = b64_std_decode(seed_b64).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Internal error.",
        )
    })?;
    if raw.len() != 32 {
        return Err(AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Internal error.",
        ));
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&raw);
    Ok(arr)
}

fn exam_gate_for_preopen(
    conn: &rusqlite::Connection,
    exam_version_id: &str,
) -> Result<(String, bool, i64, bool), AppError> {
    let row = conn
        .query_row(
            "SELECT state, incident_mode, duration_ms, score_visible_to_student FROM exam_versions WHERE exam_version_id=?1",
            params![exam_version_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)),
        )
        .optional()
        .map_err(internal_err)?;
    let (state_s, incident, duration, visible) =
        row.ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Exam not found."))?;
    if state_s != "ARMED" && state_s != "RUNNING" {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "exam_not_open",
            "Exam not open.",
        ));
    }
    Ok((state_s, incident != 0, duration, visible != 0))
}

fn exam_gate_for_ready(
    conn: &rusqlite::Connection,
    exam_version_id: &str,
) -> Result<(String, bool, i64, bool), AppError> {
    let row = conn
        .query_row(
            "SELECT state, incident_mode, duration_ms, score_visible_to_student FROM exam_versions WHERE exam_version_id=?1",
            params![exam_version_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)),
        )
        .optional()
        .map_err(internal_err)?;
    let (state_s, incident, duration, visible) =
        row.ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Exam not found."))?;
    if state_s != "RUNNING" {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "exam_not_running",
            "Exam not running.",
        ));
    }
    Ok((state_s, incident != 0, duration, visible != 0))
}

fn exam_gate_for_unlock(
    conn: &mut rusqlite::Connection,
    exam_version_id: &str,
) -> Result<(String, bool, i64, bool), AppError> {
    exam_gate_for_ready(conn, exam_version_id)
}

fn exam_duration_ms(
    conn: &mut rusqlite::Connection,
    exam_version_id: &str,
) -> Result<i64, anyhow::Error> {
    Ok(conn.query_row(
        "SELECT duration_ms FROM exam_versions WHERE exam_version_id=?1",
        params![exam_version_id],
        |r| r.get::<_, i64>(0),
    )?)
}

fn question_count(
    conn: &mut rusqlite::Connection,
    exam_version_id: &str,
) -> Result<i64, anyhow::Error> {
    Ok(conn.query_row(
        "SELECT COUNT(1) FROM questions WHERE exam_version_id=?1",
        params![exam_version_id],
        |r| r.get::<_, i64>(0),
    )?)
}

fn build_attempt_orders(
    conn: &mut rusqlite::Connection,
    exam_version_id: &str,
    attempt_seed_b64: &str,
    random_default: bool,
    max_run_per_tag: u32,
    intelligent_spacing: bool,
    min_tag_spacing: usize,
) -> Result<(String, String), AppError> {
    let seed_bytes = decode_seed_b64(attempt_seed_b64)?;
    let mut seed_arr = [0u8; 32];
    seed_arr.copy_from_slice(&seed_bytes);

    // fetch questions (id, position, tags, choices ids)
    let mut stmt = conn
        .prepare("SELECT question_id, position, tags_json, choices_json FROM questions WHERE exam_version_id=?1 ORDER BY position ASC")
        .map_err(internal_err)?;
    let rows = stmt
        .query_map(params![exam_version_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(internal_err)?;
    let mut qs: Vec<(String, i64, Vec<String>, Vec<String>)> = Vec::new();
    for row in rows {
        let (qid, pos, tags_json, choices_json) = row.map_err(internal_err)?;
        let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_else(|_| Vec::new());
        let choice_ids: Vec<String> = serde_json::from_str::<Vec<Value>>(&choices_json)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| v.get("id").and_then(|x| x.as_str()).map(|s| s.to_string()))
            .collect();
        qs.push((qid, pos, tags, choice_ids));
    }

    let mut question_ids: Vec<String> = qs.iter().map(|q| q.0.clone()).collect();

    // Determine randomization flag from exam_versions.question_order_random, fallback to config default
    let randomize = conn
        .query_row(
            "SELECT question_order_random FROM exam_versions WHERE exam_version_id=?1",
            params![exam_version_id],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(internal_err)?
        .map(|v| v != 0)
        .unwrap_or(random_default);

    if !randomize {
        // fixed order by position already
    } else if intelligent_spacing && max_run_per_tag > 0 {
        // CDC §8: Intelligent spacing to avoid clustering
        let items: Vec<(String, Vec<String>)> = qs
            .iter()
            .map(|(qid, _pos, tags, _choices)| (qid.clone(), tags.clone()))
            .collect();
        question_ids = crate::randomize::intelligent_shuffle(&items, seed_arr, min_tag_spacing);
    } else if max_run_per_tag == 0 {
        // pure Fisher–Yates (deterministic)
        crate::randomize::shuffle_fy_in_place(&mut question_ids, seed_arr);
    } else {
        // tag-aware anti-repetition (deterministic "bag")
        let items: Vec<(String, Vec<String>)> = qs
            .iter()
            .map(|(qid, _pos, tags, _choices)| (qid.clone(), tags.clone()))
            .collect();
        question_ids = crate::randomize::tag_bag_order(&items, seed_arr, max_run_per_tag);
    }

    // choices order map (qid -> ordered choice ids)
    let mut choice_map = serde_json::Map::new();
    for (qid, _pos, _tags, choice_ids) in qs.iter() {
        let per_q_seed =
            crate::crypto::sha256_bytes(&[seed_arr.to_vec(), qid.as_bytes().to_vec()].concat());
        let seed_u64 = u64::from_le_bytes(per_q_seed[0..8].try_into().unwrap());
        let mut ids = choice_ids.clone();
        crate::randomize::shuffle_with_seed(&mut ids, seed_u64);
        choice_map.insert(qid.clone(), serde_json::to_value(ids).unwrap_or(json!([])));
    }

    Ok((
        serde_json::to_string(&question_ids).map_err(internal_err)?,
        serde_json::to_string(&choice_map).map_err(internal_err)?,
    ))
}

fn make_unlock_token(
    state: &crate::state::AppState,
    exam_version_id: &str,
    attempt_id: &str,
    window_index: i64,
    max_progress: i64,
) -> Result<UnlockTokenV1, AppError> {
    // derive window key
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let seed_b64: String = conn
        .query_row(
            "SELECT attempt_seed_b64 FROM attempts WHERE attempt_id=?1",
            params![attempt_id],
            |r| r.get::<_, String>(0),
        )
        .map_err(internal_err)?;
    let seed_bytes = decode_seed_b64(&seed_b64)?;
    let exam_version_key =
        crate::crypto::derive_exam_version_key(&state.root_secret, exam_version_id)
            .map_err(internal_err_any)?;
    let attempt_key = crate::crypto::derive_attempt_key(&exam_version_key, attempt_id, &seed_bytes)
        .map_err(internal_err_any)?;
    let window_key =
        crate::crypto::derive_window_key(&attempt_key, window_index).map_err(internal_err_any)?;

    let now = now_ms();
    let payload = UnlockTokenPayloadV1 {
        token_version: 1,
        attempt_id: attempt_id.to_string(),
        exam_version_id: exam_version_id.to_string(),
        window_index,
        issued_at_ms: now,
        expires_at_ms: now + (state.cfg.exam.unlock_token_ttl_ms as i64),
        max_progress,
        window_key_b64: b64_std_encode(&window_key),
    };
    let payload_bytes = serde_json::to_vec(&payload).map_err(internal_err)?;
    let payload_b64 = b64_std_encode(&payload_bytes);
    let sig_b64 = crate::crypto::sign_ed25519_b64(&state.signing_key, &payload_bytes);

    Ok(UnlockTokenV1 {
        token_v: 1,
        kid: state.cfg.security.ed25519_kid.clone(),
        payload_b64,
        sig_b64,
    })
}

fn compute_answers_commitment_sha256_b64(
    conn: &mut rusqlite::Connection,
    exam_version_id: &str,
    attempt_id: &str,
    q_order_json: &str,
) -> Result<String, AppError> {
    let q_order: Vec<String> = serde_json::from_str(q_order_json).map_err(internal_err)?;

    // Fetch question meta (type and choice mapping for TF boolean fallback)
    let mut qmeta = Vec::with_capacity(q_order.len());
    for qid in q_order.iter() {
        let (qtype, choices_json) = conn
            .query_row(
                "SELECT qtype, choices_json FROM questions WHERE question_id=?1 AND exam_version_id=?2",
                params![qid, exam_version_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .map_err(internal_err)?;
        qmeta.push((qid.clone(), qtype, choices_json));
    }

    // Fetch answers by question_index
    let mut amap: std::collections::HashMap<i64, Value> = std::collections::HashMap::new();
    let mut stmt = conn
        .prepare("SELECT question_index, answer_json FROM attempt_answers WHERE attempt_id=?1")
        .map_err(internal_err)?;
    let rows = stmt
        .query_map(params![attempt_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(internal_err)?;
    for row in rows {
        let (idx, aj) = row.map_err(internal_err)?;
        let v: Value = serde_json::from_str(&aj).unwrap_or(json!({}));
        amap.insert(idx, v);
    }

    // Encode answers_canonical_v1
    let mut out: Vec<u8> = Vec::new();
    for (i, (qid, qtype, choices_json)) in qmeta.iter().enumerate() {
        // qid len + bytes
        let qid_bytes = qid.as_bytes();
        out.extend_from_slice(&(qid_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(qid_bytes);

        let tcode: u8 = match qtype.as_str() {
            "SCQ" => 1,
            "MCQ" => 2,
            "TF" => 3,
            _ => 0,
        };
        out.push(tcode);

        let ans = amap.get(&(i as i64)).cloned().unwrap_or(json!({}));
        match qtype.as_str() {
            "MCQ" => {
                let mut ids: Vec<String> = ans
                    .get("choice_ids")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_else(|| Vec::new());
                ids.sort();
                out.extend_from_slice(&(ids.len() as u16).to_le_bytes());
                for cid in ids {
                    let b = cid.as_bytes();
                    out.extend_from_slice(&(b.len() as u16).to_le_bytes());
                    out.extend_from_slice(b);
                }
            }
            "SCQ" | "TF" => {
                // accept {"choice_id": "..."} or {"value": true/false} (TF legacy)
                let mut cid_opt: Option<String> = ans
                    .get("choice_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if cid_opt.is_none() && qtype == "TF" {
                    if let Some(v) = ans.get("value").and_then(|v| v.as_bool()) {
                        // map bool to choice_id using choices order: assume labels "Vrai"/"Faux" or index 0/1
                        let choices: Vec<Value> =
                            serde_json::from_str(choices_json).unwrap_or_default();
                        let idx = if v { 0 } else { 1 };
                        if let Some(choice) = choices.get(idx) {
                            cid_opt = choice
                                .get("id")
                                .and_then(|x| x.as_str())
                                .map(|s| s.to_string());
                        }
                    }
                }
                if let Some(cid) = cid_opt {
                    let b = cid.as_bytes();
                    out.extend_from_slice(&(b.len() as u16).to_le_bytes());
                    out.extend_from_slice(b);
                } else {
                    out.extend_from_slice(&0u16.to_le_bytes());
                }
            }
            _ => {
                out.extend_from_slice(&0u16.to_le_bytes());
            }
        }
    }

    Ok(crate::crypto::sha256_b64(&out))
}

fn score_visible_to_student(
    conn: &rusqlite::Connection,
    exam_version_id: &str,
) -> Result<bool, AppError> {
    Ok(conn
        .query_row(
            "SELECT score_visible_to_student FROM exam_versions WHERE exam_version_id=?1",
            params![exam_version_id],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(internal_err)?
        .unwrap_or(0)
        != 0)
}

fn maybe_student_score_milli(
    conn: &rusqlite::Connection,
    exam_version_id: &str,
    attempt_id: &str,
) -> Result<Option<i64>, AppError> {
    if !score_visible_to_student(conn, exam_version_id)? {
        return Ok(None);
    }

    let total = conn
        .query_row(
            "SELECT score_total_milli FROM attempt_grades WHERE attempt_id=?1 AND revision_id=0",
            params![attempt_id],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(internal_err)?
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Grade not found."))?;

    Ok(Some(total))
}

pub(crate) fn compute_and_store_grade(
    conn: &rusqlite::Connection,
    exam_version_id: &str,
    attempt_id: &str,
    revision_id: i64,
    algo_version: &str,
) -> Result<(i64, i64), AppError> {
    // NOTE: Use conn within a transaction in caller.
    // Fetch order
    let q_order_json: String = conn
        .query_row(
            "SELECT question_order_json FROM attempts WHERE attempt_id=?1",
            params![attempt_id],
            |r| r.get::<_, String>(0),
        )
        .map_err(internal_err)?;
    let q_order: Vec<String> = serde_json::from_str(&q_order_json).map_err(internal_err)?;

    // fetch answers
    let mut amap: std::collections::HashMap<i64, Value> = std::collections::HashMap::new();
    let mut stmt = conn
        .prepare("SELECT question_index, answer_json FROM attempt_answers WHERE attempt_id=?1")
        .map_err(internal_err)?;
    let rows = stmt
        .query_map(params![attempt_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(internal_err)?;
    for row in rows {
        let (idx, aj) = row.map_err(internal_err)?;
        let v: Value = serde_json::from_str(&aj).unwrap_or(json!({}));
        amap.insert(idx, v);
    }

    let mut total: i64 = 0;
    let mut max: i64 = 0;

    // inputs hash = sha256 of (exam_version_id + attempt_id + canonical answers hash + question answer keys)
    let mut inputs = Vec::new();
    inputs.extend_from_slice(exam_version_id.as_bytes());
    inputs.extend_from_slice(attempt_id.as_bytes());

    for (i, qid) in q_order.iter().enumerate() {
        let (qtype, answer_json, weight_milli) = conn
            .query_row(
                "SELECT qtype, answer_json, weight_milli FROM questions WHERE question_id=?1 AND exam_version_id=?2",
                params![qid, exam_version_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)),
            )
            .map_err(internal_err)?;
        max += weight_milli;
        inputs.extend_from_slice(qid.as_bytes());
        inputs.extend_from_slice(answer_json.as_bytes());

        let ans = amap.get(&(i as i64)).cloned().unwrap_or(json!({}));
        let score_i = score_question(&qtype, &answer_json, weight_milli, &ans)?;
        total += score_i;
    }

    let percent_x10: i64 = if max > 0 {
        // rounded to 0.1%
        ((total * 1000) + (max / 2)) / max
    } else {
        0
    };

    let inputs_hash_b64 = crate::crypto::sha256_b64(&inputs);

    conn.execute(
        r#"INSERT INTO attempt_grades(attempt_id, revision_id, score_total_milli, score_max_milli, percent_x10, computed_at_ms, algo_version, inputs_hash_b64)
           VALUES(?1,?2,?3,?4,?5,?6,?7,?8)"#,
        params![attempt_id, revision_id, total, max, percent_x10, now_ms(), algo_version, inputs_hash_b64],
    )
    .map_err(internal_err)?;

    Ok((total, max))
}

pub(crate) fn score_question(
    qtype: &str,
    answer_key_json: &str,
    weight_milli: i64,
    student_ans: &Value,
) -> Result<i64, AppError> {
    match qtype {
        "SCQ" => {
            let correct = serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
            let correct_id = correct
                .get("scq_choice_id")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let chosen = student_ans
                .get("choice_id")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            Ok(if !correct_id.is_empty() && chosen == correct_id {
                weight_milli
            } else {
                0
            })
        }
        "TF" => {
            let correct = serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
            let correct_id = correct
                .get("tf_choice_id")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let chosen = student_ans
                .get("choice_id")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            Ok(if !correct_id.is_empty() && chosen == correct_id {
                weight_milli
            } else {
                0
            })
        }
        "MCQ" => {
            let correct = serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
            let correct_ids: Vec<String> = correct
                .get("mcq_choice_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_else(|| Vec::new());
            if correct_ids.is_empty() {
                return Ok(0);
            }
            let num_correct = correct_ids.len() as i64;
            let correct_set: std::collections::HashSet<String> = correct_ids.into_iter().collect();

            let chosen_ids: Vec<String> = student_ans
                .get("choice_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_else(|| Vec::new());
            let chosen_set: std::collections::HashSet<String> = chosen_ids.into_iter().collect();

            let correct_selected = chosen_set.intersection(&correct_set).count() as i64;
            let wrong_selected = chosen_set.difference(&correct_set).count() as i64;
            let raw = std::cmp::max(0, correct_selected - wrong_selected);
            let mut pts = (weight_milli * raw) / num_correct;
            if pts < 0 {
                pts = 0;
            }
            if pts > weight_milli {
                pts = weight_milli;
            }
            Ok(pts)
        }
        "ORD" => {
            // Ordering: partial credit based on correct positions
            let correct = serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
            let correct_ids: Vec<String> = correct
                .get("ord_ordered_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_else(|| Vec::new());
            if correct_ids.is_empty() {
                return Ok(0);
            }

            let student_ids: Vec<String> = student_ans
                .get("ordered_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_else(|| Vec::new());

            // Validate student answer has correct length
            if student_ids.len() != correct_ids.len() {
                return Ok(0);
            }

            // Count correct positions
            let correct_positions = correct_ids
                .iter()
                .zip(student_ids.iter())
                .filter(|(a, b)| a == b)
                .count() as i64;

            let partial_score = (correct_positions * weight_milli) / correct_ids.len() as i64;
            Ok(partial_score)
        }
        "SHORT" => {
            // Short answer: exact match with optional case-insensitive and trim
            let correct = serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
            let accepted_answers: Vec<String> = correct
                .get("short_accepted_answers")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_else(|| Vec::new());
            let case_sensitive = correct
                .get("short_case_sensitive")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let trim_whitespace = correct
                .get("short_trim_whitespace")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);

            let student_text = student_ans
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let normalized = if trim_whitespace {
                student_text.trim()
            } else {
                student_text
            };

            let is_correct = accepted_answers.iter().any(|accepted| {
                if case_sensitive {
                    accepted == normalized
                } else {
                    accepted.to_lowercase() == normalized.to_lowercase()
                }
            });

            Ok(if is_correct { weight_milli } else { 0 })
        }
        "MATCH" => {
            // Matching: partial credit based on correct pairs
            let correct = serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
            let empty_pairs = vec![];
            let correct_pairs = correct
                .get("match_pairs")
                .and_then(|v| v.as_array())
                .unwrap_or(&empty_pairs);
            if correct_pairs.is_empty() {
                return Ok(0);
            }

            let empty_student_pairs = vec![];
            let student_pairs = student_ans
                .get("pairs")
                .and_then(|v| v.as_array())
                .unwrap_or(&empty_student_pairs);

            let correct_count = correct_pairs
                .iter()
                .filter(|cp| {
                    let left_id = cp.get("left_id").and_then(|v| v.as_str()).unwrap_or("");
                    let right_id = cp.get("right_id").and_then(|v| v.as_str()).unwrap_or("");
                    student_pairs.iter().any(|sp| {
                        sp.get("left_id").and_then(|v| v.as_str()).unwrap_or("") == left_id
                            && sp.get("right_id").and_then(|v| v.as_str()).unwrap_or("") == right_id
                    })
                })
                .count() as i64;

            let partial_score = (correct_count * weight_milli) / correct_pairs.len() as i64;
            Ok(partial_score)
        }
        "FILL" => {
            // Fill in the blank: all blanks must be correct
            let correct = serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
            let empty_blanks = vec![];
            let correct_blanks = correct
                .get("fill_blanks")
                .and_then(|v| v.as_array())
                .unwrap_or(&empty_blanks);
            if correct_blanks.is_empty() {
                return Ok(0);
            }

            let empty_student_blanks = vec![];
            let student_blanks = student_ans
                .get("blanks")
                .and_then(|v| v.as_array())
                .unwrap_or(&empty_student_blanks);
            if student_blanks.len() != correct_blanks.len() {
                return Ok(0);
            }

            let mut correct_count = 0i64;
            for (idx, correct_blank) in correct_blanks.iter().enumerate() {
                let accepted_answers: Vec<String> = correct_blank
                    .get("accepted_answers")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_else(|| Vec::new());
                let case_sensitive = correct_blank
                    .get("case_sensitive")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                if let Some(student_blank) = student_blanks.get(idx) {
                    let student_text = student_blank
                        .get("value")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim();

                    let is_correct = accepted_answers.iter().any(|accepted| {
                        if case_sensitive {
                            accepted == student_text
                        } else {
                            accepted.to_lowercase() == student_text.to_lowercase()
                        }
                    });

                    if is_correct {
                        correct_count += 1;
                    }
                }
            }

            // Partial credit based on correct blanks
            let partial_score = (correct_count * weight_milli) / correct_blanks.len() as i64;
            Ok(partial_score)
        }
        "NUMERIC" => {
            // Numeric: check if within tolerance
            let correct = serde_json::from_str::<Value>(answer_key_json).unwrap_or(json!({}));
            let correct_value = correct
                .get("numeric_value")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let tolerance = correct
                .get("numeric_tolerance")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let tolerance_type = correct
                .get("numeric_tolerance_type")
                .and_then(|v| v.as_str())
                .unwrap_or("Absolute");

            let student_value = student_ans
                .get("value")
                .and_then(|v| v.as_f64())
                .unwrap_or(f64::NAN);
            if student_value.is_nan() {
                return Ok(0);
            }

            let is_correct = match tolerance_type {
                "Percentage" => {
                    // Avoid division by zero: if correct_value is near 0, convert percentage to absolute
                    if correct_value.abs() < 1e-10 {
                        (student_value - correct_value).abs() <= (tolerance / 100.0)
                    } else {
                        (student_value - correct_value).abs()
                            <= (correct_value.abs() * tolerance / 100.0)
                    }
                }
                _ => (student_value - correct_value).abs() <= tolerance,
            };

            Ok(if is_correct { weight_milli } else { 0 })
        }
        _ => Ok(0),
    }
}

fn record_violation(
    state: &crate::state::AppState,
    conn: &mut rusqlite::Connection,
    exam_version_id: &str,
    attempt_id: &str,
    actor: &AuthContext,
    kind: &str,
    payload: &Value,
) -> Result<(), AppError> {
    // increment counter and store event (bounded)
    let now = now_ms();
    let tx = conn.transaction().map_err(internal_err)?;
    let violations: i64 = tx
        .query_row(
            "SELECT violations FROM attempts WHERE attempt_id=?1",
            params![attempt_id],
            |r| r.get(0),
        )
        .map_err(internal_err)?;
    let new_v = violations + 1;
    tx.execute(
        "UPDATE attempts SET violations=?1 WHERE attempt_id=?2",
        params![new_v, attempt_id],
    )
    .map_err(internal_err)?;

    let event_id = format!("evt_{}", Uuid::new_v4());
    tx.execute(
        "INSERT INTO attempt_events(event_id, attempt_id, ts_ms, kind, payload_json) VALUES(?1,?2,?3,?4,?5)",
        params![event_id, attempt_id, now, kind, payload.to_string()],
    )
    .map_err(internal_err)?;

    // auto-seal if threshold reached
    if (new_v as u32) >= state.cfg.exam.auto_seal_violations_max {
        // best-effort auto seal without client hash
        // (strict: do it in a dedicated function; v1 keeps simple)
        let _ = auto_seal_attempt(
            state,
            tx,
            exam_version_id,
            attempt_id,
            "policy:violations_max",
            actor,
        );
        return Ok(());
    }

    tx.commit().map_err(internal_err)?;
    Ok(())
}

fn auto_seal_attempt(
    state: &crate::state::AppState,
    tx: rusqlite::Transaction,
    exam_version_id: &str,
    attempt_id: &str,
    reason: &str,
    actor: &AuthContext,
) -> Result<(), AppError> {
    let now = now_ms();

    let updated = tx
        .execute(
            "UPDATE attempts SET state='AUTO_SEALED', sealed_at_ms=?1, sealed_reason=?2 WHERE attempt_id=?3 AND state IN ('PREOPEN','ACTIVE','LOCKDOWN')",
            params![now, reason, attempt_id],
        )
        .map_err(internal_err)?;
    if updated != 1 {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "bad_state",
            "Attempt not in a sealable state.",
        ));
    }

    // Compute score (server-side) best-effort; do not leak details.
    let _ = compute_and_store_grade(&tx, exam_version_id, attempt_id, 0, "grade_algo_v1");

    // Audit (append-only hash chain) first so receipt can include the chain head.
    let audit_chain_head = crate::audit::append_event(
        &tx,
        Some(actor),
        "req_auto",
        "attempt.auto_sealed",
        Some("attempt"),
        Some(attempt_id),
        &json!({"exam_version_id": exam_version_id, "reason": reason}).to_string(),
    )
    .unwrap_or_else(|_| "audit_unknown".to_string());

    // Receipt if missing (idempotent).
    let existing = tx
        .query_row(
            "SELECT 1 FROM attempt_seal_receipts WHERE attempt_id=?1",
            params![attempt_id],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(internal_err)?;
    if existing.is_none() {
        // Pull pack sha + seed (best-effort for pack sha if missing).
        let (pack_path_opt, pack_sha_b64_opt, seed_b64): (Option<String>, Option<String>, String) = tx
            .query_row(
                "SELECT pack_path, pack_sha256_b64, attempt_seed_b64 FROM attempts WHERE attempt_id=?1",
                params![attempt_id],
                |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?)),
            )
            .map_err(internal_err)?;

        let mut pack_sha256_b64 = pack_sha_b64_opt
            .clone()
            .unwrap_or_else(|| "unknown".to_string());
        if pack_sha_b64_opt.is_none() {
            if let Some(p) = pack_path_opt.as_deref() {
                if let Ok(bytes) = fs::read(p) {
                    pack_sha256_b64 = crate::crypto::sha256_b64(&bytes);
                }
            }
        }

        let seed_bytes = b64_std_decode(&seed_b64).map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "bad_seed",
                "Invalid attempt seed.",
            )
        })?;
        let random_seed_commitment = crate::crypto::sha256_b64(&seed_bytes);

        let score_milli_for_student = if score_visible_to_student(&tx, exam_version_id)
            .unwrap_or(false)
        {
            tx.query_row(
                "SELECT score_total_milli FROM attempt_grades WHERE attempt_id=?1 AND revision_id=0",
                params![attempt_id],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .map_err(internal_err)?
        } else {
            None
        };

        let receipt = ReceiptV1 {
            schema: "receipt_v1".to_string(),
            attempt_id: attempt_id.to_string(),
            exam_version_id: exam_version_id.to_string(),
            user_id: actor.user_id,
            sealed_at_ms: now,
            score_milli: score_milli_for_student,
            pack_sha256_b64: pack_sha256_b64.clone(),
            random_seed_commitment,
            audit_chain_head,
        };
        let receipt_bytes = serde_json::to_vec(&receipt).map_err(internal_err)?;
        let payload_b64 = b64_std_encode(&receipt_bytes);
        let sig_b64 = crate::crypto::sign_ed25519_b64(&state.signing_key, &receipt_bytes);

        let _ = tx.execute(
            "INSERT INTO attempt_seal_receipts(attempt_id, receipt_v, kid, payload_b64, sig_b64, created_at_ms) VALUES(?1,1,?2,?3,?4,?5)",
            params![attempt_id, state.cfg.security.ed25519_kid, payload_b64, sig_b64, now],
        );
    }

    tx.commit().map_err(internal_err)?;
    Ok(())
}

fn internal_err<E: std::fmt::Debug>(_e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "Internal error.",
    )
}

fn internal_err_any<E: std::fmt::Debug>(_e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "Internal error.",
    )
}
