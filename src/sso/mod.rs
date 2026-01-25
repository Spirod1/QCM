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
}
