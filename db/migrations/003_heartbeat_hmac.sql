-- 0003_heartbeat_hmac.sql - heartbeat secret + last_seen_ms
BEGIN;

ALTER TABLE attempts ADD COLUMN heartbeat_secret_b64 TEXT;
ALTER TABLE attempts ADD COLUMN last_seen_ms INTEGER;

-- Backfill from previous heartbeat field when present.
UPDATE attempts
  SET last_seen_ms = COALESCE(last_seen_ms, last_heartbeat_at_ms);

COMMIT;
