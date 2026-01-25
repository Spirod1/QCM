-- 020_sso_login_audit.sql - SSO Login Audit Trail

CREATE TABLE IF NOT EXISTS sso_login_audit(
  audit_id INTEGER PRIMARY KEY AUTOINCREMENT,
  provider_id TEXT NOT NULL,
  external_id TEXT,
  user_id INTEGER,
  success INTEGER NOT NULL,
  failure_reason TEXT,
  ip_address TEXT,
  user_agent TEXT,
  created_at_ms INTEGER NOT NULL,
  FOREIGN KEY(provider_id) REFERENCES sso_providers(provider_id) ON DELETE CASCADE,
  FOREIGN KEY(user_id) REFERENCES users(user_id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_sso_login_audit_provider ON sso_login_audit(provider_id);
CREATE INDEX IF NOT EXISTS idx_sso_login_audit_user ON sso_login_audit(user_id);
CREATE INDEX IF NOT EXISTS idx_sso_login_audit_created ON sso_login_audit(created_at_ms);
CREATE INDEX IF NOT EXISTS idx_sso_login_audit_success ON sso_login_audit(success);
