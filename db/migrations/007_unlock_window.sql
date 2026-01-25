-- 0007_unlock_window.sql - Sliding window N enforcement (CDC)
-- Adds server-side source-of-truth fields to attempts.

ALTER TABLE attempts ADD COLUMN max_progress_idx INTEGER NOT NULL DEFAULT 0;
ALTER TABLE attempts ADD COLUMN current_idx INTEGER NOT NULL DEFAULT 0;
ALTER TABLE attempts ADD COLUMN window_n INTEGER NOT NULL DEFAULT 6;
ALTER TABLE attempts ADD COLUMN unlocked_from_idx INTEGER NOT NULL DEFAULT 0;
ALTER TABLE attempts ADD COLUMN unlocked_to_idx INTEGER NOT NULL DEFAULT 0;

-- Backfill from legacy max_progress if present (kept for compatibility).
UPDATE attempts
SET max_progress_idx = CASE WHEN max_progress >= 0 THEN max_progress ELSE 0 END,
    current_idx = CASE WHEN max_progress >= 0 THEN max_progress ELSE 0 END,
    unlocked_to_idx = CASE WHEN max_progress >= 0 THEN max_progress ELSE 0 END,
    unlocked_from_idx = CASE
        WHEN (CASE WHEN max_progress >= 0 THEN max_progress ELSE 0 END) - (window_n - 1) > 0
        THEN (CASE WHEN max_progress >= 0 THEN max_progress ELSE 0 END) - (window_n - 1)
        ELSE 0
    END;
