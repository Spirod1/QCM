#![allow(dead_code)]

use crate::error::AppError;
use crate::models::{AuthContext, LoginRequest, LoginResponse, MeResponse, Role};
use crate::util::{b64url_encode, now_ms};
use axum::extract::State;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use axum::Json;
use getrandom::getrandom;
use rand_core::OsRng;
use rand_core::RngCore;
use rusqlite::{params, OptionalExtension};
use serde_json::json;

/// Generate a cryptographically secure token with dual entropy sources
///
/// Provides defense in depth by mixing two independent entropy sources:
/// 1. getrandom (system entropy via syscall)
/// 2. OsRng (Rust's OS RNG)
///
/// The two sources are XORed together, ensuring that even if one source
/// is compromised, the token remains secure as long as the other source
/// provides good entropy.
fn generate_secure_token() -> anyhow::Result<[u8; 32]> {
    let mut token = [0u8; 32];

    // Primary entropy source (getrandom syscall)
    getrandom(&mut token)
        .map_err(|_| anyhow::anyhow!("Failed to generate secure token: entropy source failure"))?;

    // Secondary entropy source (OsRng)
    let mut rng = OsRng;
    let mut secondary = [0u8; 32];
    rng.fill_bytes(&mut secondary);

    // XOR both sources for defense in depth
    for i in 0..32 {
        token[i] ^= secondary[i];
    }

    // Securely zero secondary buffer
    crate::crypto::secure_zero::secure_zero(&mut secondary);

    Ok(token)
}

/// Parse cookie with comprehensive security checks
///
/// Defends against:
/// - Cookie header size attacks (max 8KB)
/// - Null byte injection
/// - Control character injection
/// - Timing attacks via constant-time comparison
fn parse_cookie(cookies: &str, name: &str) -> Option<String> {
    // Validation: Max cookie header size (RFC 6265 recommends 4KB, we allow 8KB)
    if cookies.len() > 8192 {
        return None;
    }

    // Check for null bytes (injection attack)
    if cookies.contains('\0') || name.contains('\0') {
        return None;
    }

    // Check for control characters (except tab which is allowed in HTTP)
    for c in cookies.chars() {
        if c.is_control() && c != '\t' {
            return None;
        }
    }

    for part in cookies.split(';') {
        let p = part.trim();

        // Limit individual cookie size
        if p.len() > 4096 {
            continue;
        }

        if let Some((k, v)) = p.split_once('=') {
            let k_trimmed = k.trim();

            // Constant-time name comparison to prevent timing attacks
            if crate::crypto::ct_compare::ct_eq_str(k_trimmed, name) {
                let v_trimmed = v.trim();

                // Validate value characters (must be ASCII graphic or space)
                if v_trimmed.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
                    return Some(v_trimmed.to_string());
                }
            }
        }
    }
    None
}

fn role_requires_mfa(cfg: &crate::config::SecurityConfig, role: &Role) -> bool {
    let target = role.as_str();
    cfg.mfa_required_for_roles
        .iter()
        .any(|r| r.eq_ignore_ascii_case(target))
}

pub async fn auth_middleware<B>(
    State(state): State<crate::state::AppState>,
    mut req: Request<B>,
    next: Next<B>,
) -> Result<Response, AppError> {
    let token_opt = extract_session_token(
        req.headers(),
        &state.cfg.security.auth_mode,
        &state.cfg.security.cookie_name,
    );

    if let Some(token) = token_opt {
        let now = now_ms();
        let conn = crate::db::conn(&state.db).map_err(internal_err)?;
        let row = conn
            .query_row(
                r#"SELECT s.session_id, s.csrf_token, s.expires_at_ms, s.last_seen_ms,
                          u.user_id, u.username, u.role, u.mfa_enabled, u.user_storage_ns
                   FROM sessions s
                   JOIN users u ON u.user_id = s.user_id
                   WHERE s.session_id = ?1"#,
                params![token],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, i64>(7)?,
                        r.get::<_, String>(8)?,
                    ))
                },
            )
            .optional()
            .map_err(internal_err)?;

        if let Some((
            session_id,
            csrf_token,
            expires_at_ms,
            last_seen_ms,
            user_id,
            username,
            role_s,
            mfa_enabled_i64,
            user_storage_ns,
        )) = row
        {
            // CDC Step22: session TTL + idle timeout + MFA enforcement (admin/grader)
            let path = req.uri().path();
            let is_login = matches!(path, "/login" | "/admin/login" | "/grader/login");
            let auth_sensitive = path == "/me"
                || path == "/logout"
                || path.starts_with("/admin")
                || path.starts_with("/grader");

            // TTL expiry
            if expires_at_ms < now {
                // session expired; delete best-effort
                let _ = conn.execute(
                    "DELETE FROM sessions WHERE session_id = ?1",
                    params![session_id],
                );
                if auth_sensitive && !is_login {
                    return Err(AppError::new(
                        StatusCode::UNAUTHORIZED,
                        "session_expired",
                        "Session expired. Please login again.",
                    ));
                }
            } else {
                let role = match role_s.as_str() {
                    "admin" => Role::Admin,
                    "grader" => Role::Grader,
                    _ => Role::Student,
                };

                // Idle timeout (applied to MFA-required roles by default)
                if role_requires_mfa(&state.cfg.security, &role) {
                    let idle_ms = (state.cfg.security.session_idle_minutes as i64) * 60_000;
                    if idle_ms > 0 && (now - last_seen_ms) > idle_ms {
                        let _ = conn.execute(
                            "DELETE FROM sessions WHERE session_id = ?1",
                            params![session_id],
                        );
                        if auth_sensitive && !is_login {
                            return Err(AppError::new(
                                StatusCode::UNAUTHORIZED,
                                "session_expired",
                                "Session expired. Please login again.",
                            ));
                        }
                        // treat as unauthenticated for non-sensitive endpoints
                        return Ok(next.run(req).await);
                    }
                }

                // MFA mandatory roles: never accept a legacy session for admin/grader without MFA.
                if role_requires_mfa(&state.cfg.security, &role) && mfa_enabled_i64 == 0 {
                    let _ = conn.execute(
                        "DELETE FROM sessions WHERE session_id = ?1",
                        params![session_id],
                    );
                    if auth_sensitive && !is_login {
                        return Err(AppError::new(
                            StatusCode::LOCKED,
                            "mfa_enroll_required",
                            "MFA enrollment required.",
                        )
                        .with_details(json!({"next":"setup"})));
                    }
                    // Do not attach ctx; allow request to proceed as unauthenticated (eg /login).
                    return Ok(next.run(req).await);
                }

                let ctx = AuthContext {
                    user_id,
                    username,
                    role,
                    mfa_enabled: mfa_enabled_i64 != 0,
                    csrf_token,
                    user_storage_ns,
                    session_id,
                };
                req.extensions_mut().insert(ctx);

                let _ = conn.execute(
                    "UPDATE sessions SET last_seen_ms=?1 WHERE session_id=?2",
                    params![now, token],
                );
            }
        }
    }

    Ok(next.run(req).await)
}

/// Extract session token with security hardening
///
/// Defends against:
/// - Header injection attacks
/// - Case sensitivity attacks
/// - Whitespace bypasses
/// - Malformed Bearer tokens
pub(crate) fn extract_session_token(
    headers: &HeaderMap,
    mode: &str,
    cookie_name: &str,
) -> Option<String> {
    if mode == "header" {
        // Get Authorization header
        let auth_value = headers.get("authorization")?;

        // Convert to string with validation
        let auth = auth_value.to_str().ok()?;

        // Check for header injection attempts (null bytes, control chars)
        if auth.contains('\0') {
            return None;
        }
        for c in auth.chars() {
            if c.is_control() && c != '\t' {
                return None;
            }
        }

        // Trim whitespace
        let auth = auth.trim();

        // Case-insensitive Bearer prefix check
        if auth.len() < 7 {
            return None;
        }

        let prefix = &auth[..7];
        if !prefix.eq_ignore_ascii_case("bearer ") {
            return None;
        }

        // Extract token part
        let token = auth[7..].trim();

        // Validate token is not empty and contains only safe characters
        if token.is_empty() {
            return None;
        }

        // Token should be alphanumeric, dash, underscore (base64url-like)
        if !token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '=')
        {
            return None;
        }

        Some(token.to_string())
    } else {
        // Cookie mode
        let cookies = headers.get("cookie")?.to_str().ok()?;
        parse_cookie(cookies, cookie_name)
    }
}

pub async fn require_admin<B>(
    State(state): State<crate::state::AppState>,
    req: Request<B>,
    next: Next<B>,
) -> Result<Response, AppError> {
    require_role_with_state(&state, Role::Admin, req, next).await
}
pub async fn require_grader<B>(
    State(state): State<crate::state::AppState>,
    req: Request<B>,
    next: Next<B>,
) -> Result<Response, AppError> {
    require_role_with_state(&state, Role::Grader, req, next).await
}
pub async fn require_student<B>(
    State(state): State<crate::state::AppState>,
    req: Request<B>,
    next: Next<B>,
) -> Result<Response, AppError> {
    require_role_with_state(&state, Role::Student, req, next).await
}

async fn require_role_with_state<B>(
    state: &crate::state::AppState,
    role: Role,
    mut req: Request<B>,
    next: Next<B>,
) -> Result<Response, AppError> {
    let ctx_opt = req.extensions().get::<AuthContext>().cloned();
    let ctx = match ctx_opt {
        Some(c) => c,
        None => {
            return Err(AppError::new(
                StatusCode::UNAUTHORIZED,
                "not_authenticated",
                "Authentication required.",
            ));
        }
    };
    if ctx.role != role {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Forbidden.",
        ));
    }
    // CDC Step22: roles requiring MFA must have MFA enrolled.
    if role_requires_mfa(&state.cfg.security, &ctx.role) && !ctx.mfa_enabled {
        return Err(AppError::new(
            StatusCode::LOCKED,
            "mfa_enroll_required",
            "MFA enrollment required.",
        )
        .with_details(json!({"next":"setup"})));
    }
    req.extensions_mut().insert(ctx);
    Ok(next.run(req).await)
}

/// CSRF check for cookie-based auth.
/// Apply this middleware to admin/grader routers (mutating endpoints).
pub async fn csrf_check<B>(
    State(state): State<crate::state::AppState>,
    req: Request<B>,
    next: Next<B>,
) -> Result<Response, AppError> {
    if state.cfg.security.auth_mode != "cookie" {
        return Ok(next.run(req).await);
    }
    let method = req.method().clone();
    let is_mutating = matches!(
        method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    if !is_mutating {
        return Ok(next.run(req).await);
    }

    let ctx = req
        .extensions()
        .get::<AuthContext>()
        .cloned()
        .ok_or_else(|| {
            AppError::new(
                StatusCode::UNAUTHORIZED,
                "not_authenticated",
                "Authentication required.",
            )
        })?;

    let header_name = state.cfg.security.csrf_header_name.as_str();
    let token = req
        .headers()
        .get(header_name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !crate::crypto::ct_compare::ct_eq_str(token, &ctx.csrf_token) {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "csrf_failed",
            "CSRF token missing or invalid.",
        ));
    }
    Ok(next.run(req).await)
}

pub async fn post_login_student(
    State(state): State<crate::state::AppState>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), AppError> {
    crate::middleware::rate_limit::check_login(&headers, &body.identifier)?;

    login_with_role(state, body, Role::Student).await
}

pub async fn post_login_admin(
    State(state): State<crate::state::AppState>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), AppError> {
    crate::middleware::rate_limit::check_login(&headers, &body.identifier)?;

    login_with_role(state, body, Role::Admin).await
}

pub async fn post_login_grader(
    State(state): State<crate::state::AppState>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), AppError> {
    crate::middleware::rate_limit::check_login(&headers, &body.identifier)?;

    login_with_role(state, body, Role::Grader).await
}

/// Unified login endpoint - accepts any role and auto-detects from database
pub async fn post_unified_login(
    State(state): State<crate::state::AppState>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), AppError> {
    crate::middleware::rate_limit::check_login(&headers, &body.identifier)?;

    unified_login(state, body).await
}

async fn unified_login(
    state: crate::state::AppState,
    body: LoginRequest,
) -> Result<(HeaderMap, Json<LoginResponse>), AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let row = conn
        .query_row(
            "SELECT user_id, pw_hash, role, mfa_enabled, disabled FROM users WHERE username=?1 OR email=?1 OR student_id=?1",
            params![body.identifier],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?)),
        )
        .optional()
        .map_err(internal_err)?;

    let (user_id, pw_hash, role_s, mfa_enabled_i64, disabled_i64) = match row {
        Some(r) => r,
        None => {
            return Err(AppError::new(
                StatusCode::UNAUTHORIZED,
                "invalid_credentials",
                "Invalid credentials.",
            ));
        }
    };

    let role = match role_s.as_str() {
        "admin" => Role::Admin,
        "grader" => Role::Grader,
        _ => Role::Student,
    };

    if disabled_i64 != 0 {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "disabled",
            "Account disabled.",
        ));
    }
    if !verify_password(&pw_hash, &body.password) {
        return Err(AppError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "Invalid credentials.",
        ));
    }

    // CDC Step22: MFA enforcement is role-driven by config (security.mfa_required_for_roles).
    if role_requires_mfa(&state.cfg.security, &role) {
        let next = if mfa_enabled_i64 != 0 {
            "verify"
        } else {
            "setup"
        };
        let (pre_session_id, csrf_token) = create_pre_mfa_session(
            &mut conn,
            user_id,
            role.clone(),
            state.cfg.security.mfa_pre_session_ttl_minutes,
            state.cfg.security.single_session_per_user,
        )
        .map_err(internal_err)?;

        let mut headers = HeaderMap::new();
        if state.cfg.security.auth_mode == "cookie" {
            let max_age_s = (state.cfg.security.mfa_pre_session_ttl_minutes as i64) * 60;
            let mut cookie = format!(
                "{}={}; Path=/; HttpOnly; SameSite={}; Max-Age={}",
                state.cfg.security.cookie_name,
                pre_session_id,
                state.cfg.security.cookie_same_site,
                max_age_s
            );
            if state.cfg.security.cookie_secure {
                cookie.push_str("; Secure");
            }
            headers.insert("set-cookie", cookie.parse().unwrap());
        }

        let resp = LoginResponse {
            csrf_token: Some(csrf_token.clone()),
            session_token: if state.cfg.security.auth_mode == "header" {
                Some(pre_session_id.clone())
            } else {
                None
            },
            role: role.as_str().to_string(),
            mfa_next: Some(next.to_string()),
            mfa_backup_codes: None,
        };
        return Ok((headers, Json(resp)));
    }

    let (session_id, csrf_token) = create_session(
        &mut conn,
        user_id,
        state.cfg.security.session_ttl_minutes,
        state.cfg.security.single_session_per_user,
    )
    .map_err(internal_err)?;

    let mut headers = HeaderMap::new();
    if state.cfg.security.auth_mode == "cookie" {
        let max_age_s = (state.cfg.security.session_ttl_minutes as i64) * 60;
        let mut cookie = format!(
            "{}={}; Path=/; HttpOnly; SameSite={}; Max-Age={}",
            state.cfg.security.cookie_name,
            session_id,
            state.cfg.security.cookie_same_site,
            max_age_s
        );
        if state.cfg.security.cookie_secure {
            cookie.push_str("; Secure");
        }
        headers.insert("set-cookie", cookie.parse().unwrap());
    }

    let resp = LoginResponse {
        csrf_token: Some(csrf_token.clone()),
        session_token: if state.cfg.security.auth_mode == "header" {
            Some(session_id.clone())
        } else {
            None
        },
        role: role.as_str().to_string(),
        mfa_next: None,
        mfa_backup_codes: None,
    };
    Ok((headers, Json(resp)))
}

async fn login_with_role(
    state: crate::state::AppState,
    body: LoginRequest,
    expected_role: Role,
) -> Result<(HeaderMap, Json<LoginResponse>), AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let row = conn
        .query_row(
            "SELECT user_id, pw_hash, role, mfa_enabled, disabled FROM users WHERE username=?1 OR email=?1 OR student_id=?1",
            params![body.identifier],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?)),
        )
        .optional()
        .map_err(internal_err)?;

    let (user_id, pw_hash, role_s, mfa_enabled_i64, disabled_i64) = match row {
        Some(r) => r,
        None => {
            return Err(AppError::new(
                StatusCode::UNAUTHORIZED,
                "invalid_credentials",
                "Invalid credentials.",
            ));
        }
    };

    let role = match role_s.as_str() {
        "admin" => Role::Admin,
        "grader" => Role::Grader,
        _ => Role::Student,
    };
    if role != expected_role {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Forbidden.",
        ));
    }
    if disabled_i64 != 0 {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "disabled",
            "Account disabled.",
        ));
    }
    if !verify_password(&pw_hash, &body.password) {
        return Err(AppError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "Invalid credentials.",
        ));
    }

    // CDC Step22: MFA enforcement is role-driven by config (security.mfa_required_for_roles).
    if role_requires_mfa(&state.cfg.security, &role) {
        let next = if mfa_enabled_i64 != 0 {
            "verify"
        } else {
            "setup"
        };
        let (pre_session_id, csrf_token) = create_pre_mfa_session(
            &mut conn,
            user_id,
            role.clone(),
            state.cfg.security.mfa_pre_session_ttl_minutes,
            state.cfg.security.single_session_per_user,
        )
        .map_err(internal_err)?;

        let mut headers = HeaderMap::new();
        if state.cfg.security.auth_mode == "cookie" {
            let max_age_s = (state.cfg.security.mfa_pre_session_ttl_minutes as i64) * 60;
            let mut cookie = format!(
                "{}={}; Path=/; HttpOnly; SameSite={}; Max-Age={}",
                state.cfg.security.cookie_name,
                pre_session_id,
                state.cfg.security.cookie_same_site,
                max_age_s
            );
            if state.cfg.security.cookie_secure {
                cookie.push_str("; Secure");
            }
            headers.insert("set-cookie", cookie.parse().unwrap());
        }

        let resp = LoginResponse {
            csrf_token: Some(csrf_token.clone()),
            session_token: if state.cfg.security.auth_mode == "header" {
                Some(pre_session_id.clone())
            } else {
                None
            },
            role: role.as_str().to_string(),
            mfa_next: Some(next.to_string()),
            mfa_backup_codes: None,
        };
        return Ok((headers, Json(resp)));
    }

    let (session_id, csrf_token) = create_session(
        &mut conn,
        user_id,
        state.cfg.security.session_ttl_minutes,
        state.cfg.security.single_session_per_user,
    )
    .map_err(internal_err)?;

    let mut headers = HeaderMap::new();
    if state.cfg.security.auth_mode == "cookie" {
        let max_age_s = (state.cfg.security.session_ttl_minutes as i64) * 60;
        let mut cookie = format!(
            "{}={}; Path=/; HttpOnly; SameSite={}; Max-Age={}",
            state.cfg.security.cookie_name,
            session_id,
            state.cfg.security.cookie_same_site,
            max_age_s
        );
        if state.cfg.security.cookie_secure {
            cookie.push_str("; Secure");
        }
        headers.insert("set-cookie", cookie.parse().unwrap());
    }

    let resp = LoginResponse {
        csrf_token: Some(csrf_token.clone()),
        session_token: if state.cfg.security.auth_mode == "header" {
            Some(session_id.clone())
        } else {
            None
        },
        role: role.as_str().to_string(),
        mfa_next: None,
        mfa_backup_codes: None,
    };
    Ok((headers, Json(resp)))
}

pub async fn get_me(
    State(_state): State<crate::state::AppState>,
    ctx_opt: Option<axum::extract::Extension<AuthContext>>,
) -> Result<Json<MeResponse>, AppError> {
    let ctx = ctx_opt.map(|c| c.0).ok_or_else(|| {
        AppError::new(
            StatusCode::UNAUTHORIZED,
            "not_authenticated",
            "Authentication required.",
        )
    })?;

    Ok(Json(MeResponse {
        username: ctx.username.clone(),
        role: ctx.role.as_str().to_string(),
        user_storage_ns: ctx.user_storage_ns,
        visible_tabs: crate::models::get_visible_tabs(&ctx.role),
    }))
}

/// Logout endpoint (idempotent): deletes the current session if present.
pub async fn post_logout(
    State(state): State<crate::state::AppState>,
    headers: HeaderMap,
) -> Result<Json<crate::models::OkResponse>, AppError> {
    let sid_opt = extract_session_token(
        &headers,
        &state.cfg.security.auth_mode,
        &state.cfg.security.cookie_name,
    );
    let sid = match sid_opt {
        Some(s) => s,
        None => return Ok(Json(crate::models::OkResponse { ok: true })),
    };

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let _ = conn.execute("DELETE FROM sessions WHERE session_id = ?1", params![sid]);
    let _ = conn.execute(
        "DELETE FROM pre_mfa_sessions WHERE pre_session_id = ?1",
        params![sid],
    );
    Ok(Json(crate::models::OkResponse { ok: true }))
}

pub fn hash_password(password: &str) -> anyhow::Result<String> {
    use argon2::password_hash::{PasswordHasher, SaltString};
    use argon2::Argon2;
    let mut rng = OsRng;
    let salt = SaltString::generate(&mut rng);
    let argon2 = Argon2::default();
    let hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow::anyhow!("argon2 hash_password: {e}"))?
        .to_string();
    Ok(hash)
}

pub fn verify_password(pw_hash: &str, password: &str) -> bool {
    use argon2::password_hash::{PasswordHash, PasswordVerifier};
    use argon2::Argon2;

    // Always parse a dummy hash to maintain constant time
    // This prevents timing attacks based on hash validity
    let dummy_hash = "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    let (parsed, is_valid_hash) = match PasswordHash::new(pw_hash) {
        Ok(p) => (p, true),
        Err(_) => (PasswordHash::new(dummy_hash).unwrap(), false),
    };

    let verify_result = Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok();

    // Constant-time AND: both must be true
    is_valid_hash & verify_result
}

pub(crate) fn create_session(
    conn: &mut rusqlite::Connection,
    user_id: i64,
    ttl_minutes: u64,
    single_session_per_user: bool,
) -> anyhow::Result<(String, String)> {
    let sid = generate_secure_token()?;
    let session_id = b64url_encode(&sid);

    let csrf = generate_secure_token()?;
    let csrf_token = b64url_encode(&csrf);

    let now = now_ms();
    let expires = now + (ttl_minutes as i64) * 60_000;

    // CDC: single active session per account (configurable, default true)
    if single_session_per_user {
        conn.execute("DELETE FROM sessions WHERE user_id = ?1", params![user_id])?;
        conn.execute(
            "DELETE FROM pre_mfa_sessions WHERE user_id = ?1",
            params![user_id],
        )?;
    }

    conn.execute(
        "INSERT INTO sessions(session_id, user_id, csrf_token, created_at_ms, expires_at_ms, last_seen_ms) VALUES(?,?,?,?,?,?)",
        params![session_id, user_id, csrf_token, now, expires, now],
    )?;

    Ok((session_id, csrf_token))
}

fn internal_err<E: std::fmt::Debug>(_e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "Internal error.",
    )
    .with_details(json!({"hint":"see server logs"}))
}

pub(crate) fn create_pre_mfa_session(
    conn: &mut rusqlite::Connection,
    user_id: i64,
    role: Role,
    ttl_minutes: u64,
    single_session_per_user: bool,
) -> anyhow::Result<(String, String)> {
    let sid = generate_secure_token()?;
    let pre_session_id = b64url_encode(&sid);

    let csrf = generate_secure_token()?;
    let csrf_token = b64url_encode(&csrf);

    let now = now_ms();
    let expires = now + (ttl_minutes as i64) * 60_000;

    // Single active session per account: drop any existing sessions (including pre-MFA).
    if single_session_per_user {
        conn.execute("DELETE FROM sessions WHERE user_id = ?1", params![user_id])?;
        conn.execute(
            "DELETE FROM pre_mfa_sessions WHERE user_id = ?1",
            params![user_id],
        )?;
    }

    conn.execute(
        "INSERT INTO pre_mfa_sessions(pre_session_id, user_id, role, csrf_token, created_at_ms, expires_at_ms, last_seen_ms) VALUES(?,?,?,?,?,?,?)",
        params![pre_session_id, user_id, role.as_str(), csrf_token, now, expires, now],
    )?;

    Ok((pre_session_id, csrf_token))
}

/// Check if system needs initial setup (no users exist)
pub async fn check_setup_status(
    State(state): State<crate::state::AppState>,
) -> Result<Json<crate::models::SetupStatus>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .map_err(internal_err)?;

    let needs_setup = count == 0;
    let message = if needs_setup {
        "No users found. System needs initial setup.".to_string()
    } else {
        "System is already configured.".to_string()
    };

    Ok(Json(crate::models::SetupStatus {
        needs_setup,
        message,
    }))
}

/// Create first admin user (only works if no users exist)
pub async fn setup_first_admin(
    State(state): State<crate::state::AppState>,
    Json(body): Json<crate::models::SetupAdminRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    // Check that no users exist
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .map_err(internal_err)?;

    if count > 0 {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "setup_already_complete",
            "System already has users. Cannot run initial setup.",
        ));
    }

    // Validate username
    let username = body.username.trim();

    if username.len() < 3 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_username",
            "Username must be at least 3 characters.",
        ));
    }

    if username.len() > 32 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_username",
            "Username must not exceed 32 characters.",
        ));
    }

    // Validate username characters (alphanumeric, underscore, hyphen)
    if !username
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_username",
            "Username can only contain letters, numbers, underscores, and hyphens.",
        ));
    }

    // Validate password strength (basic check)
    if body.password.len() < 8 {
        return Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "weak_password",
            "Password must be at least 8 characters.",
        ));
    }

    // Hash password
    let pw_hash = hash_password(&body.password).map_err(internal_err)?;

    // Check if username already exists (defensive, should not happen on first setup)
    let existing_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM users WHERE username=?1",
            params![username],
            |r| r.get(0),
        )
        .map_err(internal_err)?;

    if existing_count > 0 {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "username_exists",
            "Username already exists.",
        ));
    }

    // Generate unique user_storage_ns
    let ns_token = generate_secure_token().map_err(internal_err)?;
    let user_storage_ns = b64url_encode(&ns_token[0..16]);

    let now = now_ms();

    // Create admin user (email can be NULL since SMTP is not configured yet)
    let user_id = conn
        .query_row(
            "INSERT INTO users(username, email, role, pw_hash, user_storage_ns, created_at_ms, disabled) VALUES(?1,NULL,'admin',?2,?3,?4,0) RETURNING user_id",
            params![username, pw_hash, user_storage_ns, now],
            |r| r.get::<_, i64>(0),
        )
        .map_err(internal_err)?;

    // Create session
    let (session_id, csrf_token) = create_session(
        &mut conn,
        user_id,
        state.cfg.security.session_ttl_minutes,
        state.cfg.security.single_session_per_user,
    )
    .map_err(internal_err)?;

    let mut headers = HeaderMap::new();
    if state.cfg.security.auth_mode == "cookie" {
        let max_age_s = (state.cfg.security.session_ttl_minutes as i64) * 60;
        let mut cookie = format!(
            "{}={}; Path=/; HttpOnly; SameSite={}; Max-Age={}",
            state.cfg.security.cookie_name,
            session_id,
            state.cfg.security.cookie_same_site,
            max_age_s
        );
        if state.cfg.security.cookie_secure {
            cookie.push_str("; Secure");
        }
        headers.insert("set-cookie", cookie.parse().unwrap());
    }

    let resp = LoginResponse {
        csrf_token: Some(csrf_token),
        session_token: if state.cfg.security.auth_mode == "header" {
            Some(session_id)
        } else {
            None
        },
        role: "admin".to_string(),
        mfa_next: None,
        mfa_backup_codes: None,
    };

    Ok((headers, Json(resp)))
}
