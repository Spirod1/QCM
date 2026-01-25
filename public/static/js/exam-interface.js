// Exam Interface - Ultra-clean student exam interface
(function(window) {
  'use strict';

  /**
   * Exam Interface
   */
  const ExamInterface = {
    currentExam: null,
    currentQuestionIndex: 0,
    answers: {},
    timer: null,
    startTime: null,

    /**
     * Initialize exam interface
     * @param {HTMLElement} container
     * @param {number|string} examId
     */
    async init(container, examId) {
      if (!container) return;

      this.container = container;
      await this.loadExam(examId);
      this.renderExam();
      this.startTimer();
    },

    /**
     * Load exam data
     */
    async loadExam(examId) {
      // Simulate API call
      await new Promise(resolve => setTimeout(resolve, 500));

      this.currentExam = {
        id: examId,
        title: 'Mathématiques L1',
        duration: 5400000, // 1h30 in ms
        questions: [
          {
            id: 1,
            text: 'Quelle est la dérivée de f(x) = x² + 3x ?',
            type: 'single',
            media: null,
            answers: [
              { id: 'a', text: '2x + 3' },
              { id: 'b', text: '2x' },
              { id: 'c', text: 'x² + 3' },
              { id: 'd', text: '3x + 2' }
            ]
          },
          {
            id: 2,
            text: 'Résoudre l\'équation: 2x + 5 = 13',
            type: 'single',
            media: null,
            answers: [
              { id: 'a', text: 'x = 4' },
              { id: 'b', text: 'x = 9' },
              { id: 'c', text: 'x = 8' },
              { id: 'd', text: 'x = 6' }
            ]
          },
          {
            id: 3,
            text: 'Quelle est la valeur de π (pi) ?',
            type: 'single',
            media: null,
            answers: [
              { id: 'a', text: '3.14159...' },
              { id: 'b', text: '2.71828...' },
              { id: 'c', text: '1.41421...' },
              { id: 'd', text: '1.61803...' }
            ]
          }
        ]
      };

      this.startTime = Date.now();
      this.answers = {};
    },

    /**
     * Render exam interface
     */
    renderExam() {
      const question = this.currentExam.questions[this.currentQuestionIndex];
      const progress = ((this.currentQuestionIndex + 1) / this.currentExam.questions.length) * 100;

      this.container.innerHTML = `
        <div class="exam-layout">
          <!-- Header with timer -->
          <div class="exam-header">
            <h1 class="exam-title">${this.currentExam.title}</h1>
            <div class="exam-timer" id="exam-timer">
              ⏱️ <span id="timer-display">1:30:00</span>
            </div>
          </div>

          <!-- Progress bar -->
          <div class="exam-progress">
            <div class="progress-bar" style="height: 12px;">
              <div class="progress-fill" style="width: ${progress}%"></div>
            </div>
            <p style="margin-top: var(--space-sm); font-size: var(--font-subhead); color: var(--text-tertiary); text-align: center;">
              Question ${this.currentQuestionIndex + 1} sur ${this.currentExam.questions.length}
            </p>
          </div>

          <!-- Question -->
          <div class="exam-question">
            <div class="exam-question-number">
              Question ${this.currentQuestionIndex + 1}
            </div>

            ${question.media ? `
              <div class="exam-question-media">
                ${this.renderMedia(question.media)}
              </div>
            ` : ''}

            <div class="exam-question-text">
              ${question.text}
            </div>

            <div class="exam-answers" id="exam-answers">
              ${this.renderAnswers(question)}
            </div>
          </div>

          <!-- Navigation -->
          <div class="exam-navigation">
            <button class="btn btn-secondary" id="prev-btn" ${this.currentQuestionIndex === 0 ? 'disabled' : ''}>
              ← Précédent
            </button>
            
            ${this.currentQuestionIndex === this.currentExam.questions.length - 1 ? `
              <button class="btn btn-danger" id="finish-btn" style="margin-left: auto;">
                🏁 Terminer l'examen
              </button>
            ` : `
              <button class="btn btn-primary" id="next-btn" style="margin-left: auto;">
                Suivant →
              </button>
            `}
          </div>

          <!-- Question navigator -->
          <div class="exam-question-nav">
            ${this.renderQuestionNav()}
          </div>
        </div>
      `;

      this.attachEventListeners();
    },

    /**
     * Render answers
     */
    renderAnswers(question) {
      return question.answers.map(answer => {
        const isSelected = this.answers[question.id] === answer.id;
        return `
          <div class="exam-answer ${isSelected ? 'selected' : ''}" data-answer-id="${answer.id}">
            <div class="exam-answer-radio"></div>
            <div class="exam-answer-text">${answer.text}</div>
          </div>
        `;
      }).join('');
    },

    /**
     * Render media
     */
    renderMedia(media) {
      if (media.type === 'image') {
        return `<img src="${media.url}" alt="Question media" style="max-width: 100%; border-radius: var(--radius-md);">`;
      } else if (media.type === 'video') {
        return `<video src="${media.url}" controls style="max-width: 100%; border-radius: var(--radius-md);"></video>`;
      } else if (media.type === 'audio') {
        return `<audio src="${media.url}" controls style="width: 100%;"></audio>`;
      }
      return '';
    },

    /**
     * Render question navigator
     */
    renderQuestionNav() {
      return this.currentExam.questions.map((q, index) => {
        const isAnswered = this.answers[q.id] !== undefined;
        const isCurrent = index === this.currentQuestionIndex;
        
        return `
          <button class="exam-question-nav-btn ${isAnswered ? 'answered' : ''} ${isCurrent ? 'current' : ''}" 
                  data-question-index="${index}">
            ${index + 1}
          </button>
        `;
      }).join('');
    },

    /**
     * Attach event listeners
     */
    attachEventListeners() {
      // Answer selection
      document.querySelectorAll('.exam-answer').forEach(answerEl => {
        answerEl.addEventListener('click', () => {
          const answerId = answerEl.dataset.answerId;
          const questionId = this.currentExam.questions[this.currentQuestionIndex].id;
          
          // Update answer
          this.answers[questionId] = answerId;
          
          // Update UI
          document.querySelectorAll('.exam-answer').forEach(el => {
            el.classList.remove('selected');
          });
          answerEl.classList.add('selected');

          // Haptic feedback
          if (window.AppleInteractions) {
            window.AppleInteractions.hapticFeedback('light');
          }

          // Auto-advance after short delay (optional)
          // setTimeout(() => this.nextQuestion(), 500);
        });
      });

      // Previous button
      const prevBtn = document.getElementById('prev-btn');
      if (prevBtn) {
        prevBtn.addEventListener('click', () => this.previousQuestion());
      }

      // Next button
      const nextBtn = document.getElementById('next-btn');
      if (nextBtn) {
        nextBtn.addEventListener('click', () => this.nextQuestion());
      }

      // Finish button
      const finishBtn = document.getElementById('finish-btn');
      if (finishBtn) {
        finishBtn.addEventListener('click', () => this.finishExam());
      }

      // Question navigator
      document.querySelectorAll('.exam-question-nav-btn').forEach(btn => {
        btn.addEventListener('click', () => {
          const index = parseInt(btn.dataset.questionIndex);
          this.goToQuestion(index);
        });
      });

      // Keyboard navigation
      document.addEventListener('keydown', this.handleKeyboard.bind(this));
    },

    /**
     * Handle keyboard navigation
     */
    handleKeyboard(e) {
      if (e.key === 'ArrowRight') {
        this.nextQuestion();
      } else if (e.key === 'ArrowLeft') {
        this.previousQuestion();
      } else if (e.key >= '1' && e.key <= '4') {
        // Quick answer selection with number keys
        const answerIndex = parseInt(e.key) - 1;
        const answers = document.querySelectorAll('.exam-answer');
        if (answers[answerIndex]) {
          answers[answerIndex].click();
        }
      }
    },

    /**
     * Go to next question
     */
    nextQuestion() {
      if (this.currentQuestionIndex < this.currentExam.questions.length - 1) {
        this.currentQuestionIndex++;
        this.renderExam();
        window.scrollTo({ top: 0, behavior: 'smooth' });
      }
    },

    /**
     * Go to previous question
     */
    previousQuestion() {
      if (this.currentQuestionIndex > 0) {
        this.currentQuestionIndex--;
        this.renderExam();
        window.scrollTo({ top: 0, behavior: 'smooth' });
      }
    },

    /**
     * Go to specific question
     */
    goToQuestion(index) {
      if (index >= 0 && index < this.currentExam.questions.length) {
        this.currentQuestionIndex = index;
        this.renderExam();
        window.scrollTo({ top: 0, behavior: 'smooth' });
      }
    },

    /**
     * Start timer
     */
    startTimer() {
      const updateTimer = () => {
        const elapsed = Date.now() - this.startTime;
        const remaining = Math.max(0, this.currentExam.duration - elapsed);
        
        const hours = Math.floor(remaining / 3600000);
        const minutes = Math.floor((remaining % 3600000) / 60000);
        const seconds = Math.floor((remaining % 60000) / 1000);
        
        const display = `${hours}:${minutes.toString().padStart(2, '0')}:${seconds.toString().padStart(2, '0')}`;
        
        const timerDisplay = document.getElementById('timer-display');
        const timerContainer = document.getElementById('exam-timer');
        
        if (timerDisplay) {
          timerDisplay.textContent = display;
        }
        
        if (timerContainer) {
          // Change color based on remaining time
          if (remaining < 300000) { // Less than 5 minutes
            timerContainer.className = 'exam-timer danger';
          } else if (remaining < 600000) { // Less than 10 minutes
            timerContainer.className = 'exam-timer warning';
          }
        }
        
        // Auto-submit when time runs out
        if (remaining === 0) {
          clearInterval(this.timer);
          this.finishExam(true);
        }
      };
      
      this.timer = setInterval(updateTimer, 1000);
      updateTimer();
    },

    /**
     * Finish exam
     */
    finishExam(autoSubmit = false) {
      const answeredCount = Object.keys(this.answers).length;
      const totalQuestions = this.currentExam.questions.length;
      
      let message = autoSubmit 
        ? 'Le temps est écoulé. Votre examen a été automatiquement soumis.'
        : `Vous avez répondu à ${answeredCount} question(s) sur ${totalQuestions}.\n\nÊtes-vous sûr de vouloir terminer l'examen ?`;
      
      if (autoSubmit || confirm(message)) {
        clearInterval(this.timer);
        document.removeEventListener('keydown', this.handleKeyboard);
        
        // Submit exam
        this.submitExam();
      }
    },

    /**
     * Submit exam
     */
    async submitExam() {
      // Show loading
      if (window.AppleInteractions) {
        const overlay = window.AppleInteractions.showLoadingOverlay(
          this.container,
          'Envoi de votre examen...'
        );
        
        await new Promise(resolve => setTimeout(resolve, 1500));
        
        window.AppleInteractions.hideLoadingOverlay(overlay);
      }

      // Show success
      this.showSuccessScreen();
    },

    /**
     * Show success screen
     */
    showSuccessScreen() {
      this.container.innerHTML = `
        <div class="exam-layout" style="text-align: center; padding: var(--space-3xl);">
          <div style="margin-bottom: var(--space-xl);">
            ${window.AppleInteractions ? '' : '<div style="font-size: 80px;">✓</div>'}
          </div>
          <h1 style="font-size: var(--font-largeTitle); margin-bottom: var(--space-md); color: var(--apple-green);">
            Examen terminé !
          </h1>
          <p style="font-size: var(--font-title3); color: var(--text-secondary); margin-bottom: var(--space-xl);">
            Votre copie a été soumise avec succès
          </p>
          <div class="card" style="max-width: 500px; margin: 0 auto var(--space-xl) auto;">
            <h3 style="margin-bottom: var(--space-md);">Résumé</h3>
            <div class="list">
              <div class="list-item">
                <span>Questions répondues</span>
                <strong>${Object.keys(this.answers).length} / ${this.currentExam.questions.length}</strong>
              </div>
              <div class="list-item">
                <span>Temps passé</span>
                <strong>${this.formatDuration(Date.now() - this.startTime)}</strong>
              </div>
            </div>
          </div>
          <button class="btn btn-primary btn-lg" onclick="location.reload()">
            Retour au tableau de bord
          </button>
        </div>
      `;

      // Show success checkmark animation
      if (window.AppleInteractions) {
        const container = this.container.querySelector('.exam-layout');
        const checkmark = window.AppleInteractions.showSuccessCheckmark(container);
        checkmark.style.marginBottom = 'var(--space-xl)';
        container.insertBefore(checkmark, container.firstChild);
      }
    },

    /**
     * Format duration
     */
    formatDuration(ms) {
      const minutes = Math.floor(ms / 60000);
      const seconds = Math.floor((ms % 60000) / 1000);
      return `${minutes}min ${seconds}s`;
    }
  };

  // Export to global
  window.ExamInterface = ExamInterface;

})(window);
