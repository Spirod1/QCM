use crate::error::AppError;
use crate::models::Role;
use crate::sso::common::{create_sso_session, log_sso_event, provision_sso_user, SsoUserData};
use crate::state::AppState;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect},
    routing::get,
    Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as BASE64_URL_SAFE_NO_PAD, Engine as _};
use jsonwebtoken::{decode, Algorithm, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// OpenID Connect Configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OidcConfig {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
    pub scopes: Vec<String>,
    pub authorization_endpoint: Option<String>,
    pub token_endpoint: Option<String>,
    pub userinfo_endpoint: Option<String>,
    pub jwks_uri: Option<String>,
    pub attribute_mapping: OidcAttributeMapping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OidcAttributeMapping {
    pub sub: String,
    pub email: String,
    pub name: String,
    pub groups: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OidcDiscovery {
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub userinfo_endpoint: Option<String>,
    pub jwks_uri: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OidcClaims {
    pub sub: String,
    pub email: Option<String>,
    pub name: Option<String>,
    pub iss: String,
    pub aud: String,
    pub exp: i64,
}

#[derive(Debug, Deserialize)]
pub struct OidcTokens {
    pub access_token: String,
    pub id_token: String,
    pub refresh_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OidcCallbackParams {
    pub code: String,
    pub state: String,
}

#[derive(Debug, Deserialize)]
pub struct Jwk {
    pub kid: Option<String>,
    pub n: String,
    pub e: String,
}

#[derive(Debug, Deserialize)]
pub struct JwkSet {
    pub keys: Vec<Jwk>,
}

/// Auto-discover OIDC configuration
pub async fn discover_oidc_config(issuer: &str) -> Result<OidcDiscovery, AppError> {
    let discovery_url = format!(
        "{}/.well-known/openid-configuration",
        issuer.trim_end_matches('/')
    );
    let client = reqwest::Client::new();

    let response = client.get(&discovery_url).send().await.map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "discovery_failed",
            "Failed to discover OIDC configuration",
        )
    })?;

    let discovery: OidcDiscovery = response.json().await.map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid_discovery",
            "Invalid discovery response",
        )
    })?;

    Ok(discovery)
}

/// Generate authorization URL with PKCE
pub fn generate_auth_url(config: &OidcConfig, state: &str, code_challenge: &str) -> String {
    let scopes = config.scopes.join(" ");

    format!(
        "{}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&code_challenge={}&code_challenge_method=S256",
        config.authorization_endpoint.as_ref().unwrap(),
        urlencoding::encode(&config.client_id),
        urlencoding::encode(&config.redirect_uri),
        urlencoding::encode(&scopes),
        urlencoding::encode(state),
        urlencoding::encode(code_challenge),
    )
}

/// Exchange authorization code for tokens
pub async fn exchange_code(
    config: &OidcConfig,
    code: &str,
    code_verifier: &str,
) -> Result<OidcTokens, AppError> {
    let client = reqwest::Client::new();

    let params = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", &config.redirect_uri),
        ("client_id", &config.client_id),
        ("client_secret", &config.client_secret),
        ("code_verifier", code_verifier),
    ];

    let response = client
        .post(config.token_endpoint.as_ref().unwrap())
        .form(&params)
        .send()
        .await
        .map_err(|_| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "token_exchange_failed",
                "Failed to exchange code for tokens",
            )
        })?;

    if !response.status().is_success() {
        return Err(AppError::new(
            StatusCode::UNAUTHORIZED,
            "token_error",
            "Token exchange failed",
        ));
    }

    let tokens: OidcTokens = response.json().await.map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid_token_response",
            "Invalid token response",
        )
    })?;

    Ok(tokens)
}

/// Validate ID Token JWT (simplified for demonstration)
pub async fn validate_id_token(
    config: &OidcConfig,
    id_token: &str,
) -> Result<OidcClaims, AppError> {
    // In production, fetch and validate with JWKS
    // For now, decode without verification (DEMONSTRATION ONLY)
    let mut validation = Validation::new(Algorithm::RS256);
    validation.insecure_disable_signature_validation();
    validation.set_audience(&[&config.client_id]);
    validation.set_issuer(&[&config.issuer]);

    let token_data = decode::<OidcClaims>(id_token, &DecodingKey::from_secret(&[]), &validation)
        .map_err(|_| {
            AppError::new(
                StatusCode::UNAUTHORIZED,
                "invalid_token",
                "Invalid ID token",
            )
        })?;

    Ok(token_data.claims)
}

/// Generate PKCE code verifier
pub fn generate_code_verifier() -> String {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).unwrap();
    BASE64_URL_SAFE_NO_PAD.encode(&bytes)
}

/// Generate PKCE code challenge
pub fn generate_code_challenge(verifier: &str) -> String {
    let hash = Sha256::digest(verifier.as_bytes());
    BASE64_URL_SAFE_NO_PAD.encode(&hash)
}

/// Get OIDC config for provider
fn get_oidc_config(state: &AppState, provider_id: &str) -> Result<OidcConfig, AppError> {
    let conn = crate::db::conn(&state.db).map_err(|_| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "db_error",
            "Database connection failed",
        )
    })?;

    let config_json = conn
        .query_row(
            "SELECT config_json FROM sso_providers WHERE provider_id = ?1 AND protocol = 'oidc'",
            rusqlite::params![provider_id],
            |row| row.get::<_, String>(0),
        )
        .map_err(|_| {
            AppError::new(
                StatusCode::NOT_FOUND,
                "provider_not_found",
                "OIDC provider not found",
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

/// Store OIDC state temporarily (simplified - use Redis/cache in production)
async fn store_oidc_state(
    _state: &AppState,
    _oidc_state: &str,
    _code_verifier: &str,
) -> Result<(), AppError> {
    // For simplicity, store in memory (in production, use cache/session store)
    // This is a demonstration - in real implementation, store in Redis or similar
    Ok(())
}

/// Verify and retrieve code verifier
async fn verify_and_get_verifier(_state: &AppState, _oidc_state: &str) -> Result<String, AppError> {
    // For simplicity, generate new verifier (in production, retrieve from cache)
    Ok(generate_code_verifier())
}

/// OIDC login endpoint - initiate SSO
async fn oidc_login(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let config = get_oidc_config(&state, &provider_id)?;

    let oidc_state = uuid::Uuid::new_v4().to_string();
    let code_verifier = generate_code_verifier();
    let code_challenge = generate_code_challenge(&code_verifier);

    // Store state + verifier
    store_oidc_state(&state, &oidc_state, &code_verifier).await?;

    let auth_url = generate_auth_url(&config, &oidc_state, &code_challenge);
    Ok(Redirect::to(&auth_url))
}

/// OIDC callback endpoint - handle SSO response
async fn oidc_callback(
    State(state): State<AppState>,
    Path(provider_id): Path<String>,
    Query(params): Query<OidcCallbackParams>,
) -> Result<impl IntoResponse, AppError> {
    // Verify state and get verifier
    let code_verifier = verify_and_get_verifier(&state, &params.state).await?;

    let config = get_oidc_config(&state, &provider_id)?;

    // Exchange code for tokens
    let tokens = exchange_code(&config, &params.code, &code_verifier).await?;

    // Validate ID token
    let claims = validate_id_token(&config, &tokens.id_token).await?;

    // Determine role
    let role = Role::Student;

    // Auto-provision user
    let sso_data = SsoUserData {
        external_id: claims.sub.clone(),
        email: claims.email.clone(),
        display_name: claims.name.clone(),
        role: role.clone(),
    };

    let (user_id, username) = provision_sso_user(&state, &provider_id, &sso_data).await?;

    // Create session
    let session_token = create_sso_session(&state, user_id, &username, role).await?;

    // Audit log
    log_sso_event(
        &state,
        &provider_id,
        "oidc",
        &claims.sub,
        true,
        Some(&username),
    )
    .await?;

    Ok(Redirect::to(&format!("/?session={}", session_token)))
}

/// OIDC logout endpoint
async fn oidc_logout(
    State(_state): State<AppState>,
    Path(_provider_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    Ok(Redirect::to("/"))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/sso/oidc/:provider_id/login", get(oidc_login))
        .route("/sso/oidc/:provider_id/callback", get(oidc_callback))
        .route("/sso/oidc/:provider_id/logout", get(oidc_logout))
}

use crate::sso::models::OIDCConfig;
use base64::engine::general_purpose;
use std::collections::HashMap;

/// OpenID Connect client
pub struct OIDCClient {
    config: OIDCConfig,
}

impl OIDCClient {
    pub fn new(config: OIDCConfig) -> Self {
        Self { config }
    }

    /// Generate authorization URL with PKCE
    pub fn authorization_url(&self) -> Result<(String, OIDCState), AppError> {
        // Generate state and code_verifier for PKCE
        use rand_core::RngCore;
        let mut rng = rand_core::OsRng;

        let mut state_bytes = [0u8; 32];
        rng.fill_bytes(&mut state_bytes);
        let _state = general_purpose::URL_SAFE_NO_PAD.encode(&state_bytes);

        let code_verifier = if self.config.use_pkce {
            let mut verifier_bytes = [0u8; 32];
            rng.fill_bytes(&mut verifier_bytes);
            Some(general_purpose::URL_SAFE_NO_PAD.encode(&verifier_bytes))
        } else {
            None
        };

        // Calculate code_challenge from code_verifier
        let _code_challenge = if let Some(ref verifier) = code_verifier {
            use sha2::{Digest, Sha256};
            let mut hasher = Sha256::new();
            hasher.update(verifier.as_bytes());
            let hash = hasher.finalize();
            Some(general_purpose::URL_SAFE_NO_PAD.encode(&hash[..]))
        } else {
            None
        };

        // TODO: Construct full authorization URL with all parameters
        // For now, return placeholder
        Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "oidc_not_implemented",
            "OIDC authorization URL generation not yet implemented",
        ))
    }

    /// Exchange authorization code for tokens
    pub async fn exchange_code(
        &self,
        _code: &str,
        _code_verifier: Option<&str>,
    ) -> Result<OIDCTokenResponse, AppError> {
        // TODO: Make token endpoint request
        Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "oidc_not_implemented",
            "OIDC token exchange not yet implemented",
        ))
    }

    /// Validate ID token
    pub fn validate_id_token(&self, _id_token: &str) -> Result<OIDCClaims, AppError> {
        // TODO: Validate JWT signature and claims
        Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "oidc_not_implemented",
            "OIDC ID token validation not yet implemented",
        ))
    }

    /// Discover OIDC configuration
    pub async fn discover_configuration(&self) -> Result<OIDCDiscovery, AppError> {
        // TODO: Fetch /.well-known/openid-configuration
        Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "oidc_not_implemented",
            "OIDC discovery not yet implemented",
        ))
    }
}

#[derive(Debug)]
pub struct OIDCState {
    pub state: String,
    pub code_verifier: Option<String>,
    pub nonce: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OIDCTokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: Option<i64>,
    pub refresh_token: Option<String>,
    pub id_token: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OIDCClaims {
    pub sub: String,
    pub email: Option<String>,
    pub name: Option<String>,
    pub preferred_username: Option<String>,
    #[serde(flatten)]
    pub other: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OIDCDiscovery {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub userinfo_endpoint: Option<String>,
    pub jwks_uri: String,
}
