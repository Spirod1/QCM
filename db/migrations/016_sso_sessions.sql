-- 016_sso_sessions.sql - SSO Session Tracking and Audit
PRAGMA foreign_keys = ON;

-- SSO login attempts and audit log
CREATE TABLE IF NOT EXISTS sso_login_audit(
  audit_id TEXT PRIMARY KEY,
  provider_id TEXT NOT NULL,
  ts_ms INTEGER NOT NULL,
  success INTEGER NOT NULL,
  user_id INTEGER,
  username TEXT,
  external_user_id TEXT,
  external_attributes_json TEXT,
  error_message TEXT,
  ip_address TEXT,
  user_agent TEXT,
  
  FOREIGN KEY(provider_id) REFERENCES sso_providers(provider_id) ON DELETE RESTRICT,
  FOREIGN KEY(user_id) REFERENCES users(user_id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_sso_login_audit_ts ON sso_login_audit(ts_ms);
CREATE INDEX IF NOT EXISTS idx_sso_login_audit_provider ON sso_login_audit(provider_id, ts_ms);
CREATE INDEX IF NOT EXISTS idx_sso_login_audit_user ON sso_login_audit(user_id, ts_ms);

-- External user ID mapping (for SSO user provisioning)
CREATE TABLE IF NOT EXISTS sso_user_mapping(
  user_id INTEGER NOT NULL,
  provider_id TEXT NOT NULL,
  external_user_id TEXT NOT NULL,
  external_attributes_json TEXT,
  first_login_ms INTEGER NOT NULL,
  last_login_ms INTEGER NOT NULL,
  
  PRIMARY KEY (user_id, provider_id),
  FOREIGN KEY(user_id) REFERENCES users(user_id) ON DELETE CASCADE,
  FOREIGN KEY(provider_id) REFERENCES sso_providers(provider_id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX IF NOT EXISTS ux_sso_external_user ON sso_user_mapping(provider_id, external_user_id);
