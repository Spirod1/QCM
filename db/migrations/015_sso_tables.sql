-- SSO Provider configurations
CREATE TABLE IF NOT EXISTS sso_providers (
    provider_id TEXT PRIMARY KEY,
    protocol TEXT NOT NULL CHECK(protocol IN ('saml', 'oidc', 'ldap', 'cas')),
    display_name TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    config_json TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

-- SSO user mappings (link SSO identities to local users)
-- This extends the users table with SSO-specific columns
-- Note: The users table already exists, we're adding columns via ALTER
ALTER TABLE users ADD COLUMN sso_provider_id TEXT;
ALTER TABLE users ADD COLUMN sso_external_id TEXT;

CREATE INDEX IF NOT EXISTS idx_users_sso_lookup 
    ON users(sso_provider_id, sso_external_id);
