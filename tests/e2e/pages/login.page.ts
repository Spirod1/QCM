import { Page, Locator, expect } from '@playwright/test';

/**
 * Login Page Object
 * Handles all login-related interactions
 */
export class LoginPage {
  readonly page: Page;
  readonly usernameInput: Locator;
  readonly passwordInput: Locator;
  readonly loginButton: Locator;
  readonly errorMessage: Locator;
  readonly setupAdminButton: Locator;

  constructor(page: Page) {
    this.page = page;
    // Adjust these selectors based on actual HTML structure
    this.usernameInput = page.locator('input[name="username"], input[type="text"]').first();
    this.passwordInput = page.locator('input[name="password"], input[type="password"]').first();
    this.loginButton = page.locator('button[type="submit"], button:has-text("Login"), button:has-text("Se connecter")').first();
    this.errorMessage = page.locator('.error, .alert-error, [role="alert"]');
    this.setupAdminButton = page.locator('button:has-text("Setup"), button:has-text("Create Admin")');
  }

  /**
   * Navigate to login page
   */
  async goto() {
    await this.page.goto('/');
  }

  /**
   * Navigate to admin login page
   */
  async gotoAdminLogin() {
    await this.page.goto('/admin');
  }

  /**
   * Login with username and password
   */
  async login(username: string, password: string) {
    await this.usernameInput.fill(username);
    await this.passwordInput.fill(password);
    await this.loginButton.click();
    // Wait for navigation to complete
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Login with email
   */
  async loginWithEmail(email: string, password: string) {
    await this.usernameInput.fill(email);
    await this.passwordInput.fill(password);
    await this.loginButton.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Login with student ID
   */
  async loginWithStudentId(studentId: string, password: string) {
    await this.usernameInput.fill(studentId);
    await this.passwordInput.fill(password);
    await this.loginButton.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Setup first admin (when database is empty)
   */
  async setupFirstAdmin(username: string, email: string, password: string) {
    // Navigate to setup page
    await this.page.goto('/setup/admin');
    
    // Fill in admin details
    await this.page.locator('input[name="username"]').fill(username);
    await this.page.locator('input[name="email"]').fill(email);
    await this.page.locator('input[name="password"]').fill(password);
    
    // Confirm password if required
    const confirmPassword = this.page.locator('input[name="confirm_password"], input[name="password_confirm"]');
    if (await confirmPassword.count() > 0) {
      await confirmPassword.fill(password);
    }
    
    await this.setupAdminButton.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Check if login was successful
   */
  async isLoggedIn(): Promise<boolean> {
    // Check for indicators that user is logged in
    // This could be presence of logout button, user menu, etc.
    const logoutButton = this.page.locator('button:has-text("Logout"), button:has-text("Déconnexion"), a:has-text("Logout")');
    return await logoutButton.count() > 0;
  }

  /**
   * Get error message text
   */
  async getErrorMessage(): Promise<string> {
    await this.errorMessage.waitFor({ state: 'visible', timeout: 5000 });
    return await this.errorMessage.textContent() || '';
  }

  /**
   * Logout
   */
  async logout() {
    const logoutButton = this.page.locator('button:has-text("Logout"), button:has-text("Déconnexion"), a:has-text("Logout")');
    await logoutButton.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Check if specific tab is visible (for role-based visibility testing)
   */
  async isTabVisible(tabName: string): Promise<boolean> {
    const tab = this.page.locator(`a:has-text("${tabName}"), button:has-text("${tabName}"), [role="tab"]:has-text("${tabName}")`);
    return await tab.count() > 0;
  }

  /**
   * Verify role-based visibility
   */
  async verifyStudentView() {
    // Students should only see Exams and Training tabs
    await expect(await this.isTabVisible('Exams')).toBe(true);
    await expect(await this.isTabVisible('Training')).toBe(true);
    
    // Students should not see Admin tab
    await expect(await this.isTabVisible('Admin')).toBe(false);
  }

  /**
   * Verify admin has full access
   */
  async verifyAdminView() {
    // Admin should see all tabs
    await expect(await this.isTabVisible('Admin')).toBe(true);
  }
}
