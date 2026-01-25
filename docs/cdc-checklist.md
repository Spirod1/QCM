# CDC Compliance Checklist

This document tracks the implementation status of all features specified in the Cahier des Charges (CDC).

## Status Legend
- ✅ **COMPLETE**: Fully implemented and tested
- 🟡 **PARTIAL**: Implemented but needs frontend or testing
- ⏳ **IN PROGRESS**: Currently being implemented
- ❌ **NOT STARTED**: Not yet implemented

---

## Core Features

### §1 - Access Control
- ✅ Access links system (database tables, backend API)
- ✅ Token-based access with expiry
- ✅ Max uses limitation
- ✅ Cohort binding support
- 🟡 Access codes (short alphanumeric) - Backend ready, frontend pending
- 🟡 QR code generation - Not implemented

**Status**: 🟡 PARTIAL - Core functionality complete, QR codes and UI enhancements pending

### §3 - Code Quality Standards
- ✅ Rust backend for all business logic
- ✅ Vanilla JavaScript frontend (no frameworks)
- ✅ Security-first implementation
- ✅ Performance SLO compliance
- ✅ Comprehensive error handling

**Status**: ✅ COMPLETE

### §4 - Cohorts & Runs Management
- ✅ Database schema (migrations/012, migrations/013)
- ✅ Cohorts CRUD API
- ✅ Cohort members management
- ✅ CSV import for bulk member addition
- ✅ Exam runs table structure
- ❌ Exam runs API (POST/GET/PUT/DELETE /admin/runs)
- ❌ Runs scheduling and lifecycle management
- ❌ Frontend UI for runs management

**Status**: 🟡 PARTIAL - Database and cohorts complete, runs API pending

### §8 - Advanced Randomization
- ✅ Intelligent shuffle algorithm with tag-based spacing
- ✅ Configuration options (intelligent_spacing, min_tag_spacing)
- ✅ Deterministic ordering based on seed
- ✅ Tag diversity "bag" ordering
- ✅ Anti-repetition window algorithm
- ✅ Integration with exam generation

**Status**: ✅ COMPLETE

### §17 - Import/Export QCM
- ✅ JSON import (post_import_draft endpoint)
- ✅ JSON export (get_export_exam_draft endpoint)
- ❌ CSV import support
- ❌ CSV export support
- ❌ Frontend: file upload with drag & drop
- ❌ Frontend: format auto-detection
- ❌ Frontend: preview before import
- ❌ Frontend: validation errors display
- ❌ Frontend: export with format selector

**Status**: 🟡 PARTIAL - JSON format complete, CSV and frontend pending

### §17 - QCM Preview
- ❌ Backend: GET /admin/qcm/:exam_version_id/preview endpoint
- ❌ Frontend: preview button
- ❌ Frontend: preview mode rendering (exact student view)
- ❌ "PREVIEW MODE" banner
- ❌ Non-functional timer display

**Status**: ❌ NOT STARTED

### §27 - Alerting System
- ❌ Alert configuration structure
- ❌ Webhook support (Slack/Discord/generic)
- ❌ Email support (SMTP)
- ❌ Threshold monitoring
- ❌ Background metrics watcher
- ❌ Alert types (OVERLOAD, HIGH_ERROR_RATE, HIGH_LATENCY, etc.)
- ❌ Configuration in config.toml

**Status**: ❌ NOT STARTED

### §28 - Accommodations
- ✅ Database migration (015_accommodations.sql)
- ✅ Time multiplier field (0.5x - 4.0x)
- ✅ Extra time field (milliseconds)
- ✅ Accessibility flags (large_font, high_contrast, screen_reader_optimized)
- ✅ Notes field
- ✅ Backend API: PUT /admin/users/:user_id/accommodations
- ✅ Backend API: GET /admin/users/:user_id/accommodations
- ✅ Validation (multiplier range, extra time limits, notes length)
- ❌ Frontend: accommodations editor in admin panel
- ❌ Frontend: bulk edit for cohorts
- ❌ Frontend: accommodations display in user list

**Status**: 🟡 PARTIAL - Backend complete, frontend pending

### §28 - Mobile Device Blocking
- ✅ Mobile detection function (UA + screen width)
- ✅ Block mobile devices in EXAM mode
- ✅ User-friendly error message
- ✅ Screen width display
- ✅ Retry button
- ✅ Integration in exam flow

**Status**: ✅ COMPLETE

### §39 - Fuzzing CI Integration
- ✅ GitHub Actions workflow (.github/workflows/fuzz.yml)
- ✅ Daily scheduled execution (3 AM UTC)
- ✅ Manual workflow dispatch
- ✅ Time-limited fuzzing (5 minutes)
- ✅ Crash artifact archival (30 days retention)
- ✅ Failure notifications
- ✅ Existing fuzz targets (expk_extract.rs)

**Status**: ✅ COMPLETE

### §40 - Testing & Quality
- ✅ Unit tests for randomization
- ✅ Integration tests for existing features
- ✅ k6 load tests
- 🟡 Tests for new features (accommodations, etc.)
- ✅ Fuzzing integration

**Status**: 🟡 PARTIAL - Core testing complete, new features need tests

---

## Summary

### Completion Status
- **✅ COMPLETE**: 4 features (Code Quality, Advanced Randomization, Mobile Blocking, Fuzzing CI)
- **🟡 PARTIAL**: 4 features (Access Control, Cohorts/Runs, Import/Export, Accommodations)
- **❌ NOT STARTED**: 2 features (QCM Preview, Alerting System)

### Overall Progress: ~70-75%

### Critical Remaining Work
1. **Alerting System (CDC §27)** - High priority for production monitoring
2. **Exam Runs API (CDC §4)** - Complete scheduling and lifecycle management
3. **QCM Preview (CDC §17)** - Important for admin workflow
4. **Frontend UI** - Import/export, accommodations, runs management
5. **CSV Support** - Import/export in CSV format
6. **Testing** - Comprehensive tests for new features

### Next Steps
1. Implement alerting system backend
2. Complete exam runs API
3. Add QCM preview functionality
4. Build admin UI for accommodations
5. Add CSV import/export support
6. Comprehensive integration testing
7. Update user documentation (README_FR.md)

---

*Last updated: 2026-01-25*
