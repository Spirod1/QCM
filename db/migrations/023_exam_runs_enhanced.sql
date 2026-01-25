-- 023_exam_runs_enhanced.sql
-- Extends exam_runs table with scheduling, lifecycle management, and cohort support

PRAGMA foreign_keys = ON;

-- Add cohort_id column
ALTER TABLE exam_runs ADD COLUMN cohort_id TEXT;

-- Add title and description
ALTER TABLE exam_runs ADD COLUMN title TEXT;
ALTER TABLE exam_runs ADD COLUMN description TEXT;

-- Add scheduling fields
ALTER TABLE exam_runs ADD COLUMN scheduled_start_ms INTEGER;
ALTER TABLE exam_runs ADD COLUMN scheduled_end_ms INTEGER;
ALTER TABLE exam_runs ADD COLUMN duration_override_ms INTEGER;

-- Add status and lifecycle timestamps
ALTER TABLE exam_runs ADD COLUMN status TEXT NOT NULL DEFAULT 'scheduled' 
    CHECK(status IN ('scheduled', 'open', 'closed', 'cancelled'));
ALTER TABLE exam_runs ADD COLUMN opened_at_ms INTEGER;

-- Add settings fields
ALTER TABLE exam_runs ADD COLUMN allow_late_start INTEGER NOT NULL DEFAULT 1;
ALTER TABLE exam_runs ADD COLUMN late_start_grace_ms INTEGER NOT NULL DEFAULT 900000;
ALTER TABLE exam_runs ADD COLUMN auto_open INTEGER NOT NULL DEFAULT 1;
ALTER TABLE exam_runs ADD COLUMN auto_close INTEGER NOT NULL DEFAULT 1;

-- Add metadata
ALTER TABLE exam_runs ADD COLUMN created_by INTEGER;
ALTER TABLE exam_runs ADD COLUMN created_at_ms INTEGER;
ALTER TABLE exam_runs ADD COLUMN updated_at_ms INTEGER;

-- Rename started_by_user_id to created_by for consistency (SQLite doesn't support RENAME COLUMN in old versions)
-- We'll handle this by keeping both columns and migrating data
UPDATE exam_runs SET created_by = started_by_user_id WHERE created_by IS NULL;
UPDATE exam_runs SET created_at_ms = started_at_ms WHERE created_at_ms IS NULL;
UPDATE exam_runs SET updated_at_ms = started_at_ms WHERE updated_at_ms IS NULL;
UPDATE exam_runs SET title = 'Legacy Run' WHERE title IS NULL;
UPDATE exam_runs SET scheduled_start_ms = started_at_ms WHERE scheduled_start_ms IS NULL;
UPDATE exam_runs SET scheduled_end_ms = COALESCE(closed_at_ms, started_at_ms + 3600000) WHERE scheduled_end_ms IS NULL;
UPDATE exam_runs SET opened_at_ms = started_at_ms WHERE opened_at_ms IS NULL;
UPDATE exam_runs SET status = CASE 
    WHEN closed_at_ms IS NOT NULL THEN 'closed'
    ELSE 'open'
END WHERE status = 'scheduled';

-- Create indexes for new queries
CREATE INDEX IF NOT EXISTS idx_runs_cohort ON exam_runs(cohort_id);
CREATE INDEX IF NOT EXISTS idx_runs_status ON exam_runs(status);
CREATE INDEX IF NOT EXISTS idx_runs_schedule ON exam_runs(scheduled_start_ms, scheduled_end_ms);

-- Add foreign key for cohort_id (can't add FK to existing column in SQLite, so this is for documentation)
-- FOREIGN KEY (cohort_id) REFERENCES cohorts(cohort_id)
