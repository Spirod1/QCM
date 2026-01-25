use crate::error::AppError;
use crate::models::{Role, AuthContext};
use crate::state::AppState;
use axum::{extract::{State, Path}, response::Json, routing::get, Router};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use axum::http::StatusCode;

/// SSO Provider information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsoProvider {
    pub provider_id: String,
    pub protocol: String,      // "saml", "oidc", "ldap"
    pub display_name: String,
    pub enabled: bool,
}

/// SSO user assertion data
#[derive(Debug, Clone)]
pub struct SsoUserData {
    pub external_id: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub role: Role,
}

/// Get list of enabled SSO providers
async fn get_providers(
    State(state): State<AppState>,
) -> Result<Json<Vec<SsoProvider>>, AppError> {
    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database connection failed")
    })?;
    
    let mut stmt = conn.prepare(
        "SELECT provider_id, protocol, display_name, enabled FROM sso_providers WHERE enabled = 1"
    ).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database query failed")
    })?;
    
    let providers = stmt.query_map([], |row| {
        Ok(SsoProvider {
            provider_id: row.get(0)?,
            protocol: row.get(1)?,
            display_name: row.get(2)?,
            enabled: row.get::<_, i64>(3)? == 1,
        })
    }).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database query failed")
    })?
    .collect::<Result<Vec<_>, _>>()
    .map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database query failed")
    })?;
    
    Ok(Json(providers))
}

/// Auto-provision or update user from SSO data
pub async fn provision_sso_user(
    state: &AppState,
    provider_id: &str,
    sso_data: &SsoUserData,
) -> Result<(i64, String), AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database connection failed")
    })?;
    
    // Check if user exists with this SSO identity
    let existing = conn.query_row(
        "SELECT user_id, username FROM users WHERE sso_provider_id = ?1 AND sso_external_id = ?2",
        params![provider_id, &sso_data.external_id],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    ).optional().map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database query failed")
    })?;
    
    if let Some((user_id, username)) = existing {
        // Update existing user
        conn.execute(
            "UPDATE users SET role = ?1, updated_at_ms = ?2 WHERE user_id = ?3",
            params![sso_data.role.as_str(), crate::util::now_ms(), user_id]
        ).map_err(|_| {
            AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to update user")
        })?;
        Ok((user_id, username))
    } else {
        // Create new user
        let username = sso_data.email.clone()
            .or_else(|| sso_data.display_name.clone())
            .unwrap_or_else(|| format!("sso_{}", &sso_data.external_id));
        
        let now = crate::util::now_ms();
        let user_storage_ns = uuid::Uuid::new_v4().to_string();
        
        conn.execute(
            "INSERT INTO users (username, password_hash, role, sso_provider_id, sso_external_id, \
             mfa_enabled, user_storage_ns, created_at_ms, updated_at_ms) \
             VALUES (?1, '', ?2, ?3, ?4, 0, ?5, ?6, ?6)",
            params![&username, sso_data.role.as_str(), provider_id, &sso_data.external_id, &user_storage_ns, now]
        ).map_err(|_| {
            AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to create user")
        })?;
        
        let user_id = conn.last_insert_rowid();
        Ok((user_id, username))
    }
}

/// Create SSO session
pub async fn create_sso_session(
    state: &AppState,
    user_id: i64,
    username: &str,
    role: Role,
) -> Result<String, AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database connection failed")
    })?;
    
    let session_id = uuid::Uuid::new_v4().to_string();
    let csrf_token = uuid::Uuid::new_v4().to_string();
    let now = crate::util::now_ms();
    let expires_at_ms = now + (state.cfg.security.session_ttl_minutes as i64 * 60 * 1000);
    
    conn.execute(
        "INSERT INTO sessions (session_id, user_id, csrf_token, created_at_ms, last_seen_ms, expires_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?4, ?5)",
        params![&session_id, user_id, &csrf_token, now, expires_at_ms]
    ).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Failed to create session")
    })?;
    
    Ok(session_id)
}

/// Log SSO authentication event
pub async fn log_sso_event(
    state: &AppState,
    provider_id: &str,
    protocol: &str,
    external_id: &str,
    success: bool,
    username: Option<&str>,
) -> Result<(), AppError> {
    let mut conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", "Database connection failed")
    })?;
    
    let event_type = if success { "sso_login_success" } else { "sso_login_failure" };
    let data = serde_json::json!({
        "provider_id": provider_id,
        "protocol": protocol,
        "external_id": external_id,
        "username": username,
    }).to_string();
    
    crate::audit::append_event(
        &conn,
        None,
        &uuid::Uuid::new_v4().to_string(),
        event_type,
        Some("sso"),
        Some(provider_id),
        &data,
    ).map_err(|_| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "audit_error", "Failed to log event")
    })?;
    
    Ok(())
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/sso/providers", get(get_providers))
}
