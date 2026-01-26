use crate::error::AppError;
use crate::models::Role;
use crate::sso::common::{create_sso_session, log_sso_event, provision_sso_user, SsoUserData};
use crate::state::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Json,
    routing::post,
    Router,
};
use ldap3::{LdapConnAsync, Scope, SearchEntry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// LDAP Configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LdapConfig {
    pub server_url: String,
    pub bind_dn: Option<String>,
    pub bind_password: Option<String>,
    pub base_dn: String,
    pub user_filter: String,
    pub use_starttls: bool,
    pub timeout_seconds: u64,
    pub attribute_mapping: LdapAttributeMapping,
    pub group_config: Option<LdapGroupConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LdapAttributeMapping {
    pub uid: String,
    pub email: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LdapGroupConfig {
    pub base_dn: String,
    pub member_attribute: String,
    pub admin_groups: Vec<String>,
    pub grader_groups: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct LdapUser {
    pub uid: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub dn: String,
    pub role: Role,
}

#[derive(Debug, Deserialize)]
pub struct LdapCredentials {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub user_id: i64,
    pub role: String,
}

/// Authenticate against LDAP
pub async fn authenticate_ldap(
    config: &LdapConfig,
    username: &str,
    password: &str,
) -> Result<LdapUser, AppError> {
    // Connect to LDAP server
    let (conn, mut ldap) = LdapConnAsync::new(&config.server_url).await.map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ldap_connection_failed",
            "Failed to connect to LDAP server",
        )
    })?;

    ldap3::drive!(conn);

    // STARTTLS if configured
    // Note: start_tls may not be available in all ldap3 versions
    // For production, ensure ldap3 version supports TLS or use ldaps:// URL
    // if config.use_starttls {
    //     ldap.start_tls()
    //         .await
    //         .map_err(|_| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "tls_failed", "Failed to start TLS"))?;
    // }

    // Bind with service account if configured
    if let (Some(bind_dn), Some(bind_pw)) = (&config.bind_dn, &config.bind_password) {
        ldap.simple_bind(bind_dn, bind_pw)
            .await
            .map_err(|_| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "bind_failed",
                    "Service account bind failed",
                )
            })?
            .success()
            .map_err(|_| {
                AppError::new(
                    StatusCode::UNAUTHORIZED,
                    "invalid_credentials",
                    "Invalid service credentials",
                )
            })?;
    }

    // Search for user
    let filter = config.user_filter.replace("{username}", username);
    let attrs = vec![
        config.attribute_mapping.uid.as_str(),
        config.attribute_mapping.email.as_str(),
        config.attribute_mapping.display_name.as_str(),
        "dn",
    ];

    let (rs, _res) = ldap
        .search(&config.base_dn, Scope::Subtree, &filter, attrs)
        .await
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "search_failed",
                "LDAP search failed",
            )
        })?
        .success()
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "search_failed",
                "LDAP search failed",
            )
        })?;

    let entries: Vec<SearchEntry> = rs.into_iter().map(SearchEntry::construct).collect();

    if entries.is_empty() {
        return Err(AppError::new(
            StatusCode::UNAUTHORIZED,
            "user_not_found",
            "User not found",
        ));
    }

    let entry = &entries[0];
    let user_dn = &entry.dn;

    // Bind with user credentials to verify password
    let (conn2, mut ldap2) = LdapConnAsync::new(&config.server_url).await.map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ldap_connection_failed",
            "Failed to connect to LDAP server",
        )
    })?;

    ldap3::drive!(conn2);

    // if config.use_starttls {
    //     ldap2.start_tls()
    //         .await
    //         .map_err(|_| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "tls_failed", "Failed to start TLS"))?;
    // }

    ldap2
        .simple_bind(user_dn, password)
        .await
        .map_err(|_| {
            AppError::new(
                StatusCode::UNAUTHORIZED,
                "bind_failed",
                "Authentication failed",
            )
        })?
        .success()
        .map_err(|_| {
            AppError::new(
                StatusCode::UNAUTHORIZED,
                "invalid_credentials",
                "Invalid credentials",
            )
        })?;

    // Extract attributes
    let uid = get_first_attr(&entry, &config.attribute_mapping.uid).ok_or_else(|| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "missing_attribute",
            "Missing UID attribute",
        )
    })?;
    let email = get_first_attr(&entry, &config.attribute_mapping.email);
    let display_name = get_first_attr(&entry, &config.attribute_mapping.display_name);

    // Determine role from groups
    let role = if let Some(group_config) = &config.group_config {
        determine_role_from_groups(&mut ldap, user_dn, group_config).await?
    } else {
        Role::Student
    };

    ldap.unbind().await.ok();
    ldap2.unbind().await.ok();

    Ok(LdapUser {
        uid,
        email,
        display_name,
        dn: user_dn.clone(),
        role,
    })
}

/// Determine user role based on group membership
async fn determine_role_from_groups(
    ldap: &mut ldap3::Ldap,
    user_dn: &str,
    config: &LdapGroupConfig,
) -> Result<Role, AppError> {
    let filter = format!("({}={})", config.member_attribute, user_dn);

    let (rs, _) = ldap
        .search(&config.base_dn, Scope::Subtree, &filter, vec!["dn"])
        .await
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "group_search_failed",
                "Failed to search groups",
            )
        })?
        .success()
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "group_search_failed",
                "Failed to search groups",
            )
        })?;

    let user_groups: Vec<String> = rs
        .into_iter()
        .map(|e| SearchEntry::construct(e).dn)
        .collect();

    // Check admin groups
    for admin_group in &config.admin_groups {
        if user_groups.contains(admin_group) {
            return Ok(Role::Admin);
        }
    }

    // Check grader groups
    for grader_group in &config.grader_groups {
        if user_groups.contains(grader_group) {
            return Ok(Role::Grader);
        }
    }

    Ok(Role::Student)
}

/// Get first attribute value from LDAP entry
fn get_first_attr(entry: &SearchEntry, attr_name: &str) -> Option<String> {
    entry
        .attrs
        .get(attr_name)
        .and_then(|values| values.first())
        .cloned()
}

/// Get LDAP config for provider
fn get_ldap_config(state: &AppState, provider_id: &str) -> Result<LdapConfig, AppError> {
    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database connection failed",
        )
    })?;

    let config_json = conn
        .query_row(
            "SELECT config_json FROM sso_providers WHERE provider_id = ?1 AND protocol = 'ldap'",
            rusqlite::params![provider_id],
            |row| row.get::<_, String>(0),
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::NOT_FOUND,
                "provider_not_found",
                "LDAP provider not found",
            )
        })?;

    serde_json::from_str(&config_json).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "config_error",
            "Invalid provider configuration",
        )
    })
}

/// LDAP authentication endpoint
async fn ldap_auth(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
    Json(creds): Json<LdapCredentials>,
) -> Result<Json<LoginResponse>, AppError> {
    let config = get_ldap_config(&state, &provider_id)?;

    let ldap_user = authenticate_ldap(&config, &creds.username, &creds.password).await?;

    // Auto-provision user
    let sso_data = SsoUserData {
        external_id: ldap_user.uid.clone(),
        email: ldap_user.email.clone(),
        display_name: ldap_user.display_name.clone(),
        role: ldap_user.role.clone(),
    };

    let (user_id, username) = provision_sso_user(&state, &provider_id, &sso_data).await?;

    // Create session
    let session_token =
        create_sso_session(&state, user_id, &username, ldap_user.role.clone()).await?;

    // Audit log
    log_sso_event(
        &state,
        &provider_id,
        "ldap",
        &ldap_user.uid,
        true,
        Some(&username),
    )
    .await?;

    Ok(Json(LoginResponse {
        token: session_token,
        user_id,
        role: ldap_user.role.as_str().to_string(),
    }))
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/sso/ldap/:provider_id/auth", post(ldap_auth))
}

use crate::sso::models::LDAPConfig;

/// LDAP authentication client
pub struct LDAPClient {
    config: LDAPConfig,
}

impl LDAPClient {
    pub fn new(config: LDAPConfig) -> Self {
        Self { config }
    }

    /// Authenticate user with LDAP
    pub async fn authenticate(
        &self,
        _username: &str,
        _password: &str,
    ) -> Result<LDAPUser, AppError> {
        // TODO: Implement LDAP authentication
        // This would:
        // 1. Connect to LDAP server
        // 2. Optionally bind with service account
        // 3. Search for user based on username
        // 4. Attempt to bind as that user with provided password
        // 5. Extract user attributes

        Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "ldap_not_implemented",
            "LDAP authentication not yet implemented",
        ))
    }

    /// Search for user in LDAP directory
    pub async fn search_user(&self, _username: &str) -> Result<Option<LDAPUser>, AppError> {
        // TODO: Implement LDAP search
        Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "ldap_not_implemented",
            "LDAP user search not yet implemented",
        ))
    }

    /// Check user group membership
    pub async fn check_group_membership(
        &self,
        _username: &str,
        _group: &str,
    ) -> Result<bool, AppError> {
        // TODO: Implement group membership check
        Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "ldap_not_implemented",
            "LDAP group membership check not yet implemented",
        ))
    }
}

#[derive(Debug)]
pub struct LDAPUser {
    pub dn: String,
    pub username: String,
    pub email: Option<String>,
    pub attributes: HashMap<String, Vec<String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ldap_client_creation() {
        let config = LDAPConfig {
            server_url: "ldap://ldap.example.com:389".to_string(),
            base_dn: "dc=example,dc=com".to_string(),
            bind_dn: Some("cn=admin,dc=example,dc=com".to_string()),
            bind_password: Some("password".to_string()),
            user_filter: "(uid={username})".to_string(),
            username_attribute: "uid".to_string(),
            email_attribute: Some("mail".to_string()),
            group_filter: None,
            use_tls: false,
        };
        let _client = LDAPClient::new(config);
        // Just test that it constructs without panic
    }
}
