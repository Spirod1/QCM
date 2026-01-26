# End-to-End Testing with Playwright

This directory contains comprehensive E2E tests for the QCM platform using Playwright.

## 🎯 Test Coverage

### Authentication Tests (`auth.spec.ts`)
- ✅ Login with username, email, and student ID
- ✅ Invalid credentials handling
- ✅ Session persistence and logout
- ✅ Role-based visibility (student vs admin)
- ✅ Security tests (SQL injection, XSS prevention)

### Admin Flow Tests (`admin.spec.ts`)
- ✅ Cohort creation and management
- ✅ Member management (single + bulk CSV import)
- ✅ Exam run creation and scheduling
- ✅ Manual run open/close operations
- ✅ QCM import (JSON and CSV formats)
- ✅ QCM export and preview
- ✅ Analytics dashboard access
- ✅ Access link generation and QR codes
- ✅ User accommodation management

### Exam Flow Tests (`exam.spec.ts`)
- ✅ Student joining available runs
- ✅ Lobby phase and waiting
- ✅ Question display and navigation
- ✅ Single and multiple choice answering
- ✅ Autosave functionality
- ✅ Timer display and countdown
- ✅ Manual exam submission (seal)
- ✅ Violation detection (focus loss)
- ✅ Receipt generation

### Training Flow Tests (`training.spec.ts`)
- ✅ Training session start
- ✅ Question answering with immediate feedback
- ✅ SRS review card ratings
- ✅ Training statistics viewing
- ✅ Progress persistence

## 📁 Project Structure

```
tests/e2e/
├── fixtures/
│   └── test-data.ts          # Test users, exam data, fixtures
├── pages/
│   ├── login.page.ts         # Login page object
│   ├── admin.page.ts         # Admin dashboard page object
│   ├── exam.page.ts          # Exam interface page object
│   └── training.page.ts      # Training interface page object
├── auth.spec.ts              # Authentication tests
├── admin.spec.ts             # Admin operations tests
├── exam.spec.ts              # Exam flow tests
└── training.spec.ts          # Training flow tests
```

## 🚀 Getting Started

### Prerequisites

- Node.js 18 or higher
- Rust and Cargo (for building the QCM server)
- The QCM server must be built and initialized

### Installation

1. Install Node.js dependencies:
```bash
npm install
```

2. Install Playwright browsers:
```bash
npm run playwright:install
```

3. Build and initialize the QCM server:
```bash
# Build the server
cargo build --release

# Copy binary to bin directory
mkdir -p bin
cp target/release/qcm_server bin/qcm_server.exe

# Initialize database and create test users
bin/qcm_server.exe --config config/config.toml init
```

## 🧪 Running Tests

### Run all tests
```bash
npm run test:e2e
```

### Run tests with UI mode (interactive)
```bash
npm run test:e2e:ui
```

### Run tests in debug mode
```bash
npm run test:e2e:debug
```

### Run tests in headed mode (see browser)
```bash
npm run test:e2e:headed
```

### Run tests for specific browser
```bash
npm run test:e2e:chromium
npm run test:e2e:firefox
npm run test:e2e:webkit
```

### Run specific test file
```bash
npx playwright test auth.spec.ts
npx playwright test admin.spec.ts
npx playwright test exam.spec.ts
npx playwright test training.spec.ts
```

### Run tests matching a pattern
```bash
npx playwright test --grep "login"
npx playwright test --grep "cohort"
```

## 📊 Test Reports

After running tests, view the HTML report:
```bash
npx playwright show-report
```

The report includes:
- Test results summary
- Screenshots of failures
- Video recordings of failed tests
- Detailed traces for debugging

## 🔧 Configuration

Test configuration is in `playwright.config.ts`. Key settings:

- **Base URL**: `http://127.0.0.1:8080`
- **Browsers**: Chromium, Firefox, WebKit
- **Timeouts**: 
  - Test timeout: 60 seconds
  - Action timeout: 10 seconds
  - Navigation timeout: 30 seconds
- **Screenshots**: Captured on failure
- **Videos**: Recorded on failure
- **Trace**: Collected on first retry

### Server Configuration

The tests expect the QCM server to be available at `http://127.0.0.1:8080`. The Playwright configuration automatically starts the server using:

```bash
bin/qcm_server.exe --config config/config.toml serve
```

The server is started before tests run and stopped after tests complete.

## 👤 Test Users

Default test users (created by `init` command):

| Username | Email | Password | Role | Student ID |
|----------|-------|----------|------|------------|
| admin | admin@example.com | admin123! | Admin | - |
| grader | grader@example.com | grader123! | Grader | - |
| student | student@example.com | student123! | Student | STU001 |
| student2 | student2@example.com | student123! | Student | STU002 |

These credentials are defined in `fixtures/test-data.ts`.

## 🎭 Page Object Model

Tests use the Page Object Model (POM) pattern for maintainability:

### LoginPage
- `login(username, password)` - Login with credentials
- `loginWithEmail(email, password)` - Login using email
- `loginWithStudentId(id, password)` - Login using student ID
- `logout()` - Logout current user
- `isLoggedIn()` - Check if user is logged in

### AdminPage
- `createCohort(name, description)` - Create new cohort
- `addMemberToCohort(cohort, username)` - Add member to cohort
- `importMembersCSV(cohort, csv)` - Bulk import members
- `createExamRun(title, start, end)` - Create exam run
- `openRun(title)` / `closeRun(title)` - Manage runs
- `importQCMJSON(json)` / `importQCMCSV(csv)` - Import QCMs
- `exportQCM(title)` - Export QCM
- `viewAnalytics()` - View analytics dashboard

### ExamPage
- `joinRun(title)` - Join an exam run
- `answerSingleChoice(index)` - Answer single choice question
- `answerMultipleChoice(indices)` - Answer multiple choice question
- `goToNextQuestion()` / `goToPreviousQuestion()` - Navigate
- `submitExam()` - Submit/seal exam
- `getReceipt()` - Get receipt after submission

### TrainingPage
- `startTrainingSession()` - Start training
- `answerQuestion(index)` - Answer question
- `getFeedback()` - Get immediate feedback
- `rateCard(rating)` - Rate SRS card
- `viewStatistics()` - View training statistics

## 🐛 Debugging Tests

### Debug a specific test
```bash
npx playwright test auth.spec.ts --debug
```

### Generate trace for a test
```bash
npx playwright test --trace on
```

### View trace
```bash
npx playwright show-trace trace.zip
```

### Use Playwright Inspector
The debug mode opens the Playwright Inspector, allowing you to:
- Step through tests
- Inspect page elements
- View console logs
- See network requests

## 🔄 CI/CD Integration

Tests run automatically on:
- Push to `main` or `develop` branches
- Pull requests to `main` or `develop`
- Manual workflow dispatch

See `.github/workflows/e2e.yml` for CI configuration.

### Artifacts

On test failure, the following artifacts are uploaded:
- HTML test report (30 days retention)
- Video recordings (7 days retention)
- Screenshots (7 days retention)

## 📝 Writing New Tests

### Basic test structure:
```typescript
import { test, expect } from '@playwright/test';
import { LoginPage } from './pages/login.page';

test.describe('My Feature Tests', () => {
  let loginPage: LoginPage;

  test.beforeEach(async ({ page }) => {
    loginPage = new LoginPage(page);
    await loginPage.goto();
  });

  test('should do something', async ({ page }) => {
    // Your test code here
    await loginPage.login('username', 'password');
    expect(await loginPage.isLoggedIn()).toBe(true);
  });
});
```

### Best Practices:
1. Use Page Object Model for all page interactions
2. Add proper waits for async operations
3. Include cleanup between tests if needed
4. Use descriptive test names
5. Add assertions to verify expected behavior
6. Handle dynamic content appropriately
7. Use test.skip() for tests that require specific setup

## 🛠️ Troubleshooting

### Tests fail with "Target closed"
- Ensure the QCM server is running
- Check that the server is accessible at `http://127.0.0.1:8080`
- Increase timeout values in playwright.config.ts

### Tests time out
- Increase the test timeout in playwright.config.ts
- Check server logs for errors
- Ensure database is properly initialized

### Server fails to start
- Build the server: `cargo build --release`
- Initialize database: `bin/qcm_server.exe init`
- Check `config/config.toml` is present

### Browser installation fails
- Run: `npx playwright install --with-deps`
- On Linux, install system dependencies: `npx playwright install-deps`

## 📚 Resources

- [Playwright Documentation](https://playwright.dev)
- [Playwright Best Practices](https://playwright.dev/docs/best-practices)
- [Page Object Model](https://playwright.dev/docs/pom)
- [Debugging Tests](https://playwright.dev/docs/debug)

## 🤝 Contributing

When adding new tests:
1. Follow the existing test structure
2. Use the Page Object Model pattern
3. Add tests to appropriate spec files
4. Update this README if adding new features
5. Ensure tests pass locally before submitting PR
6. Add proper documentation and comments

## ✅ Test Coverage Goals

Current test suite covers:
- ✅ Authentication flows
- ✅ Admin operations
- ✅ Exam taking flows
- ✅ Training mode
- ✅ Role-based access control
- ✅ Basic security testing

The test suite aims for 100% coverage of critical user journeys and CDC compliance requirements.
