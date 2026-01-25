# Unified Login System - Testing Guide

## Overview
The unified login system allows users to authenticate with email, username, OR student_id.

## Setup Endpoints

### Check Setup Status
```bash
curl http://localhost:8080/setup/status
```

**Response when setup needed:**
```json
{
  "needs_setup": true,
  "message": "No users found. System needs initial setup."
}
```

**Response when already configured:**
```json
{
  "needs_setup": false,
  "message": "System is already configured."
}
```

### Create First Admin
```bash
curl -X POST http://localhost:8080/setup/admin \
  -H "Content-Type: application/json" \
  -d '{
    "email": "admin@university.edu",
    "password": "SecurePass123!"
  }'
```

**Success Response (header mode):**
```json
{
  "csrf_token": "abc123...",
  "session_token": "xyz789...",
  "role": "admin",
  "mfa_next": null,
  "mfa_backup_codes": null
}
```

**Error if users exist:**
```json
{
  "error": "setup_already_complete",
  "message": "System already has users. Cannot run initial setup."
}
```

## Login with Unified Identifier

### Student Login
```bash
# Login with email
curl -X POST http://localhost:8080/login \
  -H "Content-Type: application/json" \
  -d '{
    "identifier": "student@university.edu",
    "password": "mypassword"
  }'

# OR login with username
curl -X POST http://localhost:8080/login \
  -H "Content-Type: application/json" \
  -d '{
    "identifier": "john_doe",
    "password": "mypassword"
  }'

# OR login with student_id
curl -X POST http://localhost:8080/login \
  -H "Content-Type: application/json" \
  -d '{
    "identifier": "20240123",
    "password": "mypassword"
  }'
```

### Admin Login
```bash
curl -X POST http://localhost:8080/admin/login \
  -H "Content-Type: application/json" \
  -d '{
    "identifier": "admin@university.edu",
    "password": "SecurePass123!"
  }'
```

### Grader Login
```bash
curl -X POST http://localhost:8080/grader/login \
  -H "Content-Type: application/json" \
  -d '{
    "identifier": "grader@university.edu",
    "password": "graderpass"
  }'
```

## Migration

The database migration (015_unified_login.sql) adds:
- `email TEXT` column (nullable, unique index)
- `student_id TEXT` column (nullable, unique index)

Existing users can continue using username-only until they add email/student_id.

## Implementation Details

### LoginRequest Model
```rust
pub struct LoginRequest {
    pub identifier: String,  // Changed from username
    pub password: String,
}
```

### SQL Query
```sql
SELECT user_id, pw_hash, role, mfa_enabled, disabled 
FROM users 
WHERE username=?1 OR email=?1 OR student_id=?1
```

### Setup Validation
- Email must contain single '@' with non-empty local and domain parts
- Domain must contain at least one '.'
- Password must be at least 8 characters
- Username is extracted from email (before '@')
- Handles username collisions with random suffix

## Security Notes

1. **Rate Limiting**: Login endpoints use existing rate limiting
2. **MFA**: MFA requirements remain unchanged for admin/grader roles
3. **Session Management**: All session features work as before
4. **CSRF Protection**: Cookie mode CSRF tokens work unchanged
5. **Setup Endpoint**: Only works when database is empty (safe for production)
