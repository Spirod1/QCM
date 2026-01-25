use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SSOProvider {
    pub provider_id: String,
    pub name: String,
    pub protocol: SSOProtocol,
    pub enabled: bool,
    pub config: ProviderConfig,
    pub display_name: String,
    pub button_color: Option<String>,
    pub icon_url: Option<String>,
    pub priority: i32,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "UPPERCASE")]
pub enum SSOProtocol {
    CAS,
    SAML,
    OIDC,
    LDAP,
}

impl SSOProtocol {
    pub fn as_str(&self) -> &str {
        match self {
            SSOProtocol::CAS => "CAS",
            SSOProtocol::SAML => "SAML",
            SSOProtocol::OIDC => "OIDC",
            SSOProtocol::LDAP => "LDAP",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ProviderConfig {
    #[serde(rename = "CAS")]
    CAS(CASConfig),
    #[serde(rename = "SAML")]
    SAML(SAMLConfig),
    #[serde(rename = "OIDC")]
    OIDC(OIDCConfig),
    #[serde(rename = "LDAP")]
    LDAP(LDAPConfig),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CASConfig {
    pub server_url: String,
    pub version: CASVersion,
    pub service_url: String,
    pub validate_cert: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CASVersion {
    #[serde(rename = "1.0")]
    V1,
    #[serde(rename = "2.0")]
    V2,
    #[serde(rename = "3.0")]
    V3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SAMLConfig {
    pub idp_entity_id: String,
    pub idp_sso_url: String,
    pub idp_cert: String,
    pub sp_entity_id: String,
    pub sp_acs_url: String,
    pub sp_private_key: Option<String>,
    pub sp_cert: Option<String>,
    pub sign_requests: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OIDCConfig {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
    pub scopes: Vec<String>,
    pub use_pkce: bool,
    pub discovery_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LDAPConfig {
    pub server_url: String,
    pub base_dn: String,
    pub bind_dn: Option<String>,
    pub bind_password: Option<String>,
    pub user_filter: String,
    pub username_attribute: String,
    pub email_attribute: Option<String>,
    pub group_filter: Option<String>,
    pub use_tls: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SSOUserMapping {
    pub mapping_id: i64,
    pub user_id: i64,
    pub provider_id: String,
    pub external_id: String,
    pub external_username: Option<String>,
    pub external_email: Option<String>,
    pub attributes: Option<HashMap<String, String>>,
    pub created_at_ms: i64,
    pub last_login_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SSOLoginAudit {
    pub audit_id: i64,
    pub provider_id: String,
    pub external_id: Option<String>,
    pub user_id: Option<i64>,
    pub success: bool,
    pub failure_reason: Option<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at_ms: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateProviderRequest {
    pub name: String,
    pub protocol: SSOProtocol,
    pub display_name: String,
    pub button_color: Option<String>,
    pub icon_url: Option<String>,
    pub priority: Option<i32>,
    pub config: ProviderConfig,
}

#[derive(Debug, Serialize)]
pub struct ProviderListItem {
    pub provider_id: String,
    pub display_name: String,
    pub protocol: String,
    pub button_color: Option<String>,
    pub icon_url: Option<String>,
}
