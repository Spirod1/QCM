use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Redirect},
    routing::{get, post},
    Json, Router,
};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::AuthContext;
use crate::error::AppError;

fn internal_err<E: std::fmt::Display>(e: E) -> AppError {
    AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", "Internal error.")
        .with_details(serde_json::json!({ "cause": e.to_string() }))
}

fn generic_invalid() -> AppError {
    AppError::new(
        StatusCode::FORBIDDEN,
        "access_invalid",
        "Accès invalide ou expiré.",
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    Student,
    Grader,
}

impl Audience {
    fn as_str(self) -> &'static str {
        match self {
            Audience::Student => "student",
            Audience::Grader => "grader",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "student" => Some(Audience::Student),
            "grader" => Some(Audience::Grader),
            _ => None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateAccessLinkRequest {
    pub audience: String, // "student"|"grader"
    pub expires_in_minutes: Option<i64>,
    pub max_uses: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct CreateAccessLinkResponse {
    pub url: String,
    pub code: String,
    pub link_id: String,
    pub expires_at_ms: Option<i64>,
    pub max_uses: i64,
}

#[derive(Debug, Serialize)]
pub struct AccessLinkSummary {
    pub link_id: String,
    pub exam_version_id: String,
    pub audience: String,
    pub code: String,
    pub active: bool,
    pub max_uses: i64,
    pub use_count: i64,
    pub expires_at_ms: Option<i64>,
    pub created_at_ms: i64,
    pub created_by_user_id: i64,
}

#[derive(Debug, Deserialize)]
pub struct ResolveAccessRequest {
    pub token: Option<String>,
    pub code: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ResolveAccessResponse {
    pub ok: bool,
    pub audience: Option<String>,
    pub exam_version_id: Option<String>,
    pub exam_title: Option<String>,
    pub state: Option<String>,
    pub message: Option<String>,
    pub constraints: Option<ResolveConstraints>,
}

#[derive(Debug, Serialize)]
pub struct ResolveConstraints {
    pub expires_at_ms: Option<i64>,
    pub max_uses: i64,
    pub remaining_uses: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct AccessHint {
    pub kind: AccessHintKind,
    pub value: String, // raw token or raw code
}

#[derive(Debug, Clone, Copy)]
pub enum AccessHintKind {
    Token,
    Code,
}

pub fn router() -> Router<crate::state::AppState> {
    Router::new()
        .route("/join/:token", get(get_join))
        .route("/code/:code", get(get_code))
        .route("/public/resolve_access", post(post_resolve_access))
}

pub async fn get_join(Path(token): Path<String>) -> impl IntoResponse {
    // Redirect into SPA while keeping token in URL for the initial resolve.
    // The SPA should immediately resolve and then remove it from the address bar.
    let t = urlencoding::encode(&token);
    Redirect::to(&format!("/?join={t}"))
}

async fn get_code(Path(code): Path<String>) -> impl IntoResponse {
    // Redirect into SPA while keeping code in URL for the initial resolve.
    // The SPA should immediately resolve and then remove it from the address bar.
    let norm = normalize_code(&code);
    let c = urlencoding::encode(&norm);
    Redirect::to(&format!("/?code={c}"))
}


pub async fn post_resolve_access(
    State(state): State<crate::state::AppState>,
    headers: HeaderMap,
    Json(req): Json<ResolveAccessRequest>,
) -> Result<Json<ResolveAccessResponse>, AppError> {
    let hint = if let Some(t) = req.token.as_ref() {
        crate::middleware::rate_limit::check_public_resolve_access(&headers, t)?;
        Some(AccessHint {
            kind: AccessHintKind::Token,
            value: t.clone(),
        })
    } else if let Some(c) = req.code.as_ref() {
        crate::middleware::rate_limit::check_public_resolve_access(&headers, c)?;
        Some(AccessHint {
            kind: AccessHintKind::Code,
            value: normalize_code(c),
        })
    } else {
        None
    };

    let Some(hint) = hint else {
        return Ok(Json(ResolveAccessResponse {
            ok: false,
            audience: None,
            exam_version_id: None,
            exam_title: None,
            state: None,
            message: Some("Token ou code requis.".to_string()),
            constraints: None,
        }));
    };

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let row = find_link_row(&state, &mut conn, &hint).map_err(internal_err)?;
    let Some(row) = row else {
        return Ok(Json(ResolveAccessResponse {
            ok: false,
            audience: None,
            exam_version_id: None,
            exam_title: None,
            state: None,
            message: Some("Accès invalide ou expiré.".to_string()),
            constraints: None,
        }));
    };

    // Validate link constraints (no consumption here).
    let now = crate::util::now_ms();
    if !row.active
        || row.is_expired(now)
        || row.is_exhausted()
    {
        return Ok(Json(ResolveAccessResponse {
            ok: false,
            audience: None,
            exam_version_id: None,
            exam_title: None,
            state: None,
            message: Some("Accès invalide ou expiré.".to_string()),
            constraints: None,
        }));
    }

    let (title, state_s) = conn
        .query_row(
            "SELECT title, state FROM exam_versions WHERE exam_version_id=?1",
            params![row.exam_version_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(internal_err)?
        .unwrap_or_else(|| ("(examen introuvable)".to_string(), "UNKNOWN".to_string()));

    let mut msg = None;
    if state_s != "ARMED" && state_s != "RUNNING" {
        msg = Some(format!("Examen non accessible (état={state_s})."));
    }

    let remaining = if row.max_uses == 0 {
        None
    } else {
        Some((row.max_uses - row.use_count).max(0))
    };

    Ok(Json(ResolveAccessResponse {
        ok: true,
        audience: Some(row.audience.clone()),
        exam_version_id: Some(row.exam_version_id.clone()),
        exam_title: Some(title),
        state: Some(state_s),
        message: msg,
        constraints: Some(ResolveConstraints {
            expires_at_ms: row.expires_at_ms,
            max_uses: row.max_uses,
            remaining_uses: remaining,
        }),
    }))
}

#[derive(Debug)]
struct LinkRow {
    link_id: String,
    exam_version_id: String,
    audience: String,
    active: bool,
    max_uses: i64,
    use_count: i64,
    expires_at_ms: Option<i64>,
}

impl LinkRow {
    fn is_expired(&self, now: i64) -> bool {
        self.expires_at_ms.map(|t| now >= t).unwrap_or(false)
    }
    fn is_exhausted(&self) -> bool {
        self.max_uses > 0 && self.use_count >= self.max_uses
    }
}

fn find_link_row(
    state: &crate::state::AppState,
    conn: &mut rusqlite::Connection,
    hint: &AccessHint,
) -> Result<Option<LinkRow>, anyhow::Error> {
    match hint.kind {
        AccessHintKind::Token => {
            let token_hash = token_hash_b64(state, &hint.value)?;
            conn.query_row(
                r#"SELECT link_id, exam_version_id, audience, active, max_uses, use_count, expires_at_ms
                   FROM exam_access_links WHERE token_hash=?1 LIMIT 1"#,
                params![token_hash],
                |r| {
                    Ok(LinkRow {
                        link_id: r.get(0)?,
                        exam_version_id: r.get(1)?,
                        audience: r.get(2)?,
                        active: r.get::<_, i64>(3)? != 0,
                        max_uses: r.get(4)?,
                        use_count: r.get(5)?,
                        expires_at_ms: r.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        }
        AccessHintKind::Code => {
            conn.query_row(
                r#"SELECT link_id, exam_version_id, audience, active, max_uses, use_count, expires_at_ms
                   FROM exam_access_links WHERE code=?1 LIMIT 1"#,
                params![normalize_code(&hint.value)],
                |r| {
                    Ok(LinkRow {
                        link_id: r.get(0)?,
                        exam_version_id: r.get(1)?,
                        audience: r.get(2)?,
                        active: r.get::<_, i64>(3)? != 0,
                        max_uses: r.get(4)?,
                        use_count: r.get(5)?,
                        expires_at_ms: r.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        }
    }
}

fn token_hash_b64(state: &crate::state::AppState, token: &str) -> Result<String, anyhow::Error> {
    use base64::Engine;

    // token is base64url(no-pad) of random bytes.
    let urlb64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let raw = match urlb64.decode(token.as_bytes()) {
        Ok(v) => v,
        Err(_) => return Ok("".to_string()),
    };
    if raw.is_empty() {
        return Ok("".to_string());
    }
    let mac = crate::crypto::hmac_sha256(&state.root_secret[..], &raw);
    let b64 = base64::engine::general_purpose::STANDARD;
    Ok(b64.encode(mac))
}

fn normalize_code(s: &str) -> String {
    let mut out = String::with_capacity(16);
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
        }
    }
    if out.len() == 8 {
        out.insert(4, '-');
    }
    out
}

fn gen_token_b64url() -> String {
    use base64::Engine;
    use rand_core::RngCore;

    let mut b = [0u8; 32];
    let mut rng = rand_core::OsRng;
    rng.fill_bytes(&mut b);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

fn gen_code() -> String {
    use rand_core::RngCore;

    // Crockford-like Base32 alphabet (no I,L,O,U).
    const ALPH: &[u8] = b"ABCDEFGHJKMNPQRSTVWXYZ23456789";
    let mut raw = [0u8; 8];
    let mut rng = rand_core::OsRng;
    rng.fill_bytes(&mut raw);
    let mut s = String::with_capacity(9);
    for i in 0..8 {
        let idx = (raw[i] as usize) % ALPH.len();
        if i == 4 {
            s.push('-');
        }
        s.push(ALPH[idx] as char);
    }
    s
}

pub async fn post_create_access_link(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
    axum::extract::Extension(ctx): axum::extract::Extension<AuthContext>,
    Json(req): Json<CreateAccessLinkRequest>,
) -> Result<Json<CreateAccessLinkResponse>, AppError> {
    let aud = Audience::parse(req.audience.as_str())
        .ok_or_else(|| AppError::new(StatusCode::BAD_REQUEST, "bad_request", "Audience invalide."))?;

    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Ensure exam_version exists
    let exists: Option<String> = conn
        .query_row(
            "SELECT exam_version_id FROM exam_versions WHERE exam_version_id=?1",
            params![exam_version_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal_err)?;
    if exists.is_none() {
        return Err(AppError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "Exam version introuvable.",
        ));
    }

    let now = crate::util::now_ms();
    let expires_at_ms = req
        .expires_in_minutes
        .and_then(|m| if m > 0 { Some(now + m * 60_000) } else { None });

    let max_uses = req.max_uses.unwrap_or(0).max(0);

    let token = gen_token_b64url();
    let token_hash = token_hash_b64(&state, &token).map_err(internal_err)?;
    if token_hash.is_empty() {
        return Err(internal_err("token generation failed"));
    }

    let link_id = Uuid::new_v4().to_string();

    // Insert with code uniqueness retry.
    let mut last_err: Option<String> = None;
    for _ in 0..16 {
        let code = gen_code();
        let r = conn.execute(
            r#"INSERT INTO exam_access_links(
                 link_id, exam_version_id, audience, token_hash, code, active,
                 max_uses, use_count, expires_at_ms, created_at_ms, created_by_user_id
               ) VALUES(?1,?2,?3,?4,?5,1,?6,0,?7,?8,?9)"#,
            params![
                link_id,
                exam_version_id,
                aud.as_str(),
                token_hash,
                code,
                max_uses,
                expires_at_ms,
                now,
                ctx.user_id
            ],
        );
        match r {
            Ok(_) => {
                let url = format!("{}/join/{}", state.cfg.base_origin(), token);
                return Ok(Json(CreateAccessLinkResponse {
                    url,
                    code,
                    link_id: link_id.clone(),
                    expires_at_ms,
                    max_uses,
                }));
            }
            Err(e) => {
                last_err = Some(e.to_string());
                // Retry on UNIQUE(code) collision.
                continue;
            }
        }
    }

    Err(internal_err(format!(
        "failed to insert link after retries: {:?}",
        last_err
    )))
}

pub async fn get_list_access_links(
    State(state): State<crate::state::AppState>,
    Path(exam_version_id): Path<String>,
) -> Result<Json<Vec<AccessLinkSummary>>, AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let mut stmt = conn
        .prepare(
            r#"SELECT link_id, exam_version_id, audience, code, active, max_uses, use_count, expires_at_ms, created_at_ms, created_by_user_id
               FROM exam_access_links
               WHERE exam_version_id=?1
               ORDER BY created_at_ms DESC"#,
        )
        .map_err(internal_err)?;
    let rows = stmt
        .query_map(params![exam_version_id], |r| {
            Ok(AccessLinkSummary {
                link_id: r.get(0)?,
                exam_version_id: r.get(1)?,
                audience: r.get(2)?,
                code: r.get(3)?,
                active: r.get::<_, i64>(4)? != 0,
                max_uses: r.get(5)?,
                use_count: r.get(6)?,
                expires_at_ms: r.get(7)?,
                created_at_ms: r.get(8)?,
                created_by_user_id: r.get(9)?,
            })
        })
        .map_err(internal_err)?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(internal_err)?);
    }
    Ok(Json(out))
}

pub async fn post_revoke_access_link(
    State(state): State<crate::state::AppState>,
    Path(link_id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    conn.execute(
        "UPDATE exam_access_links SET active=0 WHERE link_id=?1",
        params![link_id],
    )
    .map_err(internal_err)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// Called on "consumption" events (student preopen success, grader results/analytics access).
/// If no access hint header is present, this is a no-op.
pub fn consume_if_present(
    state: &crate::state::AppState,
    conn: &mut rusqlite::Connection,
    headers: &HeaderMap,
    exam_version_id: &str,
    audience: Audience,
    user_id: i64,
) -> Result<Option<String>, AppError> {
    let hint = extract_hint(headers);
    let Some(hint) = hint else {
        return Ok(None);
    };

    // Resolve row; if invalid, refuse (clear and explicit).
    let row = find_link_row(state, conn, &hint).map_err(internal_err)?;
    let Some(row) = row else {
        return Err(generic_invalid());
    };

    if row.exam_version_id != exam_version_id || row.audience != audience.as_str() {
        return Err(generic_invalid());
    }

    let now = crate::util::now_ms();
    if !row.active || row.is_expired(now) || row.is_exhausted() {
        return Err(generic_invalid());
    }

    // Atomic consume (idempotent per (link_id,user_id,audience)).
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal_err)?;

    // Re-check under the write lock.
    let row2: Option<LinkRow> = match hint.kind {
        AccessHintKind::Token => {
            let token_hash = token_hash_b64(state, &hint.value).map_err(internal_err)?;
            tx.query_row(
                r#"SELECT link_id, exam_version_id, audience, active, max_uses, use_count, expires_at_ms
                   FROM exam_access_links WHERE token_hash=?1 LIMIT 1"#,
                params![token_hash],
                |r| {
                    Ok(LinkRow {
                        link_id: r.get(0)?,
                        exam_version_id: r.get(1)?,
                        audience: r.get(2)?,
                        active: r.get::<_, i64>(3)? != 0,
                        max_uses: r.get(4)?,
                        use_count: r.get(5)?,
                        expires_at_ms: r.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(internal_err)?
        }
        AccessHintKind::Code => {
            let code = normalize_code(&hint.value);
            tx.query_row(
                r#"SELECT link_id, exam_version_id, audience, active, max_uses, use_count, expires_at_ms
                   FROM exam_access_links WHERE code=?1 LIMIT 1"#,
                params![code],
                |r| {
                    Ok(LinkRow {
                        link_id: r.get(0)?,
                        exam_version_id: r.get(1)?,
                        audience: r.get(2)?,
                        active: r.get::<_, i64>(3)? != 0,
                        max_uses: r.get(4)?,
                        use_count: r.get(5)?,
                        expires_at_ms: r.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(internal_err)?
        }
    };

    let Some(row2) = row2 else {
        return Err(generic_invalid());
    };

    if row2.exam_version_id != exam_version_id || row2.audience != audience.as_str() {
        return Err(generic_invalid());
    }
    if !row2.active || row2.is_expired(now) || row2.is_exhausted() {
        return Err(generic_invalid());
    }

    // If already consumed by this user, idempotent.
    let ins = tx.execute(
        r#"INSERT OR IGNORE INTO exam_access_link_uses(link_id, user_id, audience, consumed_at_ms)
           VALUES(?1,?2,?3,?4)"#,
        params![row2.link_id, user_id, audience.as_str(), now],
    )
    .map_err(internal_err)?;

    if ins == 0 {
        tx.commit().map_err(internal_err)?;
        return Ok(Some(row2.link_id));
    }

    let updated = tx
        .execute(
            r#"UPDATE exam_access_links
               SET use_count = use_count + 1
               WHERE link_id=?1
                 AND active=1
                 AND (expires_at_ms IS NULL OR expires_at_ms > ?2)
                 AND (max_uses=0 OR use_count < max_uses)"#,
            params![row2.link_id, now],
        )
        .map_err(internal_err)?;

    if updated != 1 {
        // Rollback the per-user marker best-effort, then fail.
        let _ = tx.execute(
            "DELETE FROM exam_access_link_uses WHERE link_id=?1 AND user_id=?2 AND audience=?3",
            params![row2.link_id, user_id, audience.as_str()],
        );
        return Err(generic_invalid());
    }

    tx.commit().map_err(internal_err)?;
    Ok(Some(row2.link_id))
}

fn extract_hint(headers: &HeaderMap) -> Option<AccessHint> {
    if let Some(v) = headers.get("x-access-token").and_then(|v| v.to_str().ok()) {
        let s = v.trim();
        if !s.is_empty() {
            return Some(AccessHint {
                kind: AccessHintKind::Token,
                value: s.to_string(),
            });
        }
    }
    if let Some(v) = headers.get("x-access-code").and_then(|v| v.to_str().ok()) {
        let s = v.trim();
        if !s.is_empty() {
            return Some(AccessHint {
                kind: AccessHintKind::Code,
                value: normalize_code(s),
            });
        }
    }
    None
}

/// Get QR code SVG for an access link
#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QrFormat {
    Png,
    Svg,
}

#[derive(Debug, Deserialize)]
pub struct QrCodeParams {
    #[serde(default = "default_format")]
    format: QrFormat,
}

fn default_format() -> QrFormat {
    QrFormat::Svg
}

pub async fn get_access_link_qr(
    State(state): State<crate::state::AppState>,
    Path(link_id): Path<String>,
    Query(params): Query<QrCodeParams>,
) -> Result<impl IntoResponse, AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    
    // Get the access link token
    let row: Result<(String, String), rusqlite::Error> = conn.query_row(
        "SELECT exam_version_id, code FROM exam_access_links WHERE link_id=?1 AND active=1",
        params![link_id],
        |r| Ok((r.get(0)?, r.get(1)?))
    );
    
    let (_, code) = row.map_err(|_| AppError::new(
        StatusCode::NOT_FOUND,
        "not_found",
        "Access link not found or inactive."
    ))?;
    
    // Generate URL using the code
    let url = format!("{}/code/{}", state.cfg.base_origin(), code);
    
    // Generate QR code based on format
    match params.format {
        QrFormat::Png => {
            // Generate QR code as PNG
            let png_data = crate::qrcode::generate_qr_png(&url, 300).map_err(|e| {
                internal_err(format!("QR code generation failed: {}", e))
            })?;
            
            // Return as PNG response
            Ok((
                StatusCode::OK,
                [(
                    axum::http::header::CONTENT_TYPE,
                    "image/png",
                ), (
                    axum::http::header::CACHE_CONTROL,
                    "no-cache, no-store, must-revalidate",
                )],
                png_data
            ))
        }
        QrFormat::Svg => {
            // Generate QR code as SVG
            let svg = crate::qrcode::generate_qr_svg(&url, 300).map_err(|e| {
                internal_err(format!("QR code generation failed: {}", e))
            })?;
            
            // Return as SVG response
            Ok((
                StatusCode::OK,
                [(
                    axum::http::header::CONTENT_TYPE,
                    "image/svg+xml",
                ), (
                    axum::http::header::CACHE_CONTROL,
                    "no-cache, no-store, must-revalidate",
                )],
                svg.into_bytes()
            ))
        }
    }
}
