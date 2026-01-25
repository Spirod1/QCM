-- 019_sso_user_mapping.sql - External Identity Mapping

CREATE TABLE IF NOT EXISTS sso_user_mapping(
  mapping_id INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id INTEGER NOT NULL,
  provider_id TEXT NOT NULL,
  external_id TEXT NOT NULL,
  external_username TEXT,
  external_email TEXT,
  attributes_json TEXT,
  created_at_ms INTEGER NOT NULL,
  last_login_ms INTEGER NOT NULL,
  FOREIGN KEY(user_id) REFERENCES users(user_id) ON DELETE CASCADE,
  FOREIGN KEY(provider_id) REFERENCES sso_providers(provider_id) ON DELETE CASCADE,
  UNIQUE(provider_id, external_id)
);

CREATE INDEX IF NOT EXISTS idx_sso_user_mapping_user_id ON sso_user_mapping(user_id);
CREATE INDEX IF NOT EXISTS idx_sso_user_mapping_provider ON sso_user_mapping(provider_id);
CREATE INDEX IF NOT EXISTS idx_sso_user_mapping_external_id ON sso_user_mapping(external_id);
