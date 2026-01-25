use std::sync::Arc;

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderValue, Request};
use axum::middleware::Next;
use axum::response::Response;

use crate::config::Config;

const CSP: &str = "default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; object-src 'none'; img-src 'none'; media-src 'none'; font-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; worker-src 'self'; manifest-src 'self';";

pub async fn security_headers_middleware(
    State(cfg): State<Arc<Config>>,
    req: Request<Body>,
    next: Next<Body>,
) -> Response {
    let path = req.uri().path().to_string();
    let is_metrics = path == "/metrics";

    let mut res = next.run(req).await;

    // Always present (including /metrics)
    res.headers_mut().insert(
        header::HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );

    if is_metrics {
        // /metrics keeps its own Content-Type; no CSP here.
        return res;
    }

    res.headers_mut().insert(
        header::HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("no-referrer"),
    );
    res.headers_mut().insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=(), usb=(), magnetometer=(), gyroscope=()"),
    );
    res.headers_mut().insert(
        header::HeaderName::from_static("cross-origin-opener-policy"),
        HeaderValue::from_static("same-origin"),
    );
    res.headers_mut().insert(
        header::HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );
    // NOTE: Cross-Origin-Embedder-Policy intentionally NOT set here (require-corp is risky if any cross-origin exists).

    res.headers_mut().insert(
        header::HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    res.headers_mut().insert(
        header::HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(CSP),
    );

    // HSTS only when TLS is enabled.
    if cfg.tls.as_ref().map(|t| t.enable).unwrap_or(false) {
        res.headers_mut().insert(
            header::HeaderName::from_static("strict-transport-security"),
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }

    // Cache-Control rules
    let is_exam_related = path.starts_with("/exam/")
        || path.starts_with("/packs/")
        || path.starts_with("/public/exams")
        || path.starts_with("/public/keys");

    let is_static = path.starts_with("/static/")
        || path.ends_with(".js")
        || path.ends_with(".css");

    let content_type = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let is_html = content_type.contains("text/html") || path == "/";

    if is_html {
        res.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store, max-age=0"),
        );
        res.headers_mut().insert(
            header::PRAGMA,
            HeaderValue::from_static("no-cache"),
        );
    } else if is_exam_related {
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    } else if is_static {
        // No fingerprinting => safe default.
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }

    res
}
