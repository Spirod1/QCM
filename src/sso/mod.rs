// SSO Multi-Protocol Module
pub mod config;
pub mod saml;
pub mod cas;
pub mod oidc;
pub mod ldap;
pub mod provisioning;
pub mod grade_sync;

use axum::Router;
use crate::state::AppState;

/// Create SSO router with all protocol endpoints
pub fn router() -> Router<AppState> {
    use axum::routing::{get, post};
    
    Router::new()
        // Public - list enabled providers
        .route("/sso/providers", get(get_public_providers))
        
        // SAML 2.0 endpoints
        .route("/sso/saml/:provider_id/login", get(saml::saml_login))
        .route("/sso/saml/:provider_id/acs", post(saml::saml_acs))
        .route("/sso/saml/:provider_id/metadata", get(saml::saml_metadata))
        .route("/sso/saml/:provider_id/slo", get(saml::saml_slo))
        
        // CAS endpoints
        .route("/sso/cas/:provider_id/login", get(cas::cas_login))
        .route("/sso/cas/:provider_id/callback", get(cas::cas_callback))
        .route("/sso/cas/:provider_id/logout", get(cas::cas_logout))
        
        // OIDC endpoints
        .route("/sso/oidc/:provider_id/login", get(oidc::oidc_login))
        .route("/sso/oidc/:provider_id/callback", get(oidc::oidc_callback))
        .route("/sso/oidc/:provider_id/logout", get(oidc::oidc_logout))
        
        // LDAP endpoint (POST with credentials)
        .route("/sso/ldap/:provider_id/auth", post(ldap::ldap_auth))
}

/// Create admin router for SSO provider management
pub fn admin_router() -> Router<AppState> {
    use axum::routing::{get, post, put, delete};
    
    Router::new()
        .route("/admin/sso/providers", post(admin_create_provider).get(admin_list_providers))
        .route("/admin/sso/providers/:id", get(admin_get_provider).put(admin_update_provider).delete(admin_delete_provider))
        .route("/admin/sso/providers/:id/test", post(admin_test_provider))
}

use crate::error::AppError;
use axum::extract::{State, Path, Extension};
use axum::Json;
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize)]
pub struct PublicProvider {
    pub provider_id: String,
    pub display_name: String,
    pub logo_url: Option<String>,
    pub protocol: String,
}

#[derive(Debug, Serialize)]
pub struct PublicProvidersResponse {
    pub providers: Vec<PublicProvider>,
}

/// GET /sso/providers - List enabled SSO providers for login page
async fn get_public_providers(
    State(state): State<AppState>,
) -> Result<Json<PublicProvidersResponse>, AppError> {
    use rusqlite::params;
    
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(axum::http::StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Database error: {}", e))
    })?;
    
    let mut stmt = conn.prepare(
        "SELECT provider_id, display_name, logo_url, protocol FROM sso_providers WHERE enabled = 1 ORDER BY display_name"
    ).map_err(|e| {
        AppError::new(axum::http::StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Query error: {}", e))
    })?;
    
    let providers = stmt.query_map(params![], |row| {
        Ok(PublicProvider {
            provider_id: row.get(0)?,
            display_name: row.get(1)?,
            logo_url: row.get(2)?,
            protocol: row.get(3)?,
        })
    }).map_err(|e| {
        AppError::new(axum::http::StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Query error: {}", e))
    })?.collect::<Result<Vec<_>, _>>().map_err(|e| {
        AppError::new(axum::http::StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Row error: {}", e))
    })?;
    
    Ok(Json(PublicProvidersResponse { providers }))
}

// Admin endpoints - placeholders for now
use crate::models::AuthContext;

async fn admin_create_provider(
    State(_state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<serde_json::Value>, AppError> {
    Err(AppError::new(axum::http::StatusCode::NOT_IMPLEMENTED, "not_implemented", "Admin provider creation not yet implemented"))
}

async fn admin_list_providers(
    State(_state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<serde_json::Value>, AppError> {
    Err(AppError::new(axum::http::StatusCode::NOT_IMPLEMENTED, "not_implemented", "Admin provider listing not yet implemented"))
}

async fn admin_get_provider(
    State(_state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
    Path(_id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    Err(AppError::new(axum::http::StatusCode::NOT_IMPLEMENTED, "not_implemented", "Admin get provider not yet implemented"))
}

async fn admin_update_provider(
    State(_state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
    Path(_id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    Err(AppError::new(axum::http::StatusCode::NOT_IMPLEMENTED, "not_implemented", "Admin update provider not yet implemented"))
}

async fn admin_delete_provider(
    State(_state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
    Path(_id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    Err(AppError::new(axum::http::StatusCode::NOT_IMPLEMENTED, "not_implemented", "Admin delete provider not yet implemented"))
}

async fn admin_test_provider(
    State(_state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
    Path(_id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    Err(AppError::new(axum::http::StatusCode::NOT_IMPLEMENTED, "not_implemented", "Admin test provider not yet implemented"))
}
