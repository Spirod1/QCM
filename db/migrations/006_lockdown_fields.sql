-- 0006_lockdown_fields.sql - server-authoritative liveness lockdown fields
PRAGMA foreign_keys = OFF;
BEGIN;

-- Rebuild attempts to:
-- - enforce last_seen_ms NOT NULL DEFAULT 0 (previously nullable)
-- - add offline_budget_ms, lockdown_reason, lockdown_at_ms
CREATE TABLE IF NOT EXISTS attempts_new(
  attempt_id TEXT PRIMARY KEY,
  exam_version_id TEXT NOT NULL,
  user_id INTEGER NOT NULL,
  state TEXT NOT NULL CHECK(state IN ('PREOPEN','ACTIVE','LOCKDOWN','SEALED','AUTO_SEALED')),
  created_at_ms INTEGER NOT NULL,
  started_at_ms INTEGER,
  sealed_at_ms INTEGER,
  sealed_reason TEXT,
  attempt_seed_b64 TEXT NOT NULL,
  writer_token TEXT,
  writer_token_issued_at_ms INTEGER,
  last_client_seq INTEGER NOT NULL DEFAULT 0,
  last_server_ack_seq INTEGER NOT NULL DEFAULT 0,
  last_heartbeat_at_ms INTEGER,
  max_progress INTEGER NOT NULL DEFAULT 0,
  violations INTEGER NOT NULL DEFAULT 0,
  question_order_json TEXT NOT NULL,
  choice_order_json TEXT NOT NULL,
  pack_path TEXT,
  pack_sha256_b64 TEXT,
  current_grade_revision INTEGER NOT NULL DEFAULT 0,
  answers_commitment_sha256_b64 TEXT,
  heartbeat_secret_b64 TEXT,

  -- liveness
  last_seen_ms INTEGER NOT NULL DEFAULT 0,
  offline_budget_ms INTEGER NOT NULL DEFAULT 0,
  lockdown_reason TEXT,
  lockdown_at_ms INTEGER,

  FOREIGN KEY(exam_version_id) REFERENCES exam_versions(exam_version_id) ON DELETE RESTRICT,
  FOREIGN KEY(user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);

INSERT INTO attempts_new(
  attempt_id, exam_version_id, user_id, state, created_at_ms, started_at_ms, sealed_at_ms, sealed_reason,
  attempt_seed_b64, writer_token, writer_token_issued_at_ms,
  last_client_seq, last_server_ack_seq, last_heartbeat_at_ms, max_progress, violations,
  question_order_json, choice_order_json, pack_path, pack_sha256_b64, current_grade_revision, answers_commitment_sha256_b64,
  heartbeat_secret_b64,
  last_seen_ms, offline_budget_ms, lockdown_reason, lockdown_at_ms
)
SELECT
  attempt_id, exam_version_id, user_id, state, created_at_ms, started_at_ms, sealed_at_ms, sealed_reason,
  attempt_seed_b64, writer_token, writer_token_issued_at_ms,
  last_client_seq, last_server_ack_seq, last_heartbeat_at_ms, max_progress, violations,
  question_order_json, choice_order_json, pack_path, pack_sha256_b64, current_grade_revision, answers_commitment_sha256_b64,
  heartbeat_secret_b64,
  COALESCE(last_seen_ms, 0) AS last_seen_ms,
  0 AS offline_budget_ms,
  NULL AS lockdown_reason,
  NULL AS lockdown_at_ms
FROM attempts;

DROP TABLE attempts;
ALTER TABLE attempts_new RENAME TO attempts;

-- Recreate invariants / indexes from earlier migrations.
DROP INDEX IF EXISTS ux_active_attempt;
CREATE UNIQUE INDEX IF NOT EXISTS ux_active_attempt ON attempts(exam_version_id, user_id)
WHERE state IN ('PREOPEN','ACTIVE','LOCKDOWN');

CREATE INDEX IF NOT EXISTS idx_attempts_exam ON attempts(exam_version_id, state);

COMMIT;
PRAGMA foreign_keys = ON;
