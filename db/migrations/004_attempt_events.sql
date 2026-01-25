-- 0004_attempt_events.sql - anti-cheat events (seq + meta)
PRAGMA foreign_keys = OFF;
BEGIN;

ALTER TABLE attempt_events RENAME TO attempt_events_old;

CREATE TABLE IF NOT EXISTS attempt_events(
  attempt_id TEXT NOT NULL,
  seq INTEGER NOT NULL,
  ts_ms INTEGER NOT NULL,
  type TEXT NOT NULL,
  meta_json TEXT NOT NULL,
  PRIMARY KEY (attempt_id, seq),
  FOREIGN KEY(attempt_id) REFERENCES attempts(attempt_id) ON DELETE CASCADE
);

-- v1 data (event_id/kind/payload_json) is intentionally not migrated (non-critical telemetry).
DROP TABLE attempt_events_old;

CREATE INDEX IF NOT EXISTS idx_attempt_events_attempt ON attempt_events(attempt_id);

COMMIT;
PRAGMA foreign_keys = ON;
