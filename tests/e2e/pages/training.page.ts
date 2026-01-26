import { Page, Locator, expect } from '@playwright/test';

/**
 * Training Page Object
 * Handles all training mode interactions
 */
export class TrainingPage {
  readonly page: Page;
  
  // Training elements
  readonly startButton: Locator;
  readonly questionText: Locator;
  readonly submitAnswerButton: Locator;
  readonly feedbackSection: Locator;
  readonly nextCardButton: Locator;
  readonly statisticsButton: Locator;
  
  // SRS review elements
  readonly reviewButton: Locator;
  readonly easyButton: Locator;
  readonly goodButton: Locator;
  readonly hardButton: Locator;
  readonly againButton: Locator;

  constructor(page: Page) {
    this.page = page;
    
    // Training
    this.startButton = page.locator('button:has-text("Start Training"), button:has-text("Begin")');
    this.questionText = page.locator('.question-text, .training-question');
    this.submitAnswerButton = page.locator('button:has-text("Submit"), button:has-text("Check Answer")');
    this.feedbackSection = page.locator('.feedback, .answer-feedback, .result');
    this.nextCardButton = page.locator('button:has-text("Next"), button:has-text("Continue")');
    this.statisticsButton = page.locator('button:has-text("Statistics"), button:has-text("Stats"), a:has-text("Stats")');
    
    // SRS review
    this.reviewButton = page.locator('button:has-text("Review"), button:has-text("Start Review")');
    this.easyButton = page.locator('button:has-text("Easy")');
    this.goodButton = page.locator('button:has-text("Good")');
    this.hardButton = page.locator('button:has-text("Hard")');
    this.againButton = page.locator('button:has-text("Again")');
  }

  /**
   * Navigate to training page
   */
  async goto() {
    await this.page.goto('/training');
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Start a training session
   */
  async startTrainingSession() {
    await this.goto();
    await this.startButton.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Answer a question in training mode
   */
  async answerQuestion(choiceIndex: number) {
    // Select answer
    const choices = this.page.locator('input[type="radio"], input[type="checkbox"]');
    await choices.nth(choiceIndex).check();
    
    // Submit answer
    await this.submitAnswerButton.click();
    
    // Wait for feedback
    await this.feedbackSection.waitFor({ state: 'visible' });
  }

  /**
   * Answer multiple choice question in training
   */
  async answerMultipleChoice(choiceIndices: number[]) {
    const choices = this.page.locator('input[type="checkbox"]');
    
    for (const index of choiceIndices) {
      await choices.nth(index).check();
    }
    
    await this.submitAnswerButton.click();
    await this.feedbackSection.waitFor({ state: 'visible' });
  }

  /**
   * Get immediate feedback text
   */
  async getFeedback(): Promise<string> {
    await this.feedbackSection.waitFor({ state: 'visible' });
    return await this.feedbackSection.textContent() || '';
  }

  /**
   * Verify immediate feedback is shown
   */
  async verifyImmediateFeedback() {
    const feedback = await this.getFeedback();
    
    // Feedback should contain either "Correct" or "Incorrect"
    expect(feedback.toLowerCase()).toMatch(/correct|incorrect|right|wrong/);
  }

  /**
   * Check if answer was correct
   */
  async isAnswerCorrect(): Promise<boolean> {
    const feedback = await this.getFeedback();
    return feedback.toLowerCase().includes('correct') || feedback.toLowerCase().includes('right');
  }

  /**
   * Proceed to next card
   */
  async goToNextCard() {
    await this.nextCardButton.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Start SRS review session
   */
  async startSRSReview() {
    await this.goto();
    await this.reviewButton.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Rate card difficulty in SRS review
   */
  async rateCard(rating: 'again' | 'hard' | 'good' | 'easy') {
    switch (rating) {
      case 'again':
        await this.againButton.click();
        break;
      case 'hard':
        await this.hardButton.click();
        break;
      case 'good':
        await this.goodButton.click();
        break;
      case 'easy':
        await this.easyButton.click();
        break;
    }
    
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * View training statistics
   */
  async viewStatistics() {
    await this.statisticsButton.click();
    await this.page.waitForLoadState('networkidle');
  }

  /**
   * Get statistics data
   */
  async getStatistics(): Promise<{
    totalCards: number;
    cardsReviewed: number;
    correctAnswers: number;
    accuracyRate: number;
  }> {
    await this.viewStatistics();
    
    // Parse statistics from page
    const totalCards = await this.parseStatValue('total', 'cards');
    const cardsReviewed = await this.parseStatValue('reviewed', 'studied');
    const correctAnswers = await this.parseStatValue('correct');
    const accuracyRate = await this.parseStatValue('accuracy', 'rate');
    
    return {
      totalCards,
      cardsReviewed,
      correctAnswers,
      accuracyRate
    };
  }

  /**
   * Helper to parse statistic values from the UI
   * Searches for elements containing any of the provided keywords and extracts numeric values
   * @param keywords - Array of keyword strings to search for in the UI (e.g., 'total', 'cards')
   * @returns The parsed numeric value, or 0 if not found
   */
  private async parseStatValue(...keywords: string[]): Promise<number> {
    for (const keyword of keywords) {
      const stat = this.page.locator(`text=/.*${keyword}.*/i`).first();
      if (await stat.count() > 0) {
        const text = await stat.textContent();
        const match = text?.match(/\d+\.?\d*/);
        if (match) {
          return parseFloat(match[0]);
        }
      }
    }
    return 0;
  }

  /**
   * Verify training statistics are displayed
   */
  async verifyStatisticsDisplayed() {
    const stats = await this.getStatistics();
    
    // At least one stat should be available
    expect(stats.totalCards + stats.cardsReviewed + stats.correctAnswers).toBeGreaterThan(0);
  }

  /**
   * Complete training session with multiple questions
   */
  async completeTrainingSession(answers: number[], expectedCorrect: number) {
    await this.startTrainingSession();
    
    let correctCount = 0;
    
    for (const answer of answers) {
      await this.answerQuestion(answer);
      
      if (await this.isAnswerCorrect()) {
        correctCount++;
      }
      
      // Go to next card if available
      if (await this.nextCardButton.count() > 0) {
        await this.goToNextCard();
      }
    }
    
    // Verify expected number of correct answers
    expect(correctCount).toBe(expectedCorrect);
  }

  /**
   * Get current question text
   */
  async getCurrentQuestion(): Promise<string> {
    return await this.questionText.textContent() || '';
  }

  /**
   * Check if training session is active
   */
  async isSessionActive(): Promise<boolean> {
    return await this.questionText.count() > 0;
  }

  /**
   * Get number of cards remaining in session
   */
  async getCardsRemaining(): Promise<number> {
    const indicator = this.page.locator('.cards-remaining, .progress');
    if (await indicator.count() > 0) {
      const text = await indicator.textContent();
      const match = text?.match(/\d+/);
      return match ? parseInt(match[0]) : 0;
    }
    return 0;
  }
}
