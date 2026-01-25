// OpenID Connect Client Implementation
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{State, Path, Query};
use axum::response::Response;
use axum::http::StatusCode;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct OidcCallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// GET /sso/oidc/:provider_id/login - Initiate OIDC authorization
pub async fn oidc_login(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "OIDC login not yet implemented"))
}

/// GET /sso/oidc/:provider_id/callback - OIDC callback handler
pub async fn oidc_callback(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
    Query(_query): Query<OidcCallbackQuery>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "OIDC callback not yet implemented"))
}

/// GET /sso/oidc/:provider_id/logout - OIDC logout
pub async fn oidc_logout(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "OIDC logout not yet implemented"))
}
