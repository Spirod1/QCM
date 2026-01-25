// Navigation System - 2 Clics Maximum
(function(window) {
  'use strict';

  /**
   * Navigation structure by role
   */
  const NAV_STRUCTURE = {
    student: [
      { id: 'take-exam', label: 'Passer un examen', icon: '📝', action: 'exam.list' },
      { id: 'my-results', label: 'Mes résultats', icon: '📊', action: 'results.list' }
    ],
    grader: [
      { id: 'create-qcm', label: 'Créer QCM', icon: '➕', action: 'qcm.create' },
      { id: 'my-qcms', label: 'Mes QCM', icon: '📚', action: 'qcm.list' },
      { id: 'correct', label: 'Corriger', icon: '✓', action: 'grading.list' }
    ],
    admin: [
      { id: 'create-qcm', label: 'Créer QCM', icon: '➕', action: 'qcm.create' },
      { id: 'my-qcms', label: 'Mes QCM', icon: '📚', action: 'qcm.list' },
      { id: 'admin-panel', label: 'Administration', icon: '⚙️', action: 'admin.dashboard' },
      { id: 'users', label: 'Utilisateurs', icon: '👥', action: 'admin.users' }
    ]
  };

  /**
   * Current navigation state
   */
  let currentRole = null;
  let currentScreen = 'home';
  let navigationHistory = [];

  /**
   * Initialize navigation
   * @param {string} role - User role: 'student', 'grader', 'admin'
   */
  function init(role) {
    currentRole = role;
    renderHome();
  }

  /**
   * Render home screen with role-based actions
   */
  function renderHome() {
    currentScreen = 'home';
    const container = document.getElementById('app');
    if (!container) return;

    const actions = NAV_STRUCTURE[currentRole] || [];

    container.innerHTML = '';

    // Welcome section
    const welcomeCard = document.createElement('div');
    welcomeCard.className = 'card';
    welcomeCard.style.marginBottom = 'var(--space-lg)';
    welcomeCard.innerHTML = `
      <h2>Bienvenue</h2>
      <p style="color: var(--apple-gray);">Que souhaitez-vous faire ?</p>
    `;
    container.appendChild(welcomeCard);

    // Action buttons
    const actionsGrid = document.createElement('div');
    actionsGrid.style.display = 'grid';
    actionsGrid.style.gridTemplateColumns = 'repeat(auto-fit, minmax(250px, 1fr))';
    actionsGrid.style.gap = 'var(--space-md)';

    actions.forEach(action => {
      const actionCard = document.createElement('div');
      actionCard.className = 'card';
      actionCard.style.cursor = 'pointer';
      actionCard.style.transition = 'transform var(--transition-normal)';
      actionCard.innerHTML = `
        <div style="font-size: 48px; margin-bottom: var(--space-md);">${action.icon}</div>
        <h3>${action.label}</h3>
      `;
      
      actionCard.addEventListener('mouseenter', () => {
        actionCard.style.transform = 'translateY(-4px)';
      });
      
      actionCard.addEventListener('mouseleave', () => {
        actionCard.style.transform = 'translateY(0)';
      });
      
      actionCard.addEventListener('click', () => {
        navigateTo(action.action);
      });

      actionsGrid.appendChild(actionCard);
    });

    container.appendChild(actionsGrid);
  }

  /**
   * Navigate to a specific screen
   * @param {string} screen - Screen identifier
   * @param {object} params - Navigation parameters
   */
  function navigateTo(screen, params = {}) {
    navigationHistory.push({ screen: currentScreen, params });
    currentScreen = screen;

    const container = document.getElementById('app');
    if (!container) return;

    // Route to appropriate screen
    switch (screen) {
      case 'exam.list':
        renderExamList();
        break;
      case 'results.list':
        renderResultsList();
        break;
      case 'qcm.create':
        renderQCMEditor();
        break;
      case 'qcm.list':
        renderQCMList();
        break;
      case 'grading.list':
        renderGradingList();
        break;
      case 'admin.dashboard':
        renderAdminDashboard();
        break;
      case 'admin.users':
        renderAdminUsers();
        break;
      default:
        renderHome();
    }
  }

  /**
   * Navigate back
   */
  function navigateBack() {
    if (navigationHistory.length > 0) {
      const previous = navigationHistory.pop();
      currentScreen = previous.screen;
      navigateTo(previous.screen, previous.params);
    } else {
      renderHome();
    }
  }

  /**
   * Get current navigation depth
   */
  function getNavigationDepth() {
    return navigationHistory.length;
  }

  // Placeholder render functions (to be implemented by specific modules)
  function renderExamList() {
    const container = document.getElementById('app');
    container.innerHTML = `
      <div class="card">
        <button class="btn btn-secondary" onclick="Navigation.back()">← Retour</button>
        <h2>Liste des examens</h2>
        <p style="color: var(--apple-gray);">Sélectionnez un examen à passer</p>
      </div>
    `;
  }

  function renderResultsList() {
    const container = document.getElementById('app');
    container.innerHTML = `
      <div class="card">
        <button class="btn btn-secondary" onclick="Navigation.back()">← Retour</button>
        <h2>Mes résultats</h2>
        <p style="color: var(--apple-gray);">Consultez vos résultats d'examens</p>
      </div>
    `;
  }

  function renderQCMEditor() {
    const container = document.getElementById('app');
    container.innerHTML = `
      <div class="card">
        <button class="btn btn-secondary" onclick="Navigation.back()">← Retour</button>
        <h2>Créer un QCM</h2>
        <div id="qcm-editor-container"></div>
      </div>
    `;
    
    // Initialize QCM editor if available
    if (window.QCMEditor) {
      const editorContainer = document.getElementById('qcm-editor-container');
      window.QCMEditor.init(editorContainer);
    }
  }

  function renderQCMList() {
    const container = document.getElementById('app');
    container.innerHTML = `
      <div class="card">
        <button class="btn btn-secondary" onclick="Navigation.back()">← Retour</button>
        <h2>Mes QCM</h2>
        <p style="color: var(--apple-gray);">Gérez vos questionnaires</p>
      </div>
    `;
  }

  function renderGradingList() {
    const container = document.getElementById('app');
    container.innerHTML = `
      <div class="card">
        <button class="btn btn-secondary" onclick="Navigation.back()">← Retour</button>
        <h2>Corriger les examens</h2>
        <p style="color: var(--apple-gray);">Sélectionnez un examen à corriger</p>
      </div>
    `;
  }

  function renderAdminDashboard() {
    const container = document.getElementById('app');
    container.innerHTML = `
      <div class="card">
        <button class="btn btn-secondary" onclick="Navigation.back()">← Retour</button>
        <h2>Tableau de bord Admin</h2>
        <p style="color: var(--apple-gray);">Statistiques et gestion du système</p>
      </div>
    `;
  }

  function renderAdminUsers() {
    const container = document.getElementById('app');
    container.innerHTML = `
      <div class="card">
        <button class="btn btn-secondary" onclick="Navigation.back()">← Retour</button>
        <h2>Gestion des utilisateurs</h2>
        <p style="color: var(--apple-gray);">Créer, modifier et supprimer des utilisateurs</p>
      </div>
    `;
  }

  // Export to global object
  window.Navigation = {
    init,
    navigateTo,
    back: navigateBack,
    home: renderHome,
    getDepth: getNavigationDepth
  };

})(window);
