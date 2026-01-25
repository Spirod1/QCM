// LDAP Authentication Implementation
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{State, Path};
use axum::response::Response;
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct LdapAuthRequest {
    username: String,
    password: String,
}

/// POST /sso/ldap/:provider_id/auth - LDAP authentication
pub async fn ldap_auth(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
    Json(_body): Json<LdapAuthRequest>,
) -> Result<Response, AppError> {
    Err(AppError::new(StatusCode::NOT_IMPLEMENTED, "not_implemented", "LDAP auth not yet implemented"))
}
