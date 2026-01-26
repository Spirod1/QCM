//! User Accommodations Module (CDC §28)
//!
//! Provides accessibility accommodations for users with special needs.

#![allow(dead_code)]
//! Includes time extensions, extra breaks, and other accessibility features.

use crate::db;
use crate::error::AppError;
use crate::models::{AuthContext, Role};
use crate::state::AppState;
use crate::util::now_ms;
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

/// User accommodation settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserAccommodation {
    pub user_id: i64,
    pub time_multiplier: f64,
    pub extra_breaks: bool,
    pub large_font: bool,
    pub screen_reader_compat: bool,
    pub notes: String,
    pub created_by: Option<i64>,
    pub created_at_ms: i64,
    pub updated_at_ms: Option<i64>,
}

impl UserAccommodation {
    /// Create default accommodation (no modifications)
    pub fn default_for_user(user_id: i64) -> Self {
        Self {
            user_id,
            time_multiplier: 1.0,
            extra_breaks: false,
            large_font: false,
            screen_reader_compat: false,
            notes: String::new(),
            created_by: None,
            created_at_ms: now_ms(),
            updated_at_ms: None,
        }
    }
}

/// Request body for creating/updating accommodation
#[derive(Debug, Deserialize)]
pub struct AccommodationRequest {
    pub time_multiplier: Option<f64>,
    pub extra_breaks: Option<bool>,
    pub large_font: Option<bool>,
    pub screen_reader_compat: Option<bool>,
    pub notes: Option<String>,
}

impl AccommodationRequest {
    fn validate(&self) -> Result<(), String> {
        if let Some(tm) = self.time_multiplier {
            if tm < 1.0 || tm > 3.0 {
                return Err("time_multiplier must be between 1.0 and 3.0".to_string());
            }
        }
        Ok(())
    }
}

/// Get adjusted duration based on user accommodations
///
/// # Arguments
/// * `base_ms` - Base duration in milliseconds
/// * `user_id` - User ID to check for accommodations
/// * `db` - Database pool
///
/// # Returns
/// Adjusted duration in milliseconds
pub fn get_adjusted_duration(
    base_ms: i64,
    user_id: i64,
    db: &r2d2::Pool<r2d2_sqlite::SqliteConnectionManager>,
) -> Result<i64, AppError> {
    let conn = db::conn(db).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;

    let accommodation: Option<UserAccommodation> = conn
        .query_row(
            "SELECT user_id, time_multiplier, extra_breaks, large_font, screen_reader_compat,
                    notes, created_by, created_at_ms, updated_at_ms
             FROM user_accommodations WHERE user_id = ?1",
            params![user_id],
            |row| {
                Ok(UserAccommodation {
                    user_id: row.get(0)?,
                    time_multiplier: row.get(1)?,
                    extra_breaks: row.get::<_, i64>(2)? != 0,
                    large_font: row.get::<_, i64>(3)? != 0,
                    screen_reader_compat: row.get::<_, i64>(4)? != 0,
                    notes: row.get(5)?,
                    created_by: row.get(6)?,
                    created_at_ms: row.get(7)?,
                    updated_at_ms: row.get(8)?,
                })
            },
        )
        .optional()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?;

    match accommodation {
        Some(acc) => Ok((base_ms as f64 * acc.time_multiplier).round() as i64),
        None => Ok(base_ms),
    }
}

// ===== Handlers =====

/// Create or update accommodation for a user (admin only)
pub async fn create_accommodation(
    State(state): State<AppState>,
    Path(user_id): Path<i64>,
    Extension(ctx): Extension<AuthContext>,
    Json(req): Json<AccommodationRequest>,
) -> Result<Json<UserAccommodation>, AppError> {
    // Check admin permission
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Forbidden",
        ));
    }

    // Validate request
    req.validate()
        .map_err(|e| AppError::new(StatusCode::BAD_REQUEST, "bad_request", e))?;

    let conn = db::conn(&state.db).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;
    let now = now_ms();

    // Check if user exists
    let user_exists: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM users WHERE user_id = ?1",
            params![user_id],
            |row| {
                let count: i64 = row.get(0)?;
                Ok(count > 0)
            },
        )
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?;

    if !user_exists {
        return Err(AppError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "User not found",
        ));
    }

    // Get existing accommodation or create new
    let existing: Option<UserAccommodation> = conn
        .query_row(
            "SELECT user_id, time_multiplier, extra_breaks, large_font, screen_reader_compat,
                    notes, created_by, created_at_ms, updated_at_ms
             FROM user_accommodations WHERE user_id = ?1",
            params![user_id],
            |row| {
                Ok(UserAccommodation {
                    user_id: row.get(0)?,
                    time_multiplier: row.get(1)?,
                    extra_breaks: row.get::<_, i64>(2)? != 0,
                    large_font: row.get::<_, i64>(3)? != 0,
                    screen_reader_compat: row.get::<_, i64>(4)? != 0,
                    notes: row.get(5)?,
                    created_by: row.get(6)?,
                    created_at_ms: row.get(7)?,
                    updated_at_ms: row.get(8)?,
                })
            },
        )
        .optional()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?;

    let mut accommodation = existing.unwrap_or_else(|| {
        let mut acc = UserAccommodation::default_for_user(user_id);
        acc.created_by = Some(ctx.user_id);
        acc
    });

    // Update fields
    if let Some(tm) = req.time_multiplier {
        accommodation.time_multiplier = tm;
    }
    if let Some(eb) = req.extra_breaks {
        accommodation.extra_breaks = eb;
    }
    if let Some(lf) = req.large_font {
        accommodation.large_font = lf;
    }
    if let Some(src) = req.screen_reader_compat {
        accommodation.screen_reader_compat = src;
    }
    if let Some(notes) = req.notes {
        accommodation.notes = notes;
    }

    accommodation.updated_at_ms = Some(now);

    // Save to database
    conn.execute(
        "INSERT OR REPLACE INTO user_accommodations 
         (user_id, time_multiplier, extra_breaks, large_font, screen_reader_compat,
          notes, created_by, created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            accommodation.user_id,
            accommodation.time_multiplier,
            accommodation.extra_breaks as i64,
            accommodation.large_font as i64,
            accommodation.screen_reader_compat as i64,
            &accommodation.notes,
            accommodation.created_by,
            accommodation.created_at_ms,
            accommodation.updated_at_ms,
        ],
    )
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;

    Ok(Json(accommodation))
}

/// Get accommodation for a user
pub async fn get_accommodation(
    State(state): State<AppState>,
    Path(user_id): Path<i64>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<UserAccommodation>, AppError> {
    // Admin can view any, users can view their own
    if ctx.role != Role::Admin && ctx.user_id != user_id {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Forbidden",
        ));
    }

    let conn = db::conn(&state.db).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;

    let accommodation: Option<UserAccommodation> = conn
        .query_row(
            "SELECT user_id, time_multiplier, extra_breaks, large_font, screen_reader_compat,
                    notes, created_by, created_at_ms, updated_at_ms
             FROM user_accommodations WHERE user_id = ?1",
            params![user_id],
            |row| {
                Ok(UserAccommodation {
                    user_id: row.get(0)?,
                    time_multiplier: row.get(1)?,
                    extra_breaks: row.get::<_, i64>(2)? != 0,
                    large_font: row.get::<_, i64>(3)? != 0,
                    screen_reader_compat: row.get::<_, i64>(4)? != 0,
                    notes: row.get(5)?,
                    created_by: row.get(6)?,
                    created_at_ms: row.get(7)?,
                    updated_at_ms: row.get(8)?,
                })
            },
        )
        .optional()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?;

    match accommodation {
        Some(acc) => Ok(Json(acc)),
        None => Ok(Json(UserAccommodation::default_for_user(user_id))),
    }
}

/// Delete accommodation for a user (admin only)
pub async fn delete_accommodation(
    State(state): State<AppState>,
    Path(user_id): Path<i64>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<serde_json::Value>, AppError> {
    // Check admin permission
    if ctx.role != Role::Admin {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Forbidden",
        ));
    }

    let conn = db::conn(&state.db).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;

    conn.execute(
        "DELETE FROM user_accommodations WHERE user_id = ?1",
        params![user_id],
    )
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;

    Ok(Json(serde_json::json!({ "success": true })))
}

/// Create the accommodations router
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/admin/user/:user_id/accommodation",
            post(create_accommodation),
        )
        .route("/admin/user/:user_id/accommodation", get(get_accommodation))
        .route(
            "/admin/user/:user_id/accommodation",
            delete(delete_accommodation),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_accommodation_validation() {
        let valid = AccommodationRequest {
            time_multiplier: Some(1.5),
            extra_breaks: Some(true),
            large_font: Some(false),
            screen_reader_compat: Some(true),
            notes: Some("Needs 50% extra time".to_string()),
        };
        assert!(valid.validate().is_ok());

        let invalid = AccommodationRequest {
            time_multiplier: Some(3.5), // Too high
            extra_breaks: None,
            large_font: None,
            screen_reader_compat: None,
            notes: None,
        };
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn test_default_accommodation() {
        let acc = UserAccommodation::default_for_user(123);
        assert_eq!(acc.user_id, 123);
        assert_eq!(acc.time_multiplier, 1.0);
        assert!(!acc.extra_breaks);
    }
}
