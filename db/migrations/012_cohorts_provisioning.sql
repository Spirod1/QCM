-- 0012_cohorts_provisioning.sql - Cohorts + admin provisioning + user disable
PRAGMA foreign_keys = ON;

-- Users disable flag (0=active, 1=disabled)
ALTER TABLE users ADD COLUMN disabled INTEGER NOT NULL DEFAULT 0;

-- Cohorts
CREATE TABLE IF NOT EXISTS cohorts(
  cohort_id TEXT PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  created_at_ms INTEGER NOT NULL,
  created_by_user_id INTEGER NOT NULL,
  FOREIGN KEY(created_by_user_id) REFERENCES users(user_id)
);

CREATE TABLE IF NOT EXISTS cohort_members(
  cohort_id TEXT NOT NULL,
  user_id INTEGER NOT NULL,
  added_at_ms INTEGER NOT NULL,
  PRIMARY KEY(cohort_id, user_id),
  FOREIGN KEY(cohort_id) REFERENCES cohorts(cohort_id),
  FOREIGN KEY(user_id) REFERENCES users(user_id)
);

CREATE INDEX IF NOT EXISTS idx_cohort_members_user_id ON cohort_members(user_id);
CREATE INDEX IF NOT EXISTS idx_cohort_members_cohort_id ON cohort_members(cohort_id);
