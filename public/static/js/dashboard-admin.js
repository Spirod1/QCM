// Dashboard Admin - Ultra-simplified admin interface
(function(window) {
  'use strict';

  /**
   * Admin Dashboard
   */
  const DashboardAdmin = {
    /**
     * Initialize admin dashboard
     * @param {HTMLElement} container
     */
    init(container) {
      if (!container) return;

      this.renderDashboard(container);
      this.loadStats();
      this.loadRecentQCMs();
    },

    /**
     * Render dashboard layout
     */
    renderDashboard(container) {
      container.innerHTML = `
        <div class="dashboard-hero">
          <h1 class="dashboard-hero-title">Bienvenue, Admin 👋</h1>
          <p class="dashboard-hero-subtitle">Gérez vos QCM en 2 clics maximum</p>
          <div class="dashboard-hero-action">
            <button class="btn btn-primary btn-lg" id="create-qcm-btn">
              ➕ Créer un QCM
            </button>
          </div>
        </div>

        <div class="stats-grid" id="stats-grid">
          <div class="stat-card">
            <div class="stat-card-icon">📝</div>
            <div class="skeleton skeleton-text" style="width: 80px; height: 40px;"></div>
            <div class="stat-card-label">Mes QCM</div>
            <a href="#" class="stat-card-action">Gérer →</a>
          </div>
          <div class="stat-card">
            <div class="stat-card-icon">📊</div>
            <div class="skeleton skeleton-text" style="width: 80px; height: 40px;"></div>
            <div class="stat-card-label">Examens actifs</div>
            <a href="#" class="stat-card-action">Voir →</a>
          </div>
          <div class="stat-card">
            <div class="stat-card-icon">👥</div>
            <div class="skeleton skeleton-text" style="width: 80px; height: 40px;"></div>
            <div class="stat-card-label">Étudiants</div>
            <a href="#" class="stat-card-action">Voir →</a>
          </div>
        </div>

        <div class="section-header">
          <h2 class="section-title">Derniers QCM</h2>
          <a href="#" class="section-action" id="view-all-qcms">Voir tout →</a>
        </div>

        <div id="recent-qcms" class="card-grid">
          ${this.renderSkeletonCards(3)}
        </div>

        <!-- Drop Zone for quick QCM creation -->
        <div class="section-header" style="margin-top: var(--space-2xl);">
          <h2 class="section-title">Création rapide</h2>
        </div>
        
        <div class="drop-zone" id="quick-drop-zone">
          <div class="drop-zone-icon">📁</div>
          <div class="drop-zone-title">Glissez vos fichiers ici</div>
          <div class="drop-zone-subtitle">Images, vidéos, audio</div>
          <div class="drop-zone-hint">PNG, JPG, GIF, WebP, MP4, WebM, MP3, WAV, OGG</div>
        </div>
      `;

      this.attachEventListeners();
    },

    /**
     * Attach event listeners
     */
    attachEventListeners() {
      // Create QCM button
      const createBtn = document.getElementById('create-qcm-btn');
      if (createBtn) {
        createBtn.addEventListener('click', () => this.createQCM());
      }

      // View all QCMs
      const viewAllBtn = document.getElementById('view-all-qcms');
      if (viewAllBtn) {
        viewAllBtn.addEventListener('click', (e) => {
          e.preventDefault();
          this.viewAllQCMs();
        });
      }

      // Drop zone
      const dropZone = document.getElementById('quick-drop-zone');
      if (dropZone && window.MediaUpload) {
        this.initDropZone(dropZone);
      }
    },

    /**
     * Initialize drop zone for file upload
     */
    initDropZone(dropZone) {
      ['dragenter', 'dragover', 'dragleave', 'drop'].forEach(eventName => {
        dropZone.addEventListener(eventName, (e) => {
          e.preventDefault();
          e.stopPropagation();
        });
      });

      ['dragenter', 'dragover'].forEach(eventName => {
        dropZone.addEventListener(eventName, () => {
          dropZone.classList.add('drag-over');
        });
      });

      ['dragleave', 'drop'].forEach(eventName => {
        dropZone.addEventListener(eventName', () => {
          dropZone.classList.remove('drag-over');
        });
      });

      dropZone.addEventListener('drop', async (e) => {
        const files = Array.from(e.dataTransfer.files);
        if (files.length > 0) {
          await this.handleFilesUpload(files);
        }
      });

      dropZone.addEventListener('click', () => {
        const input = document.createElement('input');
        input.type = 'file';
        input.multiple = true;
        input.accept = 'image/*,video/*,audio/*';
        input.onchange = async (e) => {
          const files = Array.from(e.target.files);
          if (files.length > 0) {
            await this.handleFilesUpload(files);
          }
        };
        input.click();
      });
    },

    /**
     * Handle files upload
     */
    async handleFilesUpload(files) {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast(`Upload de ${files.length} fichier(s)...`, 'info', 3000);
      }

      // Here you would implement the actual upload logic
      // For now, just show a success message
      setTimeout(() => {
        if (window.AppleInteractions) {
          window.AppleInteractions.showToast('Fichiers uploadés avec succès!', 'success');
        }
      }, 1500);
    },

    /**
     * Load statistics
     */
    async loadStats() {
      try {
        // Simulate API call
        await new Promise(resolve => setTimeout(resolve, 800));
        
        const stats = {
          qcms: 12,
          exams: 3,
          students: 156
        };

        // Update stats cards
        const statsGrid = document.getElementById('stats-grid');
        if (statsGrid) {
          statsGrid.innerHTML = `
            <div class="stat-card hover-lift">
              <div class="stat-card-icon">📝</div>
              <div class="stat-card-value">${stats.qcms}</div>
              <div class="stat-card-label">Mes QCM</div>
              <a href="#qcms" class="stat-card-action">Gérer →</a>
            </div>
            <div class="stat-card hover-lift">
              <div class="stat-card-icon">📊</div>
              <div class="stat-card-value">${stats.exams}</div>
              <div class="stat-card-label">Examens actifs</div>
              <a href="#exams" class="stat-card-action">Voir →</a>
            </div>
            <div class="stat-card hover-lift">
              <div class="stat-card-icon">👥</div>
              <div class="stat-card-value">${stats.students}</div>
              <div class="stat-card-label">Étudiants</div>
              <a href="#students" class="stat-card-action">Voir →</a>
            </div>
          `;

          // Animate in
          if (window.AppleInteractions) {
            statsGrid.querySelectorAll('.stat-card').forEach((card, index) => {
              setTimeout(() => {
                window.AppleInteractions.animateIn(card, 'slide-in-bottom');
              }, index * 100);
            });
          }
        }
      } catch (error) {
        console.error('Failed to load stats:', error);
      }
    },

    /**
     * Load recent QCMs
     */
    async loadRecentQCMs() {
      try {
        // Simulate API call
        await new Promise(resolve => setTimeout(resolve, 1000));
        
        const qcms = [
          { id: 1, title: 'Mathématiques L1', questions: 20, created: '2024-01-15' },
          { id: 2, title: 'Physique L2', questions: 15, created: '2024-01-14' },
          { id: 3, title: 'Chimie L1', questions: 25, created: '2024-01-13' }
        ];

        const container = document.getElementById('recent-qcms');
        if (container) {
          container.innerHTML = qcms.map(qcm => `
            <div class="card card-interactive hover-lift">
              <div class="card-header">
                <div>
                  <h3 class="card-title">📄 ${qcm.title}</h3>
                  <p class="card-subtitle">${qcm.questions} questions</p>
                </div>
                <span class="badge badge-neutral">${qcm.created}</span>
              </div>
              <div class="card-footer">
                <button class="btn btn-secondary btn-sm" onclick="DashboardAdmin.editQCM(${qcm.id})">Modifier</button>
                <button class="btn btn-primary btn-sm" onclick="DashboardAdmin.launchExam(${qcm.id})">Lancer</button>
              </div>
            </div>
          `).join('');

          // Animate in
          if (window.AppleInteractions) {
            container.querySelectorAll('.card').forEach((card, index) => {
              setTimeout(() => {
                window.AppleInteractions.animateIn(card, 'fade-in');
              }, index * 150);
            });
          }
        }
      } catch (error) {
        console.error('Failed to load recent QCMs:', error);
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
          <div class="skeleton skeleton-text" style="width: 60%;"></div>
        </div>
      `).join('');
    },

    /**
     * Create new QCM (2 clicks max)
     */
    createQCM() {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast('Création d\'un nouveau QCM...', 'info', 2000);
      }

      // Navigate to QCM editor
      setTimeout(() => {
        if (window.QCMEditor) {
          const container = document.getElementById('app');
          window.QCMEditor.init(container);
        } else {
          console.log('Navigate to QCM editor');
        }
      }, 300);
    },

    /**
     * Edit QCM
     */
    editQCM(qcmId) {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast(`Ouverture du QCM #${qcmId}...`, 'info', 2000);
      }

      // Navigate to editor with QCM data
      setTimeout(() => {
        console.log('Edit QCM:', qcmId);
      }, 300);
    },

    /**
     * Launch exam
     */
    launchExam(qcmId) {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast('Lancement de l\'examen...', 'success', 2000);
      }

      setTimeout(() => {
        console.log('Launch exam:', qcmId);
      }, 300);
    },

    /**
     * View all QCMs
     */
    viewAllQCMs() {
      if (window.AppleInteractions) {
        window.AppleInteractions.showToast('Affichage de tous les QCM...', 'info', 2000);
      }

      setTimeout(() => {
        console.log('View all QCMs');
      }, 300);
    }
  };

  // Export to global
  window.DashboardAdmin = DashboardAdmin;

})(window);
