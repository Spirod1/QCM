-- 015_sso_providers.sql - SSO Provider Configuration
PRAGMA foreign_keys = ON;

-- SSO Provider configuration table
CREATE TABLE IF NOT EXISTS sso_providers(
  provider_id TEXT PRIMARY KEY,
  display_name TEXT NOT NULL,
  logo_url TEXT,
  protocol TEXT NOT NULL CHECK(protocol IN ('saml2','cas','oidc','ldap')),
  enabled INTEGER NOT NULL DEFAULT 1,
  
  -- Protocol-specific configuration stored as JSON
  config_json TEXT NOT NULL,
  
  -- User provisioning settings
  auto_create_users INTEGER NOT NULL DEFAULT 0,
  default_role TEXT NOT NULL DEFAULT 'student' CHECK(default_role IN ('admin','grader','student')),
  attribute_mapping_json TEXT NOT NULL,
  
  -- Audit fields
  created_at_ms INTEGER NOT NULL,
  created_by_user_id INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL,
  updated_by_user_id INTEGER NOT NULL,
  
  FOREIGN KEY(created_by_user_id) REFERENCES users(user_id) ON DELETE RESTRICT,
  FOREIGN KEY(updated_by_user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);

CREATE INDEX IF NOT EXISTS idx_sso_providers_enabled ON sso_providers(enabled) WHERE enabled = 1;
