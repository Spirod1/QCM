use axum::body::Body;
use axum::extract::MatchedPath;
use axum::http::Request;
use axum::middleware::Next;
use axum::response::Response;
use std::time::Instant;

/// Global HTTP metrics middleware (low-cardinality labels).
pub async fn http_metrics_middleware(req: Request<Body>, next: Next<Body>) -> Response {
    let t0 = Instant::now();

    let method_label: &'static str = match req.method().as_str() {
        "GET" => "GET",
        "POST" => "POST",
        "PUT" => "PUT",
        "DELETE" => "DELETE",
        "PATCH" => "PATCH",
        _ => "OTHER",
    };

    let uri_path = req.uri().path().to_string();
    let matched = req
        .extensions()
        .get::<MatchedPath>()
        .map(|m| m.as_str().to_string());
    let route_label = normalize_route(matched.as_deref(), &uri_path);

    let res = next.run(req).await;

    let status = res.status().as_u16();
    let status_class: &'static str = match status / 100 {
        2 => "2xx",
        3 => "3xx",
        4 => "4xx",
        5 => "5xx",
        _ => "other",
    };

    let dur = t0.elapsed().as_secs_f64();
    crate::metrics::inc_http_request(method_label, route_label, status_class);
    crate::metrics::observe_http_request_duration(method_label, route_label, dur);

    res
}

fn normalize_route(matched: Option<&str>, path: &str) -> &'static str {
    // Prefer MatchedPath where available (stable, no ids), then map to stable route names.
    if let Some(m) = matched {
        return match m {
            "/" => "/",
            "/metrics" => "/metrics",
            "/login" => "/login",
            "/logout" => "/logout",
            "/me" => "/me",
            "/public/exams" => "/public/exams",
            "/public/keys" => "/public/keys",
            "/packs/:attempt_id" => "/packs/*",
            "/exam/:exam_version_id/preopen" => "/exam/preopen",
            "/exam/:exam_version_id/ready" => "/exam/ready",
            "/exam/:exam_version_id/status" => "/exam/status",
            "/exam/:exam_version_id/resume" => "/exam/resume",
            "/exam/:exam_version_id/unlock_window" => "/exam/unlock_window",
            "/exam/:exam_version_id/item" => "/exam/item",
            "/exam/:exam_version_id/heartbeat" => "/exam/heartbeat",
            "/exam/:exam_version_id/autosave" => "/exam/submit",
            "/exam/:exam_version_id/event" => "/exam/event",
            "/exam/:exam_version_id/seal" => "/exam/seal",
            _ => "other",
        };
    }

    // Fallback normalization (static files are served by fallback_service)
    if path == "/" {
        return "/";
    }
    if path == "/metrics" {
        return "/metrics";
    }
    if path.starts_with("/static/") {
        return "/static/*";
    }
    if path.starts_with("/packs/") {
        return "/packs/*";
    }
    if path.starts_with("/exam/") {
        return "/exam/*";
    }
    "other"
}
