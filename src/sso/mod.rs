pub mod saml;
pub mod oidc;
pub mod ldap;
pub mod common;

use crate::error::AppError;
use crate::models::Role;
use crate::state::AppState;
use axum::Router;

/// SSO router combining all protocols
pub fn router() -> Router<AppState> {
    Router::new()
        .merge(saml::routes())
        .merge(oidc::routes())
        .merge(ldap::routes())
        .merge(common::routes())
pub mod cas;
pub mod common;
pub mod grade_sync;
pub mod ldap;
pub mod models;
pub mod oidc;
pub mod saml;

use crate::error::AppError;
use crate::models::OkResponse;
use crate::state::AppState;
use crate::util::{b64url_encode, now_ms};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::sso::models::{CreateProviderRequest, ProviderListItem, SSOProtocol};

// Helper to convert Result<T, anyhow::Error> to Result<T, AppError>
fn map_db_err<T>(result: anyhow::Result<T>) -> Result<T, AppError> {
    result.map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            &format!("Database error: {}", e),
        )
    })
}

/// Create SSO router with all endpoints
pub fn router() -> Router<AppState> {
    Router::new()
        // Admin - Provider management
        .route("/admin/sso/providers", post(create_provider))
        .route("/admin/sso/providers", get(list_providers_admin))
        .route("/admin/sso/providers/:provider_id", get(get_provider))
        .route("/admin/sso/providers/:provider_id", put(update_provider))
        .route("/admin/sso/providers/:provider_id", delete(delete_provider))
        // Public - Provider list for login page
        .route("/sso/providers", get(list_providers_public))
        // CAS endpoints
        .route("/sso/cas/:provider_id/login", get(cas_login))
        .route("/sso/cas/:provider_id/callback", get(cas_callback))
        .route("/sso/cas/:provider_id/logout", get(cas_logout))
        // SAML endpoints
        .route("/sso/saml/:provider_id/login", get(saml_login))
        .route("/sso/saml/:provider_id/acs", post(saml_acs))
        .route("/sso/saml/:provider_id/metadata", get(saml_metadata))
        // OIDC endpoints
        .route("/sso/oidc/:provider_id/login", get(oidc_login))
        .route("/sso/oidc/:provider_id/callback", get(oidc_callback))
        // LDAP endpoint
        .route("/sso/ldap/:provider_id/auth", post(ldap_auth))
        // Grade export - TEMPORARILY DISABLED
        // .route("/admin/exams/:exam_id/grades/export", get(export_grades))
}

// ===== Admin - Provider Management =====

async fn create_provider(
    State(state): State<AppState>,
    Json(req): Json<CreateProviderRequest>,
) -> Result<Json<OkResponse>, AppError> {
    let now = now_ms();
    let provider_id = Uuid::new_v4().to_string();
    let conn = map_db_err(crate::db::conn(&state.db))?;

    let config_json = serde_json::to_string(&req.config).map_err(|e| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_config",
            &format!("Invalid provider config: {}", e),
        )
    })?;

    conn.execute(
        r#"INSERT INTO sso_providers 
           (provider_id, name, protocol, enabled, config_json, display_name, button_color, icon_url, priority, created_at_ms, updated_at_ms)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"#,
        params![
            &provider_id,
            &req.name,
            req.protocol.as_str(),
            1,
            &config_json,
            &req.display_name,
            &req.button_color,
            &req.icon_url,
            req.priority.unwrap_or(100),
            now,
            now
        ],
    )
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            &format!("Failed to create SSO provider: {}", e),
        )
    })?;

    Ok(Json(OkResponse {
        ok: true,
    }))
}

async fn list_providers_admin(
    State(state): State<AppState>,
) -> Result<Json<Vec<models::SSOProvider>>, AppError> {
    let conn = map_db_err(crate::db::conn(&state.db))?;
    let mut stmt = conn
        .prepare(
            r#"SELECT provider_id, name, protocol, enabled, config_json, display_name, 
                      button_color, icon_url, priority, created_at_ms, updated_at_ms
               FROM sso_providers
               ORDER BY priority, name"#,
        )
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                &format!("Failed to query providers: {}", e),
            )
        })?;

    let providers = stmt
        .query_map([], |row| {
            let protocol_str: String = row.get(2)?;
            let protocol = match protocol_str.as_str() {
                "CAS" => SSOProtocol::CAS,
                "SAML" => SSOProtocol::SAML,
                "OIDC" => SSOProtocol::OIDC,
                "LDAP" => SSOProtocol::LDAP,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };

            let config_json: String = row.get(4)?;
            let config = serde_json::from_str(&config_json)
                .map_err(|_| rusqlite::Error::InvalidQuery)?;

            Ok(models::SSOProvider {
                provider_id: row.get(0)?,
                name: row.get(1)?,
                protocol,
                enabled: row.get::<_, i64>(3)? != 0,
                config,
                display_name: row.get(5)?,
                button_color: row.get(6)?,
                icon_url: row.get(7)?,
                priority: row.get(8)?,
                created_at_ms: row.get(9)?,
                updated_at_ms: row.get(10)?,
            })
        })
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                &format!("Failed to fetch providers: {}", e),
            )
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                &format!("Failed to parse providers: {}", e),
            )
        })?;

    Ok(Json(providers))
}

async fn get_provider(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<Json<models::SSOProvider>, AppError> {
    let _conn = map_db_err(crate::db::conn(&state.db))?;
    // Implementation similar to list_providers_admin but for single provider
    Err(AppError::new(
        StatusCode::NOT_IMPLEMENTED,
        "not_implemented",
        "Get provider endpoint not yet implemented",
    ))
}

async fn update_provider(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
    Json(req): Json<CreateProviderRequest>,
) -> Result<Json<OkResponse>, AppError> {
    // Implementation to update provider
    Err(AppError::new(
        StatusCode::NOT_IMPLEMENTED,
        "not_implemented",
        "Update provider endpoint not yet implemented",
    ))
}

async fn delete_provider(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<Json<OkResponse>, AppError> {
    let conn = map_db_err(crate::db::conn(&state.db))?;
    conn.execute(
        "DELETE FROM sso_providers WHERE provider_id = ?1",
        params![&provider_id],
    )
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            &format!("Failed to delete provider: {}", e),
        )
    })?;

    Ok(Json(OkResponse {
        ok: true,
    }))
}

// ===== Public - Provider List =====

async fn list_providers_public(
    State(state): State<AppState>,
) -> Result<Json<Vec<ProviderListItem>>, AppError> {
    let conn = map_db_err(crate::db::conn(&state.db))?;
    let mut stmt = conn
        .prepare(
            r#"SELECT provider_id, display_name, protocol, button_color, icon_url
               FROM sso_providers
               WHERE enabled = 1
               ORDER BY priority, name"#,
        )
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                &format!("Failed to query providers: {}", e),
            )
        })?;

    let providers = stmt
        .query_map([], |row| {
            Ok(ProviderListItem {
                provider_id: row.get(0)?,
                display_name: row.get(1)?,
                protocol: row.get(2)?,
                button_color: row.get(3)?,
                icon_url: row.get(4)?,
            })
        })
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                &format!("Failed to fetch providers: {}", e),
            )
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                &format!("Failed to parse providers: {}", e),
            )
        })?;

    Ok(Json(providers))
}

// ===== CAS Endpoints =====

async fn cas_login(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<String, AppError> {
    Err(AppError::new(
        StatusCode::NOT_IMPLEMENTED,
        "not_implemented",
        "CAS login not yet implemented",
    ))
}

async fn cas_callback(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<String, AppError> {
    Err(AppError::new(
        StatusCode::NOT_IMPLEMENTED,
        "not_implemented",
        "CAS callback not yet implemented",
    ))
}

async fn cas_logout(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<String, AppError> {
    Err(AppError::new(
        StatusCode::NOT_IMPLEMENTED,
        "not_implemented",
        "CAS logout not yet implemented",
    ))
}

// ===== SAML Endpoints =====

async fn saml_login(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<String, AppError> {
    Err(AppError::new(
        StatusCode::NOT_IMPLEMENTED,
        "not_implemented",
        "SAML login not yet implemented",
    ))
}

async fn saml_acs(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<String, AppError> {
    Err(AppError::new(
        StatusCode::NOT_IMPLEMENTED,
        "not_implemented",
        "SAML ACS not yet implemented",
    ))
}

async fn saml_metadata(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<String, AppError> {
    let conn = map_db_err(crate::db::conn(&state.db))?;
    
    // Fetch provider config
    let config_json: String = conn
        .query_row(
            "SELECT config_json FROM sso_providers WHERE provider_id = ?1 AND protocol = 'SAML'",
            params![&provider_id],
            |row| row.get(0),
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::NOT_FOUND,
                "provider_not_found",
                "SAML provider not found",
            )
        })?;

    let config: models::ProviderConfig = serde_json::from_str(&config_json).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "config_error",
            &format!("Invalid provider config: {}", e),
        )
    })?;

    match config {
        models::ProviderConfig::SAML(saml_config) => {
            let sp = saml::SAMLServiceProvider::new(saml_config);
            let metadata = sp.generate_metadata()?;
            Ok(metadata)
        }
        _ => Err(AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_provider",
            "Provider is not a SAML provider",
        )),
    }
}

// ===== OIDC Endpoints =====

async fn oidc_login(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<String, AppError> {
    Err(AppError::new(
        StatusCode::NOT_IMPLEMENTED,
        "not_implemented",
        "OIDC login not yet implemented",
    ))
}

async fn oidc_callback(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<String, AppError> {
    Err(AppError::new(
        StatusCode::NOT_IMPLEMENTED,
        "not_implemented",
        "OIDC callback not yet implemented",
    ))
}

// ===== LDAP Endpoint =====

#[derive(Debug, Deserialize)]
struct LDAPAuthRequest {
    username: String,
    password: String,
}

async fn ldap_auth(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
    Json(req): Json<LDAPAuthRequest>,
) -> Result<Json<OkResponse>, AppError> {
    Err(AppError::new(
        StatusCode::NOT_IMPLEMENTED,
        "not_implemented",
        "LDAP auth not yet implemented",
    ))
}

// ===== Grade Export =====

#[derive(Debug, Deserialize)]
struct ExportGradesQuery {
    format: String,
    scale: String,
}

async fn export_grades(
    State(state): State<AppState>,
    Path(exam_id): Path<String>,
    Query(query): Query<ExportGradesQuery>,
) -> Result<(StatusCode, String), AppError> {
    let conn = map_db_err(crate::db::conn(&state.db))?;

    let format = match query.format.to_uppercase().as_str() {
        "JSON" => grade_sync::ExportFormat::JSON,
        "CSV" => grade_sync::ExportFormat::CSV,
        "XML" => grade_sync::ExportFormat::XML,
        _ => {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_format",
                "Invalid format. Must be JSON, CSV, or XML",
            ))
        }
    };

    let scale = match query.scale.as_str() {
        "french_20" => grade_sync::GradeScale::French20,
        "letter" => grade_sync::GradeScale::Letter,
        "ects" => grade_sync::GradeScale::ECTS,
        "percentage" => grade_sync::GradeScale::Percentage,
        _ => {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "invalid_scale",
                "Invalid scale. Must be french_20, letter, ects, or percentage",
            ))
        }
    };

    let result = grade_sync::export_grades(&conn, &exam_id, format, scale).await?;
    Ok((StatusCode::OK, result))
}
