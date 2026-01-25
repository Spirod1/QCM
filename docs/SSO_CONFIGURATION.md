# SSO Configuration Guide

This guide explains how to configure SSO (Single Sign-On) providers for the QCM platform. The platform supports four SSO protocols: CAS, SAML 2.0, OpenID Connect (OIDC), and LDAP.

## Table of Contents

- [Overview](#overview)
- [CAS Configuration](#cas-configuration)
- [SAML 2.0 Configuration](#saml-20-configuration)
- [OpenID Connect (OIDC) Configuration](#openid-connect-oidc-configuration)
- [LDAP Configuration](#ldap-configuration)
- [Grade Export and Synchronization](#grade-export-and-synchronization)
- [API Endpoints](#api-endpoints)

## Overview

The SSO system allows universities to:
- Integrate their existing authentication systems
- Auto-provision user accounts from external identities
- Maintain audit trails of login attempts
- Export grades in multiple formats and scales

## CAS Configuration

Central Authentication Service (CAS) is widely used in French universities.

### Supported Versions
- CAS 1.0
- CAS 2.0
- CAS 3.0 (with attribute extraction)

### Configuration Example

```json
{
  "name": "University CAS",
  "protocol": "CAS",
  "display_name": "University Login",
  "button_color": "#003366",
  "priority": 10,
  "config": {
    "type": "CAS",
    "server_url": "https://cas.university.edu",
    "version": "3.0",
    "service_url": "https://qcm.university.edu/sso/cas/callback",
    "validate_cert": true
  }
}
```

### Configuration Parameters

- `server_url`: Base URL of your CAS server
- `version`: CAS protocol version ("1.0", "2.0", or "3.0")
- `service_url`: Callback URL for your QCM instance
- `validate_cert`: Whether to validate SSL certificates (recommended: true)

### Login Flow

1. User clicks "University Login" button
2. User is redirected to CAS server
3. After authentication, CAS redirects back with a ticket
4. QCM validates the ticket with CAS server
5. User is logged in or auto-provisioned

## SAML 2.0 Configuration

SAML 2.0 is the most common SSO protocol, used by 80% of French universities.

### Configuration Example

```json
{
  "name": "University SAML",
  "protocol": "SAML",
  "display_name": "University SSO",
  "button_color": "#006400",
  "priority": 5,
  "config": {
    "type": "SAML",
    "idp_entity_id": "https://idp.university.edu",
    "idp_sso_url": "https://idp.university.edu/saml/login",
    "idp_cert": "-----BEGIN CERTIFICATE-----\nMIIC...certificate content...==\n-----END CERTIFICATE-----",
    "sp_entity_id": "https://qcm.university.edu",
    "sp_acs_url": "https://qcm.university.edu/sso/saml/acs",
    "sp_private_key": null,
    "sp_cert": null,
    "sign_requests": false
  }
}
```

### Configuration Parameters

- `idp_entity_id`: Identity Provider's entity ID
- `idp_sso_url`: IDP's Single Sign-On URL
- `idp_cert`: IDP's public certificate (PEM format)
- `sp_entity_id`: Service Provider (QCM) entity ID
- `sp_acs_url`: Assertion Consumer Service URL
- `sp_private_key`: Optional SP private key for signing requests
- `sp_cert`: Optional SP certificate
- `sign_requests`: Whether to sign authentication requests

### Metadata Endpoint

QCM automatically generates SP metadata at:
```
GET /sso/saml/{provider_id}/metadata
```

Share this URL with your Identity Provider to configure the integration.

## OpenID Connect (OIDC) Configuration

Modern SSO protocol with OAuth 2.0 foundation.

### Configuration Example

```json
{
  "name": "University OIDC",
  "protocol": "OIDC",
  "display_name": "Sign in with University",
  "button_color": "#0066cc",
  "priority": 15,
  "config": {
    "type": "OIDC",
    "issuer": "https://oidc.university.edu",
    "client_id": "qcm-platform",
    "client_secret": "your-client-secret-here",
    "redirect_uri": "https://qcm.university.edu/sso/oidc/callback",
    "scopes": ["openid", "profile", "email"],
    "use_pkce": true,
    "discovery_url": "https://oidc.university.edu/.well-known/openid-configuration"
  }
}
```

### Configuration Parameters

- `issuer`: OpenID Provider's issuer identifier
- `client_id`: OAuth 2.0 client ID
- `client_secret`: OAuth 2.0 client secret
- `redirect_uri`: Callback URL for QCM
- `scopes`: Requested scopes (always include "openid")
- `use_pkce`: Enable PKCE for additional security (recommended)
- `discovery_url`: Optional OpenID Discovery endpoint

### Recommended Settings

- Always use PKCE (`use_pkce: true`)
- Request `openid`, `profile`, and `email` scopes
- Ensure `redirect_uri` matches exactly in both configurations

## LDAP Configuration

Direct LDAP authentication for smaller institutions.

### Configuration Example

```json
{
  "name": "University LDAP",
  "protocol": "LDAP",
  "display_name": "University Account",
  "button_color": "#8B4513",
  "priority": 20,
  "config": {
    "type": "LDAP",
    "server_url": "ldaps://ldap.university.edu:636",
    "base_dn": "dc=university,dc=edu",
    "bind_dn": "cn=readonly,dc=university,dc=edu",
    "bind_password": "readonly-password",
    "user_filter": "(uid={username})",
    "username_attribute": "uid",
    "email_attribute": "mail",
    "group_filter": "(memberOf=cn=students,ou=groups,dc=university,dc=edu)",
    "use_tls": true
  }
}
```

### Configuration Parameters

- `server_url`: LDAP server URL (ldap:// or ldaps://)
- `base_dn`: Base Distinguished Name for searches
- `bind_dn`: Optional DN for service account binding
- `bind_password`: Password for service account
- `user_filter`: LDAP filter to find users ({username} is replaced)
- `username_attribute`: Attribute containing username
- `email_attribute`: Attribute containing email address
- `group_filter`: Optional filter for group membership checking
- `use_tls`: Use TLS/SSL (recommended: true)

### Authentication Flow

1. User enters username and password in modal
2. QCM binds to LDAP with service account (if configured)
3. Searches for user with provided username
4. Attempts to bind as found user with provided password
5. Extracts user attributes on successful authentication

## Grade Export and Synchronization

### Export Formats

Grades can be exported in three formats:

1. **JSON**: Structured data format
2. **CSV**: Spreadsheet-compatible format
3. **XML**: Standard XML format

### Grading Scales

Four grading scales are supported:

1. **french_20**: French 20-point scale (0-20)
2. **letter**: US letter grades (A, B, C, D, F with +/-)
3. **ects**: European Credit Transfer System (A, B, C, D, E, F)
4. **percentage**: Percentage scale (0-100%)

### Grade Conversion Table

| Percentage | French (20) | Letter | ECTS |
|------------|-------------|--------|------|
| 93-100%    | 18.6-20.0   | A      | A    |
| 90-92%     | 18.0-18.5   | A-     | A    |
| 87-89%     | 17.4-17.9   | B+     | B    |
| 83-86%     | 16.6-17.3   | B      | B    |
| 80-82%     | 16.0-16.5   | B-     | B    |
| 70-79%     | 14.0-15.9   | C+/C/C-| C    |
| 60-69%     | 12.0-13.9   | D+/D/D-| D    |
| 50-59%     | 10.0-11.9   | D-     | E    |
| 0-49%      | 0.0-9.9     | F      | F    |

## API Endpoints

### Admin - Provider Management

#### Create SSO Provider
```http
POST /admin/sso/providers
Content-Type: application/json
Authorization: Bearer {admin-token}

{
  "name": "University SSO",
  "protocol": "SAML",
  "display_name": "University Login",
  "button_color": "#006400",
  "priority": 10,
  "config": { ... }
}
```

#### List Providers (Admin)
```http
GET /admin/sso/providers
Authorization: Bearer {admin-token}
```

#### Get Provider Details
```http
GET /admin/sso/providers/{provider_id}
Authorization: Bearer {admin-token}
```

#### Update Provider
```http
PUT /admin/sso/providers/{provider_id}
Authorization: Bearer {admin-token}
Content-Type: application/json

{
  "name": "Updated Name",
  ...
}
```

#### Delete Provider
```http
DELETE /admin/sso/providers/{provider_id}
Authorization: Bearer {admin-token}
```

### Public Endpoints

#### List Available Providers (Login Page)
```http
GET /sso/providers
```

Returns enabled providers for display on login page.

### SSO Login Endpoints

#### CAS Login
```http
GET /sso/cas/{provider_id}/login
```

#### SAML Login
```http
GET /sso/saml/{provider_id}/login
```

#### SAML Metadata
```http
GET /sso/saml/{provider_id}/metadata
```

#### OIDC Login
```http
GET /sso/oidc/{provider_id}/login
```

#### LDAP Authentication
```http
POST /sso/ldap/{provider_id}/auth
Content-Type: application/json

{
  "username": "student123",
  "password": "password"
}
```

### Grade Export

#### Export Grades
```http
GET /admin/exams/{exam_id}/grades/export?format=json&scale=french_20
Authorization: Bearer {admin-token}
```

Query Parameters:
- `format`: `json`, `csv`, or `xml`
- `scale`: `french_20`, `letter`, `ects`, or `percentage`

## Security Considerations

1. **Always use HTTPS** for all SSO endpoints
2. **Validate certificates** in production (set `validate_cert: true`)
3. **Use strong secrets** for OIDC client secrets and LDAP passwords
4. **Enable PKCE** for OIDC when possible
5. **Rotate credentials** regularly
6. **Monitor audit logs** for suspicious activity
7. **Limit provider visibility** by priority and enabled status

## Troubleshooting

### Common Issues

**Problem**: CAS ticket validation fails
- **Solution**: Verify `service_url` matches exactly between QCM and CAS configuration

**Problem**: SAML assertion signature invalid
- **Solution**: Check that `idp_cert` is the correct certificate in PEM format

**Problem**: OIDC discovery fails
- **Solution**: Verify `discovery_url` is accessible and returns valid JSON

**Problem**: LDAP bind fails
- **Solution**: Test LDAP connection with `ldapsearch` command-line tool first

### Audit Logs

All SSO login attempts are logged in the `sso_login_audit` table:
- Success/failure status
- External user ID
- Timestamp
- IP address
- User agent
- Failure reason (if applicable)

Query audit logs:
```sql
SELECT * FROM sso_login_audit 
WHERE provider_id = 'provider-uuid'
ORDER BY created_at_ms DESC
LIMIT 100;
```

## Support

For additional help:
1. Check server logs for detailed error messages
2. Verify network connectivity to SSO servers
3. Test with SSO provider's diagnostic tools
4. Review audit logs for failure patterns

## Implementation Status

**Note**: As of the current version, the SSO protocol implementations are placeholders. Full implementations require:
- HTTP client integration for CAS ticket validation
- XML parsing and signature verification for SAML
- JWT validation for OIDC
- LDAP client integration

The database schema, API endpoints, and configuration structures are production-ready.
