// Dashboard Grader - Ultra-simplified grader/corrector interface
(function(window) {
  'use strict';

  /**
   * Grader Dashboard
   */
  const DashboardGrader = {
    /**
     * Initialize grader dashboard
     * @param {HTMLElement} container
     */
    init(container) {
      if (!container) return;

      this.renderDashboard(container);
      this.loadExamsToGrade();
    },

    /**
     * Render dashboard layout
     */
    renderDashboard(container) {
      container.innerHTML = `
        <div class="dashboard-hero">
          <h1 class="dashboard-hero-title">Tableau de correction</h1>
          <p class="dashboard-hero-subtitle">Examens à corriger</p>
        </div>

        <div id="exams-to-grade">
          ${this.renderSkeletonExams(2)}
        </div>
      `;
    },

    /**
     * Load exams to grade
     */
    async loadExamsToGrade() {
      try {
        await new Promise(resolve => setTimeout(resolve, 800));
        
        const exams = [
          {
            id: 1,
            title: 'Mathématiques L1 - Session Janvier',
            corrected: 45,
            total: 50,
            average: 14.2,
            status: 'in-progress'
          },
          {
            id: 2,
            title: 'Physique L2 - Session Janvier',
            corrected: 30,
            total: 30,
            average: 12.8,
            status: 'completed'
          }
        ];

        const container = document.getElementById('exams-to-grade');
        if (container) {
          container.innerHTML = exams.map(exam => this.renderExamCard(exam)).join('');

          if (window.AppleInteractions) {
            container.querySelectorAll('.card').forEach((card, index) => {
              setTimeout(() => {
                window.AppleInteractions.animateIn(card, 'slide-in-bottom');
              }, index * 150);
            });
          }
        }
      } catch (error) {
        console.error('Failed to load exams:', error);
      }
    },

    /**
     * Render exam card
     */
    renderExamCard(exam) {
      const percentage = (exam.corrected / exam.total) * 100;
      const isComplete = exam.status === 'completed';

      return `
        <div class="card hover-lift" style="margin-bottom: var(--space-lg);">
          <div class="card-header">
            <div>
              <h3 class="card-title">📊 ${exam.title}</h3>
              <div style="display: flex; align-items: center; gap: var(--space-lg); margin-top: var(--space-md);">
                <div>
                  <span style="font-size: var(--font-title3); font-weight: 700; color: var(--text-primary);">
                    ${exam.corrected}/${exam.total}
                  </span>
                  <span style="color: var(--text-secondary);"> corrigés</span>
                </div>
                <div class="divider-vertical"></div>
                <div>
                  <span style="font-size: var(--font-subhead); color: var(--text-secondary);">
                    Moyenne:
                  </span>
                  <span style="font-size: var(--font-title3); font-weight: 700; color: var(--apple-blue);">
                    ${exam.average}/20
                  </span>
                </div>
              </div>
            </div>
            ${isComplete ? `
              <span class="badge badge-success" style="font-size: var(--font-body);">
                ✓ Terminé
              </span>
            ` : ''}
          </div>
          
          <div class="card-body">
            <div class="progress-bar" style="height: 12px;">
              <div class="progress-fill ${isComplete ? 'progress-fill-success' : ''}" 
                   style="width: ${percentage}%"></div>
            </div>
            <p style="margin-top: var(--space-sm); font-size: var(--font-subhead); color: var(--text-tertiary);">
              ${percentage.toFixed(0)}% ${isComplete ? 'complété' : 'en cours'}
            </p>
            
            ${!isComplete ? `
              <div class="alert alert-warning" style="margin-top: var(--space-md);">
                <span class="alert-icon">⚠️</span>
                <div class="alert-content">
                  <div class="alert-title">Action requise</div>
                  <div>Il reste ${exam.total - exam.corrected} copie(s) à corriger</div>
                </div>
              </div>
            ` : ''}
          </div>
          
          <div class="card-footer">
            ${isComplete ? `
              <button class="btn btn-primary" onclick="DashboardGrader.viewResults(${exam.id})">
                Voir les résultats
              </button>
              <button class="btn btn-secondary" onclick="DashboardGrader.exportResults(${exam.id})">
                Exporter
              </button>
            ` : `
              <button class="btn btn-primary" onclick="DashboardGrader.continueGrading(${exam.id})">
                Continuer la correction
              </button>
              <button class="btn btn-secondary" onclick="DashboardGrader.viewProgress(${exam.id})">
                Voir la progression
              </button>
            `}
          </div>
        </div>
      `;
    },

    /**
     * Render skeleton exams
     */
    renderSkeletonExams(count) {
      return Array.from({length: count}, () => `
        <div class="card" style="margin-bottom: var(--space-lg);">
          <div class="skeleton skeleton-title"></div>
          <div class="skeleton skeleton-text"></div>
          <div class="skeleton skeleton-text" style="width: 70%;"></div>
          <div style="margin-top: var(--space-md);">
            <div class="skeleton skeleton-text" style="height: 12px;"></div>
          </div>
        </div>
      `).join('');
    },

    /**
     * View results
     */
    viewResults(examId) {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast('Chargement des résultats...', 'info', 2000);
      }

      setTimeout(() => {
        this.showResultsModal(examId);
      }, 300);
    },

    /**
     * Show results modal
     */
    showResultsModal(examId) {
      const modal = document.createElement('div');
      modal.className = 'modal-overlay';
      modal.onclick = (e) => {
        if (e.target === modal) modal.remove();
      };

      modal.innerHTML = `
        <div class="modal" style="max-width: 900px;">
          <div class="modal-header">
            <h3 class="modal-title">Résultats - Mathématiques L1</h3>
            <button class="modal-close" onclick="this.closest('.modal-overlay').remove()">×</button>
          </div>
          <div class="modal-body">
            <div style="display: grid; grid-template-columns: 1fr 1fr; gap: var(--space-lg); margin-bottom: var(--space-lg);">
              <div class="card">
                <h4 style="margin-bottom: var(--space-md);">📈 Distribution</h4>
                <div style="text-align: center; padding: var(--space-xl);">
                  <div style="font-size: 48px; margin-bottom: var(--space-md);">📊</div>
                  <div style="font-size: var(--font-footnote); color: var(--text-tertiary);">
                    Graphique de distribution des notes
                  </div>
                </div>
              </div>
              <div class="card">
                <h4 style="margin-bottom: var(--space-md);">📊 Par Question</h4>
                <div class="list">
                  <div class="list-item">
                    <div style="display: flex; justify-content: space-between; align-items: center;">
                      <span>Q1</span>
                      <div style="flex: 1; margin: 0 var(--space-md);">
                        <div class="progress-bar" style="height: 6px;">
                          <div class="progress-fill progress-fill-success" style="width: 85%"></div>
                        </div>
                      </div>
                      <span>85%</span>
                    </div>
                  </div>
                  <div class="list-item">
                    <div style="display: flex; justify-content: space-between; align-items: center;">
                      <span>Q2</span>
                      <div style="flex: 1; margin: 0 var(--space-md);">
                        <div class="progress-bar" style="height: 6px;">
                          <div class="progress-fill progress-fill-warning" style="width: 62%"></div>
                        </div>
                      </div>
                      <span>62%</span>
                    </div>
                  </div>
                  <div class="list-item">
                    <div style="display: flex; justify-content: space-between; align-items: center;">
                      <span>Q3</span>
                      <div style="flex: 1; margin: 0 var(--space-md);">
                        <div class="progress-bar" style="height: 6px;">
                          <div class="progress-fill progress-fill-success" style="width: 71%"></div>
                        </div>
                      </div>
                      <span>71%</span>
                    </div>
                  </div>
                  <div class="list-item">
                    <div style="display: flex; justify-content: space-between; align-items: center;">
                      <span>Q4</span>
                      <div style="flex: 1; margin: 0 var(--space-md);">
                        <div class="progress-bar" style="height: 6px;">
                          <div class="progress-fill progress-fill-danger" style="width: 45%"></div>
                        </div>
                      </div>
                      <span>45% ⚠️</span>
                    </div>
                  </div>
                </div>
              </div>
            </div>
            
            <div class="alert alert-warning">
              <span class="alert-icon">⚠️</span>
              <div class="alert-content">
                <div class="alert-title">Question 4 a un taux de réussite bas</div>
                <div>Seulement 45% des étudiants ont répondu correctement</div>
              </div>
            </div>
          </div>
          <div class="modal-footer">
            <button class="btn btn-secondary" onclick="this.closest('.modal-overlay').remove()">Fermer</button>
            <button class="btn btn-primary" onclick="DashboardGrader.exportResults(${examId})">Exporter</button>
          </div>
        </div>
      `;

      document.body.appendChild(modal);

      if (window.AppleInteractions) {
        window.AppleInteractions.animateIn(modal, 'fade-in');
        window.AppleInteractions.animateIn(modal.querySelector('.modal'), 'scale-in');
      }
    },

    /**
     * Continue grading
     */
    continueGrading(examId) {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast('Reprise de la correction...', 'info', 2000);
      }

      setTimeout(() => {
        console.log('Continue grading exam:', examId);
      }, 300);
    },

    /**
     * View progress
     */
    viewProgress(examId) {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast('Affichage de la progression...', 'info', 2000);
      }

      setTimeout(() => {
        console.log('View progress for exam:', examId);
      }, 300);
    },

    /**
     * Export results
     */
    exportResults(examId) {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast('Export des résultats en cours...', 'success', 3000);
      }

      setTimeout(() => {
        console.log('Export results for exam:', examId);
      }, 300);
    }
  };

  // Export to global
  window.DashboardGrader = DashboardGrader;

})(window);
