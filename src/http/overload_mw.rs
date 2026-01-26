use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::middleware::Next;
use axum::response::IntoResponse;
use axum::response::Response;
use std::sync::atomic::Ordering;

use crate::error::AppError;
use crate::overload::{OverloadDecision, RouteClass};

pub async fn overload_middleware(
    axum::extract::State(state): axum::extract::State<crate::state::AppState>,
    req: Request<Body>,
    next: Next<Body>,
) -> Response {
    if !state.overload.enabled {
        return next.run(req).await;
    }

    let path = req.uri().path().to_string();
    let class: RouteClass = crate::overload::OverloadController::classify_path(&path);

    let autosave_qdepth = state.autosave_gc_queue_depth.load(Ordering::Relaxed);
    let ctrl = state.overload.clone();

    match ctrl.try_enter(class, autosave_qdepth) {
        Ok(guard) => {
            let resp = next.run(req).await;
            drop(guard);
            resp
        }
        Err(decision) => reject(decision, class, &path),
    }
}

fn reject(decision: OverloadDecision, class: RouteClass, path: &str) -> Response {
    // Requirements (Step29): non-critical => 503 + Retry-After, JSON stable.
    // Critical is *best-effort*; we only reject when the hard inflight cap is reached.
    let msg = match class {
        RouteClass::NonCritical => "Service temporairement indisponible (mode dégradé). Réessayez.",
        RouteClass::Critical => "Service temporairement indisponible (surcharge). Réessayez.",
    };

    let mut err = AppError::new(StatusCode::SERVICE_UNAVAILABLE, "overloaded", msg).with_details(
        serde_json::json!({
            "degraded": decision.degraded,
            "reason": decision.reason.as_str(),
            "class": match class { RouteClass::Critical => "critical", RouteClass::NonCritical => "non_critical" },
            "path": path,
        }),
    );

    if class == RouteClass::NonCritical {
        err = err.with_retry_after_ms(decision.retry_after_seconds.saturating_mul(1000));
    }

    err.into_response()
}
