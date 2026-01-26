use crate::error::AppError;
use crate::models::{AutosaveRequest, AutosaveResponse};
use axum::http::StatusCode;
use rusqlite::{params, OptionalExtension};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{timeout, Duration, Instant};

/// A single autosave mutation to be executed by the group-commit writer.
#[derive(Debug)]
pub struct AutosaveJob {
    pub attempt_id: String,
    pub exam_version_id: String,
    pub ctx: crate::models::AuthContext,
    pub writer_token: String,
    pub request_id: String,
    pub body: AutosaveRequest,
    pub respond_to: oneshot::Sender<Result<AutosaveResponse, AppError>>,
}

/// Spawn the autosave writer loop when group-commit is enabled.
/// The receiver is owned by the background task.
pub fn spawn_autosave_writer(state: crate::state::AppState, rx: mpsc::Receiver<AutosaveJob>) {
    tokio::spawn(async move {
        autosave_writer_loop(state, rx).await;
    });
}

async fn autosave_writer_loop(state: crate::state::AppState, mut rx: mpsc::Receiver<AutosaveJob>) {
    let window_ms = state
        .cfg
        .cdc
        .durability
        .autosave_group_commit_window_ms
        .max(1);
    let max_batch = state
        .cfg
        .cdc
        .durability
        .autosave_group_commit_max_batch
        .max(1) as usize;

    loop {
        let Some(first) = rx.recv().await else {
            return;
        };
        let mut batch: Vec<AutosaveJob> = Vec::with_capacity(max_batch.min(32));
        batch.push(first);

        let deadline = Instant::now() + Duration::from_millis(window_ms);

        while batch.len() < max_batch {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let remaining = deadline - now;
            match timeout(remaining, rx.recv()).await {
                Ok(Some(job)) => batch.push(job),
                Ok(None) => break,
                Err(_) => break, // window elapsed
            }
        }

        let st2 = state.clone();
        // Use spawn_blocking: rusqlite is blocking and we want to keep tokio threads responsive.
        let _ =
            tokio::task::spawn_blocking(move || process_autosave_batch_blocking(&st2, batch)).await;
    }
}

fn status_locked() -> StatusCode {
    StatusCode::from_u16(423).expect("valid status code")
}

fn internal_err<E: std::fmt::Display>(e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        format!("Internal error: {}", e),
    )
}

fn process_autosave_batch_blocking(state: &crate::state::AppState, batch: Vec<AutosaveJob>) {
    use crate::db::conn as db_conn;

    let mut conn = match db_conn(&state.db) {
        Ok(c) => c,
        Err(e) => {
            let err = internal_err(e);
            for job in batch {
                let _ = job.respond_to.send(Err(err_for_all(&err)));
            }
            return;
        }
    };

    let now = crate::util::now_ms();

    // Keep the durable "kind" compatible with the legacy autosave path.
    let kind = "autosave";

    crate::metrics::inc_autosave_gc("batches_total");
    crate::metrics::observe_autosave_gc("batch_size", batch.len() as u64);

    let t_tx = std::time::Instant::now();
    let result_vec: Result<Vec<Result<AutosaveResponse, AppError>>, AppError> =
        crate::db::tx_durable_kind(&mut conn, kind, |tx| {
            let mut out: Vec<Result<AutosaveResponse, AppError>> = Vec::with_capacity(batch.len());
            for (i, job) in batch.iter().enumerate() {
                let sp = format!("as_sp_{}", i);
                // Savepoint isolates per-job failures without losing the batch transaction benefits.
                tx.execute(&format!("SAVEPOINT {}", sp), params![])
                    .map_err(internal_err)?;

                let one = apply_one_autosave_in_tx(tx, state, job, now);

                match one {
                    Ok(resp) => {
                        tx.execute(&format!("RELEASE {}", sp), params![])
                            .map_err(internal_err)?;
                        out.push(Ok(resp));
                    }
                    Err(e) => {
                        // Roll back just this job's changes, keep others.
                        let _ = tx.execute(&format!("ROLLBACK TO {}", sp), params![]);
                        let _ = tx.execute(&format!("RELEASE {}", sp), params![]);
                        out.push(Err(e));
                    }
                }
            }
            Ok(out)
        });

    let tx_ms = t_tx.elapsed().as_millis() as u64;
    crate::metrics::observe_autosave_gc("batch_tx_ms", tx_ms);

    match result_vec {
        Ok(per_job) => {
            for (job, r) in batch.into_iter().zip(per_job.into_iter()) {
                let _ = job.respond_to.send(r);
                let new = state
                    .autosave_gc_queue_depth
                    .fetch_sub(1, std::sync::atomic::Ordering::Relaxed)
                    - 1;
                crate::metrics::set_autosave_gc_gauge("queue_depth", new.max(0));
            }
        }
        Err(e) => {
            // If the outer transaction fails (begin/commit), nothing is durable.
            for job in batch {
                let _ = job.respond_to.send(Err(err_for_all(&e)));
                let new = state
                    .autosave_gc_queue_depth
                    .fetch_sub(1, std::sync::atomic::Ordering::Relaxed)
                    - 1;
                crate::metrics::set_autosave_gc_gauge("queue_depth", new.max(0));
            }
        }
    }
}

fn err_for_all(e: &AppError) -> AppError {
    // AppError isn't Clone; re-create a coarse equivalent for fanout.
    let mut out = AppError::new(e.http, "internal", e.message.clone());
    if let Some(ms) = e.retry_after_ms {
        out = out.with_retry_after_ms(ms);
    }
    out
}

fn apply_one_autosave_in_tx(
    tx: &rusqlite::Transaction,
    state: &crate::state::AppState,
    job: &AutosaveJob,
    now_ms: i64,
) -> Result<AutosaveResponse, AppError> {
    use crate::exam_state::{require_state, AttemptState};

    // Re-check idempotency inside the batch transaction (race-safe).
    if let Some((_status, cached)) = crate::http::idempotency::read_cached_tx::<AutosaveResponse>(
        tx,
        &job.attempt_id,
        &job.request_id,
        "/exam/autosave",
    )? {
        return Ok(cached);
    }

    // Validate attempt + writer.
    let row = tx
        .query_row(
            r#"SELECT state, writer_token, last_client_seq, heartbeat_secret_b64
               FROM attempts WHERE attempt_id=?1 AND exam_version_id=?2 AND user_id=?3"#,
            params![job.attempt_id, job.exam_version_id, job.ctx.user_id],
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

    let (astate, writer_db, last_client_seq_i64, hb_secret_b64) =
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

    // Key endpoints should flush heartbeat RAM (best effort) when durable mode is batch/none.
    maybe_flush_heartbeat_ram_best_effort(tx, &job.attempt_id, state);

    if writer_db.as_deref() != Some(&job.writer_token) {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "writer_conflict",
            "Single-writer token invalid.",
        ));
    }

    if job.body.answers.len() > 10 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "too_many_answers",
            "Max 10 answers per batch.",
        ));
    }

    let last_client_seq = last_client_seq_i64.max(0) as u64;
    if job.body.client_seq <= last_client_seq {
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
        job.body.attempt_id,
        job.body.client_seq,
        job.body.client_now_ms,
        job.body.answers.len()
    );
    let provided = crate::native::b64_decode_32(&job.body.hmac_b64).map_err(|_| {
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
    for a in job.body.answers.iter() {
        tx.execute(
            r#"INSERT INTO attempt_answers(attempt_id, question_index, answer_json, updated_at_ms)
               VALUES(?1,?2,?3,?4)
               ON CONFLICT(attempt_id, question_index)
               DO UPDATE SET answer_json=excluded.answer_json, updated_at_ms=excluded.updated_at_ms"#,
            params![job.body.attempt_id, a.question_index, a.answer.to_string(), now_ms],
        )
        .map_err(internal_err)?;
    }

    tx.execute(
        "UPDATE attempts SET last_client_seq=?1, last_server_ack_seq=?1 WHERE attempt_id=?2",
        params![job.body.client_seq as i64, job.body.attempt_id],
    )
    .map_err(internal_err)?;

    // Audit (same transaction). Never store answers in audit payload.
    crate::audit::append_event(
        tx,
        Some(&job.ctx),
        &job.request_id,
        "autosave",
        Some("attempt"),
        Some(&job.attempt_id),
        &serde_json::json!({"exam_version_id": job.exam_version_id, "answers_len": job.body.answers.len()}).to_string(),
    )
    .map_err(internal_err)?;

    let resp = AutosaveResponse {
        attempt_id: job.attempt_id.clone(),
        last_server_ack_seq: job.body.client_seq,
        server_now_ms: now_ms,
        request_id: job.request_id.clone(),
    };

    let path = format!("/exam/{}/autosave", job.exam_version_id);

    crate::http::idempotency::insert_cached_tx(
        tx,
        &job.attempt_id,
        &job.request_id,
        "POST",
        &path,
        now_ms,
        200,
        &resp,
    )?;

    Ok(resp)
}

fn maybe_flush_heartbeat_ram_best_effort(
    tx: &rusqlite::Transaction,
    attempt_id: &str,
    state: &crate::state::AppState,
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
            cur.last_flush_ms = crate::util::now_ms();
        }
    }
}
