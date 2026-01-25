# QCM Platform API Reference

Complete API reference for the QCM examination platform.

**Base URL**: `https://your-domain.com`  
**Version**: 1.0  
**Last Updated**: 2026-01-25

---

## Table of Contents

1. [Authentication](#authentication)
2. [Admin - Users](#admin---users)
3. [Admin - QCM](#admin---qcm)
4. [Admin - Cohorts](#admin---cohorts)
5. [Admin - Runs](#admin---runs)
6. [Admin - Access Links](#admin---access-links)
7. [Admin - Analytics](#admin---analytics)
8. [Admin - Alerts](#admin---alerts)
9. [Admin - SSO](#admin---sso)
10. [Exam](#exam)
11. [Training](#training)
12. [SSO](#sso)
13. [Media](#media)
14. [Health & Metrics](#health--metrics)

---

## Authentication

All authenticated endpoints require a session cookie set by the login endpoints. CSRF protection is enabled for all state-modifying operations.

### POST /login
Student login endpoint.

**Request Body**:
```json
{
  "identifier": "student@example.com",  // email, username, or student_id
  "password": "student_password"
}
```

**Response** (200 OK):
```json
{
  "ok": true,
  "user": {
    "user_id": 1,
    "username": "student",
    "email": "student@example.com",
    "role": "student"
  },
  "requires_mfa": false
}
```

**Example**:
```bash
curl -X POST https://example.com/login \
  -H "Content-Type: application/json" \
  -d '{"identifier":"student@example.com","password":"pass123"}'
```

---

### POST /admin/login
Admin login endpoint.

**Request Body**:
```json
{
  "identifier": "admin@example.com",
  "password": "admin_password"
}
```

**Response** (200 OK):
```json
{
  "ok": true,
  "user": {
    "user_id": 1,
    "username": "admin",
    "email": "admin@example.com",
    "role": "admin"
  },
  "requires_mfa": false
}
```

---

### POST /grader/login
Grader login endpoint.

**Request Body**: Same as `/login`  
**Response**: Same as `/login`

---

### POST /logout
Logout current user and invalidate session.

**Authentication**: Required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### GET /me
Get current authenticated user information.

**Authentication**: Required  
**Response** (200 OK):
```json
{
  "user_id": 1,
  "username": "student",
  "email": "student@example.com",
  "role": "student",
  "mfa_enabled": false
}
```

---

### POST /setup/admin
Create first admin account (only works if no admins exist).

**Request Body**:
```json
{
  "username": "admin",
  "email": "admin@example.com",
  "password": "secure_password"
}
```

**Response** (201 Created):
```json
{
  "ok": true,
  "user_id": 1
}
```

---

### GET /setup/status
Check if initial setup is required.

**Response** (200 OK):
```json
{
  "setup_required": false,
  "has_admin": true
}
```

---

## Admin - Users

### GET /admin/users
List all users (paginated).

**Authentication**: Admin required  
**Query Parameters**:
- `page` (optional): Page number (default: 1)
- `limit` (optional): Results per page (default: 50, max: 100)
- `role` (optional): Filter by role (student/grader/admin)

**Response** (200 OK):
```json
{
  "users": [
    {
      "user_id": 1,
      "username": "student1",
      "email": "student1@example.com",
      "student_id": "S12345",
      "role": "student",
      "disabled": false,
      "created_at_ms": 1706140800000
    }
  ],
  "total": 100,
  "page": 1,
  "limit": 50
}
```

---

### POST /admin/users
Create a new user.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "username": "newstudent",
  "email": "new@example.com",
  "student_id": "S67890",
  "password": "secure_password",
  "role": "student"
}
```

**Response** (201 Created):
```json
{
  "user_id": 42,
  "username": "newstudent"
}
```

---

### PUT /admin/users/:id
Update user information.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "email": "newemail@example.com",
  "role": "grader",
  "disabled": false
}
```

**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### DELETE /admin/users/:id
Delete a user (hard delete if configured, otherwise disable).

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true,
  "deleted": true
}
```

---

### GET /admin/users/:id/accommodations
Get user's accommodations.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "user_id": 1,
  "time_multiplier": 1.5,
  "extra_breaks": true,
  "large_font": true,
  "high_contrast": false,
  "screen_reader_optimized": false,
  "notes": "Extended time due to disability"
}
```

**Status Codes**:
- 200: Accommodations found
- 404: No accommodations configured

---

### PUT /admin/users/:id/accommodations
Set or update user accommodations.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "time_multiplier": 1.5,
  "extra_breaks": true,
  "large_font": true,
  "notes": "Requires extended time"
}
```

**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### POST /admin/users/:id/disable
Disable a user account.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

## Admin - QCM

### GET /admin/qcm
List all QCM exams.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "exams": [
    {
      "exam_id": "exam_123",
      "title": "Mathematics Final",
      "duration_ms": 7200000,
      "question_count": 50,
      "created_at_ms": 1706140800000
    }
  ]
}
```

---

### POST /admin/qcm
Create or update QCM draft.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "exam_id": "exam_123",
  "draft": {
    "title": "Mathematics Final",
    "duration_ms": 7200000,
    "question_order_random": true,
    "questions": [
      {
        "type": "SCQ",
        "stem": "What is 2+2?",
        "choices": [
          {"text": "3"},
          {"text": "4"},
          {"text": "5"}
        ],
        "answer": {"scq_index": 1},
        "weight_milli": 10000,
        "tags": ["arithmetic"]
      }
    ]
  }
}
```

**Response** (201 Created):
```json
{
  "exam_id": "exam_123"
}
```

---

### GET /admin/qcm/:id
Get QCM details.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "exam_id": "exam_123",
  "title": "Mathematics Final",
  "duration_ms": 7200000,
  "questions": [...],
  "created_at_ms": 1706140800000
}
```

---

### PUT /admin/qcm/:id
Update QCM.

**Authentication**: Admin required  
**Request Body**: Same as POST /admin/qcm  
**Response**: Same as POST /admin/qcm

---

### DELETE /admin/qcm/:id
Delete QCM draft.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### GET /admin/qcm/:id/preview
Preview QCM as it will appear to students.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "exam_version_id": "v_123",
  "title": "Mathematics Final",
  "duration_ms": 7200000,
  "questions": [
    {
      "question_id": "q_1",
      "type": "SCQ",
      "stem": "What is 2+2?",
      "choices": [
        {"choice_id": "c_1", "text": "3"},
        {"choice_id": "c_2", "text": "4"},
        {"choice_id": "c_3", "text": "5"}
      ]
    }
  ],
  "preview_mode": true
}
```

---

### GET /admin/qcm/:id/export
Export QCM as JSON.

**Authentication**: Admin required  
**Response** (200 OK): JSON file download

---

### POST /admin/qcm/import
Import QCM from JSON or CSV.

**Authentication**: Admin required  
**Request Body**: `multipart/form-data` with file upload  
**Response** (201 Created):
```json
{
  "exam_id": "exam_imported_123",
  "questions_imported": 50
}
```

---

## Admin - Cohorts

### GET /admin/cohorts
List all cohorts.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "cohorts": [
    {
      "cohort_id": "cohort_123",
      "name": "Class 2026-A",
      "description": "First year students",
      "member_count": 30,
      "created_at_ms": 1706140800000
    }
  ]
}
```

---

### POST /admin/cohorts
Create a new cohort.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "name": "Class 2026-B",
  "description": "Second semester group"
}
```

**Response** (201 Created):
```json
{
  "cohort_id": "cohort_456"
}
```

---

### GET /admin/cohorts/:id
Get cohort details.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "cohort_id": "cohort_123",
  "name": "Class 2026-A",
  "description": "First year students",
  "member_count": 30,
  "created_at_ms": 1706140800000
}
```

---

### PUT /admin/cohorts/:id
Update cohort.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "name": "Class 2026-A Updated",
  "description": "Updated description"
}
```

**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### DELETE /admin/cohorts/:id
Delete cohort.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### POST /admin/cohorts/:id/members
Add member to cohort.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "user_id": 42
}
```

**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### DELETE /admin/cohorts/:id/members/:user_id
Remove member from cohort.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### POST /admin/cohorts/:id/import
Import members from CSV.

**Authentication**: Admin required  
**Request Body**: `multipart/form-data` with CSV file  
CSV Format:
```csv
username,email,student_id,password
student1,s1@example.com,S001,pass123
student2,s2@example.com,S002,pass456
```

**Response** (200 OK):
```json
{
  "imported": 2,
  "errors": []
}
```

---

## Admin - Runs

### GET /admin/runs
List all exam runs.

**Authentication**: Admin required  
**Query Parameters**:
- `status` (optional): Filter by status (scheduled/open/closed/cancelled)
- `exam_version_id` (optional): Filter by exam

**Response** (200 OK):
```json
{
  "runs": [
    {
      "run_id": "run_123",
      "exam_version_id": "v_123",
      "title": "Midterm Exam - Session A",
      "status": "scheduled",
      "scheduled_start_ms": 1706140800000,
      "scheduled_end_ms": 1706144400000,
      "cohort_id": "cohort_123",
      "created_at_ms": 1706140800000
    }
  ]
}
```

---

### POST /admin/runs
Create a new exam run.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "exam_version_id": "v_123",
  "title": "Final Exam - Session B",
  "cohort_id": "cohort_123",
  "scheduled_start_ms": 1706140800000,
  "scheduled_end_ms": 1706144400000,
  "duration_override_ms": 7200000,
  "auto_open": true,
  "auto_close": true,
  "allow_late_start": true,
  "late_start_grace_ms": 600000
}
```

**Response** (201 Created):
```json
{
  "run_id": "run_456"
}
```

---

### GET /admin/runs/:id
Get run details.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "run_id": "run_123",
  "exam_version_id": "v_123",
  "title": "Midterm Exam",
  "status": "open",
  "scheduled_start_ms": 1706140800000,
  "scheduled_end_ms": 1706144400000,
  "opened_at_ms": 1706140800000,
  "participant_count": 25,
  "completed_count": 12
}
```

---

### PUT /admin/runs/:id
Update run configuration.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "title": "Updated Title",
  "scheduled_start_ms": 1706140800000,
  "scheduled_end_ms": 1706144400000
}
```

**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### DELETE /admin/runs/:id
Delete a run (only if not started).

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### POST /admin/runs/:id/open
Manually open a run.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true,
  "opened_at_ms": 1706140800000
}
```

---

### POST /admin/runs/:id/close
Manually close a run.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true,
  "closed_at_ms": 1706144400000
}
```

---

### POST /admin/runs/:id/cancel
Cancel a run.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

## Admin - Access Links

### GET /admin/access-links
List all access links for an exam.

**Authentication**: Admin required  
**Query Parameters**:
- `exam_version_id` (required): Exam version ID

**Response** (200 OK):
```json
{
  "links": [
    {
      "link_id": "link_123",
      "exam_version_id": "v_123",
      "audience": "student",
      "token": "abc123def456",
      "code": "ABC123",
      "active": true,
      "max_uses": 50,
      "use_count": 12,
      "expires_at_ms": 1706140800000,
      "created_at_ms": 1706140800000
    }
  ]
}
```

---

### POST /admin/access-links
Create a new access link.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "exam_version_id": "v_123",
  "audience": "student",
  "expires_in_minutes": 1440,
  "max_uses": 50
}
```

**Response** (201 Created):
```json
{
  "link_id": "link_456",
  "url": "https://example.com/join/abc123def456",
  "code": "ABC123",
  "token": "abc123def456",
  "expires_at_ms": 1706227200000,
  "max_uses": 50
}
```

---

### DELETE /admin/access-links/:id
Revoke an access link.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### GET /admin/access-links/:id/qr
Get QR code for access link.

**Authentication**: Admin required  
**Response** (200 OK): SVG image (image/svg+xml)

---

## Admin - Analytics

### GET /admin/analytics/dashboard
Get overview analytics dashboard.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "total_students": 150,
  "total_exams": 12,
  "total_attempts": 450,
  "avg_completion_rate": 0.92,
  "recent_activity": [...]
}
```

---

### GET /admin/analytics/question/:id
Get analytics for a specific question.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "question_id": "q_123",
  "total_attempts": 100,
  "correct_count": 75,
  "incorrect_count": 20,
  "skip_count": 5,
  "success_rate": 0.75,
  "difficulty_score": 0.25,
  "discrimination_index": 0.45,
  "choice_distribution": {
    "c_1": 10,
    "c_2": 75,
    "c_3": 10,
    "c_4": 5
  },
  "avg_response_time_ms": 45000,
  "median_response_time_ms": 40000,
  "p95_response_time_ms": 80000,
  "p99_response_time_ms": 120000
}
```

---

### GET /admin/analytics/exam/:id
Get analytics for an exam.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "exam_version_id": "v_123",
  "total_attempts": 100,
  "completed_attempts": 92,
  "sealed_attempts": 90,
  "avg_score": 75.5,
  "median_score": 78.0,
  "std_deviation": 12.3,
  "min_score": 35.0,
  "max_score": 98.5,
  "score_distribution": [
    {"range": "0-10", "count": 2},
    {"range": "10-20", "count": 5},
    {"range": "20-30", "count": 8},
    {"range": "30-40", "count": 10}
  ],
  "avg_duration_ms": 5400000,
  "completion_rate": 0.92,
  "violation_stats": {
    "total_violations": 45,
    "by_type": {
      "focus_loss": 20,
      "tab_switch": 15,
      "fullscreen_exit": 10
    }
  }
}
```

---

### GET /admin/analytics/exam/:id/heatmap
Get question difficulty heatmap.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "exam_version_id": "v_123",
  "heatmap": [
    {
      "question_id": "q_1",
      "position": 0,
      "difficulty": 0.25,
      "success_rate": 0.85
    },
    {
      "question_id": "q_2",
      "position": 1,
      "difficulty": 0.75,
      "success_rate": 0.35
    }
  ]
}
```

---

### GET /admin/analytics/exam/:id/export
Export exam analytics as CSV.

**Authentication**: Admin required  
**Response** (200 OK): CSV file download

---

## Admin - Alerts

### GET /admin/alerts
List recent system alerts.

**Authentication**: Admin required  
**Query Parameters**:
- `limit` (optional): Number of alerts (default: 50)
- `acknowledged` (optional): Filter by acknowledgement status

**Response** (200 OK):
```json
{
  "alerts": [
    {
      "alert_id": "alert_123",
      "type": "HIGH_ERROR_RATE",
      "severity": "warning",
      "message": "Error rate exceeded 5% threshold",
      "created_at_ms": 1706140800000,
      "acknowledged": false,
      "acknowledged_by": null,
      "acknowledged_at_ms": null
    }
  ]
}
```

---

### POST /admin/alerts/:id/ack
Acknowledge an alert.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

## Admin - SSO

### GET /admin/sso/providers
List SSO providers (admin view).

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "providers": [
    {
      "provider_id": "sso_cas_1",
      "name": "University CAS",
      "protocol": "cas",
      "enabled": true,
      "auto_provision": true
    }
  ]
}
```

---

### POST /admin/sso/providers
Create SSO provider.

**Authentication**: Admin required  
**Request Body**:
```json
{
  "name": "University CAS",
  "protocol": "cas",
  "enabled": true,
  "auto_provision": true,
  "config": {
    "cas_url": "https://cas.university.edu",
    "service_url": "https://qcm.university.edu/sso/cas/callback"
  }
}
```

**Response** (201 Created):
```json
{
  "provider_id": "sso_cas_2"
}
```

---

### PUT /admin/sso/providers/:id
Update SSO provider.

**Authentication**: Admin required  
**Request Body**: Same as POST  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

### DELETE /admin/sso/providers/:id
Delete SSO provider.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

## Exam

### GET /exam/:id/lobby
Get exam lobby information (before starting).

**Authentication**: Required  
**Response** (200 OK):
```json
{
  "exam_version_id": "v_123",
  "title": "Mathematics Final",
  "duration_ms": 7200000,
  "question_count": 50,
  "instructions": "Read carefully...",
  "can_start": true,
  "already_started": false
}
```

---

### POST /exam/:id/ready
Signal readiness to start exam.

**Authentication**: Required  
**Response** (200 OK):
```json
{
  "ok": true,
  "attempt_id": "attempt_789"
}
```

---

### POST /exam/:id/unlock_window
Request next question window.

**Authentication**: Required  
**Request Body**:
```json
{
  "attempt_id": "attempt_789"
}
```

**Response** (200 OK):
```json
{
  "window": {
    "window_id": 0,
    "questions": [
      {
        "question_id": "q_1",
        "type": "SCQ",
        "stem": "What is 2+2?",
        "choices": [
          {"choice_id": "c_1", "text": "3"},
          {"choice_id": "c_2", "text": "4"}
        ]
      }
    ]
  },
  "time_remaining_ms": 7200000
}
```

---

### GET /exam/:id/item
Get current exam state.

**Authentication**: Required  
**Response** (200 OK):
```json
{
  "attempt_id": "attempt_789",
  "exam_version_id": "v_123",
  "current_window": 0,
  "time_remaining_ms": 7000000,
  "sealed": false
}
```

---

### POST /exam/:id/autosave
Save answers (idempotent).

**Authentication**: Required  
**Request Body**:
```json
{
  "attempt_id": "attempt_789",
  "answers": [
    {
      "question_id": "q_1",
      "answer": {"choice_id": "c_2"}
    }
  ],
  "client_timestamp_ms": 1706140800000
}
```

**Response** (200 OK):
```json
{
  "ok": true,
  "saved_count": 1
}
```

---

### POST /exam/:id/heartbeat
Send heartbeat with violations.

**Authentication**: Required  
**Request Body**:
```json
{
  "attempt_id": "attempt_789",
  "timestamp_ms": 1706140800000,
  "violations": [
    {"type": "focus_loss", "timestamp_ms": 1706140795000}
  ],
  "signature": "base64_signature"
}
```

**Response** (200 OK):
```json
{
  "ok": true,
  "violation_count": 1,
  "auto_sealed": false
}
```

---

### POST /exam/:id/seal
Seal exam submission.

**Authentication**: Required  
**Request Body**:
```json
{
  "attempt_id": "attempt_789",
  "final_answers": [...]
}
```

**Response** (200 OK):
```json
{
  "ok": true,
  "sealed_at_ms": 1706140800000,
  "receipt": "sealed_receipt_token"
}
```

---

## Training

### POST /training/start
Start a training session.

**Authentication**: Required  
**Request Body**:
```json
{
  "deck_id": "deck_basics"
}
```

**Response** (200 OK):
```json
{
  "session_id": "session_123",
  "question": {
    "question_id": "q_train_1",
    "stem": "What is 2+2?",
    "choices": [...]
  }
}
```

---

### POST /training/answer
Submit training answer.

**Authentication**: Required  
**Request Body**:
```json
{
  "session_id": "session_123",
  "question_id": "q_train_1",
  "answer": {"choice_id": "c_2"}
}
```

**Response** (200 OK):
```json
{
  "correct": true,
  "explanation": "2+2=4",
  "next_question": {...}
}
```

---

### GET /training/deck/:id/due
Get due cards for SRS review.

**Authentication**: Required  
**Response** (200 OK):
```json
{
  "deck_id": "deck_basics",
  "due_count": 15,
  "cards": [...]
}
```

---

### POST /training/deck/:id/review
Review a card with SRS.

**Authentication**: Required  
**Request Body**:
```json
{
  "card_id": "card_123",
  "quality": "good"
}
```

**Response** (200 OK):
```json
{
  "ok": true,
  "next_review_ms": 1706227200000
}
```

---

### GET /training/user/stats
Get user training statistics.

**Authentication**: Required  
**Response** (200 OK):
```json
{
  "total_reviews": 150,
  "correct_rate": 0.85,
  "current_streak": 7,
  "longest_streak": 15
}
```

---

## SSO

### GET /sso/providers
List available SSO providers (public).

**Response** (200 OK):
```json
{
  "providers": [
    {
      "provider_id": "sso_cas_1",
      "name": "University Login",
      "protocol": "cas"
    }
  ]
}
```

---

### GET /sso/cas/:id/login
Initiate CAS login.

**Response** (302 Redirect): Redirects to CAS server

---

### GET /sso/cas/:id/callback
CAS login callback.

**Query Parameters**:
- `ticket`: CAS ticket

**Response** (302 Redirect): Redirects to application

---

### GET /sso/saml/:id/login
Initiate SAML login.

**Response** (302 Redirect): Redirects to IdP

---

### POST /sso/saml/:id/acs
SAML Assertion Consumer Service.

**Request Body**: SAML response  
**Response** (302 Redirect): Redirects to application

---

### GET /sso/saml/:id/metadata
Get SAML SP metadata.

**Response** (200 OK): XML metadata

---

### GET /sso/oidc/:id/login
Initiate OpenID Connect login.

**Response** (302 Redirect): Redirects to OP

---

### GET /sso/oidc/:id/callback
OIDC callback.

**Query Parameters**:
- `code`: Authorization code

**Response** (302 Redirect): Redirects to application

---

### POST /sso/ldap/:id/auth
LDAP authentication.

**Request Body**:
```json
{
  "username": "student",
  "password": "password"
}
```

**Response** (200 OK):
```json
{
  "ok": true,
  "user": {...}
}
```

---

## Media

### POST /media/upload
Upload media file (images, etc.).

**Authentication**: Grader required  
**Request Body**: `multipart/form-data` with file  
**Response** (201 Created):
```json
{
  "media_id": "media_123",
  "url": "/media/media_123",
  "mime_type": "image/png",
  "size_bytes": 102400
}
```

---

### GET /media/:id
Retrieve media file.

**Authentication**: Required (based on context)  
**Response** (200 OK): Binary file data

---

### DELETE /media/:id
Delete media file.

**Authentication**: Admin required  
**Response** (200 OK):
```json
{
  "ok": true
}
```

---

## Health & Metrics

### GET /healthz
Basic health check.

**Response** (200 OK):
```json
{
  "status": "ok"
}
```

---

### GET /readyz
Readiness check (database connectivity).

**Response** (200 OK):
```json
{
  "status": "ready",
  "database": "ok"
}
```

---

### GET /metrics
Prometheus metrics endpoint.

**Response** (200 OK): Prometheus text format
```
# HELP qcm_http_requests_total Total HTTP requests
# TYPE qcm_http_requests_total counter
qcm_http_requests_total{method="GET",path="/api/exam"} 150
```

---

## Error Responses

All endpoints may return standard error responses:

### 400 Bad Request
```json
{
  "error": {
    "code": "invalid_request",
    "message": "Invalid request parameters"
  }
}
```

### 401 Unauthorized
```json
{
  "error": {
    "code": "unauthorized",
    "message": "Authentication required"
  }
}
```

### 403 Forbidden
```json
{
  "error": {
    "code": "forbidden",
    "message": "Insufficient permissions"
  }
}
```

### 404 Not Found
```json
{
  "error": {
    "code": "not_found",
    "message": "Resource not found"
  }
}
```

### 429 Too Many Requests
```json
{
  "error": {
    "code": "rate_limit_exceeded",
    "message": "Too many requests"
  }
}
```

### 500 Internal Server Error
```json
{
  "error": {
    "code": "internal_error",
    "message": "Internal server error"
  }
}
```

---

## Rate Limiting

API endpoints are rate-limited based on endpoint type:

- **Login endpoints**: 5 requests per minute
- **API endpoints**: 100 requests per minute
- **Exam endpoints**: 30 requests per minute

Rate limit headers are included in responses:
```
X-RateLimit-Limit: 100
X-RateLimit-Remaining: 95
X-RateLimit-Reset: 1706140800
```

---

## Versioning

This API uses URL-based versioning. Current version is v1 (implicit).

Future versions will be accessed via: `/v2/endpoint`

---

## Security

### HTTPS Required
All production deployments must use HTTPS.

### CSRF Protection
State-modifying endpoints require CSRF tokens via the `X-CSRF-Token` header.

### Content Security Policy
Strict CSP is enforced. See security headers in responses.

### Authentication
Session-based authentication with secure, httpOnly cookies.

---

**End of API Reference**
