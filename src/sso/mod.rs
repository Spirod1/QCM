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

// Admin endpoints
use crate::models::AuthContext;
use crate::util::now_ms;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateProviderRequest {
    pub provider_id: String,
    pub display_name: String,
    pub logo_url: Option<String>,
    pub protocol: String,
    pub config_json: String,
    pub auto_create_users: bool,
    pub default_role: String,
    pub attribute_mapping_json: String,
}

#[derive(Debug, Serialize)]
pub struct ProviderResponse {
    pub provider_id: String,
    pub display_name: String,
    pub logo_url: Option<String>,
    pub protocol: String,
    pub enabled: bool,
    pub config_json: String,
    pub auto_create_users: bool,
    pub default_role: String,
    pub attribute_mapping_json: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

async fn admin_create_provider(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Json(req): Json<CreateProviderRequest>,
) -> Result<Json<ProviderResponse>, AppError> {
    // Validate protocol
    if !matches!(req.protocol.as_str(), "saml2" | "cas" | "oidc" | "ldap") {
        return Err(AppError::new(
            axum::http::StatusCode::BAD_REQUEST,
            "invalid_protocol",
            "Protocol must be saml2, cas, oidc, or ldap",
        ));
    }
    
    // Validate default role
    if !matches!(req.default_role.as_str(), "admin" | "grader" | "student") {
        return Err(AppError::new(
            axum::http::StatusCode::BAD_REQUEST,
            "invalid_role",
            "Default role must be admin, grader, or student",
        ));
    }
    
    // Validate JSON configs
    let _: serde_json::Value = serde_json::from_str(&req.config_json)
        .map_err(|e| AppError::new(
            axum::http::StatusCode::BAD_REQUEST,
            "invalid_config",
            &format!("Invalid config JSON: {}", e),
        ))?;
    let _: serde_json::Value = serde_json::from_str(&req.attribute_mapping_json)
        .map_err(|e| AppError::new(
            axum::http::StatusCode::BAD_REQUEST,
            "invalid_mapping",
            &format!("Invalid attribute mapping JSON: {}", e),
        ))?;
    
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(axum::http::StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Database error: {}", e))
    })?;
    
    let now = now_ms();
    
    conn.execute(
        r#"INSERT INTO sso_providers(
            provider_id, display_name, logo_url, protocol, enabled,
            config_json, auto_create_users, default_role, attribute_mapping_json,
            created_at_ms, created_by_user_id, updated_at_ms, updated_by_user_id
        ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)"#,
        params![
            req.provider_id,
            req.display_name,
            req.logo_url,
            req.protocol,
            1,  // enabled
            req.config_json,
            if req.auto_create_users { 1 } else { 0 },
            req.default_role,
            req.attribute_mapping_json,
            now,
            ctx.user_id,
            now,
            ctx.user_id,
        ],
    ).map_err(|e| AppError::new(
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        "db_error",
        &format!("Failed to create provider: {}", e),
    ))?;
    
    Ok(Json(ProviderResponse {
        provider_id: req.provider_id,
        display_name: req.display_name,
        logo_url: req.logo_url,
        protocol: req.protocol,
        enabled: true,
        config_json: req.config_json,
        auto_create_users: req.auto_create_users,
        default_role: req.default_role,
        attribute_mapping_json: req.attribute_mapping_json,
        created_at_ms: now,
        updated_at_ms: now,
    }))
}

async fn admin_list_providers(
    State(state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
) -> Result<Json<Vec<ProviderResponse>>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(axum::http::StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Database error: {}", e))
    })?;
    
    let mut stmt = conn.prepare(
        r#"SELECT provider_id, display_name, logo_url, protocol, enabled,
                  config_json, auto_create_users, default_role, attribute_mapping_json,
                  created_at_ms, updated_at_ms
           FROM sso_providers
           ORDER BY display_name"#
    ).map_err(|e| AppError::new(
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        "db_error",
        &format!("Query error: {}", e),
    ))?;
    
    let providers = stmt.query_map(params![], |row| {
        Ok(ProviderResponse {
            provider_id: row.get(0)?,
            display_name: row.get(1)?,
            logo_url: row.get(2)?,
            protocol: row.get(3)?,
            enabled: row.get::<_, i64>(4)? == 1,
            config_json: row.get(5)?,
            auto_create_users: row.get::<_, i64>(6)? == 1,
            default_role: row.get(7)?,
            attribute_mapping_json: row.get(8)?,
            created_at_ms: row.get(9)?,
            updated_at_ms: row.get(10)?,
        })
    }).map_err(|e| AppError::new(
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        "db_error",
        &format!("Query error: {}", e),
    ))?.collect::<Result<Vec<_>, _>>().map_err(|e| AppError::new(
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        "db_error",
        &format!("Row error: {}", e),
    ))?;
    
    Ok(Json(providers))
}

async fn admin_get_provider(
    State(state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
    Path(id): Path<String>,
) -> Result<Json<ProviderResponse>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(axum::http::StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Database error: {}", e))
    })?;
    
    let provider: ProviderResponse = conn.query_row(
        r#"SELECT provider_id, display_name, logo_url, protocol, enabled,
                  config_json, auto_create_users, default_role, attribute_mapping_json,
                  created_at_ms, updated_at_ms
           FROM sso_providers
           WHERE provider_id = ?1"#,
        params![id],
        |row| Ok(ProviderResponse {
            provider_id: row.get(0)?,
            display_name: row.get(1)?,
            logo_url: row.get(2)?,
            protocol: row.get(3)?,
            enabled: row.get::<_, i64>(4)? == 1,
            config_json: row.get(5)?,
            auto_create_users: row.get::<_, i64>(6)? == 1,
            default_role: row.get(7)?,
            attribute_mapping_json: row.get(8)?,
            created_at_ms: row.get(9)?,
            updated_at_ms: row.get(10)?,
        })
    ).map_err(|_| AppError::new(
        axum::http::StatusCode::NOT_FOUND,
        "provider_not_found",
        "SSO provider not found",
    ))?;
    
    Ok(Json(provider))
}

#[derive(Debug, Deserialize)]
pub struct UpdateProviderRequest {
    pub display_name: Option<String>,
    pub logo_url: Option<String>,
    pub enabled: Option<bool>,
    pub config_json: Option<String>,
    pub auto_create_users: Option<bool>,
    pub default_role: Option<String>,
    pub attribute_mapping_json: Option<String>,
}

async fn admin_update_provider(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
    Path(id): Path<String>,
    Json(req): Json<UpdateProviderRequest>,
) -> Result<Json<ProviderResponse>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(axum::http::StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Database error: {}", e))
    })?;
    
    // Verify provider exists
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sso_providers WHERE provider_id = ?1",
        params![id],
        |row| row.get(0),
    ).map_err(|_| AppError::new(
        axum::http::StatusCode::NOT_FOUND,
        "provider_not_found",
        "SSO provider not found",
    ))?;
    
    if exists == 0 {
        return Err(AppError::new(
            axum::http::StatusCode::NOT_FOUND,
            "provider_not_found",
            "SSO provider not found",
        ));
    }
    
    // Build update query dynamically
    let mut updates = Vec::new();
    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    
    if let Some(display_name) = &req.display_name {
        updates.push("display_name = ?");
        params_vec.push(Box::new(display_name.clone()));
    }
    if let Some(logo_url) = &req.logo_url {
        updates.push("logo_url = ?");
        params_vec.push(Box::new(logo_url.clone()));
    }
    if let Some(enabled) = req.enabled {
        updates.push("enabled = ?");
        params_vec.push(Box::new(if enabled { 1i64 } else { 0i64 }));
    }
    if let Some(config_json) = &req.config_json {
        // Validate JSON
        let _: serde_json::Value = serde_json::from_str(config_json)
            .map_err(|e| AppError::new(
                axum::http::StatusCode::BAD_REQUEST,
                "invalid_config",
                &format!("Invalid config JSON: {}", e),
            ))?;
        updates.push("config_json = ?");
        params_vec.push(Box::new(config_json.clone()));
    }
    if let Some(auto_create) = req.auto_create_users {
        updates.push("auto_create_users = ?");
        params_vec.push(Box::new(if auto_create { 1i64 } else { 0i64 }));
    }
    if let Some(default_role) = &req.default_role {
        if !matches!(default_role.as_str(), "admin" | "grader" | "student") {
            return Err(AppError::new(
                axum::http::StatusCode::BAD_REQUEST,
                "invalid_role",
                "Default role must be admin, grader, or student",
            ));
        }
        updates.push("default_role = ?");
        params_vec.push(Box::new(default_role.clone()));
    }
    if let Some(attr_mapping) = &req.attribute_mapping_json {
        // Validate JSON
        let _: serde_json::Value = serde_json::from_str(attr_mapping)
            .map_err(|e| AppError::new(
                axum::http::StatusCode::BAD_REQUEST,
                "invalid_mapping",
                &format!("Invalid attribute mapping JSON: {}", e),
            ))?;
        updates.push("attribute_mapping_json = ?");
        params_vec.push(Box::new(attr_mapping.clone()));
    }
    
    if updates.is_empty() {
        // No updates, just return current state
        return admin_get_provider(State(state), Extension(ctx), Path(id)).await;
    }
    
    let now = now_ms();
    updates.push("updated_at_ms = ?");
    params_vec.push(Box::new(now));
    updates.push("updated_by_user_id = ?");
    params_vec.push(Box::new(ctx.user_id));
    
    let query = format!("UPDATE sso_providers SET {} WHERE provider_id = ?", updates.join(", "));
    params_vec.push(Box::new(id.clone()));
    
    let params_refs: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|b| b.as_ref()).collect();
    
    conn.execute(&query, params_refs.as_slice()).map_err(|e| AppError::new(
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        "db_error",
        &format!("Failed to update provider: {}", e),
    ))?;
    
    // Return updated provider
    admin_get_provider(State(state), Extension(ctx), Path(id)).await
}

async fn admin_delete_provider(
    State(state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(axum::http::StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Database error: {}", e))
    })?;
    
    let deleted = conn.execute(
        "DELETE FROM sso_providers WHERE provider_id = ?1",
        params![id],
    ).map_err(|e| AppError::new(
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        "db_error",
        &format!("Failed to delete provider: {}", e),
    ))?;
    
    if deleted == 0 {
        return Err(AppError::new(
            axum::http::StatusCode::NOT_FOUND,
            "provider_not_found",
            "SSO provider not found",
        ));
    }
    
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Debug, Serialize)]
pub struct TestProviderResponse {
    pub success: bool,
    pub message: String,
}

async fn admin_test_provider(
    State(_state): State<AppState>,
    Extension(_ctx): Extension<AuthContext>,
    Path(_id): Path<String>,
) -> Result<Json<TestProviderResponse>, AppError> {
    // TODO: Implement actual provider testing
    Ok(Json(TestProviderResponse {
        success: false,
        message: "Provider testing not yet implemented".to_string(),
    }))
}
