// Dashboard Student - Ultra-simplified student interface
(function(window) {
  'use strict';

  /**
   * Student Dashboard
   */
  const DashboardStudent = {
    /**
     * Initialize student dashboard
     * @param {HTMLElement} container
     */
    init(container) {
      if (!container) return;

      this.renderDashboard(container);
      this.loadUpcomingExams();
      this.loadTrainingModules();
      this.loadResults();
    },

    /**
     * Render dashboard layout
     */
    renderDashboard(container) {
      container.innerHTML = `
        <div class="dashboard-hero" style="text-align: left;">
          <h1 class="dashboard-hero-title">Bonjour, Marie 👋</h1>
          <p class="dashboard-hero-subtitle">Prêt à passer vos examens ?</p>
        </div>

        <!-- Upcoming Exam -->
        <div id="upcoming-exam" class="card" style="background: linear-gradient(135deg, var(--apple-blue) 0%, var(--apple-teal) 100%); color: white; margin-bottom: var(--space-lg);">
          <div style="display: flex; align-items: center; gap: var(--space-lg);">
            <div style="font-size: 48px;">🎯</div>
            <div style="flex: 1;">
              <h2 style="color: white; margin-bottom: var(--space-sm); font-size: var(--font-title2);">EXAMEN DISPONIBLE</h2>
              <p style="margin-bottom: var(--space-xs); opacity: 0.9;">Mathématiques L1 - Session Janvier</p>
              <p style="opacity: 0.8; font-size: var(--font-subhead);">20 questions • 1h30 • Commence dans 5 min</p>
            </div>
            <button class="btn btn-lg" style="background: white; color: var(--apple-blue);" onclick="DashboardStudent.startExam(1)">
              ▶ COMMENCER L'EXAMEN
            </button>
          </div>
        </div>

        <!-- Training Modules -->
        <div class="section-header">
          <h2 class="section-title">Entraînements disponibles</h2>
        </div>

        <div id="training-modules" class="card-grid">
          ${this.renderSkeletonCards(3)}
        </div>

        <!-- Recent Results -->
        <div class="section-header" style="margin-top: var(--space-2xl);">
          <h2 class="section-title">Mes résultats récents</h2>
          <a href="#" class="section-action">Voir tout →</a>
        </div>

        <div id="recent-results">
          <div class="skeleton skeleton-text" style="height: 80px;"></div>
        </div>
      `;

      this.attachEventListeners();
    },

    /**
     * Attach event listeners
     */
    attachEventListeners() {
      // Event listeners will be attached to dynamically created elements
    },

    /**
     * Load upcoming exams
     */
    async loadUpcomingExams() {
      // Already rendered in the template
      // In a real app, this would fetch from API
    },

    /**
     * Load training modules
     */
    async loadTrainingModules() {
      try {
        await new Promise(resolve => setTimeout(resolve, 800));
        
        const modules = [
          { id: 1, title: 'Maths', questions: 50, progress: 75, icon: '📝' },
          { id: 2, title: 'Physique', questions: 30, progress: 45, icon: '📝' },
          { id: 3, title: 'Chimie', questions: 40, progress: 90, icon: '📝' }
        ];

        const container = document.getElementById('training-modules');
        if (container) {
          container.innerHTML = modules.map(module => `
            <div class="card card-interactive hover-lift">
              <div class="card-header">
                <div>
                  <h3 class="card-title">${module.icon} ${module.title}</h3>
                  <p class="card-subtitle">${module.questions} questions</p>
                </div>
              </div>
              <div class="card-body">
                <div class="progress-bar">
                  <div class="progress-fill" style="width: ${module.progress}%"></div>
                </div>
                <p style="margin-top: var(--space-sm); font-size: var(--font-footnote); color: var(--text-tertiary);">
                  Progression: ${module.progress}%
                </p>
              </div>
              <div class="card-footer">
                <button class="btn btn-primary" onclick="DashboardStudent.startTraining(${module.id})">
                  S'entraîner
                </button>
              </div>
            </div>
          `).join('');

          if (window.AppleInteractions) {
            container.querySelectorAll('.card').forEach((card, index) => {
              setTimeout(() => {
                window.AppleInteractions.animateIn(card, 'slide-in-bottom');
              }, index * 100);
            });
          }
        }
      } catch (error) {
        console.error('Failed to load training modules:', error);
      }
    },

    /**
     * Load recent results
     */
    async loadResults() {
      try {
        await new Promise(resolve => setTimeout(resolve, 1000));
        
        const results = [
          { exam: 'Mathématiques L1', score: 16, maxScore: 20, date: '2024-01-20', grade: 'success' },
          { exam: 'Physique L2', score: 14, maxScore: 20, date: '2024-01-18', grade: 'success' },
          { exam: 'Chimie L1', score: 11, maxScore: 20, date: '2024-01-15', grade: 'warning' }
        ];

        const container = document.getElementById('recent-results');
        if (container) {
          container.innerHTML = `
            <div class="list">
              ${results.map(result => {
                const percentage = (result.score / result.maxScore) * 100;
                const badgeClass = percentage >= 75 ? 'badge-success' : percentage >= 50 ? 'badge-warning' : 'badge-danger';
                
                return `
                  <div class="list-item list-item-interactive">
                    <div style="display: flex; align-items: center; justify-content: space-between;">
                      <div>
                        <div class="list-item-title">${result.exam}</div>
                        <div class="list-item-subtitle">${result.date}</div>
                      </div>
                      <div style="text-align: right;">
                        <div class="badge ${badgeClass}" style="font-size: var(--font-title3); padding: var(--space-sm) var(--space-lg);">
                          ${result.score}/${result.maxScore}
                        </div>
                        <div style="font-size: var(--font-footnote); color: var(--text-tertiary); margin-top: var(--space-xs);">
                          ${percentage.toFixed(0)}%
                        </div>
                      </div>
                    </div>
                  </div>
                `;
              }).join('')}
            </div>
          `;

          if (window.AppleInteractions) {
            window.AppleInteractions.animateIn(container, 'fade-in');
          }
        }
      } catch (error) {
        console.error('Failed to load results:', error);
      }
    },

    /**
     * Render skeleton cards
     */
    renderSkeletonCards(count) {
      return Array.from({length: count}, () => `
        <div class="card">
          <div class="skeleton skeleton-title"></div>
          <div class="skeleton skeleton-text"></div>
          <div class="skeleton skeleton-text" style="width: 80%;"></div>
        </div>
      `).join('');
    },

    /**
     * Start exam (1 click)
     */
    startExam(examId) {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast('Démarrage de l\'examen...', 'info', 2000);
      }

      setTimeout(() => {
        if (window.ExamInterface) {
          const container = document.getElementById('app');
          window.ExamInterface.init(container, examId);
        } else {
          console.log('Start exam:', examId);
        }
      }, 300);
    },

    /**
     * Start training (1 click)
     */
    startTraining(moduleId) {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast('Démarrage de l\'entraînement...', 'info', 2000);
      }

      setTimeout(() => {
        console.log('Start training:', moduleId);
      }, 300);
    }
  };

  // Export to global
  window.DashboardStudent = DashboardStudent;

})(window);
