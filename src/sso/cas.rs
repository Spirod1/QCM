// CAS Client Implementation
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{State, Path, Query};
use axum::response::Response;
use axum::http::StatusCode;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CasCallbackQuery {
    ticket: Option<String>,
}

/// GET /sso/cas/:provider_id/login - Initiate CAS login
pub async fn cas_login(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "CAS login not yet implemented"))
}

/// GET /sso/cas/:provider_id/callback - CAS callback handler
pub async fn cas_callback(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
    Query(_query): Query<CasCallbackQuery>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "CAS callback not yet implemented"))
}

/// GET /sso/cas/:provider_id/logout - CAS logout
pub async fn cas_logout(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "CAS logout not yet implemented"))
}
