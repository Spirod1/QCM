//! Spaced Repetition System (SRS) Module (CDC §14)
//!
//! Implements the SM-2 algorithm for spaced repetition learning.
//! Based on SuperMemo 2 (SM-2) by Piotr Wozniak.

use crate::db;
use crate::error::AppError;
use crate::models::AuthContext;
use crate::state::AppState;
use crate::util::now_ms;
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// SRS card representing a learning item
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SrsCard {
    pub card_id: String,
    pub user_id: i64,
    pub deck_id: String,
    pub question_id: String,
    pub ease_factor: f64,
    pub interval_days: i64,
    pub repetitions: i32,
    pub next_review_ms: i64,
    pub last_review_ms: Option<i64>,
    pub created_at_ms: i64,
}

/// Review quality ratings (SM-2 algorithm)
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[repr(u8)]
pub enum ReviewQuality {
    Again = 0, // Complete failure - restart
    Hard = 1,  // Difficult recall
    Good = 2,  // Correct with effort
    Easy = 3,  // Perfect recall
}

impl ReviewQuality {
    fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(ReviewQuality::Again),
            1 => Some(ReviewQuality::Hard),
            2 => Some(ReviewQuality::Good),
            3 => Some(ReviewQuality::Easy),
            _ => None,
        }
    }

    fn to_u8(self) -> u8 {
        self as u8
    }
}

impl SrsCard {
    /// Review a card and update its scheduling parameters (SM-2 algorithm)
    ///
    /// Returns the next review timestamp in milliseconds
    pub fn review(&mut self, quality: ReviewQuality) -> i64 {
        let now = now_ms();
        self.last_review_ms = Some(now);

        match quality {
            ReviewQuality::Again => {
                // Reset the card
                self.repetitions = 0;
                self.interval_days = 0;
                // Review again in 1 minute for immediate retry
                self.next_review_ms = now + 60_000;
            }
            ReviewQuality::Hard | ReviewQuality::Good | ReviewQuality::Easy => {
                // Successful review
                self.repetitions += 1;

                // Update ease factor
                let q = quality.to_u8() as f64;
                self.ease_factor =
                    (self.ease_factor + (0.1 - (3.0 - q) * (0.08 + (3.0 - q) * 0.02))).max(1.3); // Minimum ease factor

                // Calculate new interval
                self.interval_days =
                    Self::calculate_interval(self.ease_factor, self.repetitions, quality);

                // Set next review time
                let interval_ms = self.interval_days * 24 * 60 * 60 * 1000;
                self.next_review_ms = now + interval_ms;
            }
        }

        self.next_review_ms
    }

    /// Calculate the next interval in days based on SM-2 algorithm
    pub fn calculate_interval(ease: f64, reps: i32, quality: ReviewQuality) -> i64 {
        match reps {
            1 => match quality {
                ReviewQuality::Hard => 1,
                ReviewQuality::Good => 1,
                ReviewQuality::Easy => 4,
                ReviewQuality::Again => 0,
            },
            2 => match quality {
                ReviewQuality::Hard => 3,
                ReviewQuality::Good => 6,
                ReviewQuality::Easy => 10,
                ReviewQuality::Again => 0,
            },
            _ => {
                // For repetitions >= 3, use the ease factor
                let prev_interval = Self::calculate_interval(ease, reps - 1, ReviewQuality::Good);
                let new_interval = (prev_interval as f64 * ease).round() as i64;

                // Adjust based on quality
                match quality {
                    ReviewQuality::Hard => (new_interval as f64 * 0.8).round() as i64,
                    ReviewQuality::Good => new_interval,
                    ReviewQuality::Easy => (new_interval as f64 * 1.3).round() as i64,
                    ReviewQuality::Again => 0,
                }
            }
        }
    }

    /// Create a new SRS card
    pub fn new(user_id: i64, deck_id: String, question_id: String) -> Self {
        let now = now_ms();
        Self {
            card_id: Uuid::new_v4().to_string(),
            user_id,
            deck_id,
            question_id,
            ease_factor: 2.5,
            interval_days: 0,
            repetitions: 0,
            next_review_ms: now, // Due immediately
            last_review_ms: None,
            created_at_ms: now,
        }
    }
}

/// Request body for reviewing a card
#[derive(Debug, Deserialize)]
pub struct ReviewRequest {
    pub question_id: String,
    pub quality: u8, // 0-3
}

/// Response for review
#[derive(Debug, Serialize)]
pub struct ReviewResponse {
    pub card_id: String,
    pub next_review_ms: i64,
    pub interval_days: i64,
}

/// SRS statistics for a user
#[derive(Debug, Serialize)]
pub struct SrsStats {
    pub total_cards: i64,
    pub due_today: i64,
    pub new_cards: i64,
    pub learning_cards: i64,
    pub mature_cards: i64,
    pub avg_ease: f64,
}

// ===== Handlers =====

/// Review a card in a deck
pub async fn review_card(
    State(state): State<AppState>,
    Path(deck_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
    Json(req): Json<ReviewRequest>,
) -> Result<Json<ReviewResponse>, AppError> {
    let quality = ReviewQuality::from_u8(req.quality).ok_or_else(|| {
        AppError::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "Invalid quality value".to_string(),
        )
    })?;

    let conn = db::conn(&state.db).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;

    // Get or create card
    let mut card = {
        let card_id = format!("{}-{}-{}", ctx.user_id, deck_id, req.question_id);

        let card_opt: Option<SrsCard> = conn
            .query_row(
                "SELECT card_id, user_id, deck_id, question_id, ease_factor, interval_days, 
                        repetitions, next_review_ms, last_review_ms, created_at_ms 
                 FROM srs_cards WHERE card_id = ?1",
                params![&card_id],
                |row| {
                    Ok(SrsCard {
                        card_id: row.get(0)?,
                        user_id: row.get(1)?,
                        deck_id: row.get(2)?,
                        question_id: row.get(3)?,
                        ease_factor: row.get(4)?,
                        interval_days: row.get(5)?,
                        repetitions: row.get(6)?,
                        next_review_ms: row.get(7)?,
                        last_review_ms: row.get(8)?,
                        created_at_ms: row.get(9)?,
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

        card_opt.unwrap_or_else(|| {
            let mut new_card = SrsCard::new(ctx.user_id, deck_id.clone(), req.question_id.clone());
            new_card.card_id = card_id;
            new_card
        })
    };

    // Perform review
    let next_review = card.review(quality);

    // Save to database
    conn.execute(
        "INSERT OR REPLACE INTO srs_cards 
         (card_id, user_id, deck_id, question_id, ease_factor, interval_days, 
          repetitions, next_review_ms, last_review_ms, created_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            &card.card_id,
            card.user_id,
            &card.deck_id,
            &card.question_id,
            card.ease_factor,
            card.interval_days,
            card.repetitions,
            card.next_review_ms,
            card.last_review_ms,
            card.created_at_ms,
        ],
    )
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;

    Ok(Json(ReviewResponse {
        card_id: card.card_id,
        next_review_ms: next_review,
        interval_days: card.interval_days,
    }))
}

/// Get due cards for a deck
pub async fn get_due_cards(
    State(state): State<AppState>,
    Path(deck_id): Path<String>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<Vec<SrsCard>>, AppError> {
    let conn = db::conn(&state.db).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;
    let now = now_ms();

    let mut stmt = conn
        .prepare(
            "SELECT card_id, user_id, deck_id, question_id, ease_factor, interval_days,
                    repetitions, next_review_ms, last_review_ms, created_at_ms
             FROM srs_cards 
             WHERE user_id = ?1 AND deck_id = ?2 AND next_review_ms <= ?3
             ORDER BY next_review_ms ASC",
        )
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?;

    let cards = stmt
        .query_map(params![ctx.user_id, &deck_id, now], |row| {
            Ok(SrsCard {
                card_id: row.get(0)?,
                user_id: row.get(1)?,
                deck_id: row.get(2)?,
                question_id: row.get(3)?,
                ease_factor: row.get(4)?,
                interval_days: row.get(5)?,
                repetitions: row.get(6)?,
                next_review_ms: row.get(7)?,
                last_review_ms: row.get(8)?,
                created_at_ms: row.get(9)?,
            })
        })
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?;

    Ok(Json(cards))
}

/// Get SRS statistics for the user
pub async fn get_user_stats(
    State(state): State<AppState>,
    Extension(ctx): Extension<AuthContext>,
) -> Result<Json<SrsStats>, AppError> {
    let conn = db::conn(&state.db).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;
    let now = now_ms();

    let total_cards: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM srs_cards WHERE user_id = ?1",
            params![ctx.user_id],
            |row| row.get(0),
        )
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?;

    let due_today: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM srs_cards WHERE user_id = ?1 AND next_review_ms <= ?2",
            params![ctx.user_id, now],
            |row| row.get(0),
        )
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?;

    let new_cards: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM srs_cards WHERE user_id = ?1 AND repetitions = 0",
            params![ctx.user_id],
            |row| row.get(0),
        )
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?;

    let learning_cards: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM srs_cards WHERE user_id = ?1 AND repetitions > 0 AND interval_days < 21",
            params![ctx.user_id],
            |row| row.get(0),
        )
        .map_err(|e| AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal_error", e.to_string()))?;

    let mature_cards: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM srs_cards WHERE user_id = ?1 AND interval_days >= 21",
            params![ctx.user_id],
            |row| row.get(0),
        )
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                e.to_string(),
            )
        })?;

    let avg_ease: f64 = conn
        .query_row(
            "SELECT AVG(ease_factor) FROM srs_cards WHERE user_id = ?1",
            params![ctx.user_id],
            |row| row.get(0),
        )
        .unwrap_or(2.5);

    Ok(Json(SrsStats {
        total_cards,
        due_today,
        new_cards,
        learning_cards,
        mature_cards,
        avg_ease,
    }))
}

/// Create the SRS router
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/training/deck/:deck_id/review", post(review_card))
        .route("/training/deck/:deck_id/due", get(get_due_cards))
        .route("/training/user/stats", get(get_user_stats))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sm2_intervals() {
        // First review - Good
        let interval = SrsCard::calculate_interval(2.5, 1, ReviewQuality::Good);
        assert_eq!(interval, 1);

        // Second review - Good
        let interval = SrsCard::calculate_interval(2.5, 2, ReviewQuality::Good);
        assert_eq!(interval, 6);

        // Third review - Good
        let interval = SrsCard::calculate_interval(2.5, 3, ReviewQuality::Good);
        assert_eq!(interval, 15); // 6 * 2.5

        // Easy should give longer intervals
        let easy_interval = SrsCard::calculate_interval(2.5, 1, ReviewQuality::Easy);
        assert_eq!(easy_interval, 4);
    }

    #[test]
    fn test_card_review() {
        let mut card = SrsCard::new(1, "deck1".to_string(), "q1".to_string());

        // First review - Good
        card.review(ReviewQuality::Good);
        assert_eq!(card.repetitions, 1);
        assert_eq!(card.interval_days, 1);

        // Second review - Good
        card.review(ReviewQuality::Good);
        assert_eq!(card.repetitions, 2);
        assert_eq!(card.interval_days, 6);

        // Failed review - resets
        card.review(ReviewQuality::Again);
        assert_eq!(card.repetitions, 0);
        assert_eq!(card.interval_days, 0);
    }

    #[test]
    fn test_ease_factor_bounds() {
        let mut card = SrsCard::new(1, "deck1".to_string(), "q1".to_string());

        // Repeatedly mark as hard to decrease ease factor
        for _ in 0..10 {
            card.review(ReviewQuality::Hard);
        }

        // Ease factor should not go below 1.3
        assert!(card.ease_factor >= 1.3);
    }
}
