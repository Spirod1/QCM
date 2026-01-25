# QCM Platform - Comprehensive Implementation Guide

## 🎯 Overview

This document describes all the modifications made to the QCM (Quiz/Exam) platform to implement unified authentication, flexible exam scheduling, role-based visibility, anonymized grading, admin alerts, and multi-layer anti-cheating systems.

## 📋 Table of Contents

1. [Compilation Fixes](#1-compilation-fixes)
2. [Unified Login System](#2-unified-login-system)
3. [Role-Based Visibility](#3-role-based-visibility)
4. [Flexible Exam Scheduling](#4-flexible-exam-scheduling)
5. [2-Click User Interface](#5-2-click-user-interface)
6. [Multi-Layer Anti-Cheating](#6-multi-layer-anti-cheating)
7. [Anonymized Grading](#7-anonymized-grading)
8. [Admin Alerts System](#8-admin-alerts-system)
9. [API Reference](#9-api-reference)
10. [Deployment Guide](#10-deployment-guide)

---

## 1. Compilation Fixes

### Issues Resolved
- **db.rs line 133**: Fixed incorrect variable reference (`conn` → `c`)
- **models.rs**: Added missing `Deserialize` derive to `SealRequest` struct
- **Build system**: Native ASM features have linker issues - use `--no-default-features` flag

### Build Commands
```bash
# Check compilation
cargo check --no-default-features

# Build for development
cargo build --no-default-features

# Build for production
cargo build --release --no-default-features
```

---

## 2. Unified Login System

### Overview
Users can now log in with a single identifier field that accepts:
- Email address (e.g., `student@university.edu`)
- Username (e.g., `john_doe`)
- Student ID (e.g., `20240123`)

### Database Changes
**Migration**: `db/migrations/015_unified_login.sql`
```sql
ALTER TABLE users ADD COLUMN email TEXT UNIQUE;
ALTER TABLE users ADD COLUMN student_id TEXT UNIQUE;
```

### API Endpoints

#### Check Setup Status
```http
GET /setup/status
```
**Response:**
```json
{
  "needs_setup": true,
  "message": "Première connexion : créez le compte administrateur"
}
```

#### Create First Admin
```http
POST /setup/admin
Content-Type: application/json

{
  "email": "admin@university.edu",
  "password": "SecurePassword123!"
}
```

#### Login (Unified)
```http
POST /login
Content-Type: application/json

{
  "identifier": "student@university.edu",  // OR username OR student_id
  "password": "mypassword"
}
```

### Implementation Details
- **File**: `src/auth.rs`
- **Function**: `login_with_role()`
- **SQL Query**: `WHERE username=?1 OR email=?1 OR student_id=?1`

---

## 3. Role-Based Visibility

### Tab Visibility Rules

| Role      | Visible Tabs                                    |
|-----------|------------------------------------------------|
| Student   | Exams, Training                                |
| Grader    | Exams, Training, Grading (anonymized)         |
| Admin     | Exams, Training, Admin, Alerts, Users         |

### API Changes

#### Get Current User Info
```http
GET /me
Authorization: Bearer {token}
```
**Response:**
```json
{
  "username": "john_doe",
  "role": "student",
  "user_storage_ns": "...",
  "visible_tabs": ["exams", "training"]
}
```

### Implementation Details
- **File**: `src/models.rs`
- **Function**: `get_visible_tabs(role: &Role) -> Vec<String>`
- **Updated**: `MeResponse` struct with `visible_tabs` field

---

## 4. Flexible Exam Scheduling

### Overview
Admins can schedule exams with complete flexibility:
- Any date and time (no restrictions)
- Configurable lobby period (students accumulate before start)
- Configurable late join window
- Multiple schedules per exam

### Exam Phases

1. **NotYet**: Before lobby opens
2. **Lobby**: Students can join and wait (accumulation phase)
3. **Running**: Exam starts, all students simultaneously
4. **LateJoinAllowed**: New students can still join (reduced time)
5. **LateJoinClosed**: No new joins, existing students continue
6. **Ended**: Exam over, all attempts auto-sealed

### Database Schema
**Migration**: `db/migrations/016_exam_schedules.sql`
```sql
CREATE TABLE exam_schedules (
    schedule_id TEXT PRIMARY KEY,
    exam_version_id TEXT NOT NULL,
    start_datetime_ms INTEGER NOT NULL,
    end_datetime_ms INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    lobby_minutes INTEGER DEFAULT 10,
    late_join_minutes INTEGER DEFAULT 15,
    created_by INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL
);
```

### API Endpoints

#### Create Schedule (Admin)
```http
POST /admin/exam/{exam_id}/schedules
Authorization: Bearer {admin_token}
Content-Type: application/json

{
  "start_datetime_ms": 1706184000000,  // Flexible date/time
  "end_datetime_ms": 1706193000000,
  "duration_ms": 5400000,              // 1.5 hours
  "lobby_minutes": 10,                 // Optional, default 10
  "late_join_minutes": 15              // Optional, default 15
}
```

#### List Schedules (Admin)
```http
GET /admin/exam/{exam_id}/schedules
Authorization: Bearer {admin_token}
```

#### Get Lobby Status (Students)
```http
GET /exam/{exam_id}/lobby
Authorization: Bearer {token}
```
**Response:**
```json
{
  "phase": "Lobby",
  "lobby_count": 15,
  "start_datetime_ms": 1706184000000,
  "remaining_ms": 120000
}
```

### Implementation Details
- **Module**: `src/exam_schedule.rs`
- **Router**: Registered in `src/main.rs`
- **Phase Logic**: `ExamSchedule::get_phase(now_ms: i64) -> ExamPhase`

---

## 5. 2-Click User Interface

### Student Interface (1 Click)

#### Scheduled Exam Card
```
┌─────────────────────────────────┐
│ Introduction à la Programmation │
│ Programmé : 25/01/2026 14:00    │
│ Durée : 1h30                    │
│ [À venir]                       │
└─────────────────────────────────┘
```

#### Lobby Phase
```
┌─────────────────────────────────┐
│ Introduction à la Programmation │
│ Début dans 2 min 30 s           │
│ 15 étudiants en attente         │
│ [⏳ EN ATTENTE...]              │
└─────────────────────────────────┘
```

#### Ready to Start (1 CLICK)
```
┌─────────────────────────────────┐
│ Introduction à la Programmation │
│ Temps restant: 90:00            │
│ [▶ COMMENCER]                   │
└─────────────────────────────────┘
```

### Admin Interface (2 Clicks)

#### CLICK 1: Open Schedule Modal
```
┌─────────────────────────────────┐
│ Introduction à la Programmation │
│ [📅 Programmer]  [▶ Activer maintenant] │
│ • 25/01/2026 14:00              │
│ • 28/01/2026 10:00              │
└─────────────────────────────────┘
```

#### CLICK 2: Confirm Schedule
```
┌────────── Programmer : Intro à la Prog ──────────┐
│                                                   │
│ Date et heure de début:    [25/01/2026 14:00]   │
│ Date et heure de fin:      [25/01/2026 16:00]   │
│                                                   │
│ Durée: [1] heures [30] minutes                   │
│                                                   │
│ ⚙️ Options avancées                              │
│   Lobby: [10] minutes                            │
│   Late join: [15] minutes                        │
│                                                   │
│                       [Annuler] [✓ Programmer]   │
└───────────────────────────────────────────────────┘
```

### Implementation
- **File**: `public/static/exam-ui-enhancements.js`
- **Functions**: 
  - `renderExamCardStudent(exam)`
  - `renderExamCardAdmin(exam)`
  - `openScheduleModal(exam)`
  - `activateExamNow(exam)`
- **Styles**: `public/static/app.css` (exam cards, modal, phases)

---

## 6. Multi-Layer Anti-Cheating

### Overview
4-5 security filters applied to EACH question:

### Filter 1: Pause Monitor
- **Detection**: Debugger/breakpoints cause time gaps > 150ms
- **Action**: Red screen overlay, exam terminated
- **Bypass Prevention**: DOM removal triggers immediate termination

### Filter 2: Interleaved Text
- **Technique**: Critical characters wrapped in filter spans
- **Effect**: Removing CSS classes makes text unreadable
- **Example**: `<span class="qf">C</span>eci est une q<span class="qf">u</span>estion`

### Filter 3: Anti-OCR
- **Technique**: Zero-width characters randomly inserted
- **Characters**: `\u200B`, `\u200C`, `\u200D`, `\uFEFF`, `\u2060`, `\u00AD`
- **Effect**: Screenshots/OCR produce garbled text

### Filter 4: Invisible Watermark
- **Technique**: CSS gradient overlay (barely visible)
- **Data**: Encoded attempt_id in DOM attributes
- **Purpose**: Trace screenshots back to source

### Filter 5: Random DOM Position
- **Technique**: Protection elements inserted randomly
- **Purpose**: Prevent automated scraping patterns

### Mouse Monitoring
- **Detection**: Frequent mouse near screen edges (DevTools location)
- **Threshold**: 10+ edge events in 5 seconds
- **Action**: Admin alert (medium severity)

### Implementation
- **File**: `public/static/exam-integrity.js`
- **Integration**: `ExamIntegrity.init(attemptId, hmacKey)`
- **Alerts**: Automatic submission to `/api/alerts`

### Usage Example
```javascript
// Initialize integrity system
ExamIntegrity.init(attemptId, hmacKey);

// Apply filters to each question
ExamIntegrity.applyFiltersToQuestion(
    questionElement,
    questionId,
    questionText
);
```

---

## 7. Anonymized Grading

### Overview
Graders see ONLY anonymous results - no student identities.

### Anonymization Rules
- ❌ No `user_id`
- ❌ No `email`
- ❌ No `name` or `username`
- ✅ Sequential candidate numbers (Candidat #1, #2, #3...)
- ✅ Attempt IDs (for detailed review)
- ✅ Scores and violations

### API Endpoint

```http
GET /grader/exam/{exam_version_id}/results/anonymized
Authorization: Bearer {grader_token}
```

**Response:**
```json
[
  {
    "candidate_number": 1,
    "attempt_id": "attempt_12345",
    "score_total_milli": 85000,
    "score_max_milli": 100000,
    "score_percent": 85.0,
    "sealed_at_ms": 1706184000000,
    "violations": 0
  },
  {
    "candidate_number": 2,
    "attempt_id": "attempt_12346",
    "score_total_milli": 72500,
    "score_max_milli": 100000,
    "score_percent": 72.5,
    "sealed_at_ms": 1706184120000,
    "violations": 2
  }
]
```

### Implementation
- **File**: `src/grader.rs`
- **Struct**: `AnonymizedResult`
- **Access**: Grader and Admin roles only

---

## 8. Admin Alerts System

### Overview
Real-time security alerts for administrators.

### Alert Types & Severity

| Alert Type            | Severity | Description                      |
|-----------------------|----------|----------------------------------|
| `debugger_detected`   | Critical | Debugger/breakpoint detected     |
| `pause_monitor_removed` | Critical | Anti-cheat system tampered    |
| `devtools_suspected`  | High     | DevTools likely open             |
| `multi_tab`           | High     | Multiple exam tabs               |
| `suspicious_mouse`    | Medium   | Unusual mouse patterns           |
| `focus_lost`          | Medium   | Window/tab focus lost            |

### Database Schema
**Migration**: `db/migrations/018_admin_alerts.sql`
```sql
CREATE TABLE admin_alerts (
    alert_id TEXT PRIMARY KEY,
    attempt_id TEXT NOT NULL,
    alert_type TEXT NOT NULL,
    severity TEXT NOT NULL,
    data_json TEXT,
    created_at_ms INTEGER NOT NULL,
    acknowledged INTEGER DEFAULT 0,
    acknowledged_by INTEGER,
    acknowledged_at_ms INTEGER
);
```

### API Endpoints

#### Submit Alert (Public - from client)
```http
POST /api/alerts
Content-Type: application/json

{
  "attempt_id": "attempt_12345",
  "alert_type": "debugger_detected",
  "data": {
    "timestamp": 1706184000000,
    "details": "Pause gap: 850ms"
  }
}
```

#### List Alerts (Admin)
```http
GET /admin/alerts
Authorization: Bearer {admin_token}
```
**Response:**
```json
[
  {
    "alert_id": "alert_abc123",
    "attempt_id": "attempt_12345",
    "alert_type": "debugger_detected",
    "severity": "critical",
    "data": {...},
    "created_at_ms": 1706184000000,
    "acknowledged": false
  }
]
```

#### Acknowledge Alert (Admin)
```http
POST /admin/alerts/{alert_id}/ack
Authorization: Bearer {admin_token}
```

### Implementation
- **Module**: `src/admin_alerts.rs`
- **Router**: Registered in `src/main.rs`
- **Auto-categorization**: `determine_severity(alert_type)`

---

## 9. API Reference

### Authentication Endpoints
- `GET /setup/status` - Check if system needs setup
- `POST /setup/admin` - Create first admin user
- `POST /login` - Unified login (student/admin/grader)
- `GET /me` - Get current user info with visible tabs
- `POST /logout` - Logout current session

### Exam Scheduling Endpoints
- `POST /admin/exam/:id/schedules` - Create schedule (Admin)
- `GET /admin/exam/:id/schedules` - List schedules (Admin)
- `PUT /admin/exam/:id/schedules/:schedule_id` - Update schedule (Admin)
- `DELETE /admin/exam/:id/schedules/:schedule_id` - Delete schedule (Admin)
- `GET /exam/:id/lobby` - Get lobby status (All roles)

### Grading Endpoints
- `GET /grader/exam/:id/results/anonymized` - Anonymized results (Grader/Admin)

### Alert Endpoints
- `POST /api/alerts` - Submit alert (Public)
- `GET /admin/alerts` - List alerts (Admin)
- `POST /admin/alerts/:id/ack` - Acknowledge alert (Admin)

---

## 10. Deployment Guide

### Prerequisites
- Rust 1.70+
- SQLite 3.35+
- Node.js (for any build tools, optional)

### Build Steps
```bash
# Clone repository
git clone https://github.com/Spirod1/QCM.git
cd QCM

# Build (without native ASM features)
cargo build --release --no-default-features

# Run migrations automatically on first start
./target/release/qcm_server
```

### Configuration
Edit `config/config.toml`:
```toml
[server]
host = "0.0.0.0"
port = 8080

[db]
path = "./data/qcm.db"
busy_timeout_ms = 5000

[security]
auth_mode = "header"  # or "cookie"
session_ttl_minutes = 480
```

### First-Time Setup
1. Start server
2. Navigate to `http://localhost:8080/setup/status`
3. Create admin: `POST /setup/admin` with email and password
4. Login with admin credentials
5. Configure exams and create users

### Production Considerations
- Use HTTPS (configure in `config.toml`)
- Enable rate limiting
- Configure CSP headers
- Set up backups for SQLite database
- Monitor `/admin/alerts` regularly
- Review audit logs

---

## 📊 Feature Completion Matrix

| Priority | Feature                        | Status | Files                        |
|----------|--------------------------------|--------|------------------------------|
| 0        | Compilation Fixes              | ✅     | db.rs, models.rs            |
| 1        | Unified Login                  | ✅     | auth.rs, models.rs, 015.sql |
| 2        | Role Visibility                | ✅     | models.rs, auth.rs          |
| 3        | Flexible Scheduling            | ✅     | exam_schedule.rs, 016.sql   |
| 4        | 2-Click Interface              | ✅     | exam-ui-enhancements.js     |
| 5        | Anti-Cheating (4-5 filters)    | ✅     | exam-integrity.js           |
| 6        | Anonymized Grading             | ✅     | grader.rs                   |
| 7        | Admin Alerts                   | ✅     | admin_alerts.rs, 018.sql    |

**All priorities: COMPLETE ✅**

---

## 🔐 Security Notes

1. **Authentication**: Sessions managed server-side, tokens rotated
2. **Authorization**: Role checks on ALL sensitive endpoints
3. **SQL Injection**: All queries use parameterized statements
4. **XSS Protection**: CSP headers, no inline scripts
5. **CSRF**: Token validation for cookie-based auth
6. **Rate Limiting**: Available via middleware (configure as needed)

---

## 📝 Testing Checklist

### Backend
- [ ] `cargo check --no-default-features` - No errors
- [ ] `cargo build --release --no-default-features` - Successful
- [ ] `cargo clippy` - No critical warnings
- [ ] Test unified login with email
- [ ] Test unified login with username
- [ ] Test unified login with student_id
- [ ] Test first admin setup
- [ ] Test exam scheduling (create, list, update, delete)
- [ ] Test lobby phase transitions
- [ ] Test anonymized grading results
- [ ] Test alert submission and listing

### Frontend
- [ ] Load index.html - No console errors
- [ ] Exam cards render correctly for each phase
- [ ] Schedule modal opens and closes
- [ ] Countdown updates in real-time
- [ ] Integrity system initializes
- [ ] Debugger detection works
- [ ] Mouse monitoring active
- [ ] Alerts sent to backend

---

## 🎓 Usage Examples

See `docs/unified_login_testing.md` for detailed test scenarios.

### Quick Start for Admins
1. Create first admin: `POST /setup/admin`
2. Login: `POST /login` with admin credentials
3. Schedule exam: `POST /admin/exam/{id}/schedules`
4. Monitor: `GET /admin/alerts`

### Quick Start for Students
1. Login: `POST /login` with any identifier
2. View exams: Check available exams
3. Join lobby when phase is "Lobby"
4. Start exam when phase is "Running"

---

## 📞 Support

For issues or questions:
- GitHub Issues: https://github.com/Spirod1/QCM/issues
- Documentation: See individual `.md` files in `docs/`

---

**Version**: 1.0.0  
**Last Updated**: January 25, 2026  
**Author**: QCM Development Team
