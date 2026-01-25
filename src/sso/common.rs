use crate::error::AppError;
use crate::util::now_ms;
use axum::http::StatusCode;
use rusqlite::{params, OptionalExtension};

/// Auto-provision user from SSO identity
pub fn auto_provision_user(
    conn: &mut rusqlite::Connection,
    external_id: &str,
    external_username: Option<&str>,
    external_email: Option<&str>,
    provider_id: &str,
) -> Result<i64, AppError> {
    let now = now_ms();
    
    // Generate a username from external_username or email
    let username = match (external_username, external_email) {
        (Some(uname), _) => uname.to_string(),
        (None, Some(email)) => email.split('@').next().unwrap_or("sso_user").to_string(),
        (None, None) => format!("sso_user_{}", external_id),
    };

    // Check if username already exists, append number if needed
    let final_username = find_available_username(conn, &username)?;

    // Create user with role 'student' by default
    // Generate a random password (user won't use it, SSO only)
    use rand_core::RngCore;
    let mut rng = rand_core::OsRng;
    let mut random_pw = [0u8; 32];
    rng.fill_bytes(&mut random_pw);
    let pw_hash = format!("sso_autoprovisioned_{}", base64::encode(&random_pw));

    let user_storage_ns = uuid::Uuid::new_v4().to_string();

    conn.execute(
        r#"INSERT INTO users (username, role, pw_hash, user_storage_ns, created_at_ms)
           VALUES (?1, ?2, ?3, ?4, ?5)"#,
        params![&final_username, "student", &pw_hash, &user_storage_ns, now],
    )
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            &format!("Failed to create user: {}", e),
        )
    })?;

    let user_id = conn.last_insert_rowid();

    // Create SSO mapping
    conn.execute(
        r#"INSERT INTO sso_user_mapping 
           (user_id, provider_id, external_id, external_username, external_email, created_at_ms, last_login_ms)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"#,
        params![user_id, provider_id, external_id, external_username, external_email, now, now],
    )
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            &format!("Failed to create SSO mapping: {}", e),
        )
    })?;

    tracing::info!(
        user_id = user_id,
        provider_id = provider_id,
        external_id = external_id,
        "Auto-provisioned SSO user"
    );

    Ok(user_id)
}

fn find_available_username(
    conn: &rusqlite::Connection,
    base_username: &str,
) -> Result<String, AppError> {
    // Try base username first
    let exists: bool = conn
        .query_row(
            "SELECT 1 FROM users WHERE username = ?1",
            params![base_username],
            |_| Ok(true),
        )
        .optional()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                &format!("Failed to check username: {}", e),
            )
        })?
        .is_some();

    if !exists {
        return Ok(base_username.to_string());
    }

    // Try appending numbers
    for i in 1..1000 {
        let candidate = format!("{}_{}", base_username, i);
        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM users WHERE username = ?1",
                params![&candidate],
                |_| Ok(true),
            )
            .optional()
            .map_err(|e| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "db_error",
                    &format!("Failed to check username: {}", e),
                )
            })?
            .is_some();

        if !exists {
            return Ok(candidate);
        }
    }

    Err(AppError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "username_exhausted",
        "Could not find available username",
    ))
}

/// Update last login time for SSO mapping
pub fn update_sso_last_login(
    conn: &mut rusqlite::Connection,
    provider_id: &str,
    external_id: &str,
) -> Result<(), AppError> {
    let now = now_ms();
    conn.execute(
        "UPDATE sso_user_mapping SET last_login_ms = ?1 WHERE provider_id = ?2 AND external_id = ?3",
        params![now, provider_id, external_id],
    )
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            &format!("Failed to update last login: {}", e),
        )
    })?;
    Ok(())
}

/// Log SSO login attempt
pub fn log_sso_login_attempt(
    conn: &mut rusqlite::Connection,
    provider_id: &str,
    external_id: Option<&str>,
    user_id: Option<i64>,
    success: bool,
    failure_reason: Option<&str>,
    ip_address: Option<&str>,
    user_agent: Option<&str>,
) -> Result<(), AppError> {
    let now = now_ms();
    conn.execute(
        r#"INSERT INTO sso_login_audit 
           (provider_id, external_id, user_id, success, failure_reason, ip_address, user_agent, created_at_ms)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
        params![
            provider_id,
            external_id,
            user_id,
            if success { 1 } else { 0 },
            failure_reason,
            ip_address,
            user_agent,
            now
        ],
    )
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            &format!("Failed to log SSO login: {}", e),
        )
    })?;
    Ok(())
}

/// Find user ID by SSO mapping
pub fn find_user_by_sso_mapping(
    conn: &rusqlite::Connection,
    provider_id: &str,
    external_id: &str,
) -> Result<Option<i64>, AppError> {
    let user_id = conn
        .query_row(
            "SELECT user_id FROM sso_user_mapping WHERE provider_id = ?1 AND external_id = ?2",
            params![provider_id, external_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "db_error",
                &format!("Failed to find user mapping: {}", e),
            )
        })?;
    Ok(user_id)
}
