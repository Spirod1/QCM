// User Auto-Provisioning from SSO
use crate::error::AppError;
use crate::models::Role;
use crate::util::{now_ms, b64url_encode};
use rusqlite::{Connection, params, OptionalExtension};
use serde_json::Value;
use rand_core::RngCore;

/// Provision or update a user from SSO attributes (simplified version)
pub fn provision_user_simple(
    conn: &Connection,
    provider_id: &str,
    username: &str,
    auto_create: bool,
    default_role: &str,
) -> Result<i64, AppError> {
    // Check if user mapping exists
    let existing_user_id: Option<i64> = conn
        .query_row(
            "SELECT user_id FROM sso_user_mapping WHERE provider_id = ?1 AND external_user_id = ?2",
            params![provider_id, username],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            &format!("Database error: {}", e),
        ))?;
    
    if let Some(user_id) = existing_user_id {
        // Update last login time
        let now = now_ms();
        let _ = conn.execute(
            "UPDATE sso_user_mapping SET last_login_ms = ?1 WHERE user_id = ?2 AND provider_id = ?3",
            params![now, user_id, provider_id],
        );
        return Ok(user_id);
    }
    
    // Check if user exists by username
    let existing_local_user: Option<i64> = conn
        .query_row(
            "SELECT user_id FROM users WHERE username = ?1",
            params![username],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            &format!("Database error: {}", e),
        ))?;
    
    let user_id = if let Some(uid) = existing_local_user {
        // Link existing user to SSO provider
        uid
    } else if auto_create {
        // Create new user
        let now = now_ms();
        let mut ns_bytes = [0u8; 16];
        rand_core::OsRng.fill_bytes(&mut ns_bytes);
        let user_storage_ns = b64url_encode(&ns_bytes);
        
        // Generate a random password (user can't use it, only SSO login works)
        let mut pw_bytes = [0u8; 32];
        rand_core::OsRng.fill_bytes(&mut pw_bytes);
        let random_password = b64url_encode(&pw_bytes);
        
        // Hash the random password using argon2
        use argon2::password_hash::{PasswordHasher, SaltString};
        let salt = SaltString::generate(&mut rand_core::OsRng);
        let argon = argon2::Argon2::default();
        let pw_hash = argon
            .hash_password(random_password.as_bytes(), &salt)
            .map_err(|e| AppError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "hash_error",
                &format!("Password hashing error: {}", e),
            ))?
            .to_string();
        
        conn.execute(
            "INSERT INTO users(username, role, pw_hash, user_storage_ns, created_at_ms) VALUES(?1,?2,?3,?4,?5)",
            params![username, default_role, pw_hash, user_storage_ns, now],
        ).map_err(|e| AppError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            &format!("Failed to create user: {}", e),
        ))?;
        
        conn.last_insert_rowid()
    } else {
        return Err(AppError::new(
            axum::http::StatusCode::FORBIDDEN,
            "user_not_found",
            "User not found and auto-provisioning is disabled",
        ));
    };
    
    // Create SSO user mapping
    let now = now_ms();
    conn.execute(
        "INSERT INTO sso_user_mapping(user_id, provider_id, external_user_id, external_attributes_json, first_login_ms, last_login_ms) VALUES(?1,?2,?3,?4,?5,?6)",
        params![user_id, provider_id, username, "{}", now, now],
    ).map_err(|e| AppError::new(
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        "db_error",
        &format!("Failed to create SSO mapping: {}", e),
    ))?;
    
    Ok(user_id)
}

/// Provision or update a user from SSO attributes (full version - not yet implemented)
pub fn provision_user(
    conn: &Connection,
    provider_id: &str,
    external_user_id: &str,
    attributes: &Value,
    auto_create: bool,
    default_role: &str,
) -> Result<i64, AppError> {
    // TODO: Implement full user provisioning with attribute mapping
    // For now, delegate to simple version
    provision_user_simple(conn, provider_id, external_user_id, auto_create, default_role)
}
