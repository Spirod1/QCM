-- 016_user_accommodations.sql - User Accommodations (CDC §28)

-- User accommodations table for accessibility and special needs
CREATE TABLE IF NOT EXISTS user_accommodations (
    user_id INTEGER PRIMARY KEY,
    time_multiplier REAL NOT NULL DEFAULT 1.0,
    extra_breaks INTEGER NOT NULL DEFAULT 0,
    large_font INTEGER NOT NULL DEFAULT 0,
    screen_reader_compat INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
    created_by INTEGER,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER,
    FOREIGN KEY (user_id) REFERENCES users(user_id) ON DELETE CASCADE,
    FOREIGN KEY (created_by) REFERENCES users(user_id) ON DELETE SET NULL
);
