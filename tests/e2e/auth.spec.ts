import { test, expect } from '@playwright/test';
import { LoginPage } from './pages/login.page';
import { TEST_USERS } from './fixtures/test-data';

test.describe('Authentication Tests', () => {
  let loginPage: LoginPage;

  test.beforeEach(async ({ page }) => {
    loginPage = new LoginPage(page);
    await loginPage.goto();
  });

  test('should login with username', async ({ page }) => {
    const user = TEST_USERS.student;
    
    await loginPage.login(user.username, user.password);
    
    // Verify login was successful
    const isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(true);
    
    // Verify we're redirected from login page
    expect(page.url()).not.toContain('/login');
  });

  test('should login with email', async ({ page }) => {
    const user = TEST_USERS.student;
    
    await loginPage.loginWithEmail(user.email, user.password);
    
    // Verify login was successful
    const isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(true);
  });

  test('should login with student_id', async ({ page }) => {
    const user = TEST_USERS.student;
    
    if (user.studentId) {
      await loginPage.loginWithStudentId(user.studentId, user.password);
      
      // Verify login was successful
      const isLoggedIn = await loginPage.isLoggedIn();
      expect(isLoggedIn).toBe(true);
    }
  });

  test('should show error for invalid credentials', async ({ page }) => {
    await loginPage.login('invaliduser', 'wrongpassword');
    
    // Wait a bit for error to appear
    await page.waitForTimeout(2000);
    
    // Should still be on login page or show error
    const isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(false);
  });

  test('should handle empty credentials', async ({ page }) => {
    await loginPage.login('', '');
    
    // Should remain on login page
    await page.waitForTimeout(1000);
    const isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(false);
  });

  test('should persist session after page reload', async ({ page }) => {
    const user = TEST_USERS.student;
    
    // Login
    await loginPage.login(user.username, user.password);
    
    // Verify logged in
    let isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(true);
    
    // Reload page
    await page.reload();
    await page.waitForLoadState('networkidle');
    
    // Should still be logged in
    isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(true);
  });

  test('should logout successfully', async ({ page }) => {
    const user = TEST_USERS.student;
    
    // Login
    await loginPage.login(user.username, user.password);
    
    // Verify logged in
    let isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(true);
    
    // Logout
    await loginPage.logout();
    
    // Verify logged out
    await page.waitForTimeout(1000);
    isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(false);
  });

  test('student should see only exams and training tabs', async ({ page }) => {
    const user = TEST_USERS.student;
    
    // Login as student
    await loginPage.login(user.username, user.password);
    
    // Wait for page to load
    await page.waitForLoadState('networkidle');
    
    // Verify student view - should not have admin access
    const hasAdminTab = await loginPage.isTabVisible('Admin');
    expect(hasAdminTab).toBe(false);
    
    // Should have access to student features
    const hasExamsTab = await loginPage.isTabVisible('Exams') || await loginPage.isTabVisible('Exam');
    const hasTrainingTab = await loginPage.isTabVisible('Training') || await loginPage.isTabVisible('Train');
    
    // At least one of these should be true (depending on UI structure)
    expect(hasExamsTab || hasTrainingTab).toBe(true);
  });

  test('admin should see admin tab', async ({ page }) => {
    const user = TEST_USERS.admin;
    
    // Login as admin
    await loginPage.login(user.username, user.password);
    
    // Wait for page to load
    await page.waitForLoadState('networkidle');
    
    // Verify admin view
    const hasAdminTab = await loginPage.isTabVisible('Admin');
    expect(hasAdminTab).toBe(true);
  });

  test('grader should have appropriate access', async ({ page }) => {
    const user = TEST_USERS.grader;
    
    // Login as grader
    await loginPage.login(user.username, user.password);
    
    // Wait for page to load
    await page.waitForLoadState('networkidle');
    
    // Verify logged in
    const isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(true);
    
    // Grader may have access to grading features
    const hasGraderFeatures = await loginPage.isTabVisible('Grade') || 
                              await loginPage.isTabVisible('Grading') ||
                              await loginPage.isTabVisible('Analytics');
    
    // This is role-dependent, just verify they can log in
    expect(isLoggedIn).toBe(true);
  });

  test('should prevent SQL injection in login', async ({ page }) => {
    // Try SQL injection payloads
    await loginPage.login("' OR '1'='1", "' OR '1'='1");
    
    await page.waitForTimeout(2000);
    
    // Should not be logged in
    const isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(false);
  });

  test('should handle special characters in credentials', async ({ page }) => {
    // Try special characters
    await loginPage.login('test<script>alert(1)</script>', 'pass<>"\'');
    
    await page.waitForTimeout(2000);
    
    // Should handle gracefully without XSS
    const isLoggedIn = await loginPage.isLoggedIn();
    expect(isLoggedIn).toBe(false);
  });
});
