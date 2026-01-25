// SAML 2.0 Service Provider Implementation
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{State, Path};
use axum::response::{IntoResponse, Redirect, Response};
use axum::http::{StatusCode, HeaderMap};
use axum::Json;

/// GET /sso/saml/:provider_id/login - Initiate SAML SSO (SP-initiated)
pub async fn saml_login(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "SAML login not yet implemented"))
}

/// POST /sso/saml/:provider_id/acs - SAML Assertion Consumer Service
pub async fn saml_acs(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
    _headers: HeaderMap,
    _body: String,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "SAML ACS not yet implemented"))
}

/// GET /sso/saml/:provider_id/metadata - SP Metadata
pub async fn saml_metadata(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "SAML metadata not yet implemented"))
}

/// GET /sso/saml/:provider_id/slo - SAML Single Logout
pub async fn saml_slo(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "SAML SLO not yet implemented"))
}
