#![allow(dead_code)]

use crate::error::AppError;
use crate::models::{AuthContext, ExamDraftQuestionV1, ExamDraftV1, Role};
use crate::state::AppState;
use crate::util::{b64url_encode, now_ms};
use axum::body::{boxed, Body};
use axum::extract::{Extension, Path, State};
use axum::http::{header, StatusCode};
use axum::response::Response;
use axum::Json;
use rand_core::{OsRng, RngCore};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

pub fn router() -> axum::Router<crate::state::AppState> {
    use axum::routing::{get, post, put};
    axum::Router::new()
        .route("/admin/qcm", post(post_upsert_draft))
        .route("/admin/qcm/:exam_id/publish", post(post_publish))
        .route("/admin/exam/:exam_version_id/arm", post(post_arm))
        .route("/admin/exam/:exam_version_id/start", post(post_start))
        .route("/admin/exam/:exam_version_id/close", post(post_close))
        .route("/admin/exam/:exam_version_id/incident", post(post_incident))
        .route("/admin/allowlist/images", post(post_allowlist_images))
        .route(
            "/admin/exam/:exam_version_id/access_link",
            post(crate::access_links::post_create_access_link),
        )
        .route(
            "/admin/exam/:exam_version_id/access_links",
            get(crate::access_links::get_list_access_links),
        )
        .route(
            "/admin/access_link/:link_id/revoke",
            post(crate::access_links::post_revoke_access_link),
        )
        .route(
            "/admin/access_link/:link_id/qr",
            get(crate::access_links::get_access_link_qr),
        )
        .route("/admin/stats", get(get_stats))
        .route("/admin/exams", get(get_exams))
        .route(
            "/admin/exam/:exam_version_id/draft",
            get(get_exam_draft).post(post_exam_draft),
        )
        .route(
            "/admin/exam/:exam_version_id/draft/validate",
            post(post_validate_exam_draft),
        )
        .route(
            "/admin/exam/:exam_version_id/export_draft.json",
            get(get_export_exam_draft),
        )
        .route("/admin/qcm/:exam_version_id/export", get(export_qcm))
        .route("/admin/exam/import_draft", post(post_import_draft))
        .route("/admin/qcm/import", post(post_import_qcm))
        .route("/admin/cohorts", post(post_create_cohort).get(get_cohorts))
        .route("/admin/cohorts/:cohort_id/members", get(get_cohort_members))
        .route(
            "/admin/cohorts/:cohort_id/import_csv",
            post(post_import_csv),
        )
        .route("/admin/users/:user_id/disable", post(post_disable_user))
        .route(
            "/admin/users/:user_id/accommodations",
            put(put_user_accommodations).get(get_user_accommodations),
        )
        .route("/admin/qcm/:exam_version_id/preview", get(get_preview))
}

#[derive(Debug, Deserialize)]
pub struct UpsertDraftRequest {
    pub exam_id: Option<String>,
    pub draft: ExamDraftV1,
}

#[derive(Debug, Serialize)]
pub struct UpsertDraftResponse {
    pub exam_id: String,
}

pub async fn post_upsert_draft(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Json(body): Json<UpsertDraftRequest>,
) -> Result<Json<UpsertDraftResponse>, AppError> {
    // ctx already enforced by middleware (require_admin)
    let ctx = ctx;
    validate_draft(&body.draft)?;

    let exam_id = body
        .exam_id
        .unwrap_or_else(|| format!("exam_{}", Uuid::new_v4()));
    let now = now_ms();
    let draft_json = serde_json::to_string(&body.draft).map_err(internal_err)?;

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let exists = conn
        .query_row(
            "SELECT 1 FROM exams WHERE exam_id=?1",
            params![exam_id],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(internal_err)?
        .is_some();

    if exists {
        conn.execute(
            "UPDATE exams SET title=?1, duration_ms=?2, question_order_random=?3, draft_json=?4, updated_at_ms=?5 WHERE exam_id=?6",
            params![
                body.draft.title,
                body.draft.duration_ms,
                if body.draft.question_order_random { 1 } else { 0 },
                draft_json,
                now,
                exam_id
            ],
        )
        .map_err(internal_err)?;
        audit(
            &conn,
            Some(&ctx),
            "exam.draft_updated",
            Some("exam"),
            Some(&exam_id),
            &json!({}).to_string(),
        )?;
    } else {
        conn.execute(
            "INSERT INTO exams(exam_id, title, duration_ms, question_order_random, draft_json, created_at_ms, updated_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                exam_id,
                body.draft.title,
                body.draft.duration_ms,
                if body.draft.question_order_random { 1 } else { 0 },
                draft_json,
                now,
                now
            ],
        )
        .map_err(internal_err)?;
        audit(
            &conn,
            Some(&ctx),
            "exam.draft_created",
            Some("exam"),
            Some(&exam_id),
            &json!({}).to_string(),
        )?;
    }

    Ok(Json(UpsertDraftResponse { exam_id }))
}

#[derive(Debug, Serialize)]
pub struct PublishResponse {
    pub exam_version_id: String,
    pub state: String,
}

pub async fn post_publish(
    State(state): State<crate::state::AppState>,
    Path(exam_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<PublishResponse>, AppError> {
    // ctx already enforced by middleware (require_admin)
    let ctx = ctx;

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let draft_json: String = conn
        .query_row(
            "SELECT draft_json FROM exams WHERE exam_id=?1",
            params![exam_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal_err)?
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Exam not found."))?;

    let draft: ExamDraftV1 = serde_json::from_str(&draft_json).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Draft parse error.",
        )
    })?;
    validate_draft(&draft)?;

    let version_num: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version_num),0)+1 FROM exam_versions WHERE exam_id=?1",
            params![exam_id],
            |r| r.get::<_, i64>(0),
        )
        .map_err(internal_err)?;

    let exam_version_id = format!("ev_{}", Uuid::new_v4());
    let now = now_ms();

    let tx = conn.transaction().map_err(internal_err)?;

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
            state.cfg.exam.window_size as i64,
            if draft.score_visible_to_student { 1 } else { 0 },
            now,
            ctx.user_id
        ],
    )
    .map_err(internal_err)?;

    // Insert questions
    for (pos, q) in draft.questions.iter().enumerate() {
        insert_question(&tx, &exam_version_id, pos as i64, q)?;
    }

    audit(
        &tx,
        Some(&ctx),
        "exam_version.published",
        Some("exam_version"),
        Some(&exam_version_id),
        &json!({"exam_id": exam_id, "version_num": version_num}).to_string(),
    )?;

    tx.commit().map_err(internal_err)?;

    Ok(Json(PublishResponse {
        exam_version_id,
        state: "PREOPEN".to_string(),
    }))
}

fn insert_question(
    conn: &rusqlite::Connection,
    exam_version_id: &str,
    position: i64,
    q: &ExamDraftQuestionV1,
) -> Result<(), AppError> {
    let question_id = format!("q_{}", Uuid::new_v4());
    let qtype = q.qtype.clone();
    let stem = q.stem.clone();
    let weight = q.weight_milli.unwrap_or(10_000);
    if !(1000..=100000).contains(&weight) {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_weight",
            "Invalid weight_milli.",
        ));
    }
    if q.choices.len() < 2 || q.choices.len() > 12 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_choices",
            "Invalid choices count.",
        ));
    }
    if qtype == "TF" && q.choices.len() != 2 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_choices",
            "TF requires exactly 2 choices.",
        ));
    }
    // generate choices with ids
    let mut choices: Vec<Value> = Vec::new();
    for ch in q.choices.iter() {
        let cid = format!("c_{}", Uuid::new_v4());
        choices.push(json!({"id": cid, "label": ch.text}));
    }

    // build answer key based on indices/bool in draft
    let answer_key = build_answer_key(&qtype, &q.answer, &choices)?;

    let tags_json = serde_json::to_string(&q.tags).unwrap_or("[]".to_string());
    let choices_json = serde_json::to_string(&choices).map_err(internal_err)?;
    let answer_json = serde_json::to_string(&answer_key).map_err(internal_err)?;
    let explanation = q.explanation.as_deref();

    conn.execute(
        r#"INSERT INTO questions(question_id, exam_version_id, qtype, stem, choices_json, answer_json, explanation, tags_json, weight_milli, position)
           VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)"#,
        params![question_id, exam_version_id, qtype, stem, choices_json, answer_json, explanation, tags_json, weight, position],
    )
    .map_err(internal_err)?;

    Ok(())
}

fn build_answer_key(
    qtype: &str,
    draft_answer: &Value,
    choices: &[Value],
) -> Result<Value, AppError> {
    match qtype {
        "SCQ" => {
            let idx = draft_answer
                .get("scq_index")
                .and_then(|v| v.as_i64())
                .ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "SCQ answer requires scq_index.",
                    )
                })?;
            let choice = choices.get(idx as usize).ok_or_else(|| {
                AppError::new(
                    StatusCode::BAD_REQUEST,
                    "invalid_answer",
                    "SCQ index out of range.",
                )
            })?;
            let cid = choice.get("id").and_then(|v| v.as_str()).unwrap_or("");
            Ok(json!({"scq_choice_id": cid}))
        }
        "TF" => {
            let val = draft_answer
                .get("tf_value")
                .and_then(|v| v.as_bool())
                .ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "TF answer requires tf_value.",
                    )
                })?;
            let idx = if val { 0 } else { 1 };
            let choice = choices.get(idx).ok_or_else(|| {
                AppError::new(
                    StatusCode::BAD_REQUEST,
                    "invalid_answer",
                    "TF requires 2 choices.",
                )
            })?;
            let cid = choice.get("id").and_then(|v| v.as_str()).unwrap_or("");
            Ok(json!({"tf_choice_id": cid}))
        }
        "MCQ" => {
            let arr = draft_answer
                .get("mcq_indices")
                .and_then(|v| v.as_array())
                .ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "MCQ answer requires mcq_indices.",
                    )
                })?;
            let mut ids: Vec<String> = Vec::new();
            for v in arr {
                let idx = v.as_i64().ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "MCQ indices must be integers.",
                    )
                })?;
                let choice = choices.get(idx as usize).ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "MCQ index out of range.",
                    )
                })?;
                let cid = choice.get("id").and_then(|v| v.as_str()).unwrap_or("");
                ids.push(cid.to_string());
            }
            ids.sort();
            ids.dedup();
            Ok(json!({"mcq_choice_ids": ids}))
        }
        "ORD" => {
            // Ordering: expects "ord_indices" array with correct order
            let arr = draft_answer
                .get("ord_indices")
                .and_then(|v| v.as_array())
                .ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "ORD answer requires ord_indices.",
                    )
                })?;
            let mut ids: Vec<String> = Vec::new();
            for v in arr {
                let idx = v.as_i64().ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "ORD indices must be integers.",
                    )
                })?;
                let choice = choices.get(idx as usize).ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "ORD index out of range.",
                    )
                })?;
                let cid = choice.get("id").and_then(|v| v.as_str()).unwrap_or("");
                ids.push(cid.to_string());
            }
            Ok(json!({"ord_ordered_ids": ids}))
        }
        "SHORT" => {
            // Short answer: expects "accepted_answers" array, "case_sensitive" bool, "trim_whitespace" bool
            let accepted = draft_answer
                .get("accepted_answers")
                .and_then(|v| v.as_array())
                .ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "SHORT answer requires accepted_answers array.",
                    )
                })?;
            let accepted_strs: Vec<String> = accepted
                .iter()
                .filter_map(|v| v.as_str())
                .map(|s| s.to_string())
                .collect();
            if accepted_strs.is_empty() {
                return Err(AppError::new(
                    StatusCode::BAD_REQUEST,
                    "invalid_answer",
                    "SHORT answer requires at least one accepted answer.",
                ));
            }
            let case_sensitive = draft_answer
                .get("case_sensitive")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let trim_whitespace = draft_answer
                .get("trim_whitespace")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            Ok(json!({
                "short_accepted_answers": accepted_strs,
                "short_case_sensitive": case_sensitive,
                "short_trim_whitespace": trim_whitespace
            }))
        }
        "MATCH" => {
            // Matching: expects "pairs" array with {left_index, right_index}
            let pairs = draft_answer
                .get("pairs")
                .and_then(|v| v.as_array())
                .ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "MATCH answer requires pairs array.",
                    )
                })?;
            let mut pair_objs: Vec<Value> = Vec::new();
            for p in pairs {
                let left_idx = p
                    .get("left_index")
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| {
                        AppError::new(
                            StatusCode::BAD_REQUEST,
                            "invalid_answer",
                            "MATCH pair requires left_index.",
                        )
                    })?;
                let right_idx = p
                    .get("right_index")
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| {
                        AppError::new(
                            StatusCode::BAD_REQUEST,
                            "invalid_answer",
                            "MATCH pair requires right_index.",
                        )
                    })?;
                let left_choice = choices.get(left_idx as usize).ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "MATCH left_index out of range.",
                    )
                })?;
                let right_choice = choices.get(right_idx as usize).ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "MATCH right_index out of range.",
                    )
                })?;
                let left_id = left_choice.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let right_id = right_choice
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                pair_objs.push(json!({"left_id": left_id, "right_id": right_id}));
            }
            Ok(json!({"match_pairs": pair_objs}))
        }
        "FILL" => {
            // Fill in the blank: expects "blanks" array with {blank_id, accepted_answers, case_sensitive}
            let blanks = draft_answer
                .get("blanks")
                .and_then(|v| v.as_array())
                .ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "FILL answer requires blanks array.",
                    )
                })?;
            let mut blank_objs: Vec<Value> = Vec::new();
            for (idx, b) in blanks.iter().enumerate() {
                let accepted = b
                    .get("accepted_answers")
                    .and_then(|v| v.as_array())
                    .ok_or_else(|| {
                        AppError::new(
                            StatusCode::BAD_REQUEST,
                            "invalid_answer",
                            "FILL blank requires accepted_answers.",
                        )
                    })?;
                let accepted_strs: Vec<String> = accepted
                    .iter()
                    .filter_map(|v| v.as_str())
                    .map(|s| s.to_string())
                    .collect();
                if accepted_strs.is_empty() {
                    return Err(AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "FILL blank requires at least one accepted answer.",
                    ));
                }
                let case_sensitive = b
                    .get("case_sensitive")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                blank_objs.push(json!({
                    "blank_id": format!("blank_{}", idx),
                    "accepted_answers": accepted_strs,
                    "case_sensitive": case_sensitive
                }));
            }
            Ok(json!({"fill_blanks": blank_objs}))
        }
        "NUMERIC" => {
            // Numeric: expects "value" (f64), "tolerance" (f64), "tolerance_type" ("Absolute" | "Percentage")
            let value = draft_answer
                .get("value")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "NUMERIC answer requires value.",
                    )
                })?;
            let tolerance = draft_answer
                .get("tolerance")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| {
                    AppError::new(
                        StatusCode::BAD_REQUEST,
                        "invalid_answer",
                        "NUMERIC answer requires tolerance.",
                    )
                })?;
            let tolerance_type = draft_answer
                .get("tolerance_type")
                .and_then(|v| v.as_str())
                .unwrap_or("Absolute");
            if tolerance_type != "Absolute" && tolerance_type != "Percentage" {
                return Err(AppError::new(
                    StatusCode::BAD_REQUEST,
                    "invalid_answer",
                    "NUMERIC tolerance_type must be 'Absolute' or 'Percentage'.",
                ));
            }
            Ok(json!({
                "numeric_value": value,
                "numeric_tolerance": tolerance,
                "numeric_tolerance_type": tolerance_type
            }))
        }
        _ => Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_type",
            "Invalid question type.",
        )),
    }
}

#[derive(Debug, Serialize)]
pub struct SimpleOk {
    pub ok: bool,
    pub state: String,
}

pub async fn post_arm(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<SimpleOk>, AppError> {
    // ctx already enforced by middleware (require_admin)
    let ctx = ctx;
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let updated = conn
        .execute(
            "UPDATE exam_versions SET state='ARMED' WHERE exam_version_id=?1 AND state='PREOPEN'",
            params![exam_version_id],
        )
        .map_err(internal_err)?;
    if updated != 1 {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "invalid_state",
            "Cannot arm from current state.",
        ));
    }
    audit(
        &conn,
        Some(&ctx),
        "exam_version.armed",
        Some("exam_version"),
        Some(&exam_version_id),
        &json!({}).to_string(),
    )?;
    Ok(Json(SimpleOk {
        ok: true,
        state: "ARMED".to_string(),
    }))
}

pub async fn post_start(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<SimpleOk>, AppError> {
    // ctx already enforced by middleware (require_admin)
    let ctx = ctx;
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Prevent multiple concurrent runs for the same exam_version_id.
    let open_run: Option<String> = conn
        .query_row(
            "SELECT run_id FROM exam_runs WHERE exam_version_id=?1 AND closed_at_ms IS NULL ORDER BY started_at_ms DESC LIMIT 1",
            params![exam_version_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal_err)?;
    if open_run.is_some() {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "run_already_open",
            "An active exam session already exists.",
        ));
    }

    let updated = conn
        .execute(
            "UPDATE exam_versions SET state='RUNNING' WHERE exam_version_id=?1 AND state='ARMED'",
            params![exam_version_id],
        )
        .map_err(internal_err)?;
    if updated != 1 {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "invalid_state",
            "Cannot start from current state.",
        ));
    }

    // Create exam run
    let now = now_ms();
    let run_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO exam_runs(run_id, exam_version_id, started_at_ms, closed_at_ms, started_by_user_id)
         VALUES (?1,?2,?3,NULL,?4)",
        params![run_id, exam_version_id, now, ctx.user_id],
    )
    .map_err(internal_err)?;

    audit(
        &conn,
        Some(&ctx),
        "exam_version.started",
        Some("exam_version"),
        Some(&exam_version_id),
        &json!({ "run_id": run_id }).to_string(),
    )?;
    Ok(Json(SimpleOk {
        ok: true,
        state: "RUNNING".to_string(),
    }))
}

pub async fn post_close(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<SimpleOk>, AppError> {
    // ctx already enforced by middleware (require_admin)
    let ctx = ctx;
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let updated = conn
        .execute(
            "UPDATE exam_versions SET state='CLOSED' WHERE exam_version_id=?1 AND state IN ('PREOPEN','ARMED','RUNNING')",
            params![exam_version_id],
        )
        .map_err(internal_err)?;
    if updated != 1 {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "invalid_state",
            "Cannot close from current state.",
        ));
    }

    // Close currently active run if any.
    let now = now_ms();
    let _ = conn.execute(
        "UPDATE exam_runs SET closed_at_ms=?1 WHERE exam_version_id=?2 AND closed_at_ms IS NULL",
        params![now, exam_version_id],
    );

    audit(
        &conn,
        Some(&ctx),
        "exam_version.closed",
        Some("exam_version"),
        Some(&exam_version_id),
        &json!({}).to_string(),
    )?;
    Ok(Json(SimpleOk {
        ok: true,
        state: "CLOSED".to_string(),
    }))
}

#[derive(Debug, Deserialize)]
pub struct IncidentRequest {
    pub enable: bool,
}

pub async fn post_incident(
    State(state): State<AppState>,
    Path(exam_version_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
    Json(body): Json<IncidentRequest>,
) -> Result<Json<SimpleOk>, AppError> {
    // ctx already enforced by middleware (require_admin)
    let ctx = ctx;
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    conn.execute(
        "UPDATE exam_versions SET incident_mode=?1 WHERE exam_version_id=?2",
        params![if body.enable { 1 } else { 0 }, exam_version_id],
    )
    .map_err(internal_err)?;
    audit(
        &conn,
        Some(&ctx),
        "exam_version.incident",
        Some("exam_version"),
        Some(&exam_version_id),
        &json!({"enable": body.enable}).to_string(),
    )?;
    Ok(Json(SimpleOk {
        ok: true,
        state: "OK".to_string(),
    }))
}

#[derive(Debug, Deserialize)]
pub struct AllowlistImagesRequest {
    pub hosts: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct AllowlistImagesResponse {
    pub ok: bool,
    pub count: usize,
}

pub async fn post_allowlist_images(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Json(body): Json<AllowlistImagesRequest>,
) -> Result<Json<AllowlistImagesResponse>, AppError> {
    // ctx already enforced by middleware (require_admin)
    let ctx = ctx;
    if body.hosts.len() > 200 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "too_many_hosts",
            "Too many hosts.",
        ));
    }
    let mut cleaned: Vec<String> = Vec::new();
    for h in body.hosts.iter() {
        let host = h.trim().to_lowercase();
        if host.is_empty() {
            continue;
        }
        if host.contains("://") || host.contains("/") || host.contains("\\") {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_host",
                "Hosts must be bare hostnames.",
            ));
        }
        cleaned.push(host);
    }
    cleaned.sort();
    cleaned.dedup();

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let tx = conn.transaction().map_err(internal_err)?;
    tx.execute("DELETE FROM allowlist_images", [])
        .map_err(internal_err)?;
    for host in cleaned.iter() {
        tx.execute(
            "INSERT INTO allowlist_images(host, created_at_ms, created_by_user_id) VALUES(?1,?2,?3)",
            params![host, now_ms(), ctx.user_id],
        )
        .map_err(internal_err)?;
    }
    audit(
        &tx,
        Some(&ctx),
        "training.allowlist_updated",
        Some("allowlist_images"),
        None,
        &json!({"count": cleaned.len()}).to_string(),
    )?;
    tx.commit().map_err(internal_err)?;

    Ok(Json(AllowlistImagesResponse {
        ok: true,
        count: cleaned.len(),
    }))
}

#[derive(Debug, Serialize)]
pub struct StatsResponse {
    pub server_now_ms: i64,
    pub users: i64,
    pub exams: i64,
    pub exam_versions: i64,
    pub attempts_total: i64,
    pub attempts_active: i64,
}

pub async fn get_stats(
    State(state): State<crate::state::AppState>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<StatsResponse>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let users = conn
        .query_row("SELECT COUNT(1) FROM users", [], |r| r.get::<_, i64>(0))
        .map_err(internal_err)?;
    let exams = conn
        .query_row("SELECT COUNT(1) FROM exams", [], |r| r.get::<_, i64>(0))
        .map_err(internal_err)?;
    let versions = conn
        .query_row("SELECT COUNT(1) FROM exam_versions", [], |r| {
            r.get::<_, i64>(0)
        })
        .map_err(internal_err)?;
    let attempts_total = conn
        .query_row("SELECT COUNT(1) FROM attempts", [], |r| r.get::<_, i64>(0))
        .map_err(internal_err)?;
    let attempts_active = conn
        .query_row(
            "SELECT COUNT(1) FROM attempts WHERE state IN ('PREOPEN','ACTIVE','LOCKDOWN')",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(internal_err)?;
    Ok(Json(StatsResponse {
        server_now_ms: now_ms(),
        users,
        exams,
        exam_versions: versions,
        attempts_total,
        attempts_active,
    }))
}

// --- admin item editor (draft) ---

#[derive(Debug, Serialize)]
pub struct AdminExamRow {
    pub exam_id: String,
    pub title: String,
    pub updated_at_ms: i64,
    pub version_count: i64,
    pub latest_exam_version_id: Option<String>,
}

pub async fn get_exams(
    State(state): State<crate::state::AppState>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<Vec<AdminExamRow>>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let mut stmt = conn
        .prepare(
            r#"SELECT e.exam_id, e.title, e.updated_at_ms,
                      (SELECT COUNT(1) FROM exam_versions ev WHERE ev.exam_id = e.exam_id) AS version_count,
                      (SELECT ev.exam_version_id FROM exam_versions ev WHERE ev.exam_id = e.exam_id ORDER BY ev.created_at_ms DESC LIMIT 1) AS latest_ev
               FROM exams e
               ORDER BY e.updated_at_ms DESC"#,
        )
        .map_err(internal_err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(AdminExamRow {
                exam_id: r.get(0)?,
                title: r.get(1)?,
                updated_at_ms: r.get(2)?,
                version_count: r.get(3)?,
                latest_exam_version_id: r.get(4)?,
            })
        })
        .map_err(internal_err)?;
    let mut out: Vec<AdminExamRow> = Vec::new();
    for row in rows {
        out.push(row.map_err(internal_err)?);
    }
    Ok(Json(out))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftSettingsV1 {
    pub question_order_random: bool,
    #[serde(default)]
    pub score_visible_to_student: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminDraftChoiceV1 {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AdminDraftCorrectV1 {
    SCQ { choice_id: String },
    MCQ { choice_ids: Vec<String> },
    TF { value: bool },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminDraftItemV1 {
    pub qtype: String, // SCQ|MCQ|TF
    pub stem: String,
    #[serde(default)]
    pub choices: Vec<AdminDraftChoiceV1>,
    pub correct: AdminDraftCorrectV1,
    #[serde(default)]
    pub explanation: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub weight_milli: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminDraftV1 {
    pub title: String,
    pub duration_ms: i64,
    pub settings: DraftSettingsV1,
    pub items: Vec<AdminDraftItemV1>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminDraftExportV1 {
    pub format: String, // "qcm-exam-draft-v1"
    pub draft: AdminDraftV1,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub path: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct DraftGetResponse {
    pub exam_id: String,
    #[serde(flatten)]
    pub draft: AdminDraftV1,
}

#[derive(Debug, Serialize)]
pub struct DraftValidateResponse {
    pub ok: bool,
    pub errors: Vec<ValidationIssue>,
}

fn resolve_exam_id(conn: &rusqlite::Connection, id: &str) -> Result<String, AppError> {
    // Prefer exam_version_id mapping, fallback to treating id as exam_id.
    if let Some(exam_id) = conn
        .query_row(
            "SELECT exam_id FROM exam_versions WHERE exam_version_id=?1",
            params![id],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(internal_err)?
    {
        return Ok(exam_id);
    }
    if let Some(exam_id) = conn
        .query_row(
            "SELECT exam_id FROM exams WHERE exam_id=?1",
            params![id],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(internal_err)?
    {
        return Ok(exam_id);
    }
    Err(AppError::new(
        StatusCode::NOT_FOUND,
        "not_found",
        "Exam not found.",
    ))
}

fn load_exam_draft(conn: &rusqlite::Connection, exam_id: &str) -> Result<ExamDraftV1, AppError> {
    let draft_json: String = conn
        .query_row(
            "SELECT draft_json FROM exams WHERE exam_id=?1",
            params![exam_id],
            |r| r.get(0),
        )
        .map_err(internal_err)?;
    let draft: ExamDraftV1 = serde_json::from_str(&draft_json).map_err(|_| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_draft_json",
            "Draft JSON is invalid.",
        )
    })?;
    Ok(draft)
}

fn to_admin_draft(d: &ExamDraftV1) -> AdminDraftV1 {
    let mut items: Vec<AdminDraftItemV1> = Vec::with_capacity(d.questions.len());
    for q in d.questions.iter() {
        let mut choices: Vec<AdminDraftChoiceV1> = Vec::new();
        for ch in q.choices.iter() {
            let id = format!("c_{}", Uuid::new_v4().simple());
            choices.push(AdminDraftChoiceV1 {
                id,
                text: ch.text.clone(),
            });
        }
        let correct = match q.qtype.as_str() {
            "SCQ" => {
                let idx = q
                    .answer
                    .get("scq_index")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0)
                    .max(0) as usize;
                let choice_id = choices
                    .get(idx)
                    .map(|c| c.id.clone())
                    .unwrap_or_else(|| choices.get(0).map(|c| c.id.clone()).unwrap_or_default());
                AdminDraftCorrectV1::SCQ { choice_id }
            }
            "MCQ" => {
                let mut ids: Vec<String> = Vec::new();
                if let Some(arr) = q.answer.get("mcq_indices").and_then(|v| v.as_array()) {
                    for v in arr {
                        if let Some(i) = v.as_i64() {
                            let iu = i.max(0) as usize;
                            if let Some(ch) = choices.get(iu) {
                                ids.push(ch.id.clone());
                            }
                        }
                    }
                }
                if ids.is_empty() {
                    if let Some(ch) = choices.get(0) {
                        ids.push(ch.id.clone());
                    }
                }
                AdminDraftCorrectV1::MCQ { choice_ids: ids }
            }
            "TF" => {
                let v = q
                    .answer
                    .get("tf_value")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                AdminDraftCorrectV1::TF { value: v }
            }
            _ => AdminDraftCorrectV1::SCQ {
                choice_id: choices.get(0).map(|c| c.id.clone()).unwrap_or_default(),
            },
        };
        items.push(AdminDraftItemV1 {
            qtype: q.qtype.clone(),
            stem: q.stem.clone(),
            choices,
            correct,
            explanation: q.explanation.clone(),
            tags: q.tags.clone(),
            weight_milli: q.weight_milli,
        });
    }

    AdminDraftV1 {
        title: d.title.clone(),
        duration_ms: d.duration_ms,
        settings: DraftSettingsV1 {
            question_order_random: d.question_order_random,
            score_visible_to_student: d.score_visible_to_student,
        },
        items,
    }
}

fn validate_admin_draft(d: &AdminDraftV1) -> Vec<ValidationIssue> {
    let mut issues: Vec<ValidationIssue> = Vec::new();
    let title = d.title.trim();
    if title.is_empty() {
        issues.push(ValidationIssue {
            path: "title".to_string(),
            code: "empty".to_string(),
            message: "Le titre est requis.".to_string(),
        });
    }
    if d.title.len() > 200 {
        issues.push(ValidationIssue {
            path: "title".to_string(),
            code: "too_long".to_string(),
            message: "Titre trop long (max 200).".to_string(),
        });
    }
    if d.duration_ms <= 0 || d.duration_ms > 24 * 60 * 60 * 1000 {
        issues.push(ValidationIssue {
            path: "duration_ms".to_string(),
            code: "invalid".to_string(),
            message: "Durée invalide.".to_string(),
        });
    }
    if d.items.is_empty() {
        issues.push(ValidationIssue {
            path: "items".to_string(),
            code: "empty".to_string(),
            message: "Au moins une question est requise.".to_string(),
        });
        return issues;
    }
    if d.items.len() > 5000 {
        issues.push(ValidationIssue {
            path: "items".to_string(),
            code: "too_many".to_string(),
            message: "Trop de questions (max 5000).".to_string(),
        });
    }

    for (qi, it) in d.items.iter().enumerate() {
        let base = format!("items[{}]", qi);
        let qt = it.qtype.as_str();
        if qt != "SCQ" && qt != "MCQ" && qt != "TF" {
            issues.push(ValidationIssue {
                path: format!("{}.qtype", base),
                code: "invalid".to_string(),
                message: "Type invalide (SCQ/MCQ/TF).".to_string(),
            });
        }
        if it.stem.trim().is_empty() {
            issues.push(ValidationIssue {
                path: format!("{}.stem", base),
                code: "empty".to_string(),
                message: "Énoncé requis.".to_string(),
            });
        }
        if it.stem.len() > 32000 {
            issues.push(ValidationIssue {
                path: format!("{}.stem", base),
                code: "too_long".to_string(),
                message: "Énoncé trop long (max 32000).".to_string(),
            });
        }
        if let Some(expl) = it.explanation.as_deref() {
            if expl.len() > 8000 {
                issues.push(ValidationIssue {
                    path: format!("{}.explanation", base),
                    code: "too_long".to_string(),
                    message: "Explication trop longue (max 8000).".to_string(),
                });
            }
        }

        if qt == "SCQ" || qt == "MCQ" || qt == "TF" {
            if it.choices.len() < 2 || it.choices.len() > 12 {
                issues.push(ValidationIssue {
                    path: format!("{}.choices", base),
                    code: "invalid_len".to_string(),
                    message: "Nombre de choix invalide (2..12).".to_string(),
                });
            }
            if qt == "TF" && it.choices.len() != 2 {
                issues.push(ValidationIssue {
                    path: format!("{}.choices", base),
                    code: "invalid_len".to_string(),
                    message: "TF requiert exactement 2 choix.".to_string(),
                });
            }
            use std::collections::HashSet;
            let mut seen: HashSet<&str> = HashSet::new();
            for (ci, ch) in it.choices.iter().enumerate() {
                if ch.id.trim().is_empty() {
                    issues.push(ValidationIssue {
                        path: format!("{}.choices[{}].id", base, ci),
                        code: "empty".to_string(),
                        message: "id requis.".to_string(),
                    });
                }
                if !seen.insert(ch.id.as_str()) {
                    issues.push(ValidationIssue {
                        path: format!("{}.choices[{}].id", base, ci),
                        code: "duplicate".to_string(),
                        message: "id dupliqué.".to_string(),
                    });
                }
                if ch.text.trim().is_empty() {
                    issues.push(ValidationIssue {
                        path: format!("{}.choices[{}].text", base, ci),
                        code: "empty".to_string(),
                        message: "Texte de choix requis.".to_string(),
                    });
                }
                if ch.text.len() > 8000 {
                    issues.push(ValidationIssue {
                        path: format!("{}.choices[{}].text", base, ci),
                        code: "too_long".to_string(),
                        message: "Texte de choix trop long (max 8000).".to_string(),
                    });
                }
            }
            let ids: Vec<&str> = it.choices.iter().map(|c| c.id.as_str()).collect();
            let id_set: std::collections::HashSet<&str> = ids.iter().copied().collect();

            match &it.correct {
                AdminDraftCorrectV1::SCQ { choice_id } => {
                    if qt != "SCQ" {
                        // allow but report
                        issues.push(ValidationIssue {
                            path: format!("{}.correct", base),
                            code: "mismatch".to_string(),
                            message: "Correct SCQ mais qtype != SCQ.".to_string(),
                        });
                    }
                    if !id_set.contains(choice_id.as_str()) {
                        issues.push(ValidationIssue {
                            path: format!("{}.correct.choice_id", base),
                            code: "unknown".to_string(),
                            message: "choice_id introuvable.".to_string(),
                        });
                    }
                }
                AdminDraftCorrectV1::MCQ { choice_ids } => {
                    if qt != "MCQ" {
                        issues.push(ValidationIssue {
                            path: format!("{}.correct", base),
                            code: "mismatch".to_string(),
                            message: "Correct MCQ mais qtype != MCQ.".to_string(),
                        });
                    }
                    if choice_ids.is_empty() {
                        issues.push(ValidationIssue {
                            path: format!("{}.correct.choice_ids", base),
                            code: "empty".to_string(),
                            message: "Au moins un choix correct requis.".to_string(),
                        });
                    }
                    let mut seen2: HashSet<&str> = HashSet::new();
                    for (k, cid) in choice_ids.iter().enumerate() {
                        if !seen2.insert(cid.as_str()) {
                            issues.push(ValidationIssue {
                                path: format!("{}.correct.choice_ids[{}]", base, k),
                                code: "duplicate".to_string(),
                                message: "choice_id dupliqué.".to_string(),
                            });
                        }
                        if !id_set.contains(cid.as_str()) {
                            issues.push(ValidationIssue {
                                path: format!("{}.correct.choice_ids[{}]", base, k),
                                code: "unknown".to_string(),
                                message: "choice_id introuvable.".to_string(),
                            });
                        }
                    }
                }
                AdminDraftCorrectV1::TF { value: _ } => {
                    if qt != "TF" {
                        issues.push(ValidationIssue {
                            path: format!("{}.correct", base),
                            code: "mismatch".to_string(),
                            message: "Correct TF mais qtype != TF.".to_string(),
                        });
                    }
                }
            }
        }

        if let Some(w) = it.weight_milli {
            if !(1000..=100000).contains(&w) {
                issues.push(ValidationIssue {
                    path: format!("{}.weight_milli", base),
                    code: "invalid".to_string(),
                    message: "weight_milli invalide (1000..100000).".to_string(),
                });
            }
        }
    }

    issues
}

fn admin_to_internal(d: &AdminDraftV1) -> Result<ExamDraftV1, AppError> {
    let mut questions: Vec<ExamDraftQuestionV1> = Vec::with_capacity(d.items.len());
    for it in d.items.iter() {
        let mut choices: Vec<crate::models::ExamDraftChoiceV1> = Vec::new();
        for ch in it.choices.iter() {
            choices.push(crate::models::ExamDraftChoiceV1 {
                text: ch.text.clone(),
            });
        }

        let answer = match &it.correct {
            AdminDraftCorrectV1::SCQ { choice_id } => {
                let idx = it
                    .choices
                    .iter()
                    .position(|c| c.id == *choice_id)
                    .unwrap_or(0) as i64;
                json!({"scq_index": idx})
            }
            AdminDraftCorrectV1::MCQ { choice_ids } => {
                let mut idxs: Vec<i64> = Vec::new();
                for cid in choice_ids.iter() {
                    if let Some(i) = it.choices.iter().position(|c| c.id == *cid) {
                        idxs.push(i as i64);
                    }
                }
                idxs.sort();
                idxs.dedup();
                json!({"mcq_indices": idxs})
            }
            AdminDraftCorrectV1::TF { value } => json!({"tf_value": *value}),
        };

        questions.push(ExamDraftQuestionV1 {
            qtype: it.qtype.clone(),
            stem: it.stem.clone(),
            choices,
            answer,
            explanation: it.explanation.clone(),
            tags: it.tags.clone(),
            weight_milli: it.weight_milli,
        });
    }

    Ok(ExamDraftV1 {
        schema: "exam_draft_v1".to_string(),
        title: d.title.clone(),
        duration_ms: d.duration_ms,
        question_order_random: d.settings.question_order_random,
        score_visible_to_student: d.settings.score_visible_to_student,
        questions,
    })
}

pub async fn get_exam_draft(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<DraftGetResponse>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let exam_id = resolve_exam_id(&conn, &exam_version_id)?;
    let draft = load_exam_draft(&conn, &exam_id)?;
    Ok(Json(DraftGetResponse {
        exam_id,
        draft: to_admin_draft(&draft),
    }))
}

pub async fn post_exam_draft(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
    Json(body): Json<AdminDraftV1>,
) -> Result<Json<SimpleOk>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let exam_id = resolve_exam_id(&conn, &exam_version_id)?;

    let errors = validate_admin_draft(&body);
    if !errors.is_empty() {
        return Err(
            AppError::new(StatusCode::BAD_REQUEST, "invalid_draft", "Draft invalide.")
                .with_details(json!({"errors": errors})),
        );
    }
    let internal = admin_to_internal(&body)?;
    // Reuse legacy validator to ensure publish compatibility.
    validate_draft(&internal)?;

    let now = now_ms();
    let draft_json = serde_json::to_string(&internal).map_err(internal_err)?;
    conn.execute(
        "UPDATE exams SET title=?1, duration_ms=?2, question_order_random=?3, draft_json=?4, updated_at_ms=?5 WHERE exam_id=?6",
        params![
            internal.title,
            internal.duration_ms,
            if internal.question_order_random { 1 } else { 0 },
            draft_json,
            now,
            exam_id
        ],
    )
    .map_err(internal_err)?;

    audit(
        &conn,
        Some(&ctx),
        "exam.draft_saved",
        Some("exam"),
        Some(&exam_id),
        &json!({}).to_string(),
    )?;
    Ok(Json(SimpleOk {
        ok: true,
        state: "OK".to_string(),
    }))
}

pub async fn post_validate_exam_draft(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<DraftValidateResponse>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let exam_id = resolve_exam_id(&conn, &exam_version_id)?;
    let draft = load_exam_draft(&conn, &exam_id)?;
    let admin = to_admin_draft(&draft);
    let errors = validate_admin_draft(&admin);
    Ok(Json(DraftValidateResponse {
        ok: errors.is_empty(),
        errors,
    }))
}

// CSV Export/Import Support

#[derive(Debug, Deserialize)]
pub struct ExportParams {
    pub format: Option<String>, // "csv" or "json", default: "json"
}

/// Convert AdminDraftV1 to CSV format
fn export_to_csv(draft: &AdminDraftV1) -> Result<String, AppError> {
    let mut wtr = csv::Writer::from_writer(vec![]);

    // Write header
    wtr.write_record(&[
        "question_id",
        "qtype",
        "stem",
        "choice_a",
        "choice_b",
        "choice_c",
        "choice_d",
        "choice_e",
        "correct_answer",
        "explanation",
        "tags",
        "weight_milli",
    ])
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "csv_write_error",
            &format!("CSV write error: {}", e),
        )
    })?;

    // Write each question
    for (idx, item) in draft.items.iter().enumerate() {
        let question_id = format!("q{}", idx + 1);

        // Pad choices to 5 elements
        let mut choices = vec!["".to_string(); 5];
        for (i, choice) in item.choices.iter().enumerate().take(5) {
            choices[i] = choice.text.clone();
        }

        // Format correct answer
        let correct_answer = match &item.correct {
            AdminDraftCorrectV1::SCQ { choice_id } => {
                // Find the choice index and convert to letter
                if let Some(idx) = item.choices.iter().position(|c| c.id == *choice_id) {
                    match idx {
                        0 => "A",
                        1 => "B",
                        2 => "C",
                        3 => "D",
                        4 => "E",
                        _ => "A",
                    }
                    .to_string()
                } else {
                    "A".to_string()
                }
            }
            AdminDraftCorrectV1::MCQ { choice_ids } => {
                let mut letters = Vec::new();
                for choice_id in choice_ids {
                    if let Some(idx) = item.choices.iter().position(|c| c.id == *choice_id) {
                        let letter = match idx {
                            0 => "A",
                            1 => "B",
                            2 => "C",
                            3 => "D",
                            4 => "E",
                            _ => continue,
                        };
                        letters.push(letter);
                    }
                }
                letters.join(",")
            }
            AdminDraftCorrectV1::TF { value } => if *value { "TRUE" } else { "FALSE" }.to_string(),
        };

        let explanation = item.explanation.as_deref().unwrap_or("");
        let tags = item.tags.join(";");
        let weight_milli = item.weight_milli.unwrap_or(1000).to_string();

        wtr.write_record(&[
            &question_id,
            &item.qtype,
            &item.stem,
            &choices[0],
            &choices[1],
            &choices[2],
            &choices[3],
            &choices[4],
            &correct_answer,
            explanation,
            &tags,
            &weight_milli,
        ])
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "csv_write_error",
                &format!("CSV write error: {}", e),
            )
        })?;
    }

    let csv_bytes = wtr.into_inner().map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "csv_write_error",
            &format!("CSV write error: {}", e),
        )
    })?;
    String::from_utf8(csv_bytes).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "csv_encode_error",
            &format!("CSV encoding error: {}", e),
        )
    })
}

#[derive(Debug, Serialize)]
pub struct ImportError {
    pub line: usize,
    pub field: String,
    pub message: String,
}

/// Parse CSV to AdminDraftV1
fn parse_csv_to_draft(
    data: &str,
    title: String,
    duration_ms: i64,
) -> Result<AdminDraftV1, Vec<ImportError>> {
    let mut rdr = csv::Reader::from_reader(data.as_bytes());
    let mut items = Vec::new();
    let mut errors = Vec::new();

    for (i, result) in rdr.records().enumerate() {
        let line = i + 2; // +1 for header, +1 for 1-indexed

        match result {
            Ok(record) => match parse_question_record(&record, line) {
                Ok(item) => items.push(item),
                Err(e) => errors.push(e),
            },
            Err(e) => {
                errors.push(ImportError {
                    line,
                    field: "row".to_string(),
                    message: format!("CSV parse error: {}", e),
                });
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok(AdminDraftV1 {
        title,
        duration_ms,
        settings: DraftSettingsV1 {
            question_order_random: false,
            score_visible_to_student: false,
        },
        items,
    })
}

fn parse_question_record(
    record: &csv::StringRecord,
    line: usize,
) -> Result<AdminDraftItemV1, ImportError> {
    let get_field = |idx: usize, field_name: &str| -> Result<String, ImportError> {
        record
            .get(idx)
            .map(|s| s.to_string())
            .ok_or_else(|| ImportError {
                line,
                field: field_name.to_string(),
                message: format!("Missing field: {}", field_name),
            })
    };

    // Parse fields
    let _question_id = get_field(0, "question_id")?;
    let qtype = get_field(1, "qtype")?;
    let stem = get_field(2, "stem")?;

    // Validate qtype
    if !["SCQ", "MCQ", "TF"].contains(&qtype.as_str()) {
        return Err(ImportError {
            line,
            field: "qtype".to_string(),
            message: format!("Invalid qtype: {}. Must be SCQ, MCQ, or TF.", qtype),
        });
    }

    // Parse choices (indices 3-7: choice_a to choice_e)
    let mut choices = Vec::new();
    let choice_letters = ["a", "b", "c", "d", "e"];
    for (idx, letter) in choice_letters.iter().enumerate() {
        if let Some(text) = record.get(3 + idx) {
            let text = text.trim().to_string();
            if !text.is_empty() {
                choices.push(AdminDraftChoiceV1 {
                    id: letter.to_string(),
                    text,
                });
            }
        }
    }

    // Parse correct answer
    let correct_answer_str = get_field(8, "correct_answer")?;
    let correct = parse_correct_answer(&correct_answer_str, &qtype, &choices, line)?;

    // Parse explanation
    let explanation = record.get(9).and_then(|s| {
        let s = s.trim();
        if s.is_empty() {
            None
        } else {
            Some(s.to_string())
        }
    });

    // Parse tags
    let tags: Vec<String> = record
        .get(10)
        .map(|s| {
            s.split(';')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect()
        })
        .unwrap_or_default();

    // Parse weight_milli
    let weight_milli = record
        .get(11)
        .and_then(|s| s.trim().parse::<i64>().ok())
        .or(Some(1000));

    Ok(AdminDraftItemV1 {
        qtype,
        stem,
        choices,
        correct,
        explanation,
        tags,
        weight_milli,
    })
}

fn parse_correct_answer(
    answer_str: &str,
    qtype: &str,
    choices: &[AdminDraftChoiceV1],
    line: usize,
) -> Result<AdminDraftCorrectV1, ImportError> {
    let answer_str = answer_str.trim().to_uppercase();

    match qtype {
        "SCQ" => {
            // Single letter like "A", "B", etc.
            if answer_str.len() != 1 {
                return Err(ImportError {
                    line,
                    field: "correct_answer".to_string(),
                    message: format!(
                        "SCQ answer must be a single letter (A-E), got: {}",
                        answer_str
                    ),
                });
            }

            let choice_idx = match answer_str.chars().next().unwrap() {
                'A' => 0,
                'B' => 1,
                'C' => 2,
                'D' => 3,
                'E' => 4,
                _ => {
                    return Err(ImportError {
                        line,
                        field: "correct_answer".to_string(),
                        message: format!("Invalid SCQ answer: {}. Must be A-E.", answer_str),
                    })
                }
            };

            if choice_idx >= choices.len() {
                return Err(ImportError {
                    line,
                    field: "correct_answer".to_string(),
                    message: format!("SCQ answer {} references non-existent choice.", answer_str),
                });
            }

            Ok(AdminDraftCorrectV1::SCQ {
                choice_id: choices[choice_idx].id.clone(),
            })
        }
        "MCQ" => {
            // Multiple letters like "A,C,E"
            let letters: Vec<&str> = answer_str.split(',').map(|s| s.trim()).collect();
            let mut choice_ids = Vec::new();

            for letter in letters {
                if letter.is_empty() {
                    continue;
                }

                if letter.len() != 1 {
                    return Err(ImportError {
                        line,
                        field: "correct_answer".to_string(),
                        message: format!("MCQ answer contains invalid letter: {}", letter),
                    });
                }

                let choice_idx = match letter.chars().next().unwrap() {
                    'A' => 0,
                    'B' => 1,
                    'C' => 2,
                    'D' => 3,
                    'E' => 4,
                    _ => {
                        return Err(ImportError {
                            line,
                            field: "correct_answer".to_string(),
                            message: format!("Invalid MCQ answer letter: {}. Must be A-E.", letter),
                        })
                    }
                };

                if choice_idx >= choices.len() {
                    return Err(ImportError {
                        line,
                        field: "correct_answer".to_string(),
                        message: format!("MCQ answer {} references non-existent choice.", letter),
                    });
                }

                choice_ids.push(choices[choice_idx].id.clone());
            }

            if choice_ids.is_empty() {
                return Err(ImportError {
                    line,
                    field: "correct_answer".to_string(),
                    message: "MCQ answer cannot be empty.".to_string(),
                });
            }

            Ok(AdminDraftCorrectV1::MCQ { choice_ids })
        }
        "TF" => {
            // "TRUE" or "FALSE"
            let value = match answer_str.as_str() {
                "TRUE" | "T" | "1" => true,
                "FALSE" | "F" | "0" => false,
                _ => {
                    return Err(ImportError {
                        line,
                        field: "correct_answer".to_string(),
                        message: format!("TF answer must be TRUE or FALSE, got: {}", answer_str),
                    })
                }
            };

            Ok(AdminDraftCorrectV1::TF { value })
        }
        _ => Err(ImportError {
            line,
            field: "qtype".to_string(),
            message: format!("Unknown question type: {}", qtype),
        }),
    }
}

pub async fn get_export_exam_draft(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Response, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let exam_id = resolve_exam_id(&conn, &exam_version_id)?;
    let draft = load_exam_draft(&conn, &exam_id)?;
    let payload = AdminDraftExportV1 {
        format: "qcm-exam-draft-v1".to_string(),
        draft: to_admin_draft(&draft),
    };
    let body = serde_json::to_string_pretty(&payload).map_err(internal_err)?;

    let mut resp = Response::new(boxed(Body::from(body)));
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json; charset=utf-8"),
    );
    let cd = format!("attachment; filename=\"{}_draft.json\"", exam_id);
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        header::HeaderValue::from_str(&cd)
            .unwrap_or(header::HeaderValue::from_static("attachment")),
    );
    Ok(resp)
}

// New export endpoint with format parameter
pub async fn export_qcm(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
    axum::extract::Query(params): axum::extract::Query<ExportParams>,
) -> Result<Response, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let exam_id = resolve_exam_id(&conn, &exam_version_id)?;
    let draft = load_exam_draft(&conn, &exam_id)?;
    let admin_draft = to_admin_draft(&draft);

    let format = params.format.as_deref().unwrap_or("json");

    match format {
        "csv" => {
            let csv_content = export_to_csv(&admin_draft)?;
            let mut resp = Response::new(boxed(Body::from(csv_content)));
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("text/csv; charset=utf-8"),
            );
            let cd = format!("attachment; filename=\"{}_draft.csv\"", exam_id);
            resp.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                header::HeaderValue::from_str(&cd)
                    .unwrap_or(header::HeaderValue::from_static("attachment")),
            );
            Ok(resp)
        }
        "json" | _ => {
            let payload = AdminDraftExportV1 {
                format: "qcm-exam-draft-v1".to_string(),
                draft: admin_draft,
            };
            let body = serde_json::to_string_pretty(&payload).map_err(internal_err)?;
            let mut resp = Response::new(boxed(Body::from(body)));
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("application/json; charset=utf-8"),
            );
            let cd = format!("attachment; filename=\"{}_draft.json\"", exam_id);
            resp.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                header::HeaderValue::from_str(&cd)
                    .unwrap_or(header::HeaderValue::from_static("attachment")),
            );
            Ok(resp)
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ImportDraftRequest {
    pub exam_version_id: Option<String>,
    pub json: String,
}

#[derive(Debug, Serialize)]
pub struct ImportDraftResponse {
    pub exam_id: String,
    pub exam_version_id: String, // for convenience (same as exam_id in this implementation)
}

pub async fn post_import_draft(
    State(state): State<crate::state::AppState>,
    Extension(ctx): Extension<AuthContext>,
    Json(body): Json<ImportDraftRequest>,
) -> Result<Json<ImportDraftResponse>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let txt = body.json.trim();
    if txt.is_empty() || txt.len() > 5_000_000 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_json",
            "JSON vide ou trop gros.",
        ));
    }

    // Accept either wrapper {format,draft} or the bare draft object.
    let parsed: Value = serde_json::from_str(txt)
        .map_err(|_| AppError::new(StatusCode::BAD_REQUEST, "invalid_json", "JSON invalide."))?;
    let draft_obj: AdminDraftV1 = if parsed.get("format").and_then(|v| v.as_str())
        == Some("qcm-exam-draft-v1")
        && parsed.get("draft").is_some()
    {
        serde_json::from_value(parsed.get("draft").cloned().unwrap()).map_err(|_| {
            AppError::new(StatusCode::BAD_REQUEST, "invalid_json", "Draft invalide.")
        })?
    } else {
        serde_json::from_value(parsed).map_err(|_| {
            AppError::new(StatusCode::BAD_REQUEST, "invalid_json", "Draft invalide.")
        })?
    };

    let errors = validate_admin_draft(&draft_obj);
    if !errors.is_empty() {
        return Err(
            AppError::new(StatusCode::BAD_REQUEST, "invalid_draft", "Draft invalide.")
                .with_details(json!({"errors": errors})),
        );
    }
    let internal = admin_to_internal(&draft_obj)?;
    validate_draft(&internal)?;

    let exam_id = format!("exam_{}", Uuid::new_v4());
    let now = now_ms();
    let draft_json = serde_json::to_string(&internal).map_err(internal_err)?;
    conn.execute(
        "INSERT INTO exams(exam_id, title, duration_ms, question_order_random, draft_json, created_at_ms, updated_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![
            exam_id,
            internal.title,
            internal.duration_ms,
            if internal.question_order_random { 1 } else { 0 },
            draft_json,
            now,
            now
        ],
    )
    .map_err(internal_err)?;
    audit(
        &conn,
        Some(&ctx),
        "exam.draft_imported",
        Some("exam"),
        Some(&exam_id),
        &json!({}).to_string(),
    )?;
    Ok(Json(ImportDraftResponse {
        exam_version_id: exam_id.clone(),
        exam_id,
    }))
}

// New import endpoint supporting CSV and JSON
#[derive(Debug, Deserialize)]
pub struct ImportQcmRequest {
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    pub duration_ms: i64,
    #[serde(default)]
    pub mode: Option<String>,
    pub format: String, // "csv" or "json"
    pub data: String,   // Content CSV or JSON
}

#[derive(Debug, Serialize)]
pub struct ImportQcmResponse {
    pub success: bool,
    pub exam_version_id: Option<String>,
    pub questions_imported: usize,
    #[serde(default)]
    pub errors: Vec<ImportError>,
}

pub async fn post_import_qcm(
    State(state): State<crate::state::AppState>,
    Extension(ctx): Extension<AuthContext>,
    Json(body): Json<ImportQcmRequest>,
) -> Result<Json<ImportQcmResponse>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Parse based on format
    let draft_obj = match body.format.as_str() {
        "csv" => match parse_csv_to_draft(&body.data, body.title.clone(), body.duration_ms) {
            Ok(draft) => draft,
            Err(errors) => {
                return Ok(Json(ImportQcmResponse {
                    success: false,
                    exam_version_id: None,
                    questions_imported: 0,
                    errors,
                }));
            }
        },
        "json" => {
            let txt = body.data.trim();
            if txt.is_empty() || txt.len() > 5_000_000 {
                return Err(AppError::new(
                    StatusCode::BAD_REQUEST,
                    "invalid_json",
                    "JSON vide ou trop gros.",
                ));
            }

            // Accept either wrapper {format,draft} or the bare draft object.
            let parsed: Value = serde_json::from_str(txt).map_err(|_| {
                AppError::new(StatusCode::BAD_REQUEST, "invalid_json", "JSON invalide.")
            })?;

            if parsed.get("format").and_then(|v| v.as_str()) == Some("qcm-exam-draft-v1")
                && parsed.get("draft").is_some()
            {
                serde_json::from_value(parsed.get("draft").cloned().unwrap()).map_err(|_| {
                    AppError::new(StatusCode::BAD_REQUEST, "invalid_json", "Draft invalide.")
                })?
            } else {
                serde_json::from_value(parsed).map_err(|_| {
                    AppError::new(StatusCode::BAD_REQUEST, "invalid_json", "Draft invalide.")
                })?
            }
        }
        _ => {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_format",
                "Format doit être 'csv' ou 'json'.",
            ));
        }
    };

    // Validate
    let validation_errors = validate_admin_draft(&draft_obj);
    if !validation_errors.is_empty() {
        let import_errors: Vec<ImportError> = validation_errors
            .into_iter()
            .map(|ve| ImportError {
                line: 0,
                field: ve.path,
                message: ve.message,
            })
            .collect();
        return Ok(Json(ImportQcmResponse {
            success: false,
            exam_version_id: None,
            questions_imported: 0,
            errors: import_errors,
        }));
    }

    let internal = admin_to_internal(&draft_obj)?;
    validate_draft(&internal)?;

    let questions_count = internal.questions.len();
    let exam_id = format!("exam_{}", Uuid::new_v4());
    let now = now_ms();
    let draft_json = serde_json::to_string(&internal).map_err(internal_err)?;

    conn.execute(
        "INSERT INTO exams(exam_id, title, duration_ms, question_order_random, draft_json, created_at_ms, updated_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![
            exam_id,
            internal.title,
            internal.duration_ms,
            if internal.question_order_random { 1 } else { 0 },
            draft_json,
            now,
            now
        ],
    )
    .map_err(internal_err)?;

    audit(
        &conn,
        Some(&ctx),
        "exam.qcm_imported",
        Some("exam"),
        Some(&exam_id),
        &json!({"format": body.format, "questions": questions_count}).to_string(),
    )?;

    Ok(Json(ImportQcmResponse {
        success: true,
        exam_version_id: Some(exam_id),
        questions_imported: questions_count,
        errors: Vec::new(),
    }))
}

// --- helpers ---

fn validate_draft(d: &ExamDraftV1) -> Result<(), AppError> {
    if d.schema != "exam_draft_v1" {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_schema",
            "Invalid schema.",
        ));
    }
    if d.title.trim().is_empty() || d.title.len() > 200 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_title",
            "Invalid title.",
        ));
    }
    if d.questions.is_empty() || d.questions.len() > 5000 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_questions",
            "Invalid questions count.",
        ));
    }
    for q in d.questions.iter() {
        validate_question(q)?;
    }
    Ok(())
}

fn validate_question(q: &ExamDraftQuestionV1) -> Result<(), AppError> {
    let qt = q.qtype.as_str();
    if qt != "SCQ" && qt != "MCQ" && qt != "TF" {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_type",
            "Invalid question type.",
        ));
    }
    if q.stem.trim().is_empty() || q.stem.len() > 32000 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_stem",
            "Invalid prompt length.",
        ));
    }
    if let Some(expl) = q.explanation.as_deref() {
        if expl.len() > 8000 {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_explanation",
                "Explanation too long.",
            ));
        }
    }
    if q.choices.len() < 2 || q.choices.len() > 12 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_choices",
            "Invalid choices count.",
        ));
    }
    if qt == "TF" && q.choices.len() != 2 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_choices",
            "TF requires exactly 2 choices.",
        ));
    }
    for c in q.choices.iter() {
        if c.text.trim().is_empty() || c.text.len() > 8000 {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_choice",
                "Invalid choice text.",
            ));
        }
    }
    Ok(())
}

fn audit(
    conn: &rusqlite::Connection,
    actor: Option<&crate::models::AuthContext>,
    action: &str,
    entity_type: Option<&str>,
    entity_id: Option<&str>,
    data_json: &str,
) -> Result<(), AppError> {
    let request_id = crate::middleware::request_id::get_current_request_id()
        .unwrap_or_else(|| "req_unknown".to_string());

    let _ = crate::audit::append_event(
        conn,
        actor,
        &request_id,
        action,
        entity_type,
        entity_id,
        data_json,
    );
    Ok(())
}

// ─────────────────────────────────────────────────────────────
// Cohorts + provisioning (CDC)
// ─────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CreateCohortRequest {
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct CreateCohortResponse {
    pub cohort_id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct CohortListRow {
    pub cohort_id: String,
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Serialize)]
pub struct CohortMemberRow {
    pub user_id: i64,
    pub username: String,
    pub created_at_ms: i64,
    pub disabled: bool,
}

#[derive(Debug, Deserialize)]
pub struct ImportCsvRequest {
    pub csv: String,
    pub mode: String, // "create_only" | "upsert"
}

#[derive(Debug, Serialize)]
pub struct ImportCsvResponse {
    pub created: Vec<CreatedCredential>,
    pub added_existing: Vec<String>,
    pub skipped_existing: Vec<String>,
    pub rows_total: usize,
}

#[derive(Debug, Serialize)]
pub struct CreatedCredential {
    pub username: String,
    pub temp_password: String,
}

#[derive(Debug, Deserialize)]
pub struct DisableUserRequest {
    pub disabled: bool,
}

#[derive(Debug, Serialize)]
pub struct DisableUserResponse {
    pub ok: bool,
    pub user_id: i64,
    pub disabled: bool,
}

pub async fn post_create_cohort(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Json(body): Json<CreateCohortRequest>,
) -> Result<Json<CreateCohortResponse>, AppError> {
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_name",
            "Cohort name is required.",
        ));
    }
    if name.len() > 64 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_name",
            "Cohort name too long (max 64).",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let cohort_id = Uuid::new_v4().to_string();
    let now = now_ms();

    let insert_res = conn.execute(
        "INSERT INTO cohorts(cohort_id, name, created_at_ms, created_by_user_id) VALUES(?1,?2,?3,?4)",
        params![cohort_id, name, now, ctx.user_id],
    );

    if let Err(e) = insert_res {
        // If the name already exists, return 409 (clear).
        let exists: Option<String> = conn
            .query_row(
                "SELECT cohort_id FROM cohorts WHERE name=?1",
                params![name],
                |r| r.get(0),
            )
            .optional()
            .map_err(internal_err)?;
        if exists.is_some() {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "cohort_exists",
                "A cohort with this name already exists.",
            ));
        }
        return Err(internal_err(e));
    }

    Ok(Json(CreateCohortResponse { cohort_id, name }))
}

pub async fn get_cohorts(
    State(state): State<crate::state::AppState>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<Vec<CohortListRow>>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let mut stmt = conn
        .prepare(
            r#"SELECT c.cohort_id, c.name, COALESCE(COUNT(cm.user_id),0) AS cnt
               FROM cohorts c
               LEFT JOIN cohort_members cm ON cm.cohort_id = c.cohort_id
               GROUP BY c.cohort_id, c.name
               ORDER BY c.name ASC"#,
        )
        .map_err(internal_err)?;

    let rows = stmt
        .query_map([], |r| {
            Ok(CohortListRow {
                cohort_id: r.get(0)?,
                name: r.get(1)?,
                count: r.get(2)?,
            })
        })
        .map_err(internal_err)?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(internal_err)?);
    }
    Ok(Json(out))
}

pub async fn get_cohort_members(
    State(state): State<crate::state::AppState>,
    Path(cohort_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<Vec<CohortMemberRow>>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let exists: Option<String> = conn
        .query_row(
            "SELECT cohort_id FROM cohorts WHERE cohort_id=?1",
            params![cohort_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal_err)?;
    if exists.is_none() {
        return Err(AppError::new(
            StatusCode::NOT_FOUND,
            "cohort_not_found",
            "Cohort not found.",
        ));
    }

    let mut stmt = conn
        .prepare(
            r#"SELECT u.user_id, u.username, u.created_at_ms, u.disabled
               FROM cohort_members cm
               JOIN users u ON u.user_id = cm.user_id
               WHERE cm.cohort_id=?1
               ORDER BY u.username ASC"#,
        )
        .map_err(internal_err)?;

    let rows = stmt
        .query_map(params![cohort_id], |r| {
            let disabled_i: i64 = r.get(3)?;
            Ok(CohortMemberRow {
                user_id: r.get(0)?,
                username: r.get(1)?,
                created_at_ms: r.get(2)?,
                disabled: disabled_i != 0,
            })
        })
        .map_err(internal_err)?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(internal_err)?);
    }
    Ok(Json(out))
}

pub async fn post_import_csv(
    State(state): State<AppState>,
    Path(cohort_id): Path<String>,
    Extension(_ctx): Extension<AuthContext>,
    Json(body): Json<ImportCsvRequest>,
) -> Result<Json<ImportCsvResponse>, AppError> {
    use std::collections::{BTreeSet, HashSet};

    let mode = body.mode.trim();
    let mode_create_only = mode == "create_only";
    let mode_upsert = mode == "upsert";
    if !mode_create_only && !mode_upsert {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_mode",
            "mode must be create_only or upsert.",
        ));
    }

    // Basic size caps to avoid huge payloads.
    if body.csv.len() > 2_000_000 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "csv_too_large",
            "CSV too large (max 2MB).",
        ));
    }

    // Parse + validate first (fail-fast, no partial changes).
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(body.csv.as_bytes());

    let headers = rdr
        .headers()
        .map_err(|_| {
            AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_csv",
                "CSV parse error (headers).",
            )
        })?
        .clone();

    let h0 = headers.get(0).unwrap_or("").trim().to_lowercase();
    if h0 != "username" {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_csv_header",
            "CSV header must have 'username' as first column.",
        ));
    }

    let mut rows_total: usize = 0;
    let mut usernames: Vec<String> = Vec::new();
    let mut seen = HashSet::<String>::new();

    for rec in rdr.records() {
        let rec = rec.map_err(|_| {
            AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_csv",
                "CSV parse error (row).",
            )
        })?;
        let u0 = rec.get(0).unwrap_or("").trim().to_string();

        // skip empty lines
        if u0.is_empty() && rec.iter().all(|v| v.trim().is_empty()) {
            continue;
        }

        rows_total += 1;
        if rows_total > 10_000 {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "too_many_rows",
                "Too many CSV rows (max 10000).",
            ));
        }

        if u0.is_empty() {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_username",
                "username is required (non-empty).",
            ));
        }
        if u0.len() > 64 {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_username",
                "username too long (max 64).",
            ));
        }
        if u0.chars().any(|c| c.is_whitespace()) {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_username",
                "username must not contain whitespace.",
            ));
        }

        // Deduplicate inside the CSV itself to keep response stable/idempotent.
        if seen.insert(u0.clone()) {
            usernames.push(u0);
        }
    }

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Cohort must exist
    let cohort_exists: Option<String> = conn
        .query_row(
            "SELECT cohort_id FROM cohorts WHERE cohort_id=?1",
            params![cohort_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal_err)?;
    if cohort_exists.is_none() {
        return Err(AppError::new(
            StatusCode::NOT_FOUND,
            "cohort_not_found",
            "Cohort not found.",
        ));
    }

    let now = now_ms();
    let tx = conn.transaction().map_err(internal_err)?;

    let mut created: Vec<CreatedCredential> = Vec::new();
    let mut added_existing = BTreeSet::<String>::new();
    let mut skipped_existing = BTreeSet::<String>::new();

    for username in usernames {
        let existing: Option<i64> = tx
            .query_row(
                "SELECT user_id FROM users WHERE username=?1",
                params![username],
                |r| r.get(0),
            )
            .optional()
            .map_err(internal_err)?;

        match (existing, mode_create_only, mode_upsert) {
            (Some(_uid), true, _) => {
                // create_only: do not add to cohort
                skipped_existing.insert(username);
            }
            (Some(uid), _, true) => {
                // upsert: add existing user to cohort if not already member
                let _ = tx
                    .execute(
                        "INSERT OR IGNORE INTO cohort_members(cohort_id, user_id, added_at_ms) VALUES(?1,?2,?3)",
                        params![cohort_id, uid, now],
                    )
                    .map_err(internal_err)?;
                if tx.changes() > 0 {
                    added_existing.insert(username);
                }
            }
            (None, _, _) => {
                // create student + add to cohort
                let mut pw_bytes = [0u8; 18]; // 24 chars b64url
                let mut ns_bytes = [0u8; 16]; // 22 chars b64url
                let mut rng = OsRng;
                rng.fill_bytes(&mut pw_bytes);
                rng.fill_bytes(&mut ns_bytes);
                let temp_password = b64url_encode(&pw_bytes);
                let user_storage_ns = b64url_encode(&ns_bytes);

                let pw_hash = crate::auth::hash_password(&temp_password).map_err(internal_err)?;

                tx.execute(
                    "INSERT INTO users(username, role, pw_hash, user_storage_ns, created_at_ms, disabled) VALUES(?1,?2,?3,?4,?5,0)",
                    params![username, Role::Student.as_str(), pw_hash, user_storage_ns, now],
                )
                .map_err(internal_err)?;

                let user_id: i64 = tx.last_insert_rowid();
                tx.execute(
                    "INSERT OR IGNORE INTO cohort_members(cohort_id, user_id, added_at_ms) VALUES(?1,?2,?3)",
                    params![cohort_id, user_id, now],
                )
                .map_err(internal_err)?;

                created.push(CreatedCredential {
                    username,
                    temp_password,
                });
            }
            _ => {}
        }
    }

    tx.commit().map_err(internal_err)?;

    Ok(Json(ImportCsvResponse {
        created,
        added_existing: added_existing.into_iter().collect(),
        skipped_existing: skipped_existing.into_iter().collect(),
        rows_total,
    }))
}

pub async fn post_disable_user(
    State(state): State<AppState>,
    Path(user_id): Path<i64>,
    Extension(_ctx): Extension<AuthContext>,
    Json(body): Json<DisableUserRequest>,
) -> Result<Json<DisableUserResponse>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let disabled_i = if body.disabled { 1 } else { 0 };
    let changed = conn
        .execute(
            "UPDATE users SET disabled=?1 WHERE user_id=?2",
            params![disabled_i, user_id],
        )
        .map_err(internal_err)?;
    if changed == 0 {
        return Err(AppError::new(
            StatusCode::NOT_FOUND,
            "user_not_found",
            "User not found.",
        ));
    }

    if body.disabled {
        // Kick immediately: remove all sessions and pre-MFA sessions.
        let _ = conn.execute("DELETE FROM sessions WHERE user_id=?1", params![user_id]);
        let _ = conn.execute(
            "DELETE FROM pre_mfa_sessions WHERE user_id=?1",
            params![user_id],
        );
    }

    Ok(Json(DisableUserResponse {
        ok: true,
        user_id,
        disabled: body.disabled,
    }))
}

// ─────────────────────────────────────────────────────────────
// Accommodations (CDC §28)
// ─────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct UserAccommodationsRequest {
    pub time_multiplier_x100: Option<i64>, // 100 = 1.0x, 150 = 1.5x, 200 = 2.0x
    pub extra_time_ms: Option<i64>,
    pub large_font: Option<bool>,
    pub high_contrast: Option<bool>,
    pub screen_reader_optimized: Option<bool>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct UserAccommodationsResponse {
    pub ok: bool,
    pub user_id: i64,
    pub accommodations: UserAccommodations,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UserAccommodations {
    pub time_multiplier_x100: i64,
    pub extra_time_ms: i64,
    pub large_font: bool,
    pub high_contrast: bool,
    pub screen_reader_optimized: bool,
    pub notes: Option<String>,
}

pub async fn put_user_accommodations(
    State(state): State<AppState>,
    Path(user_id): Path<i64>,
    Extension(_ctx): Extension<AuthContext>,
    Json(body): Json<UserAccommodationsRequest>,
) -> Result<Json<UserAccommodationsResponse>, AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Validation
    if let Some(mult) = body.time_multiplier_x100 {
        if !(50..=400).contains(&mult) {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_multiplier",
                "Time multiplier must be between 0.5x (50) and 4.0x (400).",
            ));
        }
    }
    if let Some(extra) = body.extra_time_ms {
        if extra < 0 || extra > 7200000 {
            // max 2 hours extra
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_extra_time",
                "Extra time must be between 0 and 7200000ms (2 hours).",
            ));
        }
    }
    if let Some(ref notes) = body.notes {
        if notes.len() > 1000 {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "notes_too_long",
                "Notes must be <= 1000 characters.",
            ));
        }
    }

    // Check user exists
    let exists: Option<i64> = conn
        .query_row(
            "SELECT user_id FROM users WHERE user_id=?1",
            params![user_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal_err)?;
    if exists.is_none() {
        return Err(AppError::new(
            StatusCode::NOT_FOUND,
            "user_not_found",
            "User not found.",
        ));
    }

    // Update accommodations
    let tx = conn.transaction().map_err(internal_err)?;
    if let Some(mult) = body.time_multiplier_x100 {
        tx.execute(
            "UPDATE users SET time_multiplier_x100=?1 WHERE user_id=?2",
            params![mult, user_id],
        )
        .map_err(internal_err)?;
    }
    if let Some(extra) = body.extra_time_ms {
        tx.execute(
            "UPDATE users SET extra_time_ms=?1 WHERE user_id=?2",
            params![extra, user_id],
        )
        .map_err(internal_err)?;
    }
    if let Some(lf) = body.large_font {
        tx.execute(
            "UPDATE users SET large_font=?1 WHERE user_id=?2",
            params![if lf { 1 } else { 0 }, user_id],
        )
        .map_err(internal_err)?;
    }
    if let Some(hc) = body.high_contrast {
        tx.execute(
            "UPDATE users SET high_contrast=?1 WHERE user_id=?2",
            params![if hc { 1 } else { 0 }, user_id],
        )
        .map_err(internal_err)?;
    }
    if let Some(sr) = body.screen_reader_optimized {
        tx.execute(
            "UPDATE users SET screen_reader_optimized=?1 WHERE user_id=?2",
            params![if sr { 1 } else { 0 }, user_id],
        )
        .map_err(internal_err)?;
    }
    if let Some(ref notes) = body.notes {
        tx.execute(
            "UPDATE users SET accommodation_notes=?1 WHERE user_id=?2",
            params![notes, user_id],
        )
        .map_err(internal_err)?;
    }
    tx.commit().map_err(internal_err)?;

    // Fetch updated values
    let accommodations = get_accommodations(&mut conn, user_id)?;

    Ok(Json(UserAccommodationsResponse {
        ok: true,
        user_id,
        accommodations,
    }))
}

pub async fn get_user_accommodations(
    State(state): State<AppState>,
    Path(user_id): Path<i64>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<UserAccommodations>, AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let accommodations = get_accommodations(&mut conn, user_id)?;
    Ok(Json(accommodations))
}

fn get_accommodations(
    conn: &mut rusqlite::Connection,
    user_id: i64,
) -> Result<UserAccommodations, AppError> {
    let row = conn
        .query_row(
            "SELECT time_multiplier_x100, extra_time_ms, large_font, high_contrast, screen_reader_optimized, accommodation_notes FROM users WHERE user_id=?1",
            params![user_id],
            |r| {
                Ok(UserAccommodations {
                    time_multiplier_x100: r.get(0)?,
                    extra_time_ms: r.get(1)?,
                    large_font: r.get::<_, i64>(2)? != 0,
                    high_contrast: r.get::<_, i64>(3)? != 0,
                    screen_reader_optimized: r.get::<_, i64>(4)? != 0,
                    notes: r.get(5)?,
                })
            },
        )
        .optional()
        .map_err(internal_err)?;

    row.ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "user_not_found", "User not found."))
}

// ============================================================
// Preview Mode Structures (CDC §17)
// ============================================================

#[derive(Debug, Serialize)]
pub struct PreviewResponse {
    pub exam_version_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub duration_ms: i64,
    pub mode: String, // EXAM or TRAINING
    pub questions: Vec<PreviewQuestion>,
    pub total_questions: usize,
    pub preview_mode: bool, // Always true
    pub metadata: PreviewMetadata,
}

#[derive(Debug, Serialize)]
pub struct PreviewMetadata {
    pub title: String,
    pub duration_minutes: i64,
}

#[derive(Debug, Serialize)]
pub struct PreviewQuestion {
    pub question_id: String,
    pub qtype: String, // SCQ, MCQ, TF
    pub stem: String,
    pub choices: Vec<PreviewChoice>,
    pub correct_answer: CorrectAnswer, // Visible in preview!
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>, // Visible in preview!
    pub tags: Vec<String>,
    pub weight_milli: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PreviewChoice {
    pub id: String,
    pub label: String,
    pub is_correct: bool, // Visible in preview!
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum CorrectAnswer {
    SCQ { choice_id: String },
    MCQ { choice_ids: Vec<String> },
    TF { value: bool, choice_id: String },
}

/// GET /admin/qcm/:exam_version_id/preview
/// Returns complete QCM for preview (admin only)
/// No attempt creation, no scoring
pub async fn get_preview(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthContext>,
    Path(exam_version_id): Path<String>,
) -> Result<Json<PreviewResponse>, AppError> {
    // Verify that the user is admin (middleware already enforces this, but double-check)
    if auth.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "admin_required",
            "Admin access required",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Fetch exam version metadata
    let (title, duration_ms, state_str): (String, i64, String) = conn
        .query_row(
            "SELECT title, duration_ms, state FROM exam_versions WHERE exam_version_id=?1",
            params![exam_version_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(internal_err)?
        .ok_or_else(|| {
            AppError::new(
                StatusCode::NOT_FOUND,
                "not_found",
                "Exam version not found.",
            )
        })?;

    // Fetch all questions for this exam version
    let mut stmt = conn
        .prepare(
            "SELECT question_id, qtype, stem, choices_json, answer_json, explanation, tags_json, weight_milli, position
             FROM questions WHERE exam_version_id=?1 ORDER BY position ASC"
        )
        .map_err(internal_err)?;

    let rows = stmt
        .query_map(params![exam_version_id], |r| {
            Ok((
                r.get::<_, String>(0)?,         // question_id
                r.get::<_, String>(1)?,         // qtype
                r.get::<_, String>(2)?,         // stem
                r.get::<_, String>(3)?,         // choices_json
                r.get::<_, String>(4)?,         // answer_json
                r.get::<_, Option<String>>(5)?, // explanation
                r.get::<_, String>(6)?,         // tags_json
                r.get::<_, i64>(7)?,            // weight_milli
            ))
        })
        .map_err(internal_err)?;

    let mut questions: Vec<PreviewQuestion> = Vec::new();

    for row in rows {
        let (
            question_id,
            qtype,
            stem,
            choices_json,
            answer_json,
            explanation,
            tags_json,
            weight_milli,
        ) = row.map_err(internal_err)?;

        // Parse choices
        let choices_raw: Vec<Value> = serde_json::from_str(&choices_json).map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "parse_error",
                "Failed to parse choices",
            )
        })?;

        // Parse answer
        let answer_raw: Value = serde_json::from_str(&answer_json).map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "parse_error",
                "Failed to parse answer",
            )
        })?;

        // Parse tags
        let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();

        // Build correct answer and choices with is_correct flag
        let (correct_answer, choices) = match qtype.as_str() {
            "SCQ" => {
                let correct_choice_id = answer_raw
                    .get("scq_choice_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");

                let choices: Vec<PreviewChoice> = choices_raw
                    .iter()
                    .map(|c| {
                        let id = c
                            .get("id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let label = c
                            .get("label")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let is_correct = id == correct_choice_id;
                        PreviewChoice {
                            id,
                            label,
                            is_correct,
                        }
                    })
                    .collect();

                (
                    CorrectAnswer::SCQ {
                        choice_id: correct_choice_id.to_string(),
                    },
                    choices,
                )
            }
            "MCQ" => {
                let correct_choice_ids: Vec<String> = answer_raw
                    .get("mcq_choice_ids")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();

                let choices: Vec<PreviewChoice> = choices_raw
                    .iter()
                    .map(|c| {
                        let id = c
                            .get("id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let label = c
                            .get("label")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let is_correct = correct_choice_ids.contains(&id);
                        PreviewChoice {
                            id,
                            label,
                            is_correct,
                        }
                    })
                    .collect();

                (
                    CorrectAnswer::MCQ {
                        choice_ids: correct_choice_ids,
                    },
                    choices,
                )
            }
            "TF" => {
                let correct_choice_id = answer_raw
                    .get("tf_choice_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");

                let choices: Vec<PreviewChoice> = choices_raw
                    .iter()
                    .map(|c| {
                        let id = c
                            .get("id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let label = c
                            .get("label")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let is_correct = id == correct_choice_id;
                        PreviewChoice {
                            id,
                            label,
                            is_correct,
                        }
                    })
                    .collect();

                // Determine the boolean value (true if first choice is correct)
                let value = choices.first().map(|c| c.is_correct).unwrap_or(true);

                (
                    CorrectAnswer::TF {
                        value,
                        choice_id: correct_choice_id.to_string(),
                    },
                    choices,
                )
            }
            _ => {
                // Fallback for unknown types
                let choices: Vec<PreviewChoice> = choices_raw
                    .iter()
                    .map(|c| {
                        let id = c
                            .get("id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let label = c
                            .get("label")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        PreviewChoice {
                            id,
                            label,
                            is_correct: false,
                        }
                    })
                    .collect();

                (
                    CorrectAnswer::SCQ {
                        choice_id: String::new(),
                    },
                    choices,
                )
            }
        };

        questions.push(PreviewQuestion {
            question_id,
            qtype,
            stem,
            choices,
            correct_answer,
            explanation,
            tags,
            weight_milli,
            media_url: None, // TODO: Add media support if needed
        });
    }

    let total_questions = questions.len();
    let duration_minutes = duration_ms / 60000;

    Ok(Json(PreviewResponse {
        exam_version_id: exam_version_id.clone(),
        title: title.clone(),
        description: None,
        duration_ms,
        mode: state_str,
        questions,
        total_questions,
        preview_mode: true,
        metadata: PreviewMetadata {
            title,
            duration_minutes,
        },
    }))
}

fn internal_err<E: std::fmt::Debug>(_e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "Internal error.",
    )
}
