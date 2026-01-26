import { Page, Locator, expect } from '@playwright/test';

/**
 * Login Page Object
 * Handles all login-related interactions
 * Updated for unified login (no role selector)
 */
export class LoginPage {
  readonly page: Page;
  readonly identifierInput: Locator;
  readonly passwordInput: Locator;
  readonly loginButton: Locator;
  readonly errorMessage: Locator;
  readonly setupAdminButton: Locator;

  constructor(page: Page) {
    this.page = page;
    // Adjust these selectors based on actual HTML structure
    // Unified login uses a single identifier field (no role selector)
    this.identifierInput = page.locator('input[name="username"], input[id="loginUser"], input[type="text"]').first();
    this.passwordInput = page.locator('input[name="password"], input[id="loginPass"], input[type="password"]').first();
    this.loginButton = page.locator('button[type="submit"], button:has-text("Login"), button:has-text("Se connecter")').first();
    this.errorMessage = page.locator('.error, .alert-error, .alert.danger, [role="alert"]');
    this.setupAdminButton = page.locator('button:has-text("Setup"), button:has-text("Create Admin"), button:has-text("Créer le compte administrateur")');
  }

  /**
   * Navigate to login page
   */
  async goto() {
    await this.page.goto('/');
  }

  /**
   * Navigate to admin login page (deprecated - redirects to unified login)
   */
  async gotoAdminLogin() {
    await this.page.goto('/admin');
  }

  /**
   * Login with username and password (unified login - auto-detects role)
   */
  async login(identifier: string, password: string) {
    await this.identifierInput.fill(identifier);
    await this.passwordInput.fill(password);
    await this.loginButton.click();
    // Wait for navigation to complete
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Login with email (same as login - unified endpoint accepts email, username, or student_id)
   */
  async loginWithEmail(email: string, password: string) {
    await this.login(email, password);
  }

  /**
   * Login with student ID (same as login - unified endpoint accepts email, username, or student_id)
   */
  async loginWithStudentId(studentId: string, password: string) {
    await this.login(studentId, password);
  }

  /**
   * Setup first admin (when database is empty)
   */
  async setupFirstAdmin(email: string, password: string) {
    // Check if we're already on setup page or navigate
    const currentUrl = this.page.url();
    if (!currentUrl.includes('/setup') && !await this.setupAdminButton.isVisible().catch(() => false)) {
      // Try to navigate to root, which should show setup if needed
      await this.page.goto('/');
      await this.page.waitForLoadState('networkidle');
    }
    
    // Fill in admin details
    const emailInput = this.page.locator('input[id="setupEmail"], input[type="email"]').first();
    const passwordInput = this.page.locator('input[id="setupPassword"], input[type="password"]').first();
    const confirmPasswordInput = this.page.locator('input[id="setupConfirmPassword"]').first();
    
    await emailInput.fill(email);
    await passwordInput.fill(password);
    
    // Confirm password if field exists
    if (await confirmPasswordInput.count() > 0) {
      await confirmPasswordInput.fill(password);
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
