-- 018_sso_providers.sql - SSO Provider Configuration

CREATE TABLE IF NOT EXISTS sso_providers(
  provider_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  protocol TEXT NOT NULL CHECK(protocol IN ('CAS', 'SAML', 'OIDC', 'LDAP')),
  enabled INTEGER NOT NULL DEFAULT 1,
  config_json TEXT NOT NULL,
  display_name TEXT NOT NULL,
  button_color TEXT,
  icon_url TEXT,
  priority INTEGER NOT NULL DEFAULT 100,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sso_providers_enabled ON sso_providers(enabled);
CREATE INDEX IF NOT EXISTS idx_sso_providers_protocol ON sso_providers(protocol);
CREATE INDEX IF NOT EXISTS idx_sso_providers_priority ON sso_providers(priority);
