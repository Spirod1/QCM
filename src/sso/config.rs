// SSO Provider Configuration Structures
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SsoProtocol {
    Saml2,
    Cas,
    Oidc,
    Ldap,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsoProvider {
    pub provider_id: String,
    pub display_name: String,
    pub logo_url: Option<String>,
    pub protocol: SsoProtocol,
    pub enabled: bool,
    
    // Protocol-specific configs
    pub saml_config: Option<SamlConfig>,
    pub cas_config: Option<CasConfig>,
    pub oidc_config: Option<OidcConfig>,
    pub ldap_config: Option<LdapConfig>,
    
    // User provisioning
    pub auto_create_users: bool,
    pub default_role: String,
    pub attribute_mapping: AttributeMapping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamlConfig {
    pub idp_entity_id: String,
    pub idp_sso_url: String,
    pub idp_slo_url: Option<String>,
    pub idp_cert: String,  // X.509 certificate
    pub sp_entity_id: String,
    pub sp_acs_url: String,
    pub sp_slo_url: Option<String>,
    pub sign_requests: bool,
    pub want_assertions_signed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CasConfig {
    pub cas_server_url: String,
    pub cas_version: String,  // "1.0", "2.0", "3.0"
    pub service_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OidcConfig {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    pub authorization_endpoint: Option<String>,
    pub token_endpoint: Option<String>,
    pub userinfo_endpoint: Option<String>,
    pub jwks_uri: Option<String>,
    pub redirect_uri: String,
    pub scopes: Vec<String>,
    pub use_pkce: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LdapConfig {
    pub server_url: String,  // ldap://... or ldaps://...
    pub bind_dn: Option<String>,
    pub bind_password: Option<String>,
    pub base_dn: String,
    pub user_filter: String,  // e.g., "(uid={username})"
    pub use_starttls: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttributeMapping {
    pub username_attr: String,
    pub email_attr: Option<String>,
    pub first_name_attr: Option<String>,
    pub last_name_attr: Option<String>,
    pub role_attr: Option<String>,
}
