-- 018_sso_providers.sql - SSO Provider Configuration updates
-- Migration 015 already created sso_providers, so we need to ALTER it

-- Add missing columns if they don't exist
-- Note: SQLite doesn't have ALTER TABLE ADD COLUMN IF NOT EXISTS,
-- so we need to handle this carefully by rebuilding the table

CREATE TABLE IF NOT EXISTS sso_providers_new(
  provider_id TEXT PRIMARY KEY,
  name TEXT NOT NULL DEFAULT '',
  protocol TEXT NOT NULL CHECK(protocol IN ('CAS', 'SAML', 'OIDC', 'LDAP', 'cas', 'saml', 'oidc', 'ldap')),
  enabled INTEGER NOT NULL DEFAULT 1,
  config_json TEXT NOT NULL,
  display_name TEXT NOT NULL,
  button_color TEXT,
  icon_url TEXT,
  priority INTEGER NOT NULL DEFAULT 100,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

-- Migrate existing data
INSERT INTO sso_providers_new(provider_id, name, protocol, enabled, config_json, display_name, created_at_ms, updated_at_ms, button_color, icon_url, priority)
SELECT 
  provider_id, 
  COALESCE(display_name, '') as name,
  protocol, 
  enabled, 
  config_json, 
  display_name,
  created_at_ms, 
  updated_at_ms,
  NULL as button_color,
  NULL as icon_url,
  100 as priority
FROM sso_providers;

DROP TABLE sso_providers;
ALTER TABLE sso_providers_new RENAME TO sso_providers;

CREATE INDEX IF NOT EXISTS idx_sso_providers_enabled ON sso_providers(enabled);
CREATE INDEX IF NOT EXISTS idx_sso_providers_protocol ON sso_providers(protocol);
CREATE INDEX IF NOT EXISTS idx_sso_providers_priority ON sso_providers(priority);
