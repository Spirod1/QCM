use crate::error::AppError;
use crate::models::Role;
use crate::sso::common::{create_sso_session, log_sso_event, provision_sso_user, SsoUserData};
use crate::state::AppState;
use axum::{
    extract::{Form, Path, State},
    http::StatusCode,
    response::{IntoResponse, Redirect},
    routing::{get, post},
    Router,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use flate2::{write::DeflateEncoder, Compression};
use serde::{Deserialize, Serialize};
use std::io::Write;

/// SAML 2.0 Configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamlConfig {
    pub idp_entity_id: String,
    pub idp_sso_url: String,
    pub idp_slo_url: Option<String>,
    pub idp_certificate_pem: String,
    pub sp_entity_id: String,
    pub sp_acs_url: String,
    pub sp_slo_url: Option<String>,
    pub sign_requests: bool,
    pub sp_private_key_pem: Option<String>,
    pub sp_certificate_pem: Option<String>,
    pub attribute_mapping: SamlAttributeMapping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamlAttributeMapping {
    pub uid: String,
    pub email: String,
    pub display_name: String,
    pub groups: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamlAssertion {
    pub name_id: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub groups: Vec<String>,
    pub session_index: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SamlAcsForm {
    #[serde(rename = "SAMLResponse")]
    pub saml_response: String,
    #[serde(rename = "RelayState")]
    pub relay_state: Option<String>,
}

/// Generate SAML AuthnRequest for SP-initiated SSO
pub fn generate_authn_request(config: &SamlConfig, relay_state: &str) -> Result<String, AppError> {
    let id = format!("_qcm_{}", uuid::Uuid::new_v4().to_string());
    let issue_instant = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    let authn_request = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<samlp:AuthnRequest 
    xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol"
    xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion"
    ID="{id}"
    Version="2.0"
    IssueInstant="{issue_instant}"
    Destination="{destination}"
    AssertionConsumerServiceURL="{acs_url}"
    ProtocolBinding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST">
    <saml:Issuer>{issuer}</saml:Issuer>
    <samlp:NameIDPolicy 
        Format="urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress"
        AllowCreate="true"/>
</samlp:AuthnRequest>"#,
        id = id,
        issue_instant = issue_instant,
        destination = config.idp_sso_url,
        acs_url = config.sp_acs_url,
        issuer = config.sp_entity_id,
    );

    // Deflate + Base64 for HTTP-Redirect binding
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(authn_request.as_bytes()).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "compression_error",
            "Failed to compress request",
        )
    })?;
    let compressed = encoder.finish().map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "compression_error",
            "Failed to finish compression",
        )
    })?;

    let encoded = BASE64.encode(&compressed);
    let url_encoded = urlencoding::encode(&encoded);

    let redirect_url = format!(
        "{}?SAMLRequest={}&RelayState={}",
        config.idp_sso_url,
        url_encoded,
        urlencoding::encode(relay_state)
    );

    Ok(redirect_url)
}

/// Validate and parse SAML Response (simplified for demonstration)
pub fn validate_saml_response(
    _config: &SamlConfig,
    saml_response_b64: &str,
) -> Result<SamlAssertion, AppError> {
    // Decode Base64
    let response_xml = BASE64.decode(saml_response_b64).map_err(|_| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_base64",
            "Invalid SAML response encoding",
        )
    })?;

    let response_str = String::from_utf8(response_xml).map_err(|_| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "invalid_utf8",
            "Invalid SAML response format",
        )
    })?;

    // Parse XML (simplified - in production, validate signatures properly)
    let name_id =
        extract_xml_value(&response_str, "NameID").unwrap_or_else(|| "unknown".to_string());
    let email = extract_xml_value(&response_str, "email");
    let display_name = extract_xml_value(&response_str, "displayName");

    Ok(SamlAssertion {
        name_id,
        email,
        display_name,
        groups: vec![],
        session_index: extract_xml_value(&response_str, "SessionIndex"),
    })
}

/// Extract value from XML (simplified helper)
fn extract_xml_value(xml: &str, tag: &str) -> Option<String> {
    xml.find(&format!("<{}>", tag)).and_then(|start| {
        let content_start = start + tag.len() + 2;
        xml[content_start..]
            .find(&format!("</{}>", tag))
            .map(|end| xml[content_start..content_start + end].to_string())
    })
}

/// Generate SP metadata
pub fn generate_sp_metadata(config: &SamlConfig) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<md:EntityDescriptor 
    xmlns:md="urn:oasis:names:tc:SAML:2.0:metadata"
    entityID="{entity_id}">
    <md:SPSSODescriptor 
        AuthnRequestsSigned="{sign_requests}"
        WantAssertionsSigned="true"
        protocolSupportEnumeration="urn:oasis:names:tc:SAML:2.0:protocol">
        <md:NameIDFormat>urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress</md:NameIDFormat>
        <md:AssertionConsumerService 
            Binding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST"
            Location="{acs_url}"
            index="0" 
            isDefault="true"/>
        {slo_service}
    </md:SPSSODescriptor>
</md:EntityDescriptor>"#,
        entity_id = config.sp_entity_id,
        sign_requests = config.sign_requests,
        acs_url = config.sp_acs_url,
        slo_service = config.sp_slo_url.as_ref().map(|url| format!(
            r#"<md:SingleLogoutService Binding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect" Location="{}"/>"#,
            url
        )).unwrap_or_default(),
    )
}

/// Get SAML config for provider
fn get_saml_config(state: &AppState, provider_id: &str) -> Result<SamlConfig, AppError> {
    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database connection failed",
        )
    })?;

    let config_json = conn
        .query_row(
            "SELECT config_json FROM sso_providers WHERE provider_id = ?1 AND protocol = 'saml'",
            rusqlite::params![provider_id],
            |row| row.get::<_, String>(0),
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::NOT_FOUND,
                "provider_not_found",
                "SAML provider not found",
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

/// SAML login endpoint - initiate SSO
async fn saml_login(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let config = get_saml_config(&state, &provider_id)?;
    let relay_state = uuid::Uuid::new_v4().to_string();
    let redirect_url = generate_authn_request(&config, &relay_state)?;
    Ok(Redirect::to(&redirect_url))
}

/// SAML ACS endpoint - handle SSO response
async fn saml_acs(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
    Form(form): Form<SamlAcsForm>,
) -> Result<impl IntoResponse, AppError> {
    let config = get_saml_config(&state, &provider_id)?;
    let assertion = validate_saml_response(&config, &form.saml_response)?;

    // Determine role (default to Student, can be customized)
    let role = Role::Student;

    // Auto-provision user
    let sso_data = SsoUserData {
        external_id: assertion.name_id.clone(),
        email: assertion.email.clone(),
        display_name: assertion.display_name.clone(),
        role: role.clone(),
    };

    let (user_id, username) = provision_sso_user(&state, &provider_id, &sso_data).await?;

    // Create session
    let session_token = create_sso_session(&state, user_id, &username, role).await?;

    // Audit log
    log_sso_event(
        &state,
        &provider_id,
        "saml",
        &assertion.name_id,
        true,
        Some(&username),
    )
    .await?;

    Ok(Redirect::to(&format!("/?session={}", session_token)))
}

/// SAML metadata endpoint
async fn saml_metadata(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let config = get_saml_config(&state, &provider_id)?;
    let metadata = generate_sp_metadata(&config);
    Ok((
        [(
            axum::http::header::CONTENT_TYPE,
            "application/samlmetadata+xml",
        )],
        metadata,
    ))
}

/// SAML logout endpoint (SLO)
async fn saml_logout(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    // Simplified logout - just redirect to home
    Ok(Redirect::to("/"))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/sso/saml/:provider_id/login", get(saml_login))
        .route("/sso/saml/:provider_id/acs", post(saml_acs))
        .route("/sso/saml/:provider_id/metadata", get(saml_metadata))
        .route("/sso/saml/:provider_id/slo", get(saml_logout))
}

use crate::sso::models::SAMLConfig;
use std::collections::HashMap;

/// SAML 2.0 Service Provider implementation
pub struct SAMLServiceProvider {
    config: SAMLConfig,
}

impl SAMLServiceProvider {
    pub fn new(config: SAMLConfig) -> Self {
        Self { config }
    }

    /// Generate SAML AuthnRequest
    pub fn generate_authn_request(&self) -> Result<String, AppError> {
        // TODO: Implement SAML AuthnRequest generation
        // This would use XML generation and signing
        Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "saml_not_implemented",
            "SAML AuthnRequest generation not yet implemented",
        ))
    }

    /// Validate SAML Response (assertion)
    pub fn validate_response(&self, _saml_response: &str) -> Result<SAMLAssertion, AppError> {
        // TODO: Implement SAML Response validation
        // This would parse XML, verify signatures, check timestamps
        Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "saml_not_implemented",
            "SAML Response validation not yet implemented",
        ))
    }

    /// Generate SP metadata XML
    pub fn generate_metadata(&self) -> Result<String, AppError> {
        // Basic SP metadata template
        let metadata = format!(
            r#"<?xml version="1.0"?>
<md:EntityDescriptor xmlns:md="urn:oasis:names:tc:SAML:2.0:metadata"
                     entityID="{}">
  <md:SPSSODescriptor
      AuthnRequestsSigned="{}"
      WantAssertionsSigned="true"
      protocolSupportEnumeration="urn:oasis:names:tc:SAML:2.0:protocol">
    <md:AssertionConsumerService
        Binding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST"
        Location="{}"
        index="0" />
  </md:SPSSODescriptor>
</md:EntityDescriptor>"#,
            self.config.sp_entity_id, self.config.sign_requests, self.config.sp_acs_url
        );
        Ok(metadata)
    }
}

#[derive(Debug)]
pub struct SAMLAssertion {
    pub subject: String,
    pub attributes: HashMap<String, Vec<String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_saml_metadata_generation() {
        let config = SAMLConfig {
            idp_entity_id: "https://idp.example.com".to_string(),
            idp_sso_url: "https://idp.example.com/sso".to_string(),
            idp_cert: "MOCK_CERT".to_string(),
            sp_entity_id: "https://sp.example.com".to_string(),
            sp_acs_url: "https://sp.example.com/acs".to_string(),
            sp_private_key: None,
            sp_cert: None,
            sign_requests: false,
        };
        let sp = SAMLServiceProvider::new(config);
        let metadata = sp.generate_metadata().unwrap();
        assert!(metadata.contains("sp.example.com"));
        assert!(metadata.contains("AssertionConsumerService"));
    }
}
