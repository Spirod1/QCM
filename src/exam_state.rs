#![allow(dead_code)]

use axum::http::StatusCode;

use crate::error::AppError;

/// Attempt lifecycle state (server-authoritative).
///
/// Note: DB may also store 'AUTO_SEALED' which is treated as `SEALED` at the API level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptState {
    Preopen,
    Active,
    Lockdown,
    Sealed,
}

impl AttemptState {
    pub fn as_str(&self) -> &'static str {
        match self {
            AttemptState::Preopen => "PREOPEN",
            AttemptState::Active => "ACTIVE",
            AttemptState::Lockdown => "LOCKDOWN",
            AttemptState::Sealed => "SEALED",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "PREOPEN" => Some(AttemptState::Preopen),
            "ACTIVE" => Some(AttemptState::Active),
            "LOCKDOWN" => Some(AttemptState::Lockdown),
            "SEALED" | "AUTO_SEALED" => Some(AttemptState::Sealed),
            _ => None,
        }
    }
}

/// Strict transition matrix.
pub fn can_transition(from: AttemptState, to: AttemptState) -> bool {
    use AttemptState::*;
    matches!(
        (from, to),
        (Preopen, Active)
            | (Active, Lockdown)
            | (Lockdown, Active) // recovery after server validation / incident workflow
            | (Active, Sealed)
            | (Lockdown, Sealed)
    )
}

/// Enforce the current attempt state is within the allowed set.
pub fn require_state(current: AttemptState, allowed: &[AttemptState]) -> Result<(), AppError> {
    if allowed.iter().any(|s| *s == current) {
        return Ok(());
    }
    let allowed_s: Vec<&'static str> = allowed.iter().map(|s| s.as_str()).collect();
    Err(AppError::new(
        StatusCode::from_u16(423).expect("valid status code"),
        "attempt_state",
        format!(
            "Attempt state invalid: current={} allowed={}",
            current.as_str(),
            allowed_s.join("|")
        ),
    )
    .with_details(serde_json::json!({
        "current": current.as_str(),
        "allowed": allowed_s,
    })))
}
