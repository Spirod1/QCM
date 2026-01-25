-- 0002_attempt_state_machine.sql - tighten attempts invariants
-- Note: This migration is wrapped in a transaction by the migration runner,
-- so we don't use BEGIN/COMMIT. We also can't use PRAGMA foreign_keys inside a transaction.

-- Rebuild attempts to enforce max_progress DEFAULT 0 (instead of -1) and keep schema stable.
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
  FOREIGN KEY(exam_version_id) REFERENCES exam_versions(exam_version_id) ON DELETE RESTRICT,
  FOREIGN KEY(user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);

INSERT INTO attempts_new(
  attempt_id, exam_version_id, user_id, state, created_at_ms, started_at_ms, sealed_at_ms, sealed_reason,
  attempt_seed_b64, writer_token, writer_token_issued_at_ms, last_client_seq, last_server_ack_seq, last_heartbeat_at_ms,
  max_progress, violations, question_order_json, choice_order_json, pack_path, pack_sha256_b64, current_grade_revision,
  answers_commitment_sha256_b64
)
SELECT
  attempt_id, exam_version_id, user_id, state, created_at_ms, started_at_ms, sealed_at_ms, sealed_reason,
  attempt_seed_b64, writer_token, writer_token_issued_at_ms, last_client_seq, last_server_ack_seq, last_heartbeat_at_ms,
  CASE WHEN max_progress < 0 THEN 0 ELSE max_progress END AS max_progress,
  violations, question_order_json, choice_order_json, pack_path, pack_sha256_b64, current_grade_revision,
  answers_commitment_sha256_b64
FROM attempts;

DROP TABLE attempts;
ALTER TABLE attempts_new RENAME TO attempts;

-- Invariant: single non-sealed attempt per (exam_version_id, user_id)
DROP INDEX IF EXISTS ux_active_attempt;
CREATE UNIQUE INDEX IF NOT EXISTS ux_active_attempt ON attempts(exam_version_id, user_id)
WHERE state IN ('PREOPEN','ACTIVE','LOCKDOWN');

-- supporting index
CREATE INDEX IF NOT EXISTS idx_attempts_exam ON attempts(exam_version_id, state);
