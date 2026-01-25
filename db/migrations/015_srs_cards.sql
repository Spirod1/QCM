-- 015_srs_cards.sql - Spaced Repetition System (CDC §14)

-- SRS cards table for tracking individual card reviews
CREATE TABLE IF NOT EXISTS srs_cards (
    card_id TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL,
    deck_id TEXT NOT NULL,
    question_id TEXT NOT NULL,
    ease_factor REAL NOT NULL DEFAULT 2.5,
    interval_days INTEGER NOT NULL DEFAULT 0,
    repetitions INTEGER NOT NULL DEFAULT 0,
    next_review_ms INTEGER NOT NULL,
    last_review_ms INTEGER,
    created_at_ms INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(user_id) ON DELETE CASCADE
);

-- Index for efficient due card queries
CREATE INDEX IF NOT EXISTS idx_srs_due ON srs_cards(user_id, next_review_ms);

-- Index for deck queries
CREATE INDEX IF NOT EXISTS idx_srs_deck ON srs_cards(user_id, deck_id);
