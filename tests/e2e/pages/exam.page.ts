import { Page, Locator, expect } from '@playwright/test';

/**
 * Exam Page Object
 * Handles all exam-taking interactions
 */
export class ExamPage {
  readonly page: Page;
  
  // Lobby elements
  readonly joinButton: Locator;
  readonly lobbyStatus: Locator;
  
  // Exam elements
  readonly questionText: Locator;
  readonly nextButton: Locator;
  readonly previousButton: Locator;
  readonly submitButton: Locator;
  readonly timerDisplay: Locator;
  
  // Receipt elements
  readonly receiptNumber: Locator;

  constructor(page: Page) {
    this.page = page;
    
    // Lobby
    this.joinButton = page.locator('button:has-text("Join"), button:has-text("Enter Exam")');
    this.lobbyStatus = page.locator('.lobby-status, .waiting-message');
    
    // Exam
    this.questionText = page.locator('.question-text, .question h2, h3');
    this.nextButton = page.locator('button:has-text("Next"), button:has-text("Suivant")');
    this.previousButton = page.locator('button:has-text("Previous"), button:has-text("Précédent")');
    this.submitButton = page.locator('button:has-text("Submit"), button:has-text("Seal"), button:has-text("Finish")');
    this.timerDisplay = page.locator('.timer, .countdown, [data-testid="timer"]');
    
    // Receipt
    this.receiptNumber = page.locator('.receipt-number, .confirmation-code');
  }

  /**
   * Navigate to exams page
   */
  async goto() {
    await this.page.goto('/exams');
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Join an available exam run
   */
  async joinRun(runTitle: string) {
    await this.goto();
    
    // Find and click join button for specific run
    const runCard = this.page.locator(`text="${runTitle}"`).locator('..');
    await runCard.locator('button:has-text("Join"), a:has-text("Join")').click();
    
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Wait in lobby until exam starts
   */
  async waitInLobby(timeout: number = 30000) {
    // Wait for exam to start or timeout
    await this.page.waitForSelector('.exam-started, .question', { timeout });
  }

  /**
   * Get current question number
   */
  async getCurrentQuestionNumber(): Promise<number> {
    const questionIndicator = this.page.locator('.question-number, .current-question');
    const text = await questionIndicator.textContent();
    const match = text?.match(/\d+/);
    return match ? parseInt(match[0]) : 0;
  }

  /**
   * Answer a single choice question
   */
  async answerSingleChoice(choiceIndex: number) {
    const choices = this.page.locator('input[type="radio"]');
    await choices.nth(choiceIndex).check();
    
    // Wait for autosave
    await this.page.waitForTimeout(1000);
  }

  /**
   * Answer a multiple choice question
   */
  async answerMultipleChoice(choiceIndices: number[]) {
    const choices = this.page.locator('input[type="checkbox"]');
    
    for (const index of choiceIndices) {
      await choices.nth(index).check();
    }
    
    // Wait for autosave
    await this.page.waitForTimeout(1000);
  }

  /**
   * Navigate to next question
   */
  async goToNextQuestion() {
    await this.nextButton.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Navigate to previous question
   */
  async goToPreviousQuestion() {
    await this.previousButton.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Navigate to specific question by number
   */
  async goToQuestion(questionNumber: number) {
    const questionNav = this.page.locator(`button:has-text("${questionNumber}"), a:has-text("${questionNumber}")`);
    await questionNav.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Check if autosave is working
   */
  async verifyAutosave() {
    // Look for autosave indicator
    const autosaveIndicator = this.page.locator('.autosave, .saved, [data-testid="autosave"]');
    await autosaveIndicator.waitFor({ state: 'visible', timeout: 5000 });
  }

  /**
   * Get remaining time in seconds
   */
  async getRemainingTime(): Promise<number> {
    const timerText = await this.timerDisplay.textContent();
    
    // Parse time format (e.g., "25:30" or "01:30:45")
    const parts = timerText?.match(/\d+/g);
    if (!parts) return 0;
    
    if (parts.length === 2) {
      // MM:SS format
      return parseInt(parts[0]) * 60 + parseInt(parts[1]);
    } else if (parts.length === 3) {
      // HH:MM:SS format
      return parseInt(parts[0]) * 3600 + parseInt(parts[1]) * 60 + parseInt(parts[2]);
    }
    
    return 0;
  }

  /**
   * Verify timer is counting down
   */
  async verifyTimerCountdown() {
    const initialTime = await this.getRemainingTime();
    
    // Wait 3 seconds
    await this.page.waitForTimeout(3000);
    
    const currentTime = await this.getRemainingTime();
    
    // Timer should have decreased
    expect(currentTime).toBeLessThan(initialTime);
  }

  /**
   * Manually submit/seal the exam
   * Note: Accepts any browser confirmation dialogs automatically
   */
  async submitExam() {
    // Set up dialog handler once before clicking
    const dialogHandler = (dialog: any) => dialog.accept();
    this.page.once('dialog', dialogHandler);
    
    await this.submitButton.click();
    
    // Wait for navigation to complete
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Wait for auto-seal on time expiry
   */
  async waitForAutoSeal(timeout: number = 65000) {
    // Wait for receipt or submission confirmation
    await this.page.waitForSelector('.receipt, .confirmation, .exam-complete', { timeout });
  }

  /**
   * Simulate focus loss (violation detection)
   */
  async simulateFocusLoss() {
    // Blur the page to simulate focus loss
    await this.page.evaluate(() => {
      window.dispatchEvent(new Event('blur'));
    });
    
    // Wait for violation detection
    await this.page.waitForTimeout(1000);
  }

  /**
   * Check if violation was detected
   */
  async isViolationDetected(): Promise<boolean> {
    const violationIndicator = this.page.locator('.violation, .warning, [data-violation]');
    return await violationIndicator.count() > 0;
  }

  /**
   * Get receipt after exam submission
   */
  async getReceipt(): Promise<string> {
    await this.receiptNumber.waitFor({ state: 'visible' });
    return await this.receiptNumber.textContent() || '';
  }

  /**
   * Verify receipt is generated
   */
  async verifyReceiptGenerated() {
    const receipt = await this.getReceipt();
    expect(receipt).toBeTruthy();
    expect(receipt.length).toBeGreaterThan(0);
  }

  /**
   * Check if exam is sealed/completed
   */
  async isExamSealed(): Promise<boolean> {
    const sealedIndicator = this.page.locator('.sealed, .completed, .exam-finished');
    return await sealedIndicator.count() > 0;
  }

  /**
   * Get all available questions count
   */
  async getQuestionsCount(): Promise<number> {
    const questionNav = this.page.locator('.question-nav button, .question-list button');
    return await questionNav.count();
  }

  /**
   * Complete entire exam by answering all questions
   */
  async completeExam(answers: { questionIndex: number; answer: number | number[] }[]) {
    for (const { questionIndex, answer } of answers) {
      // Navigate to question
      await this.goToQuestion(questionIndex + 1);
      
      // Answer based on type
      if (Array.isArray(answer)) {
        await this.answerMultipleChoice(answer);
      } else {
        await this.answerSingleChoice(answer);
      }
      
      // Verify autosave
      await this.verifyAutosave();
    }
    
    // Submit exam
    await this.submitExam();
  }
}
