use crate::error::AppError;
use crate::util::now_ms;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use rand_core::{OsRng, RngCore};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;

pub fn router() -> axum::Router<crate::state::AppState> {
    use axum::routing::get;
    axum::Router::new()
        .route("/training/decks", get(get_decks))
        .route("/training/start", axum::routing::post(post_start))
        .route("/training/question", get(get_question))
        .route("/training/answer", axum::routing::post(post_answer))
        .route("/training/public_decks", get(get_public_decks))
        .route("/training/deck/:deck_id", get(get_deck))
        .route("/training/image_allowlist", get(get_image_allowlist))
}

#[derive(Debug, Clone, Serialize)]
struct DeckInfo {
    deck_id: String,
    title: String,
    count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecksResponse {
    decks: Vec<DeckInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StartRequest {
    deck_id: String,
    mode: String, // "all" | "mistakes"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartResponse {
    session_id: String,
    seed_u64: u64,
    order: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnswerRequest {
    session_id: String,
    question_id: String,
    answer: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnswerResponse {
    is_correct: bool,
    correct: Value,
    explanation: String,
    mistakes_remaining: i64,
}

fn require_student(
    ctx: Option<axum::extract::Extension<crate::models::AuthContext>>,
) -> Result<crate::models::AuthContext, AppError> {
    let ctx = ctx
        .ok_or_else(|| {
            AppError::new(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Not authenticated.",
            )
        })?
        .0;
    if ctx.role != crate::models::Role::Student {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Forbidden.",
        ));
    }
    Ok(ctx)
}

fn require_request_id(headers: &axum::http::HeaderMap) -> Result<String, AppError> {
    let v = headers
        .get("x-request-id")
        .or_else(|| headers.get("X-Request-Id"))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    match v {
        Some(v) if !v.is_empty() => Ok(v),
        _ => Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "Missing X-Request-Id.",
        )),
    }
}

pub async fn get_decks(
    State(state): State<crate::state::AppState>,
    ctx: Option<axum::extract::Extension<crate::models::AuthContext>>,
) -> Result<Json<DecksResponse>, AppError> {
    let _ctx = require_student(ctx)?;
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let mut stmt = conn
        .prepare(
            "SELECT d.deck_id, d.title, (SELECT COUNT(*) FROM training_questions q WHERE q.deck_id=d.deck_id) AS cnt \
             FROM training_decks d ORDER BY d.created_at_ms DESC",
        )
        .map_err(internal_err)?;

    let mut decks = Vec::new();
    let rows = stmt
        .query_map([], |r| {
            Ok(DeckInfo {
                deck_id: r.get(0)?,
                title: r.get(1)?,
                count: r.get(2)?,
            })
        })
        .map_err(internal_err)?;

    for row in rows {
        decks.push(row.map_err(internal_err)?);
    }

    Ok(Json(DecksResponse { decks }))
}

pub async fn post_start(
    State(state): State<crate::state::AppState>,
    ctx: Option<axum::extract::Extension<crate::models::AuthContext>>,
    Json(body): Json<StartRequest>,
) -> Result<Json<StartResponse>, AppError> {
    let ctx = require_student(ctx)?;
    let now = now_ms();
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    if body.mode != "all" && body.mode != "mistakes" {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "Invalid mode.",
        ));
    }

    // Ensure deck exists
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM training_decks WHERE deck_id=?1",
            params![body.deck_id],
            |r| r.get(0),
        )
        .map_err(internal_err)?;
    if exists != 1 {
        return Err(AppError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "Deck not found.",
        ));
    }

    // Reuse existing session if any (1 active per (user, deck, mode)).
    let row: Option<(String, u64)> = conn
        .query_row(
            "SELECT session_id, seed_u64 FROM training_sessions WHERE user_id=?1 AND deck_id=?2 AND mode=?3",
            params![ctx.user_id, body.deck_id, body.mode],
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u64)),
        )
        .optional()
        .map_err(internal_err)?;

    let (session_id, seed_u64) = if let Some((sid, seed)) = row {
        (sid, seed)
    } else {
        let sid = uuid::Uuid::new_v4().to_string();
        let seed = {
            let mut b = [0u8; 8];
            {
                let mut rng = OsRng;
                rng.fill_bytes(&mut b);
            }
            u64::from_le_bytes(b)
        };
        conn.execute(
            "INSERT INTO training_sessions(session_id,user_id,deck_id,seed_u64,created_at_ms,mode) VALUES (?1,?2,?3,?4,?5,?6)",
            params![sid, ctx.user_id, body.deck_id, seed as i64, now, body.mode],
        )
        .map_err(internal_err)?;
        (sid, seed)
    };

    // Build order
    let mut ids: Vec<String> = if body.mode == "all" {
        let mut stmt = conn
            .prepare("SELECT question_id FROM training_questions WHERE deck_id=?1")
            .map_err(internal_err)?;
        let rows = stmt
            .query_map(params![body.deck_id], |r| Ok(r.get::<_, String>(0)?))
            .map_err(internal_err)?;
        let mut v = Vec::new();
        for r in rows {
            v.push(r.map_err(internal_err)?);
        }
        v
    } else {
        // mistakes
        let mut stmt = conn
            .prepare("SELECT question_id FROM training_mistakes WHERE user_id=?1 AND deck_id=?2 ORDER BY last_wrong_at_ms DESC")
            .map_err(internal_err)?;
        let rows = stmt
            .query_map(params![ctx.user_id, body.deck_id], |r| {
                Ok(r.get::<_, String>(0)?)
            })
            .map_err(internal_err)?;
        let mut v = Vec::new();
        for r in rows {
            v.push(r.map_err(internal_err)?);
        }
        v
    };

    if body.mode == "mistakes" && ids.is_empty() {
        return Ok(Json(StartResponse {
            session_id,
            seed_u64,
            order: vec![],
            message: Some("no_mistakes".to_string()),
        }));
    }

    if body.mode == "all" {
        crate::randomize::shuffle_with_seed(&mut ids, seed_u64);
    } else {
        ids = crate::randomize::order_anti_repetition(&ids, seed_u64, 10);
    }

    Ok(Json(StartResponse {
        session_id,
        seed_u64,
        order: ids,
        message: None,
    }))
}

#[derive(Debug, Clone, Serialize)]
pub struct QuestionResponse {
    question_id: String,
    prompt: String,
    choices: Vec<String>,
}

pub async fn get_question(
    State(state): State<crate::state::AppState>,
    ctx: Option<axum::extract::Extension<crate::models::AuthContext>>,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<QuestionResponse>, AppError> {
    let ctx = require_student(ctx)?;
    let session_id = q.get("session_id").cloned().ok_or_else(|| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "Missing session_id.",
        )
    })?;
    let question_id = q.get("question_id").cloned().ok_or_else(|| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "Missing question_id.",
        )
    })?;

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let deck_id: String = conn
        .query_row(
            "SELECT deck_id FROM training_sessions WHERE session_id=?1 AND user_id=?2",
            params![session_id, ctx.user_id],
            |r| r.get(0),
        )
        .map_err(|_| AppError::new(StatusCode::NOT_FOUND, "not_found", "Session not found."))?;

    let row: Option<(String, String, String)> = conn
        .query_row(
            "SELECT question_id, prompt, choices_json FROM training_questions WHERE question_id=?1 AND deck_id=?2",
            params![question_id, deck_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(internal_err)?;

    let (qid, prompt, choices_json) = row
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "not_found", "Question not found."))?;
    let choices: Vec<String> = serde_json::from_str(&choices_json).map_err(internal_err)?;

    Ok(Json(QuestionResponse {
        question_id: qid,
        prompt,
        choices,
    }))
}

pub async fn post_answer(
    State(state): State<crate::state::AppState>,
    ctx: Option<axum::extract::Extension<crate::models::AuthContext>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<AnswerRequest>,
) -> Result<Json<AnswerResponse>, AppError> {
    let ctx = require_student(ctx)?;
    let rid = require_request_id(&headers)?;
    let now = now_ms();

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Idempotent exactly-once per (session_id, request_id)
    let (_status, resp, _outcome) = crate::http::idempotency::mutate_idempotent(
        &mut conn,
        &body.session_id,
        &rid,
        "POST",
        "/training/answer",
        "/training/answer",
        "idempotency",
        now,
        |tx| {
            // Ensure session belongs to user
            let (deck_id, mode): (String, String) = tx
                .query_row(
                    "SELECT deck_id, mode FROM training_sessions WHERE session_id=?1 AND user_id=?2",
                    params![body.session_id, ctx.user_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|_| AppError::new(StatusCode::NOT_FOUND, "not_found", "Session not found."))?;

            // Fetch correct + explanation (server-only)
            let row: Option<(String, String, String)> = tx
                .query_row(
                    "SELECT correct_json, explanation, deck_id FROM training_questions WHERE question_id=?1",
                    params![body.question_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(internal_err)?;

            let (correct_json, explanation, q_deck_id) = row.ok_or_else(|| {
                AppError::new(StatusCode::NOT_FOUND, "not_found", "Question not found.")
            })?;
            if q_deck_id != deck_id {
                return Err(AppError::new(
                    StatusCode::FORBIDDEN,
                    "forbidden",
                    "Question not in this deck.",
                ));
            }

            let correct_v: Value = serde_json::from_str(&correct_json).map_err(internal_err)?;

            let is_correct = grade_answer(&correct_v, &body.answer);

            tx.execute(
                "INSERT INTO training_attempts(session_id,question_id,answered_at_ms,answer_json,is_correct) VALUES (?1,?2,?3,?4,?5)",
                params![body.session_id, body.question_id, now, body.answer.to_string(), if is_correct { 1 } else { 0 }],
            )
            .map_err(internal_err)?;

            if !is_correct {
                // upsert mistake
                tx.execute(
                    "INSERT INTO training_mistakes(user_id,deck_id,question_id,wrong_count,last_wrong_at_ms) \
                     VALUES (?1,?2,?3,1,?4) \
                     ON CONFLICT(user_id,deck_id,question_id) DO UPDATE SET \
                       wrong_count = wrong_count + 1, last_wrong_at_ms=excluded.last_wrong_at_ms",
                    params![ctx.user_id, deck_id, body.question_id, now],
                )
                .map_err(internal_err)?;
            } else if mode == "mistakes" {
                // simple rule: remove from mistakes when answered correctly in mistakes mode
                tx.execute(
                    "DELETE FROM training_mistakes WHERE user_id=?1 AND deck_id=?2 AND question_id=?3",
                    params![ctx.user_id, deck_id, body.question_id],
                )
                .map_err(internal_err)?;
            }

            let remaining: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM training_mistakes WHERE user_id=?1 AND deck_id=?2",
                    params![ctx.user_id, deck_id],
                    |r| r.get(0),
                )
                .map_err(internal_err)?;

            Ok((
                StatusCode::OK.as_u16(),
                AnswerResponse {
                    is_correct,
                    correct: correct_v,
                    explanation,
                    mistakes_remaining: remaining,
                },
            ))
        },
    )?;

    Ok(Json(resp))
}

fn grade_answer(correct: &Value, answer: &Value) -> bool {
    let c_type = correct
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("single");
    let a_type = answer
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("single");

    if c_type != a_type {
        return false;
    }

    match c_type {
        "single" => {
            let c = correct.get("idx").and_then(|v| v.as_i64());
            let a = answer.get("idx").and_then(|v| v.as_i64());
            c.is_some() && c == a
        }
        "multi" => {
            let mut c: Vec<i64> = correct
                .get("idx")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_i64()).collect())
                .unwrap_or_default();
            let mut a: Vec<i64> = answer
                .get("idx")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_i64()).collect())
                .unwrap_or_default();
            c.sort_unstable();
            a.sort_unstable();
            !c.is_empty() && c == a
        }
        _ => false,
    }
}

#[derive(Debug, Serialize)]
pub struct PublicDeckSummary {
    pub deck_id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub question_count: usize,
}

pub async fn get_public_decks(
    State(state): State<crate::state::AppState>,
) -> Result<Json<Vec<PublicDeckSummary>>, AppError> {
    let dir = state.cfg.training.public_decks_dir.clone();
    let mut out = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Cannot read decks dir.",
        )
    })?;
    for e in entries {
        if let Ok(e) = e {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&p) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    let deck_id = v
                        .get("deck_id")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string();
                    let title = v
                        .get("title")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string();
                    let tags: Vec<String> = v
                        .get("tags")
                        .and_then(|x| x.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|t| t.as_str().map(|s| s.to_string()))
                                .collect()
                        })
                        .unwrap_or_else(|| Vec::new());
                    let qcount = v
                        .get("questions")
                        .and_then(|x| x.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0);
                    if !deck_id.is_empty() && !title.is_empty() && qcount > 0 {
                        out.push(PublicDeckSummary {
                            deck_id,
                            title,
                            tags,
                            question_count: qcount,
                        });
                    }
                }
            }
        }
    }
    Ok(Json(out))
}

pub async fn get_deck(
    State(state): State<crate::state::AppState>,
    Path(deck_id): Path<String>,
) -> Result<(axum::http::HeaderMap, String), AppError> {
    let dir = state.cfg.training.public_decks_dir.clone();
    let entries = fs::read_dir(&dir).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Cannot read decks dir.",
        )
    })?;
    for e in entries {
        if let Ok(e) = e {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&p) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if v.get("deck_id").and_then(|x| x.as_str()) == Some(deck_id.as_str()) {
                        // serve exact JSON (validated in UI). No secrets beyond training.
                        let mut headers = axum::http::HeaderMap::new();
                        headers.insert(
                            "content-type",
                            "application/json; charset=utf-8".parse().unwrap(),
                        );
                        headers.insert("cache-control", "no-store".parse().unwrap());
                        return Ok((headers, raw));
                    }
                }
            }
        }
    }
    Err(AppError::new(
        StatusCode::NOT_FOUND,
        "not_found",
        "Deck not found.",
    ))
}

#[derive(Debug, Serialize)]
pub struct ImageAllowlistResponse {
    pub same_origin_only_default: bool,
    pub allowlist_hosts: Vec<String>,
    pub as_of_ms: i64,
}

pub async fn get_image_allowlist(
    State(state): State<crate::state::AppState>,
) -> Result<Json<ImageAllowlistResponse>, AppError> {
    let mut hosts: std::collections::HashSet<String> = state
        .cfg
        .training
        .image_allowlist_hosts
        .iter()
        .cloned()
        .collect();
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let mut stmt = conn
        .prepare("SELECT host FROM allowlist_images")
        .map_err(internal_err)?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(internal_err)?;
    for row in rows {
        if let Ok(h) = row {
            hosts.insert(h);
        }
    }
    let mut out: Vec<String> = hosts.into_iter().collect();
    out.sort();
    Ok(Json(ImageAllowlistResponse {
        same_origin_only_default: state.cfg.training.images_same_origin_only_default,
        allowlist_hosts: out,
        as_of_ms: now_ms(),
    }))
}

fn internal_err<E: std::fmt::Debug>(_e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "Internal error.",
    )
}
