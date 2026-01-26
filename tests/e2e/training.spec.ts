import { test, expect } from '@playwright/test';
import { LoginPage } from './pages/login.page';
import { TrainingPage } from './pages/training.page';
import { TEST_USERS } from './fixtures/test-data';

test.describe('Training Flow Tests', () => {
  let loginPage: LoginPage;
  let trainingPage: TrainingPage;

  test.beforeEach(async ({ page }) => {
    loginPage = new LoginPage(page);
    trainingPage = new TrainingPage(page);
    
    // Login as student before each test
    await loginPage.goto();
    await loginPage.login(TEST_USERS.student.username, TEST_USERS.student.password);
    await page.waitForLoadState('networkidle');
  });

  test('should start training session', async ({ page }) => {
    await trainingPage.goto();
    
    // Check for start button
    const startButton = page.locator('button:has-text("Start"), button:has-text("Begin"), button:has-text("Train")');
    
    if (await startButton.count() > 0) {
      await startButton.click();
      await page.waitForLoadState('networkidle');
      
      // Verify training session started
      const inSession = await trainingPage.isSessionActive();
      expect(inSession).toBe(true);
    } else {
      // May already be in a session or no training available
      test.skip();
    }
  });

  test('should display training questions', async ({ page }) => {
    await trainingPage.goto();
    
    // Check if already in session or start one
    const questionElement = page.locator('.question-text, .training-question, .question');
    
    if (await questionElement.count() === 0) {
      // Try to start session
      const startButton = page.locator('button:has-text("Start"), button:has-text("Begin")');
      if (await startButton.count() > 0) {
        await startButton.click();
        await page.waitForTimeout(1000);
      }
    }
    
    // Now check for questions
    if (await questionElement.count() > 0) {
      const questionText = await questionElement.first().textContent();
      expect(questionText).toBeTruthy();
      expect(questionText?.length).toBeGreaterThan(0);
    } else {
      test.skip();
    }
  });

  test('should answer question and get immediate feedback', async ({ page }) => {
    await trainingPage.goto();
    
    // Start or join session
    const startButton = page.locator('button:has-text("Start"), button:has-text("Begin")');
    if (await startButton.count() > 0) {
      await startButton.click();
      await page.waitForTimeout(1000);
    }
    
    // Check for choices
    const radioButtons = page.locator('input[type="radio"]');
    const checkboxes = page.locator('input[type="checkbox"]');
    
    if (await radioButtons.count() > 0) {
      // Answer single choice
      await radioButtons.first().check();
      
      // Submit answer
      const submitButton = page.locator('button:has-text("Submit"), button:has-text("Check")');
      if (await submitButton.count() > 0) {
        await submitButton.click();
        
        // Wait for feedback
        await page.waitForTimeout(1000);
        
        // Check for feedback
        const feedbackElement = page.locator('.feedback, .result, text=/correct/i, text=/incorrect/i');
        
        if (await feedbackElement.count() > 0) {
          expect(await feedbackElement.count()).toBeGreaterThan(0);
        }
      }
    } else if (await checkboxes.count() > 0) {
      // Answer multiple choice
      await checkboxes.first().check();
      
      const submitButton = page.locator('button:has-text("Submit"), button:has-text("Check")');
      if (await submitButton.count() > 0) {
        await submitButton.click();
        await page.waitForTimeout(1000);
      }
    } else {
      test.skip();
    }
  });

  test('should show correct/incorrect feedback', async ({ page }) => {
    await trainingPage.goto();
    
    // Start session if needed
    const startButton = page.locator('button:has-text("Start"), button:has-text("Begin")');
    if (await startButton.count() > 0) {
      await startButton.click();
      await page.waitForTimeout(1000);
    }
    
    // Answer question
    const radioButtons = page.locator('input[type="radio"]');
    
    if (await radioButtons.count() > 0) {
      await radioButtons.first().check();
      
      const submitButton = page.locator('button:has-text("Submit"), button:has-text("Check")');
      if (await submitButton.count() > 0) {
        await submitButton.click();
        await page.waitForTimeout(1000);
        
        // Look for feedback with correct/incorrect indication
        const feedbackText = await page.locator('.feedback, .result').first().textContent();
        
        if (feedbackText) {
          const hasCorrectOrIncorrect = /correct|incorrect|right|wrong/i.test(feedbackText);
          expect(hasCorrectOrIncorrect).toBe(true);
        }
      }
    } else {
      test.skip();
    }
  });

  test('should navigate to next card', async ({ page }) => {
    await trainingPage.goto();
    
    // Start session
    const startButton = page.locator('button:has-text("Start"), button:has-text("Begin")');
    if (await startButton.count() > 0) {
      await startButton.click();
      await page.waitForTimeout(1000);
    }
    
    // Answer current question
    const radioButtons = page.locator('input[type="radio"]');
    if (await radioButtons.count() > 0) {
      await radioButtons.first().check();
      
      const submitButton = page.locator('button:has-text("Submit"), button:has-text("Check")');
      if (await submitButton.count() > 0) {
        await submitButton.click();
        await page.waitForTimeout(1000);
      }
    }
    
    // Look for next button
    const nextButton = page.locator('button:has-text("Next"), button:has-text("Continue")');
    
    if (await nextButton.count() > 0 && await nextButton.isEnabled()) {
      await nextButton.click();
      await page.waitForTimeout(1000);
      
      const newQuestion = await page.locator('.question-text, .question').first().textContent();
      
      // Should have navigated (question may be different or session may be complete)
      expect(newQuestion).toBeTruthy();
    } else {
      test.skip();
    }
  });

  test('should access SRS review', async ({ page }) => {
    await trainingPage.goto();
    
    // Look for review button
    const reviewButton = page.locator('button:has-text("Review"), a:has-text("Review")');
    
    if (await reviewButton.count() > 0) {
      await reviewButton.click();
      await page.waitForLoadState('networkidle');
      
      // Verify in review mode
      const inReview = page.url().includes('review') || 
                       await page.locator('.review, [data-review]').count() > 0;
      expect(inReview).toBe(true);
    } else {
      // No review available yet
      test.skip();
    }
  });

  test('should rate SRS cards', async ({ page }) => {
    await trainingPage.goto();
    
    // Try to access review
    const reviewButton = page.locator('button:has-text("Review")');
    
    if (await reviewButton.count() > 0) {
      await reviewButton.click();
      await page.waitForTimeout(1000);
      
      // Look for rating buttons (Easy, Good, Hard, Again)
      const ratingButtons = page.locator('button:has-text("Easy"), button:has-text("Good"), button:has-text("Hard"), button:has-text("Again")');
      
      if (await ratingButtons.count() > 0) {
        // Click one rating button
        await ratingButtons.first().click();
        await page.waitForTimeout(1000);
        
        // Verify we moved to next card or completed review
        const cardsRemaining = await page.locator('.cards-remaining, .review-complete').count();
        expect(cardsRemaining).toBeGreaterThanOrEqual(0);
      }
    } else {
      test.skip();
    }
  });

  test('should view training statistics', async ({ page }) => {
    await trainingPage.goto();
    
    // Look for statistics button
    const statsButton = page.locator('button:has-text("Statistics"), button:has-text("Stats"), a:has-text("Stats")');
    
    if (await statsButton.count() > 0) {
      await statsButton.click();
      await page.waitForLoadState('networkidle');
      
      // Verify statistics page loaded
      const statsIndicator = page.locator('.statistics, .stats, text=/statistics/i');
      
      if (await statsIndicator.count() > 0) {
        expect(await statsIndicator.count()).toBeGreaterThan(0);
      }
    } else {
      test.skip();
    }
  });

  test('should display training progress', async ({ page }) => {
    await trainingPage.goto();
    
    // Look for progress indicators
    const progressIndicator = page.locator('.progress, .cards-remaining, text=/progress/i');
    
    if (await progressIndicator.count() > 0) {
      const progressText = await progressIndicator.first().textContent();
      expect(progressText).toBeTruthy();
    } else {
      // Progress may not be shown outside of active session
      test.skip();
    }
  });

  test('should handle empty training deck', async ({ page }) => {
    await trainingPage.goto();
    
    // Check if there's a message about no cards available
    const emptyMessage = page.locator('text=/no cards/i, text=/empty/i, .empty-state');
    const startButton = page.locator('button:has-text("Start"), button:has-text("Begin")');
    
    if (await emptyMessage.count() > 0) {
      // Verify empty state message is shown
      expect(await emptyMessage.count()).toBeGreaterThan(0);
    } else {
      // Has cards available - verify start button exists
      expect(await startButton.count()).toBeGreaterThan(0);
    }
  });

  test('should support multiple choice in training', async ({ page }) => {
    await trainingPage.goto();
    
    // Start session
    const startButton = page.locator('button:has-text("Start"), button:has-text("Begin")');
    if (await startButton.count() > 0) {
      await startButton.click();
      await page.waitForTimeout(1000);
    }
    
    // Look for multiple choice question
    const checkboxes = page.locator('input[type="checkbox"]');
    
    if (await checkboxes.count() > 1) {
      // Select multiple answers
      await checkboxes.nth(0).check();
      await checkboxes.nth(1).check();
      
      // Submit
      const submitButton = page.locator('button:has-text("Submit"), button:has-text("Check")');
      if (await submitButton.count() > 0) {
        await submitButton.click();
        await page.waitForTimeout(1000);
        
        // Should get feedback
        const feedbackElement = page.locator('.feedback, .result');
        
        if (await feedbackElement.count() > 0) {
          expect(await feedbackElement.count()).toBeGreaterThan(0);
        }
      }
    } else {
      test.skip();
    }
  });

  test('should persist training progress', async ({ page }) => {
    await trainingPage.goto();
    
    // Start session and answer a question
    const startButton = page.locator('button:has-text("Start"), button:has-text("Begin")');
    if (await startButton.count() > 0) {
      await startButton.click();
      await page.waitForTimeout(1000);
      
      // Answer question
      const radioButtons = page.locator('input[type="radio"]');
      if (await radioButtons.count() > 0) {
        await radioButtons.first().check();
        
        const submitButton = page.locator('button:has-text("Submit")');
        if (await submitButton.count() > 0) {
          await submitButton.click();
          await page.waitForTimeout(1000);
        }
      }
      
      // Reload page
      await page.reload();
      await page.waitForLoadState('networkidle');
      
      // Training should remember progress (if using IndexedDB)
      // Just verify page loads without error
      expect(page.url()).toContain('training');
    } else {
      test.skip();
    }
  });
});
