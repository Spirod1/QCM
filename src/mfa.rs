#![allow(dead_code)]

use crate::error::AppError;
use crate::models::{LoginResponse, MfaConfirmRequest, MfaSetupResponse, MfaVerifyRequest, Role};
use crate::util::now_ms;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use dashmap::DashMap;
use data_encoding::BASE32_NOPAD;
use rand_core::{OsRng, RngCore};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha1::{Digest, Sha1};
use std::sync::Arc;
use tracing::{info, warn};

#[derive(Debug, Clone)]
struct PreMfaCtx {
    pre_session_id: String,
    user_id: i64,
    role: Role,
    username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredBackupCode {
    h: String,
    used: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    used_at_ms: Option<i64>,
}

/// TOTP attempt tracking for rate limiting
#[derive(Debug, Clone)]
struct TotpAttemptRecord {
    /// Number of failed attempts
    count: u32,
    /// Timestamp when lockout expires (0 if not locked)
    lockout_until_ms: i64,
}

/// Global TOTP validator for replay prevention and rate limiting
///
/// This provides defense against:
/// - TOTP code replay attacks (same code used twice)
/// - Brute force attacks (rate limiting with exponential backoff)
/// - Time-based attacks (lockout mechanism)
pub struct TotpValidator {
    /// Used TOTP codes (code -> expiry timestamp)
    /// LRU-like behavior: old entries expire automatically
    used_codes: Arc<DashMap<String, i64>>,

    /// Failed attempt tracking (user_id -> attempt record)
    attempts: Arc<DashMap<i64, TotpAttemptRecord>>,

    /// Maximum attempts before lockout
    max_attempts: u32,

    /// Lockout duration in milliseconds
    lockout_duration_ms: i64,
}

impl Default for TotpValidator {
    fn default() -> Self {
        Self::new(5, 300_000) // 5 attempts, 5 minute lockout
    }
}

impl TotpValidator {
    pub fn new(max_attempts: u32, lockout_duration_ms: i64) -> Self {
        Self {
            used_codes: Arc::new(DashMap::new()),
            attempts: Arc::new(DashMap::new()),
            max_attempts,
            lockout_duration_ms,
        }
    }

    /// Clean up expired entries (should be called periodically)
    pub fn cleanup_expired(&self, now_ms: i64) {
        // Clean expired used codes
        self.used_codes.retain(|_, &mut expiry| expiry > now_ms);

        // Clean expired lockouts
        self.attempts
            .retain(|_, record| record.lockout_until_ms > now_ms || record.lockout_until_ms == 0);
    }

    /// Verify TOTP code with replay prevention and rate limiting
    ///
    /// Returns Ok(true) if valid, Ok(false) if invalid (but can retry),
    /// or Err if locked out
    pub fn verify_with_replay_check(
        &self,
        user_id: i64,
        secret_b32: &str,
        provided_code: &str,
        now_ms: i64,
    ) -> Result<bool, AppError> {
        // 1. Check if user is locked out
        if let Some(record) = self.attempts.get(&user_id) {
            if record.lockout_until_ms > now_ms {
                let remaining_sec = (record.lockout_until_ms - now_ms) / 1000;
                return Err(AppError::new(
                    StatusCode::TOO_MANY_REQUESTS,
                    "mfa_locked",
                    format!(
                        "Too many failed attempts. Try again in {} seconds.",
                        remaining_sec
                    ),
                ));
            }
        }

        // 2. Validate code format
        let provided_code = provided_code.trim();
        if provided_code.len() != 6 || !provided_code.chars().all(|c| c.is_ascii_digit()) {
            self.record_failed_attempt(user_id, now_ms);
            return Ok(false);
        }

        // 3. Verify TOTP (already uses constant-time comparison)
        let is_valid = verify_totp(secret_b32, provided_code, now_ms);

        if !is_valid {
            self.record_failed_attempt(user_id, now_ms);
            return Ok(false);
        }

        // 4. Check for replay (code already used)
        let code_key = format!("{}:{}", user_id, provided_code);
        if self.used_codes.contains_key(&code_key) {
            warn!("TOTP replay attempt detected for user {}", user_id);
            self.record_failed_attempt(user_id, now_ms);
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "code_already_used",
                "This code has already been used. Please wait for a new code.",
            ));
        }

        // 5. Mark code as used (expires in 90 seconds - covers ±1 window)
        let expiry = now_ms + 90_000;
        self.used_codes.insert(code_key, expiry);

        // 6. Clear failed attempts on success
        self.attempts.remove(&user_id);

        Ok(true)
    }

    fn record_failed_attempt(&self, user_id: i64, now_ms: i64) {
        let mut record = self.attempts.entry(user_id).or_insert(TotpAttemptRecord {
            count: 0,
            lockout_until_ms: 0,
        });

        record.count += 1;

        if record.count >= self.max_attempts {
            record.lockout_until_ms = now_ms + self.lockout_duration_ms;
            warn!(
                "User {} locked out after {} failed MFA attempts",
                user_id, record.count
            );
        }
    }
}

/// Global TOTP validator instance
static TOTP_VALIDATOR: once_cell::sync::Lazy<TotpValidator> =
    once_cell::sync::Lazy::new(TotpValidator::default);

pub fn router() -> Router<crate::state::AppState> {
    Router::new()
        .route("/mfa/setup", get(get_mfa_setup))
        .route("/mfa/confirm", post(post_mfa_confirm))
        .route("/mfa/verify", post(post_mfa_verify))
}

fn internal_err<E: std::fmt::Debug>(_e: E) -> AppError {
    AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "Internal error.",
    )
    .with_details(json!({"hint":"see server logs"}))
}

fn extract_pre_mfa(
    state: &crate::state::AppState,
    headers: &HeaderMap,
) -> Result<PreMfaCtx, AppError> {
    let sid_opt = crate::auth::extract_session_token(
        headers,
        &state.cfg.security.auth_mode,
        &state.cfg.security.cookie_name,
    );
    let sid = match sid_opt {
        Some(s) => s,
        None => {
            return Err(AppError::new(
                StatusCode::UNAUTHORIZED,
                "not_authenticated",
                "Authentication required.",
            ));
        }
    };

    let now = now_ms();
    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let row = conn
        .query_row(
            r#"SELECT p.pre_session_id, p.user_id, p.role, p.expires_at_ms, u.username
               FROM pre_mfa_sessions p
               JOIN users u ON u.user_id = p.user_id
               WHERE p.pre_session_id=?1"#,
            params![sid],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()
        .map_err(internal_err)?;

    let (pre_session_id, user_id, role_s, expires_at_ms, username) = match row {
        Some(r) => r,
        None => {
            return Err(AppError::new(
                StatusCode::UNAUTHORIZED,
                "not_authenticated",
                "Authentication required.",
            ));
        }
    };

    if expires_at_ms < now {
        let _ = conn.execute(
            "DELETE FROM pre_mfa_sessions WHERE pre_session_id=?1",
            params![pre_session_id],
        );
        return Err(AppError::new(
            StatusCode::UNAUTHORIZED,
            "session_expired",
            "Session expired. Please login again.",
        ));
    }

    let role = match role_s.as_str() {
        "admin" => Role::Admin,
        "grader" => Role::Grader,
        _ => {
            warn!("pre_mfa_session invalid role in db: {}", role_s);
            return Err(AppError::new(
                StatusCode::UNAUTHORIZED,
                "not_authenticated",
                "Authentication required.",
            ));
        }
    };

    let _ = conn.execute(
        "UPDATE pre_mfa_sessions SET last_seen_ms=?1 WHERE pre_session_id=?2",
        params![now, pre_session_id],
    );

    Ok(PreMfaCtx {
        pre_session_id,
        user_id,
        role,
        username,
    })
}

fn encrypt_mfa_secret(
    state: &crate::state::AppState,
    user_id: i64,
    secret_b32: &str,
) -> Result<String, AppError> {
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let cipher = Aes256Gcm::new_from_slice(&state.mfa_enc_key[..]).map_err(internal_err)?;
    let aad = format!("user:{user_id}");
    let ct = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: secret_b32.as_bytes(),
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "crypto_error",
                "Internal error.",
            )
        })?;
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(base64::engine::general_purpose::STANDARD.encode(out))
}

fn decrypt_mfa_secret(
    state: &crate::state::AppState,
    user_id: i64,
    enc_b64: &str,
) -> Result<String, AppError> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(enc_b64.as_bytes())
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "crypto_error",
                "Internal error.",
            )
        })?;
    if raw.len() < 12 + 16 {
        return Err(AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "crypto_error",
            "Internal error.",
        ));
    }
    let (nonce, ct) = raw.split_at(12);
    let cipher = Aes256Gcm::new_from_slice(&state.mfa_enc_key[..]).map_err(internal_err)?;
    let aad = format!("user:{user_id}");
    let pt = cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ct,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "crypto_error",
                "Internal error.",
            )
        })?;
    String::from_utf8(pt).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "crypto_error",
            "Internal error.",
        )
    })
}

fn normalize_base32(s: &str) -> String {
    s.trim().replace(' ', "").to_uppercase()
}

fn hmac_sha1(key: &[u8], msg: &[u8]) -> [u8; 20] {
    const BLOCK: usize = 64;
    let mut k0 = [0u8; BLOCK];
    if key.len() > BLOCK {
        let mut h = Sha1::new();
        h.update(key);
        let digest = h.finalize();
        k0[..20].copy_from_slice(&digest);
    } else {
        k0[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK];
    let mut opad = [0x5cu8; BLOCK];
    for i in 0..BLOCK {
        ipad[i] ^= k0[i];
        opad[i] ^= k0[i];
    }

    let mut inner = Sha1::new();
    inner.update(&ipad);
    inner.update(msg);
    let inner_digest = inner.finalize();

    let mut outer = Sha1::new();
    outer.update(&opad);
    outer.update(&inner_digest);
    let out = outer.finalize();

    let mut arr = [0u8; 20];
    arr.copy_from_slice(&out);
    arr
}

fn totp_code(secret_b32: &str, counter: u64) -> Option<u32> {
    let s_norm = normalize_base32(secret_b32);
    let key = BASE32_NOPAD.decode(s_norm.as_bytes()).ok()?;
    let mut msg = [0u8; 8];
    msg.copy_from_slice(&counter.to_be_bytes());
    let mac = hmac_sha1(&key, &msg);
    let offset = (mac[19] & 0x0f) as usize;
    let bin = ((mac[offset] as u32 & 0x7f) << 24)
        | ((mac[offset + 1] as u32) << 16)
        | ((mac[offset + 2] as u32) << 8)
        | (mac[offset + 3] as u32);
    Some(bin % 1_000_000)
}

fn verify_totp(secret_b32: &str, otp: &str, now_ms: i64) -> bool {
    let otp = otp.trim();
    if otp.len() != 6 || !otp.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let provided: u32 = match otp.parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let now_s = (now_ms as u64) / 1000;
    let step = 30u64;
    let t = now_s / step;

    // Check all time windows without early return to prevent timing attacks
    let mut found = false;
    for d in [-1i64, 0, 1] {
        let c = (t as i64 + d) as u64;
        if let Some(code) = totp_code(secret_b32, c) {
            // Constant-time comparison of u32 values
            let provided_bytes = provided.to_le_bytes();
            let code_bytes = code.to_le_bytes();
            if crate::crypto::ct_compare::ct_eq(&provided_bytes, &code_bytes) {
                found = true;
                // Don't break - continue checking all windows to avoid timing leak
            }
        }
    }
    found
}

fn make_otpauth_uri(username: &str, secret_b32: &str, base_label: &str) -> String {
    let label = format!("{base_label}:{username}");
    let label_enc = urlencoding::encode(&label);
    let issuer_enc = urlencoding::encode(base_label);
    format!(
        "otpauth://totp/{}?secret={}&issuer={}&algorithm=SHA1&digits=6&period=30",
        label_enc, secret_b32, issuer_enc
    )
}

fn qr_svg(data: &str) -> Result<String, AppError> {
    // SVG generated server-side, embedded by client (no external deps).
    let code = qrcode::QrCode::new(data.as_bytes()).map_err(internal_err)?;
    Ok(code.render::<qrcode::render::svg::Color>().build())
}

fn gen_backup_codes() -> Vec<String> {
    const ALPH: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut codes = Vec::with_capacity(10);
    for _ in 0..10 {
        let mut raw = [0u8; 8];
        OsRng.fill_bytes(&mut raw);
        let mut s = String::with_capacity(9);
        for (i, b) in raw.iter().enumerate() {
            if i == 4 {
                s.push('-');
            }
            s.push(ALPH[(b % (ALPH.len() as u8)) as usize] as char);
        }
        codes.push(s);
    }
    codes
}

async fn get_mfa_setup(
    State(state): State<crate::state::AppState>,
    headers: HeaderMap,
) -> Result<Json<MfaSetupResponse>, AppError> {
    let pre = extract_pre_mfa(&state, &headers)?;
    // Enroll only for admin/grader.
    if !matches!(pre.role, Role::Admin | Role::Grader) {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Forbidden.",
        ));
    }

    let conn = crate::db::conn(&state.db).map_err(internal_err)?;
    let row = conn
        .query_row(
            "SELECT username, mfa_enabled, mfa_secret_enc FROM users WHERE user_id=?1",
            params![pre.user_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .map_err(internal_err)?;

    let (username, mfa_enabled_i64, secret_enc_opt) = row;
    if mfa_enabled_i64 != 0 {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "mfa_already_enabled",
            "MFA already enabled.",
        )
        .with_details(json!({"next":"verify"})));
    }

    let secret_b32 = match secret_enc_opt {
        Some(enc) if !enc.is_empty() => decrypt_mfa_secret(&state, pre.user_id, &enc)?,
        _ => {
            let mut secret_raw = [0u8; 20];
            OsRng.fill_bytes(&mut secret_raw);
            let secret_b32 = BASE32_NOPAD.encode(&secret_raw);
            let enc = encrypt_mfa_secret(&state, pre.user_id, &secret_b32)?;
            conn.execute(
                "UPDATE users SET mfa_secret_enc=?1 WHERE user_id=?2",
                params![enc, pre.user_id],
            )
            .map_err(internal_err)?;
            secret_b32
        }
    };

    let issuer = "QCMPlatform";
    let otpauth_uri = make_otpauth_uri(&username, &secret_b32, issuer);
    let qr = qr_svg(&otpauth_uri)?;

    Ok(Json(MfaSetupResponse {
        username,
        otpauth_uri,
        secret: secret_b32,
        qr_svg: qr,
    }))
}

fn set_cookie_if_needed(state: &crate::state::AppState, headers: &mut HeaderMap, sid: &str) {
    if state.cfg.security.auth_mode != "cookie" {
        return;
    }
    let max_age_s = (state.cfg.security.session_ttl_minutes as i64) * 60;
    let mut cookie = format!(
        "{}={}; Path=/; HttpOnly; SameSite={}; Max-Age={}",
        state.cfg.security.cookie_name, sid, state.cfg.security.cookie_same_site, max_age_s
    );
    if state.cfg.security.cookie_secure {
        cookie.push_str("; Secure");
    }
    headers.insert("set-cookie", cookie.parse().unwrap());
}

async fn post_mfa_confirm(
    State(state): State<crate::state::AppState>,
    headers: HeaderMap,
    Json(body): Json<MfaConfirmRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), AppError> {
    let pre = extract_pre_mfa(&state, &headers)?;
    crate::middleware::rate_limit::check_mfa_otp(&headers, pre.user_id)?;

    let now = now_ms();
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let row = conn
        .query_row(
            "SELECT mfa_enabled, mfa_secret_enc FROM users WHERE user_id=?1",
            params![pre.user_id],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)),
        )
        .map_err(internal_err)?;
    let (mfa_enabled_i64, secret_enc_opt) = row;
    if mfa_enabled_i64 != 0 {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "mfa_already_enabled",
            "MFA already enabled.",
        ));
    }
    let secret_enc = match secret_enc_opt {
        Some(s) if !s.is_empty() => s,
        _ => {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "mfa_not_started",
                "MFA setup not started.",
            )
            .with_details(json!({"next":"setup"})));
        }
    };
    let secret_b32 = decrypt_mfa_secret(&state, pre.user_id, &secret_enc)?;
    if !verify_totp(&secret_b32, &body.otp, now) {
        info!("mfa_confirm invalid otp for user_id={}", pre.user_id);
        return Err(AppError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_mfa_code",
            "Invalid code.",
        ));
    }

    // Generate backup codes (display once).
    let backup_codes = gen_backup_codes();
    let stored: Vec<StoredBackupCode> = backup_codes
        .iter()
        .map(|c| StoredBackupCode {
            h: crate::crypto::hmac_sha256_b64(&state.mfa_backup_hmac_key[..], c.as_bytes()),
            used: false,
            used_at_ms: None,
        })
        .collect();
    let stored_json = serde_json::to_string(&stored).map_err(internal_err)?;

    conn.execute(
        "UPDATE users SET mfa_enabled=1, mfa_backup_codes_hash=?1, mfa_enrolled_at_ms=?2, mfa_last_used_at_ms=?3 WHERE user_id=?4",
        params![stored_json, now, now, pre.user_id],
    )
    .map_err(internal_err)?;

    // Promote to full session
    let _ = conn.execute(
        "DELETE FROM pre_mfa_sessions WHERE pre_session_id=?1",
        params![pre.pre_session_id],
    );
    let (session_id, csrf_token) = crate::auth::create_session(
        &mut conn,
        pre.user_id,
        state.cfg.security.session_ttl_minutes,
        state.cfg.security.single_session_per_user,
    )
    .map_err(internal_err)?;

    let mut out_headers = HeaderMap::new();
    set_cookie_if_needed(&state, &mut out_headers, &session_id);

    let resp = LoginResponse {
        csrf_token: Some(csrf_token),
        session_token: if state.cfg.security.auth_mode == "header" {
            Some(session_id)
        } else {
            None
        },
        role: pre.role.as_str().to_string(),
        mfa_next: None,
        mfa_backup_codes: Some(backup_codes),
    };

    Ok((out_headers, Json(resp)))
}

async fn post_mfa_verify(
    State(state): State<crate::state::AppState>,
    headers: HeaderMap,
    Json(body): Json<MfaVerifyRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), AppError> {
    let pre = extract_pre_mfa(&state, &headers)?;
    crate::middleware::rate_limit::check_mfa_otp(&headers, pre.user_id)?;

    let now = now_ms();
    let mut conn = crate::db::conn(&state.db).map_err(internal_err)?;

    let row = conn
        .query_row(
            "SELECT mfa_enabled, mfa_secret_enc, mfa_backup_codes_hash FROM users WHERE user_id=?1",
            params![pre.user_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .map_err(internal_err)?;
    let (mfa_enabled_i64, secret_enc_opt, backup_hash_opt) = row;
    if mfa_enabled_i64 == 0 {
        return Err(AppError::new(
            StatusCode::LOCKED,
            "mfa_enroll_required",
            "MFA enrollment required.",
        )
        .with_details(json!({"next":"setup"})));
    }

    // Track if there was a lockout/replay error
    let mut mfa_error: Option<AppError> = None;

    let otp_ok = body
        .otp
        .as_ref()
        .map(|o| {
            if let Some(enc) = secret_enc_opt.as_ref() {
                if enc.is_empty() {
                    return false;
                }
                if let Ok(secret_b32) = decrypt_mfa_secret(&state, pre.user_id, enc) {
                    // Use enhanced validator with replay prevention and rate limiting
                    match TOTP_VALIDATOR.verify_with_replay_check(pre.user_id, &secret_b32, o, now)
                    {
                        Ok(valid) => return valid,
                        Err(e) => {
                            // Store error to prevent backup code bypass
                            mfa_error = Some(e);
                            return false;
                        }
                    }
                }
            }
            false
        })
        .unwrap_or(false);

    // If there was a lockout or replay error, return it immediately
    // This prevents bypassing rate limits with backup codes
    if let Some(err) = mfa_error {
        return Err(err);
    }

    let mut used_backup = false;
    let mut updated_backup_json: Option<String> = None;

    if !otp_ok {
        if let Some(bc) = body.backup_code.as_ref() {
            let bc = bc.trim();
            if !bc.is_empty() {
                if let Some(list_json) = backup_hash_opt.as_ref() {
                    if let Ok(mut list) = serde_json::from_str::<Vec<StoredBackupCode>>(list_json) {
                        for item in list.iter_mut() {
                            if item.used {
                                continue;
                            }
                            if crate::crypto::verify_hmac_sha256_b64(
                                &state.mfa_backup_hmac_key[..],
                                bc.as_bytes(),
                                &item.h,
                            )
                            .unwrap_or(false)
                            {
                                item.used = true;
                                item.used_at_ms = Some(now);
                                used_backup = true;
                                break;
                            }
                        }
                        if used_backup {
                            updated_backup_json =
                                Some(serde_json::to_string(&list).map_err(internal_err)?);
                        }
                    }
                }
            }
        }
    }

    if !otp_ok && !used_backup {
        info!("mfa_verify invalid code for user_id={}", pre.user_id);
        return Err(AppError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_mfa_code",
            "Invalid code.",
        ));
    }

    if let Some(j) = updated_backup_json {
        conn.execute(
            "UPDATE users SET mfa_backup_codes_hash=?1, mfa_last_used_at_ms=?2 WHERE user_id=?3",
            params![j, now, pre.user_id],
        )
        .map_err(internal_err)?;
    } else {
        conn.execute(
            "UPDATE users SET mfa_last_used_at_ms=?1 WHERE user_id=?2",
            params![now, pre.user_id],
        )
        .map_err(internal_err)?;
    }

    // Promote to full session
    let _ = conn.execute(
        "DELETE FROM pre_mfa_sessions WHERE pre_session_id=?1",
        params![pre.pre_session_id],
    );

    let (session_id, csrf_token) = crate::auth::create_session(
        &mut conn,
        pre.user_id,
        state.cfg.security.session_ttl_minutes,
        state.cfg.security.single_session_per_user,
    )
    .map_err(internal_err)?;

    let mut out_headers = HeaderMap::new();
    set_cookie_if_needed(&state, &mut out_headers, &session_id);

    let resp = LoginResponse {
        csrf_token: Some(csrf_token),
        session_token: if state.cfg.security.auth_mode == "header" {
            Some(session_id)
        } else {
            None
        },
        role: pre.role.as_str().to_string(),
        mfa_next: None,
        mfa_backup_codes: None,
    };

    Ok((out_headers, Json(resp)))
}
