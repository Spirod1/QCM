use axum::http::{header, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::{extract::State, Json};
use serde::Serialize;

use crate::error::AppError;

#[derive(Serialize)]
struct Healthz {
    status: &'static str,
    server_time_ms: u64,
}

pub async fn get_healthz() -> impl IntoResponse {
    let body = Healthz {
        status: "ok",
        server_time_ms: crate::util::now_ms() as u64,
    };
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(body),
    )
}

pub async fn get_readyz(
    State(state): State<crate::state::AppState>,
) -> Result<impl IntoResponse, AppError> {
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "not_ready",
            format!("DB connection failed: {}", e),
        )
    })?;

    // Cheap readiness probe: DB reachable.
    let _: i64 = conn.query_row("SELECT 1;", [], |r| r.get(0)).map_err(|e| {
        AppError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "not_ready",
            format!("DB probe failed: {}", e),
        )
    })?;

    let body = Healthz {
        status: "ready",
        server_time_ms: crate::util::now_ms() as u64,
    };
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(body),
    ))
}
