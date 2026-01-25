# SSO Multi-Protocol Configuration Guide

## Overview

The QCM platform now supports Single Sign-On (SSO) authentication through multiple protocols:
- **CAS** (Central Authentication Service) - Fully implemented ✅
- **SAML 2.0** - Framework ready, implementation in progress
- **OpenID Connect (OIDC)** - Framework ready, implementation in progress
- **LDAP** - Framework ready, implementation in progress

## Features

### User Management
- **Auto-provisioning**: Automatically create user accounts on first SSO login
- **User mapping**: Link external SSO identities to local user accounts
- **Audit logging**: Complete audit trail of all SSO login attempts

### Grade Synchronization
- **Multiple formats**: Export grades in JSON, CSV, or XML
- **Grade scales**: Support for French /20, US Letter grades, and ECTS
- **Export history**: Track all grade exports with timestamps

## CAS Configuration (Fully Implemented)

### Step 1: Create a CAS Provider

Use the admin API to create a CAS provider:

```bash
POST /admin/sso/providers
Content-Type: application/json

{
  "provider_id": "university_cas",
  "display_name": "Université de Paris - CAS",
  "logo_url": "https://university.fr/logo.png",
  "protocol": "cas",
  "config_json": "{
    \"cas_server_url\": \"https://cas.university.fr/login\",
    \"cas_version\": \"2.0\",
    \"service_url\": \"https://qcm.university.fr/sso/cas/university_cas/callback\"
  }",
  "auto_create_users": true,
  "default_role": "student",
  "attribute_mapping_json": "{
    \"username_attr\": \"uid\",
    \"email_attr\": \"mail\",
    \"first_name_attr\": \"givenName\",
    \"last_name_attr\": \"sn\"
  }"
}
```

### Step 2: Configure Provider Details

- **provider_id**: Unique identifier for this provider
- **display_name**: Name shown to users on login page
- **logo_url**: Optional logo URL
- **protocol**: Must be "cas" for CAS protocol
- **cas_server_url**: Full URL to your CAS server's login endpoint
- **cas_version**: "1.0", "2.0", or "3.0"
- **service_url**: Callback URL (must match your deployment URL)
- **auto_create_users**: Set to `true` to automatically create accounts on first login
- **default_role**: Default role for new users ("student", "grader", or "admin")

### Step 3: Test the Integration

1. Navigate to `/sso/providers` to see your configured provider
2. Click the CAS login button
3. You'll be redirected to your CAS server
4. After authentication, you'll be redirected back and logged in

### CAS Login Flow

```
User → /sso/cas/:provider_id/login
  ↓
CAS Server Login Page
  ↓
CAS Server (validates credentials)
  ↓
/sso/cas/:provider_id/callback?ticket=ST-xxx
  ↓
QCM validates ticket with CAS server
  ↓
User provisioned/logged in → Home page
```

## Grade Export

### Export Grades

```bash
# Export as JSON
GET /admin/exams/:exam_version_id/grades/export?format=json&scale=french_20

# Export as CSV
GET /admin/exams/:exam_version_id/grades/export?format=csv&scale=letter

# Export as XML
GET /admin/exams/:exam_version_id/grades/export?format=xml&scale=ects
```

### Available Formats
- **json**: Structured JSON with full metadata
- **csv**: Simple CSV file with headers
- **xml**: XML format compatible with various systems

### Available Scales
- **french_20**: Grades as X.XX/20 (French system)
- **letter**: A, B, C, D, F (US system)
- **ects**: A, B, C, D, E, FX, F (European Credit Transfer System)

### Example Grade Export (JSON)

```json
{
  "exam_version_id": "exam_v1",
  "exam_title": "Final Exam - Mathematics",
  "export_format": "json",
  "scale": "french_20",
  "exported_at_ms": 1706140800000,
  "grade_count": 25,
  "grades": [
    {
      "username": "alice",
      "user_id": 123,
      "attempt_id": "attempt_xyz",
      "score": 85.5,
      "max_score": 100.0,
      "percentage": 85.5,
      "grade": "17.10/20",
      "sealed_at_ms": 1706140700000
    }
  ]
}
```

## Admin API Reference

### List All Providers
```bash
GET /admin/sso/providers
```

### Get Specific Provider
```bash
GET /admin/sso/providers/:provider_id
```

### Update Provider
```bash
PUT /admin/sso/providers/:provider_id
Content-Type: application/json

{
  "display_name": "Updated Name",
  "enabled": true
}
```

### Delete Provider
```bash
DELETE /admin/sso/providers/:provider_id
```

## Security Considerations

1. **HTTPS Required**: All SSO endpoints must be served over HTTPS in production
2. **Service URLs**: Ensure callback URLs match your deployment exactly
3. **Provider Validation**: CAS ticket validation prevents replay attacks
4. **Session Security**: SSO sessions use the same secure cookie mechanism as regular logins
5. **Audit Logging**: All SSO attempts are logged in `sso_login_audit` table

## Database Tables

### sso_providers
Stores SSO provider configurations

### sso_user_mapping
Maps external SSO identities to local user accounts

### sso_login_audit
Audit log of all SSO login attempts (success and failure)

### grade_exports
History of all grade exports with metadata

## Troubleshooting

### CAS Login Fails
1. Check that `cas_server_url` is correct
2. Verify `service_url` matches your callback URL exactly
3. Check CAS server logs for validation errors
4. Review `sso_login_audit` table for error messages

### User Not Created
1. Verify `auto_create_users` is set to `true`
2. Check `default_role` is valid ("student", "grader", or "admin")
3. Review database constraints on `users` table

### Grade Export Empty
1. Verify exam has sealed attempts
2. Check that grading has been completed
3. Ensure you're using correct `exam_version_id`

## Future Protocols (Framework Ready)

### SAML 2.0
- SP metadata generation
- IdP-initiated and SP-initiated SSO
- Single Logout (SLO)
- Signature validation

### OpenID Connect
- Authorization Code flow with PKCE
- Discovery via .well-known
- JWT validation
- Refresh tokens

### LDAP
- Direct bind authentication
- Search + bind
- Group membership
- STARTTLS/LDAPS support

## Support

For issues or questions, please refer to:
- Database migrations: `db/migrations/015_sso_providers.sql`, `016_sso_sessions.sql`, `017_grade_sync.sql`
- Source code: `src/sso/` directory
- Configuration: `src/sso/config.rs`
