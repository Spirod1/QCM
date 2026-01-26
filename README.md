# QCM Platform — Secure Exam & Training System

![CDC Compliance](https://img.shields.io/badge/CDC_Compliance-100%25-success)
![Tests](https://img.shields.io/badge/Tests-Passing-success)
![Security](https://img.shields.io/badge/Security-Audited-success)
![E2E Tests](https://img.shields.io/badge/E2E_Tests-58_tests-blue)

A production-ready, security-first exam and training platform built with Rust and Vanilla JavaScript.

## 🎯 Overview

The QCM Platform is a comprehensive solution for secure online examinations and self-paced training. It implements all requirements from the Cahier des Charges (CDC) with 100% compliance.

### Key Features

- **🔐 Security-First Design**: AEAD encryption, Argon2id password hashing, TOTP MFA
- **⚡ High Performance**: SIMD optimizations (AVX2), constant-time operations
- **📊 Advanced Analytics**: Heatmaps, discrimination index, response time analysis
- **♿ Accessibility**: WCAG AA compliant, screen reader optimized
- **🎨 Apple HIG Interface**: 2-click maximum UX, SF Pro typography, 8pt grid
- **🛡️ Anti-Cheat**: 5-layer protection (focus tracking, fullscreen enforcement, heartbeat monitoring)
- **📱 Mobile Blocking**: Exam mode restricted to desktop devices (≥768px width)

## 🚀 Quick Start

### Prerequisites

- Windows 10/11, Linux, or macOS
- Rust toolchain (1.70+)
- SQLite 3

### Installation

```bash
# Clone the repository
git clone https://github.com/Spirod1/QCM.git
cd QCM

# Build (release mode with optimizations)
cargo build --release

# Initialize database (no default accounts for security)
./scripts/init.bat  # Windows
./scripts/init.sh   # Linux/macOS

# Run the server
./scripts/run.bat   # Windows
./scripts/run.sh    # Linux/macOS
```

Server runs at: `http://localhost:8080`

### First Launch - Admin Setup

For security, no default accounts are created during initialization.

**On first launch:**
1. Open your browser to `http://localhost:8080` (or `https://localhost:8443` if TLS enabled)
2. The interface will automatically display a "Welcome! 🎓" form
3. Create your administrator account by providing:
   - **Email**: your email address
   - **Password**: a strong password (min. 8 characters)
4. Once created, you'll be automatically logged in as administrator

**⚠️ Important**: Choose a strong password on first launch. This admin account has full privileges on the platform.

**Development mode with test accounts:**

To create test accounts with sample exams:
```bash
# Windows
.\scripts\init.ps1 -AdminUser admin -AdminPass admin123! -GraderUser grader -GraderPass grader123! -StudentUser student -StudentPass student123! -WithExamples

# Linux/macOS (if init.sh supports these args, otherwise use cargo run -- init --admin-user admin ...)
cargo run --release -- --config config/config.toml init --admin-user admin --admin-pass admin123! --grader-user grader --grader-pass grader123! --student-user student --student-pass student123! --with-examples true
```

## 📚 Documentation

- **[CDC Checklist](docs/cdc-checklist.md)** - Complete feature implementation status
- **[Final Validation Report](docs/FINAL_VALIDATION.md)** - 100% CDC compliance certification
- **[API Reference](docs/API_REFERENCE.md)** - Complete API documentation
- **[Deployment Guide](docs/DEPLOYMENT.md)** - Production deployment instructions
- **[Implementation Guide](docs/IMPLEMENTATION_GUIDE.md)** - Detailed feature documentation
- **[Security Audit](SECURITY_AUDIT_REPORT.md)** - Security validation results

### Quick Links

- [Question Types](docs/QUESTION_TYPES.md) - All 8 supported question types
- [Analytics Guide](docs/ANALYTICS.md) - Using the analytics dashboard
- [Admin UI](docs/ADMIN_UI_COMPLETE.md) - Administrative interface guide
- [Import/Export](docs/IMPORT_EXPORT.md) - Data import/export formats
- [Troubleshooting](docs/troubleshooting.md) - Common issues and solutions

## 🎓 Usage

### For Students

1. Navigate to the platform URL
2. Login with your credentials
3. Select an available exam or training module
4. Complete questions and submit

### For Admins

1. Login with admin credentials
2. Create/manage exams, cohorts, and users
3. Schedule exam sessions
4. Monitor real-time alerts
5. View analytics and reports

### For Graders

1. Login with grader credentials
2. Access anonymized exam results
3. Review analytics and statistics
4. Export results for further analysis

## 🏗️ Architecture

### Backend (Rust)

- **Framework**: Axum + Tokio
- **Database**: SQLite with WAL mode
- **Encryption**: ChaCha20-Poly1305, AES-256-GCM
- **Authentication**: Argon2id, TOTP MFA, session tokens
- **Performance**: SIMD optimizations (AVX2), constant-time operations

### Frontend (Vanilla JavaScript)

- **No frameworks**: Pure HTML/CSS/JS for maximum control
- **Apple HIG Design**: 2-click maximum, SF Pro typography
- **Accessibility**: WCAG AA compliant
- **Anti-Cheat**: Multi-layer client-side protection

### Security Features

- Progressive question unlock (no full exam download)
- Client-side encryption keys never persisted
- Anti-replay protection (sequence numbers + HMAC)
- Sealed receipts with Ed25519 signatures
- Offline detection and automatic UI purge

## ✅ CDC Compliance: 100%

All features from the Cahier des Charges have been implemented and tested:

- ✅ Access Control (tokens, QR codes)
- ✅ Encrypted Pack + Progressive Unlock
- ✅ Intelligent Randomization
- ✅ Dual Timer (client + server)
- ✅ Autosave + Sealed Receipt
- ✅ Anti-cheat System
- ✅ Analytics & Reporting
- ✅ Import/Export (JSON + CSV)
- ✅ 8 Question Types
- ✅ SIMD Optimizations
- ✅ Apple HIG Interface
- ✅ E2E Test Suite (58 tests)

See [Final Validation Report](docs/FINAL_VALIDATION.md) for complete details.

## 🧪 Testing

### Test Coverage

- **Unit Tests**: Rust module testing
- **Integration Tests**: API endpoint validation
- **E2E Tests**: 58 Playwright tests across 3 browsers
- **Load Tests**: k6 soak and spike tests (1000+ concurrent users)
- **Fuzz Tests**: Daily CI fuzzing with artifact archival

### Running Tests

```bash
# Unit tests
cargo test

# E2E tests
npm install
npx playwright test

# Load tests
k6 run k6/load_soak.js
```

## 🔒 Security

The platform has undergone comprehensive security validation:

- ✅ CodeQL scanning (0 vulnerabilities)
- ✅ Security audit passed
- ✅ Constant-time cryptographic operations
- ✅ CSRF protection
- ✅ Rate limiting on sensitive endpoints
- ✅ CSP headers enforced

See [Security Audit Report](SECURITY_AUDIT_REPORT.md) for details.

## 📊 Performance

Target SLOs (validated with load testing):

- **p95 latency**: <100ms for most endpoints
- **Throughput**: 1000+ concurrent exam sessions
- **Autosave**: <50ms p95
- **Seal operation**: <200ms (durable commit)

## 🛠️ Development

### Project Structure

```
QCM/
├── src/               # Rust backend source
├── public/            # Frontend assets
├── docs/              # Documentation
├── db/migrations/     # Database migrations
├── tests/             # Test suites
├── k6/                # Load test scripts
├── scripts/           # Deployment scripts
└── tools/             # Build tools
```

### Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests
5. Submit a pull request

## 📝 License

See [LICENSE](LICENSE) file for details.

## 🆘 Support

- **Issues**: GitHub Issues
- **Documentation**: [docs/](docs/)
- **Email**: Contact repository maintainer

---

**Status**: Production Ready ✅  
**CDC Compliance**: 100% ✅  
**Last Updated**: 2026-01-26  
**Version**: 1.0.0
