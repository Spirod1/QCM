// CAS Client Implementation
use crate::error::AppError;
use crate::state::AppState;
use crate::sso::config::CasConfig;
use crate::util::now_ms;
use axum::extract::{State, Path, Query};
use axum::response::{Response, Redirect};
use axum::http::{StatusCode, HeaderMap, header};
use serde::Deserialize;
use rusqlite::params;

#[derive(Debug, Deserialize)]
pub struct CasCallbackQuery {
    ticket: Option<String>,
}

/// GET /sso/cas/:provider_id/login - Initiate CAS login
pub async fn cas_login(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<Response, AppError> {
    // Load provider configuration
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Database error: {}", e))
    })?;
    
    let (enabled, config_json): (i64, String) = conn
        .query_row(
            "SELECT enabled, config_json FROM sso_providers WHERE provider_id = ?1 AND protocol = 'cas'",
            params![provider_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|_| AppError::new(StatusCode::NOT_FOUND, "provider_not_found", "CAS provider not found"))?;
    
    if enabled == 0 {
        return Err(AppError::new(StatusCode::FORBIDDEN, "provider_disabled", "This SSO provider is disabled"));
    }
    
    let cas_config: CasConfig = serde_json::from_str(&config_json)
        .map_err(|e| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "config_error", &format!("Invalid CAS config: {}", e)))?;
    
    // Build CAS login URL
    let service_url = urlencoding::encode(&cas_config.service_url);
    let cas_login_url = format!("{}?service={}", cas_config.cas_server_url, service_url);
    
    Ok(Redirect::temporary(&cas_login_url).into_response())
}

/// GET /sso/cas/:provider_id/callback - CAS callback handler
pub async fn cas_callback(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
    Query(query): Query<CasCallbackQuery>,
) -> Result<Response, AppError> {
    let ticket = query.ticket.ok_or_else(|| {
        AppError::new(StatusCode::BAD_REQUEST, "missing_ticket", "CAS ticket parameter is required")
    })?;
    
    // Load provider configuration
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Database error: {}", e))
    })?;
    
    let (enabled, config_json, auto_create, default_role, attr_mapping): (i64, String, i64, String, String) = conn
        .query_row(
            "SELECT enabled, config_json, auto_create_users, default_role, attribute_mapping_json FROM sso_providers WHERE provider_id = ?1 AND protocol = 'cas'",
            params![provider_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )
        .map_err(|_| AppError::new(StatusCode::NOT_FOUND, "provider_not_found", "CAS provider not found"))?;
    
    if enabled == 0 {
        return Err(AppError::new(StatusCode::FORBIDDEN, "provider_disabled", "This SSO provider is disabled"));
    }
    
    let cas_config: CasConfig = serde_json::from_str(&config_json)
        .map_err(|e| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "config_error", &format!("Invalid CAS config: {}", e)))?;
    
    // Validate ticket with CAS server
    let username = validate_cas_ticket(&cas_config, &ticket).await?;
    
    // Provision or get user
    let user_id = match crate::sso::provisioning::provision_user_simple(
        &conn,
        &provider_id,
        &username,
        auto_create == 1,
        &default_role,
    ) {
        Ok(uid) => uid,
        Err(e) => {
            // Log failed login attempt
            let _ = log_sso_login(&conn, &provider_id, false, None, Some(&username), None, Some(&e.to_string()));
            return Err(e);
        }
    };
    
    // Create session (using existing auth logic)
    let session_token = create_sso_session(&conn, &state, user_id)?;
    
    // Log successful login
    let _ = log_sso_login(&conn, &provider_id, true, Some(user_id), Some(&username), None, None);
    
    // Set cookie and redirect to home page
    let cookie = format!(
        "{}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}",
        state.cfg.security.cookie_name,
        session_token,
        state.cfg.security.session_ttl_minutes * 60
    );
    
    Ok(Response::builder()
        .status(StatusCode::FOUND)
        .header(header::SET_COOKIE, cookie)
        .header(header::LOCATION, "/")
        .body(axum::body::Body::empty())
        .unwrap())
}

/// GET /sso/cas/:provider_id/logout - CAS logout
pub async fn cas_logout(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<Response, AppError> {
    // Load provider configuration
    let conn = crate::db::conn(&state.db).map_err(|e| {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Database error: {}", e))
    })?;
    
    let config_json: String = conn
        .query_row(
            "SELECT config_json FROM sso_providers WHERE provider_id = ?1 AND protocol = 'cas'",
            params![provider_id],
            |row| row.get(0),
        )
        .map_err(|_| AppError::new(StatusCode::NOT_FOUND, "provider_not_found", "CAS provider not found"))?;
    
    let cas_config: CasConfig = serde_json::from_str(&config_json)
        .map_err(|e| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "config_error", &format!("Invalid CAS config: {}", e)))?;
    
    // Redirect to CAS logout URL
    let cas_logout_url = format!("{}/logout", cas_config.cas_server_url.trim_end_matches("/login"));
    Ok(Redirect::temporary(&cas_logout_url).into_response())
}

/// Validate CAS ticket by calling the CAS server
async fn validate_cas_ticket(config: &CasConfig, ticket: &str) -> Result<String, AppError> {
    let validate_url = format!(
        "{}/serviceValidate?service={}&ticket={}",
        config.cas_server_url.trim_end_matches("/login"),
        urlencoding::encode(&config.service_url),
        urlencoding::encode(ticket)
    );
    
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "http_error", &format!("HTTP client error: {}", e)))?;
    
    let response = client
        .get(&validate_url)
        .send()
        .await
        .map_err(|e| AppError::new(StatusCode::BAD_GATEWAY, "cas_error", &format!("CAS server error: {}", e)))?;
    
    let xml_text = response
        .text()
        .await
        .map_err(|e| AppError::new(StatusCode::BAD_GATEWAY, "cas_error", &format!("Failed to read CAS response: {}", e)))?;
    
    // Parse CAS XML response (simple string search for now)
    if xml_text.contains("<cas:authenticationSuccess>") {
        // Extract username from <cas:user>username</cas:user>
        if let Some(start) = xml_text.find("<cas:user>") {
            if let Some(end) = xml_text[start..].find("</cas:user>") {
                let username = &xml_text[start + 10..start + end];
                return Ok(username.to_string());
            }
        }
        Err(AppError::new(StatusCode::BAD_GATEWAY, "cas_error", "Failed to parse CAS username"))
    } else if xml_text.contains("<cas:authenticationFailure") {
        Err(AppError::new(StatusCode::UNAUTHORIZED, "cas_auth_failed", "CAS authentication failed"))
    } else {
        Err(AppError::new(StatusCode::BAD_GATEWAY, "cas_error", "Invalid CAS response"))
    }
}

/// Create a session for SSO-authenticated user
fn create_sso_session(
    conn: &rusqlite::Connection,
    state: &AppState,
    user_id: i64,
) -> Result<String, AppError> {
    use rand_core::RngCore;
    use crate::util::b64url_encode;
    
    let mut session_bytes = [0u8; 32];
    rand_core::OsRng.fill_bytes(&mut session_bytes);
    let session_token = b64url_encode(&session_bytes);
    
    let mut csrf_bytes = [0u8; 32];
    rand_core::OsRng.fill_bytes(&mut csrf_bytes);
    let csrf_token = b64url_encode(&csrf_bytes);
    
    let now = now_ms();
    let expires_at_ms = now + (state.cfg.security.session_ttl_minutes as i64 * 60_000);
    
    conn.execute(
        "INSERT INTO sessions(session_id, user_id, csrf_token, created_at_ms, expires_at_ms, last_seen_ms) VALUES(?1,?2,?3,?4,?5,?6)",
        params![session_token, user_id, csrf_token, now, expires_at_ms, now],
    ).map_err(|e| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Failed to create session: {}", e)))?;
    
    Ok(session_token)
}

/// Log SSO login attempt
fn log_sso_login(
    conn: &rusqlite::Connection,
    provider_id: &str,
    success: bool,
    user_id: Option<i64>,
    username: Option<&str>,
    external_attrs: Option<&str>,
    error_msg: Option<&str>,
) -> Result<(), AppError> {
    use uuid::Uuid;
    
    let audit_id = format!("sso_audit_{}", Uuid::new_v4());
    let ts_ms = now_ms();
    
    conn.execute(
        "INSERT INTO sso_login_audit(audit_id, provider_id, ts_ms, success, user_id, username, external_user_id, external_attributes_json, error_message, ip_address, user_agent) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            audit_id,
            provider_id,
            ts_ms,
            if success { 1 } else { 0 },
            user_id,
            username,
            username,  // external_user_id same as username for CAS
            external_attrs,
            error_msg,
            None::<String>,  // ip_address
            None::<String>,  // user_agent
        ],
    ).map_err(|e| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", &format!("Failed to log SSO login: {}", e)))?;
    
    Ok(())
}
