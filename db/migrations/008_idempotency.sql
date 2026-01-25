-- 0008_idempotency.sql - Idempotency (X-Request-Id) per attempt

CREATE TABLE IF NOT EXISTS idempotency(
  attempt_id TEXT NOT NULL,
  request_id TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  method TEXT NOT NULL,
  path TEXT NOT NULL,
  status INTEGER NOT NULL,
  response_json TEXT NOT NULL,
  PRIMARY KEY (attempt_id, request_id)
);

CREATE INDEX IF NOT EXISTS idempotency_attempt_created
ON idempotency(attempt_id, created_at_ms);
