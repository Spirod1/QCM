-- 013_exam_runs_and_qnav.sql
-- Adds exam run sessions (run_id) and question navigation events (attempt_qnav) for per-question timing analytics.

CREATE TABLE exam_runs(
  run_id TEXT PRIMARY KEY,
  exam_version_id TEXT NOT NULL,
  started_at_ms INTEGER NOT NULL,
  closed_at_ms INTEGER,
  started_by_user_id INTEGER NOT NULL,
  FOREIGN KEY(exam_version_id) REFERENCES exam_versions(exam_version_id) ON DELETE CASCADE,
  FOREIGN KEY(started_by_user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);
CREATE INDEX idx_exam_runs_ev ON exam_runs(exam_version_id, started_at_ms);

ALTER TABLE attempts ADD COLUMN run_id TEXT;
CREATE INDEX idx_attempts_run ON attempts(exam_version_id, run_id, state);

ALTER TABLE attempts ADD COLUMN last_visible_idx INTEGER NOT NULL DEFAULT 0;
ALTER TABLE attempts ADD COLUMN last_visible_change_ms INTEGER;

CREATE TABLE attempt_qnav(
  attempt_id TEXT NOT NULL,
  seq INTEGER NOT NULL,
  ts_ms INTEGER NOT NULL,
  from_idx INTEGER NOT NULL,
  to_idx INTEGER NOT NULL,
  PRIMARY KEY(attempt_id, seq),
  FOREIGN KEY(attempt_id) REFERENCES attempts(attempt_id) ON DELETE CASCADE
);
CREATE INDEX idx_attempt_qnav_attempt ON attempt_qnav(attempt_id, ts_ms);
