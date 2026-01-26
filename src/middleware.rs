#![allow(dead_code)]

use axum::extract::State;
use axum::http::{HeaderName, HeaderValue, Method, Request};
use axum::middleware::Next;
use axum::response::Response;
use uuid::Uuid;

pub mod request_id {
    use super::*;
    use tokio::task_local;

    task_local! {
        static REQUEST_ID: String;
    }

    #[derive(Clone)]
    pub struct RequestId(pub String);

    pub async fn with_request_id<B>(mut req: Request<B>, next: Next<B>) -> Response {
        let rid = format!("req_{}", Uuid::new_v4());
        req.extensions_mut().insert(RequestId(rid.clone()));

        REQUEST_ID
            .scope(rid.clone(), async move {
                let mut resp = next.run(req).await;
                resp.headers_mut().insert(
                    HeaderName::from_static("x-request-id"),
                    HeaderValue::from_str(&rid)
                        .unwrap_or_else(|_| HeaderValue::from_static("req_invalid")),
                );
                resp
            })
            .await
    }

    pub fn get_current_request_id() -> Option<String> {
        REQUEST_ID.try_with(|s| s.clone()).ok()
    }
}

pub async fn security_headers<B>(
    State(state): State<crate::state::AppState>,
    req: Request<B>,
    next: Next<B>,
) -> Response {
    let mut resp = next.run(req).await;

    // Minimal hardening.
    resp.headers_mut().insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    resp.headers_mut().insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    resp.headers_mut().insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    resp.headers_mut().insert(
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("geolocation=(), microphone=(), camera=()"),
    );

    // HSTS only when TLS is enabled.
    if state.cfg.tls.is_some() {
        resp.headers_mut().insert(
            HeaderName::from_static("strict-transport-security"),
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }

    // CSP strict compatible with vanilla JS (no inline).
    // Base directives required by CDC hardening.
    let csp = "default-src 'self';         script-src 'self';         object-src 'none';         base-uri 'none';         frame-ancestors 'none';         connect-src 'self' ws: wss:;         style-src 'self';         img-src 'self' data: blob:;         worker-src 'self';         form-action 'self'";
    resp.headers_mut().insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_str(csp)
            .unwrap_or_else(|_| HeaderValue::from_static("default-src 'self'")),
    );

    resp
}

pub mod rate_limit {

    use crate::error::AppError;
    use axum::http::{HeaderMap, StatusCode};
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    #[derive(Debug, Clone)]
    struct Bucket {
        tokens: f64,
        last_ms: i64,
        last_touched_ms: i64,
    }

    static BUCKETS: OnceLock<Mutex<HashMap<String, Bucket>>> = OnceLock::new();
    static TOUCH_COUNTER: OnceLock<Mutex<u64>> = OnceLock::new();

    fn buckets() -> &'static Mutex<HashMap<String, Bucket>> {
        BUCKETS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn counter() -> &'static Mutex<u64> {
        TOUCH_COUNTER.get_or_init(|| Mutex::new(0))
    }

    fn now_ms_i64() -> i64 {
        crate::util::now_ms()
    }

    fn refill_and_take(b: &mut Bucket, cap: f64, refill_per_s: f64, cost: f64, now: i64) -> bool {
        let dt_ms = (now - b.last_ms).max(0) as f64;
        let refill = (dt_ms / 1000.0) * refill_per_s;
        b.tokens = (b.tokens + refill).min(cap);
        b.last_ms = now;
        b.last_touched_ms = now;
        if b.tokens >= cost {
            b.tokens -= cost;
            true
        } else {
            false
        }
    }

    fn check(key: &str, cap: f64, refill_per_s: f64, cost: f64) -> Result<(), AppError> {
        let now = now_ms_i64();

        // Occasional cleanup (best-effort).
        {
            let mut c = counter().lock().unwrap();
            *c += 1;
            if (*c % 1024) == 0 {
                let mut map = buckets().lock().unwrap();
                let ttl_ms = 15 * 60 * 1000; // 15 min
                map.retain(|_, v| (now - v.last_touched_ms) <= ttl_ms);
            }
        }

        let mut map = buckets().lock().unwrap();
        let b = map.entry(key.to_string()).or_insert(Bucket {
            tokens: cap,
            last_ms: now,
            last_touched_ms: now,
        });

        if refill_and_take(b, cap, refill_per_s, cost, now) {
            Ok(())
        } else {
            // Conservative retry hint: 1s.
            Err(AppError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Trop de requêtes, réessayez.",
            )
            .with_retry_after_ms(1000))
        }
    }

    pub fn client_ip_from_headers(headers: &HeaderMap) -> String {
        // Trust boundary: behind a reverse-proxy, configure forwarding headers.
        // We prefer X-Forwarded-For first value, then X-Real-IP.
        if let Some(v) = headers.get("x-forwarded-for") {
            if let Ok(s) = v.to_str() {
                if let Some(first) = s.split(',').next() {
                    let ip = first.trim();
                    if !ip.is_empty() {
                        return ip.to_string();
                    }
                }
            }
        }
        if let Some(v) = headers.get("x-real-ip") {
            if let Ok(s) = v.to_str() {
                let ip = s.trim();
                if !ip.is_empty() {
                    return ip.to_string();
                }
            }
        }
        "ip_unknown".to_string()
    }

    pub fn check_login(headers: &HeaderMap, username: &str) -> Result<(), AppError> {
        let ip = client_ip_from_headers(headers);

        // Two buckets: by (ip) and by (ip,username).
        // Goal: slow brute force without impacting exam routes.
        check(&format!("login:ip:{ip}"), 30.0, 0.5, 1.0)?;
        check(&format!("login:user:{ip}:{username}"), 10.0, 0.2, 1.0)?;
        Ok(())
    }

    pub fn check_mfa_otp(headers: &HeaderMap, user_id: i64) -> Result<(), AppError> {
        let ip = client_ip_from_headers(headers);

        // MFA attempts: 5/min by (ip,user) + a broader ip bucket to limit abuse.
        check(&format!("mfa:ip:{ip}"), 30.0, 0.5, 1.0)?; // ~30/min per IP
        check(&format!("mfa:user:{ip}:{user_id}"), 5.0, 0.0834, 1.0)?; // ~5/min per (ip,user)
        Ok(())
    }

    pub fn check_public_resolve_access(headers: &HeaderMap, hint: &str) -> Result<(), AppError> {
        let ip = client_ip_from_headers(headers);
        // Public resolve (token/code) must be hard to brute force.
        // Buckets: by IP and by (IP, hint_hash_prefix) to prevent high-rate probing.
        check(&format!("resolve:ip:{ip}"), 60.0, 1.0, 1.0)?; // ~60/min per IP
        let h = crate::crypto::sha256_hex(hint.as_bytes());
        let short = &h[..16];
        check(&format!("resolve:ip_hint:{ip}:{short}"), 15.0, 0.25, 1.0)?; // ~15/min per hint per IP
        Ok(())
    }

    pub fn check_exam_event(headers: &HeaderMap, attempt_id: &str) -> Result<(), AppError> {
        let ip = client_ip_from_headers(headers);
        // Allow small bursts but cap sustained spam. Per-attempt to not affect other users.
        check(&format!("exam:event:{attempt_id}:{ip}"), 30.0, 3.0, 1.0)
    }

    pub fn check_exam_autosave(headers: &HeaderMap, attempt_id: &str) -> Result<(), AppError> {
        let ip = client_ip_from_headers(headers);
        // Autosave should be <= 1Hz typical. Permit burst but limit sustained.
        check(&format!("exam:autosave:{attempt_id}:{ip}"), 10.0, 1.0, 1.0)
    }
}

/// Strict Origin check for mutating requests (defense-in-depth; CSRF).
pub async fn origin_check<B>(
    State(state): State<crate::state::AppState>,
    req: Request<B>,
    next: Next<B>,
) -> Result<Response, crate::error::AppError> {
    let method = req.method().clone();
    let is_mutating = matches!(
        method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );

    if is_mutating && state.cfg.security.require_origin {
        let origin = req
            .headers()
            .get("origin")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if origin != state.cfg.base_origin() {
            return Err(crate::error::AppError::new(
                axum::http::StatusCode::FORBIDDEN,
                "origin_mismatch",
                "Origin mismatch.",
            ));
        }
    }

    Ok(next.run(req).await)
}
