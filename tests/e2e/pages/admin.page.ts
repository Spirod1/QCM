import { Page, Locator, expect } from '@playwright/test';

/**
 * Admin Page Object
 * Handles all admin dashboard interactions
 */
export class AdminPage {
  readonly page: Page;
  
  // Navigation
  readonly adminTab: Locator;
  readonly cohortsTab: Locator;
  readonly runsTab: Locator;
  readonly importTab: Locator;
  readonly analyticsTab: Locator;
  readonly accessTab: Locator;

  constructor(page: Page) {
    this.page = page;
    
    // Navigation tabs
    this.adminTab = page.locator('a:has-text("Admin"), button:has-text("Admin")');
    this.cohortsTab = page.locator('a:has-text("Cohorts"), button:has-text("Cohorts")');
    this.runsTab = page.locator('a:has-text("Runs"), button:has-text("Runs")');
    this.importTab = page.locator('a:has-text("Import"), button:has-text("Import")');
    this.analyticsTab = page.locator('a:has-text("Analytics"), button:has-text("Analytics")');
    this.accessTab = page.locator('a:has-text("Access"), button:has-text("Access")');
  }

  /**
   * Navigate to admin dashboard
   */
  async goto() {
    await this.page.goto('/admin');
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Navigate to cohorts section
   */
  async gotoCohorts() {
    await this.cohortsTab.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Create a new cohort
   */
  async createCohort(name: string, description: string) {
    await this.gotoCohorts();
    
    // Click create cohort button
    const createButton = this.page.locator('button:has-text("Create Cohort"), button:has-text("New Cohort"), button:has-text("Add Cohort")');
    await createButton.click();
    
    // Fill cohort form
    await this.page.locator('input[name="name"], input[placeholder*="name"]').fill(name);
    await this.page.locator('input[name="description"], textarea[name="description"]').fill(description);
    
    // Submit form
    const submitButton = this.page.locator('button[type="submit"], button:has-text("Create"), button:has-text("Save")');
    await submitButton.click();
    
    // Wait for success
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Add a single member to cohort
   */
  async addMemberToCohort(cohortName: string, username: string) {
    await this.gotoCohorts();
    
    // Find and select cohort
    await this.page.locator(`text="${cohortName}"`).click();
    
    // Click add member
    const addMemberButton = this.page.locator('button:has-text("Add Member"), button:has-text("Add User")');
    await addMemberButton.click();
    
    // Enter username
    await this.page.locator('input[name="username"], input[placeholder*="username"]').fill(username);
    
    // Submit
    const submitButton = this.page.locator('button:has-text("Add"), button[type="submit"]');
    await submitButton.click();
    
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Bulk import members from CSV
   */
  async importMembersCSV(cohortName: string, csvContent: string) {
    await this.gotoCohorts();
    
    // Select cohort
    await this.page.locator(`text="${cohortName}"`).click();
    
    // Click import button
    const importButton = this.page.locator('button:has-text("Import"), button:has-text("Bulk Import")');
    await importButton.click();
    
    // Upload CSV or paste content
    const fileInput = this.page.locator('input[type="file"]');
    if (await fileInput.count() > 0) {
      // Create a temporary file and upload
      const buffer = Buffer.from(csvContent);
      await fileInput.setInputFiles({
        name: 'members.csv',
        mimeType: 'text/csv',
        buffer: buffer,
      });
    } else {
      // Paste into textarea
      const textarea = this.page.locator('textarea');
      await textarea.fill(csvContent);
    }
    
    // Submit
    const submitButton = this.page.locator('button:has-text("Import"), button[type="submit"]');
    await submitButton.click();
    
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Create an exam run
   */
  async createExamRun(examTitle: string, startTime?: string, endTime?: string) {
    // Navigate to runs
    await this.runsTab.click();
    await this.page.waitForLoadState('networkidle');
    
    // Click create run
    const createButton = this.page.locator('button:has-text("Create Run"), button:has-text("New Run")');
    await createButton.click();
    
    // Fill form
    await this.page.locator('input[name="title"], select[name="exam"]').fill(examTitle);
    
    if (startTime) {
      await this.page.locator('input[name="start_time"], input[type="datetime-local"]').first().fill(startTime);
    }
    
    if (endTime) {
      await this.page.locator('input[name="end_time"], input[type="datetime-local"]').last().fill(endTime);
    }
    
    // Submit
    const submitButton = this.page.locator('button[type="submit"], button:has-text("Create")');
    await submitButton.click();
    
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Open a run manually
   */
  async openRun(runTitle: string) {
    await this.runsTab.click();
    await this.page.waitForLoadState('networkidle');
    
    // Find run and click open
    const runRow = this.page.locator(`text="${runTitle}"`).locator('..');
    await runRow.locator('button:has-text("Open"), button:has-text("Start")').click();
    
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Close a run manually
   */
  async closeRun(runTitle: string) {
    await this.runsTab.click();
    await this.page.waitForLoadState('networkidle');
    
    // Find run and click close
    const runRow = this.page.locator(`text="${runTitle}"`).locator('..');
    await runRow.locator('button:has-text("Close"), button:has-text("End")').click();
    
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Import QCM from JSON
   */
  async importQCMJSON(jsonContent: string) {
    await this.importTab.click();
    await this.page.waitForLoadState('networkidle');
    
    // Select JSON format
    const formatSelect = this.page.locator('select[name="format"], input[value="json"]');
    if (await formatSelect.count() > 0) {
      await formatSelect.click();
    }
    
    // Upload or paste JSON
    const fileInput = this.page.locator('input[type="file"]');
    if (await fileInput.count() > 0) {
      const buffer = Buffer.from(jsonContent);
      await fileInput.setInputFiles({
        name: 'qcm.json',
        mimeType: 'application/json',
        buffer: buffer,
      });
    } else {
      const textarea = this.page.locator('textarea');
      await textarea.fill(jsonContent);
    }
    
    // Submit
    const importButton = this.page.locator('button:has-text("Import"), button[type="submit"]');
    await importButton.click();
    
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Import QCM from CSV
   */
  async importQCMCSV(csvContent: string) {
    await this.importTab.click();
    await this.page.waitForLoadState('networkidle');
    
    // Select CSV format
    const formatSelect = this.page.locator('select[name="format"], input[value="csv"]');
    if (await formatSelect.count() > 0) {
      await formatSelect.click();
    }
    
    // Upload or paste CSV
    const fileInput = this.page.locator('input[type="file"]');
    if (await fileInput.count() > 0) {
      const buffer = Buffer.from(csvContent);
      await fileInput.setInputFiles({
        name: 'qcm.csv',
        mimeType: 'text/csv',
        buffer: buffer,
      });
    } else {
      const textarea = this.page.locator('textarea');
      await textarea.fill(csvContent);
    }
    
    // Submit
    const importButton = this.page.locator('button:has-text("Import"), button[type="submit"]');
    await importButton.click();
    
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Export QCM
   */
  async exportQCM(examTitle: string) {
    await this.page.goto('/admin');
    
    // Find exam and click export
    const examRow = this.page.locator(`text="${examTitle}"`).locator('..');
    await examRow.locator('button:has-text("Export"), a:has-text("Export")').click();
    
    // Wait for download
    const downloadPromise = this.page.waitForEvent('download');
    const download = await downloadPromise;
    
    return download;
  }

  /**
   * Preview QCM
   */
  async previewQCM(examTitle: string) {
    await this.page.goto('/admin');
    
    // Find exam and click preview
    const examRow = this.page.locator(`text="${examTitle}"`).locator('..');
    await examRow.locator('button:has-text("Preview"), a:has-text("Preview")').click();
    
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * View analytics dashboard
   */
  async viewAnalytics() {
    await this.analyticsTab.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Create access link
   */
  async createAccessLink(cohortName: string) {
    await this.accessTab.click();
    await this.page.waitForLoadState('networkidle');
    
    // Create access link
    const createButton = this.page.locator('button:has-text("Create Link"), button:has-text("Generate Link")');
    await createButton.click();
    
    // Select cohort
    await this.page.locator('select[name="cohort"]').selectOption({ label: cohortName });
    
    // Submit
    const submitButton = this.page.locator('button[type="submit"], button:has-text("Create")');
    await submitButton.click();
    
    await this.page.waitForLoadState('networkidle');
    
    // Get the generated link
    const linkElement = this.page.locator('input[readonly], code, .access-link');
    return await linkElement.textContent();
  }

  /**
   * Generate QR code for access link
   */
  async generateQRCode(accessLink: string) {
    await this.accessTab.click();
    await this.page.waitForLoadState('networkidle');
    
    // Find link and generate QR
    const linkRow = this.page.locator(`text="${accessLink}"`).locator('..');
    await linkRow.locator('button:has-text("QR Code"), button:has-text("Generate QR")').click();
    
    // Wait for QR code to appear
    const qrCode = this.page.locator('img[alt*="QR"], canvas, .qr-code');
    await qrCode.waitFor({ state: 'visible' });
    
    return qrCode;
  }

  /**
   * Manage user accommodations
   */
  async setUserAccommodation(username: string, accommodationType: string, value: string) {
    await this.page.goto('/admin/accommodations');
    
    // Find user
    await this.page.locator('input[placeholder*="Search"], input[name="search"]').fill(username);
    await this.page.keyboard.press('Enter');
    
    // Click on user
    await this.page.locator(`text="${username}"`).click();
    
    // Set accommodation
    await this.page.locator(`select[name="${accommodationType}"], input[name="${accommodationType}"]`).fill(value);
    
    // Save
    const saveButton = this.page.locator('button:has-text("Save"), button[type="submit"]');
    await saveButton.click();
    
    await this.page.waitForLoadState('networkidle');
  }
}
