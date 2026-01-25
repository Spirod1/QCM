# Exam Runs API

## Overview

The Exam Runs API provides comprehensive management of exam sessions (runs) with scheduling, lifecycle management, and cohort-based access control. This implements CDC §4 (Change Data Capture section 4) requirements.

## Architecture

### Data Model

#### ExamRun Structure
- `run_id`: Unique identifier for the run
- `exam_version_id`: Reference to the exam version
- `cohort_id`: Optional cohort restriction
- `title`: Human-readable title for the run
- `description`: Optional description
- **Scheduling:**
  - `scheduled_start_ms`: When the exam opens (timestamp in milliseconds)
  - `scheduled_end_ms`: When the exam closes (timestamp in milliseconds)
  - `duration_override_ms`: Optional override for individual student duration
- **Status:** `scheduled` | `open` | `closed` | `cancelled`
- **Timestamps:**
  - `opened_at_ms`: When run was actually opened
  - `closed_at_ms`: When run was actually closed
- **Settings:**
  - `allow_late_start`: Allow students to start after opening
  - `late_start_grace_ms`: Grace period for late starts (default: 15 minutes)
  - `auto_open`: Automatically open at scheduled_start_ms
  - `auto_close`: Automatically close at scheduled_end_ms
- **Metadata:**
  - `created_by`: User who created the run
  - `created_at_ms`: Creation timestamp
  - `updated_at_ms`: Last update timestamp

### Run Status Lifecycle

```
SCHEDULED → OPEN → CLOSED
    ↓         ↓
    CANCELLED
```

- **SCHEDULED**: Run is created but not yet open
- **OPEN**: Students can join and take the exam
- **CLOSED**: Exam session is complete
- **CANCELLED**: Run was cancelled (can be cancelled from SCHEDULED or OPEN)

## API Endpoints

### Admin Endpoints

All admin endpoints require admin role and CSRF protection.

#### List Runs
```
GET /admin/runs
GET /admin/runs?exam_id=xxx
GET /admin/runs?cohort_id=xxx
GET /admin/runs?status=open
```

Returns array of ExamRun objects matching the filters.

#### Get Run Details
```
GET /admin/runs/:run_id
```

Returns single ExamRun object.

#### Create Run
```
POST /admin/runs
Content-Type: application/json

{
  "exam_version_id": "exam_version_uuid",
  "cohort_id": "cohort_uuid",  // optional
  "title": "Session Janvier 2026",
  "description": "Exam de mi-session",  // optional
  "scheduled_start_ms": 1706000000000,
  "scheduled_end_ms": 1706010000000,
  "duration_override_ms": null,  // optional
  "allow_late_start": true,  // default: true
  "late_start_grace_ms": 900000,  // default: 15 min
  "auto_open": true,  // default: true
  "auto_close": true  // default: true
}
```

**Validations:**
- `scheduled_end_ms` must be after `scheduled_start_ms`
- `exam_version_id` must exist
- `cohort_id` must exist if provided

#### Update Run
```
PUT /admin/runs/:run_id
Content-Type: application/json

{
  "title": "Updated Title",  // optional
  "scheduled_start_ms": 1706001000000,  // optional
  // ... any field from create except exam_version_id and cohort_id
}
```

**Restrictions:**
- Can only update runs in SCHEDULED state
- Cannot change `exam_version_id` or `cohort_id`

#### Delete Run
```
DELETE /admin/runs/:run_id
```

**Restrictions:**
- Can only delete runs in SCHEDULED state
- Cannot delete runs with existing attempts

#### Manual Actions

Open run manually:
```
POST /admin/runs/:run_id/open
```
- Changes status from SCHEDULED to OPEN
- Sets `opened_at_ms` to current time

Close run manually:
```
POST /admin/runs/:run_id/close
```
- Changes status from OPEN to CLOSED  
- Sets `closed_at_ms` to current time

Cancel run:
```
POST /admin/runs/:run_id/cancel
```
- Changes status to CANCELLED
- Can cancel SCHEDULED or OPEN runs
- Cannot cancel CLOSED or already CANCELLED runs

### Student Endpoints

Student endpoints require student role and CSRF protection.

#### List Available Runs
```
GET /student/runs
```

Returns runs that are:
- Status = OPEN
- Either no cohort restriction OR student is member of the cohort

#### Join Run
```
POST /student/runs/:run_id/join
```

Creates an attempt for the student to take the exam.

**Validations:**
- Run must be OPEN
- Student must be in cohort (if cohort is specified)
- Late start grace period must not be expired (if `allow_late_start` is true)
- Student must not already have an attempt for this run

**Response:**
```json
{
  "ok": true,
  "attempt_id": "attempt_uuid",
  "exam_version_id": "exam_version_uuid",
  "run_id": "run_uuid"
}
```

## Background Scheduler

The background scheduler runs every 30 seconds and:

1. **Auto-opens runs:**
   - Finds runs with `status='scheduled'`, `auto_open=1`, and `scheduled_start_ms <= now()`
   - Changes status to 'open' and sets `opened_at_ms`

2. **Auto-closes runs:**
   - Finds runs with `status='open'`, `auto_close=1`, and `scheduled_end_ms <= now()`
   - Changes status to 'closed' and sets `closed_at_ms`

## Database Schema

See migration `db/migrations/023_exam_runs_enhanced.sql` for the complete schema.

Key indexes:
- `idx_runs_cohort`: Fast cohort-based lookups
- `idx_runs_status`: Fast status filtering
- `idx_runs_schedule`: Scheduler queries

## Usage Examples

### Create a scheduled exam session

```bash
# Create a run for a specific cohort
curl -X POST http://localhost:8080/admin/runs \
  -H "Content-Type: application/json" \
  -H "X-CSRF-Token: $CSRF_TOKEN" \
  -H "Cookie: qcm_session=$SESSION" \
  -d '{
    "exam_version_id": "exam_version_abc123",
    "cohort_id": "cohort_xyz789",
    "title": "Midterm Exam - January 2026",
    "scheduled_start_ms": 1706000000000,
    "scheduled_end_ms": 1706007200000,
    "allow_late_start": true,
    "late_start_grace_ms": 900000,
    "auto_open": true,
    "auto_close": true
  }'
```

### Student joins an open run

```bash
# Student lists available runs
curl http://localhost:8080/student/runs \
  -H "Cookie: qcm_session=$STUDENT_SESSION"

# Student joins a run
curl -X POST http://localhost:8080/student/runs/run_abc123/join \
  -H "X-CSRF-Token: $CSRF_TOKEN" \
  -H "Cookie: qcm_session=$STUDENT_SESSION"
```

### Manual run management

```bash
# Open a run manually (before scheduled time)
curl -X POST http://localhost:8080/admin/runs/run_abc123/open \
  -H "X-CSRF-Token: $CSRF_TOKEN" \
  -H "Cookie: qcm_session=$ADMIN_SESSION"

# Close a run early
curl -X POST http://localhost:8080/admin/runs/run_abc123/close \
  -H "X-CSRF-Token: $CSRF_TOKEN" \
  -H "Cookie: qcm_session=$ADMIN_SESSION"
```

## Testing

### Integration Tests

To test the full lifecycle:

```bash
cargo test --test exam_runs_lifecycle
```

### Manual Testing

1. Start the server: `cargo run --no-default-features -- --config config/config.toml serve`
2. Initialize DB: `cargo run --no-default-features -- --config config/config.toml init`
3. Use the examples above with curl or your preferred HTTP client

## Security Considerations

- All admin endpoints are protected by admin role middleware
- All student endpoints are protected by student role middleware
- All modifying endpoints require CSRF token validation
- Cohort membership is verified before allowing students to join runs
- Late start grace periods prevent students from joining too late
- Status transitions are validated to prevent invalid state changes

## Future Enhancements

Potential future improvements:
- Email notifications for run start/end
- Automatic reminders before run start
- Analytics on run participation
- Bulk run creation from templates
- Run cloning/duplication
- Integration with calendar systems (iCal export)
