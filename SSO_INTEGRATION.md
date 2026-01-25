# SSO Integration Instructions

The SSO implementation has been completed with support for:
- SAML 2.0
- OpenID Connect (OIDC)
- LDAP

## Frontend Integration

To integrate SSO into the login page:

1. Add an empty `<div id="sso-buttons"></div>` element after the login form in app.js renderLoginCard function
2. The SSO JavaScript will automatically populate this div with provider buttons when loaded
3. CSS is already included in index.html

Example modification for app.js:
```javascript
function renderLoginCard(){
  const card = el("div", {class:"card"});
  card.appendChild(el("h3", {text:"Connexion"}));
  
  // ... existing form code ...
  
  // Add SSO container after the form
  const ssoContainer = el("div", {id:"sso-buttons"});
  card.appendChild(ssoContainer);
  
  return card;
}
```

## Configuration

Add SSO providers to the database:

```sql
-- Example SAML provider
INSERT INTO sso_providers (provider_id, protocol, display_name, enabled, config_json, created_at_ms, updated_at_ms)
VALUES ('univ_saml', 'saml', 'Université (SAML)', 1, 
  '{"idp_entity_id":"https://idp.univ.fr","idp_sso_url":"https://idp.univ.fr/saml/sso",...}',
  CAST(strftime('%s', 'now') * 1000 AS INTEGER),
  CAST(strftime('%s', 'now') * 1000 AS INTEGER));

-- Example OIDC provider
INSERT INTO sso_providers (provider_id, protocol, display_name, enabled, config_json, created_at_ms, updated_at_ms)
VALUES ('azure_oidc', 'oidc', 'Microsoft Azure', 1,
  '{"issuer":"https://login.microsoftonline.com/...","client_id":"...","client_secret":"...",...}',
  CAST(strftime('%s', 'now') * 1000 AS INTEGER),
  CAST(strftime('%s', 'now') * 1000 AS INTEGER));

-- Example LDAP provider
INSERT INTO sso_providers (provider_id, protocol, display_name, enabled, config_json, created_at_ms, updated_at_ms)
VALUES ('ldap_main', 'ldap', 'LDAP Institutionnel', 1,
  '{"server_url":"ldaps://ldap.univ.fr:636","base_dn":"ou=people,dc=univ,dc=fr",...}',
  CAST(strftime('%s', 'now') * 1000 AS INTEGER),
  CAST(strftime('%s', 'now') * 1000 AS INTEGER));
```

## Endpoints

- `GET /sso/providers` - List enabled SSO providers
- `GET /sso/saml/:provider_id/login` - Initiate SAML SSO
- `POST /sso/saml/:provider_id/acs` - SAML Assertion Consumer Service
- `GET /sso/saml/:provider_id/metadata` - SP metadata for IdP configuration
- `GET /sso/oidc/:provider_id/login` - Initiate OIDC flow
- `GET /sso/oidc/:provider_id/callback` - OIDC callback
- `POST /sso/ldap/:provider_id/auth` - LDAP authentication

## Security Notes

- SAML signature validation is simplified for demonstration (production should use proper XML signature verification)
- OIDC JWT validation currently bypasses signature check (production must validate with JWKS)
- LDAP STARTTLS is commented out (ensure using ldaps:// or proper TLS setup)
- Auto-provisioning creates users automatically - ensure proper security review
- All SSO events are logged in the audit table
