-- 0010_mfa.sql - MFA for admin/grader (TOTP + backup codes)
PRAGMA foreign_keys = ON;

-- Users MFA fields
ALTER TABLE users ADD COLUMN mfa_enabled INTEGER NOT NULL DEFAULT 0;
ALTER TABLE users ADD COLUMN mfa_secret_enc TEXT;
ALTER TABLE users ADD COLUMN mfa_backup_codes_hash TEXT;
ALTER TABLE users ADD COLUMN mfa_enrolled_at_ms INTEGER;
ALTER TABLE users ADD COLUMN mfa_last_used_at_ms INTEGER;

-- Pre-MFA sessions (TTL short; used after password, before OTP/backup verification)
CREATE TABLE IF NOT EXISTS pre_mfa_sessions(
  pre_session_id TEXT PRIMARY KEY,
  user_id INTEGER NOT NULL,
  role TEXT NOT NULL CHECK(role IN ('admin','grader')),
  csrf_token TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  expires_at_ms INTEGER NOT NULL,
  last_seen_ms INTEGER NOT NULL,
  FOREIGN KEY(user_id) REFERENCES users(user_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_pre_mfa_sessions_user_id ON pre_mfa_sessions(user_id);
