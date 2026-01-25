// Error Handler with Error Codes
(function(window) {
  'use strict';

  // Error severity icons
  const SEVERITY_ICONS = {
    error: '❌',
    warning: '⚠️',
    info: 'ℹ️'
  };

  /**
   * Error categories and codes
   */
  const ERROR_CATALOG = {
    // Navigation errors
    NAV_001: {
      title: 'Navigation impossible',
      message: 'La page demandée n\'existe pas.',
      solution: 'Retournez à l\'accueil et réessayez.',
      severity: 'error'
    },
    NAV_002: {
      title: 'Accès refusé',
      message: 'Vous n\'avez pas les permissions nécessaires.',
      solution: 'Connectez-vous avec un compte autorisé.',
      severity: 'error'
    },
    
    // Media errors
    MEDIA_001: {
      title: 'Format non supporté',
      message: 'Ce type de fichier ne peut pas être utilisé.',
      solution: 'Utilisez: JPG, PNG, GIF, WebP, MP4, WebM, MP3, WAV, OGG',
      severity: 'error'
    },
    MEDIA_002: {
      title: 'Fichier trop volumineux',
      message: 'Le fichier dépasse la taille maximale autorisée.',
      solution: 'Images: max 10MB, Vidéos: max 100MB, Audio: max 20MB',
      severity: 'error'
    },
    MEDIA_003: {
      title: 'Échec de l\'upload',
      message: 'Le fichier n\'a pas pu être envoyé au serveur.',
      solution: 'Vérifiez votre connexion et réessayez.',
      severity: 'error'
    },
    
    // QCM errors
    QCM_001: {
      title: 'Question invalide',
      message: 'La question ne contient pas assez de données.',
      solution: 'Ajoutez au moins un titre et deux réponses.',
      severity: 'warning'
    },
    QCM_002: {
      title: 'Aucune réponse correcte',
      message: 'Au moins une réponse doit être marquée comme correcte.',
      solution: 'Cochez la case d\'au moins une réponse.',
      severity: 'warning'
    },
    
    // Authentication errors
    AUTH_001: {
      title: 'Session expirée',
      message: 'Votre session a expiré.',
      solution: 'Reconnectez-vous pour continuer.',
      severity: 'warning'
    },
    AUTH_002: {
      title: 'Identifiants incorrects',
      message: 'Le nom d\'utilisateur ou le mot de passe est incorrect.',
      solution: 'Vérifiez vos identifiants et réessayez.',
      severity: 'error'
    },
    
    // Network errors
    NET_001: {
      title: 'Erreur réseau',
      message: 'Impossible de contacter le serveur.',
      solution: 'Vérifiez votre connexion internet.',
      severity: 'error'
    },
    NET_002: {
      title: 'Délai dépassé',
      message: 'La requête a pris trop de temps.',
      solution: 'Réessayez dans quelques instants.',
      severity: 'warning'
    },
    
    // Exam errors
    EXAM_001: {
      title: 'Examen non disponible',
      message: 'Cet examen n\'est pas encore ouvert.',
      solution: 'Attendez l\'heure de début de l\'examen.',
      severity: 'info'
    },
    EXAM_002: {
      title: 'Temps écoulé',
      message: 'Le temps imparti pour l\'examen est écoulé.',
      solution: 'Votre examen a été automatiquement soumis.',
      severity: 'warning'
    }
  };

  /**
   * Show error modal
   * @param {string} code - Error code (e.g., 'MEDIA_001')
   * @param {object} options - Additional options (customMessage, customSolution)
   */
  function showError(code, options = {}) {
    const errorDef = ERROR_CATALOG[code];
    
    if (!errorDef) {
      console.error('Unknown error code:', code);
      code = 'UNKNOWN';
    }
    
    const title = options.customTitle || (errorDef ? errorDef.title : 'Erreur');
    const message = options.customMessage || (errorDef ? errorDef.message : 'Une erreur est survenue.');
    const solution = options.customSolution || (errorDef ? errorDef.solution : 'Contactez le support.');
    const severity = errorDef ? errorDef.severity : 'error';
    const icon = SEVERITY_ICONS[severity];
    
    // Create overlay
    const overlay = document.createElement('div');
    overlay.className = 'error-modal-overlay';
    
    // Create modal
    const modal = document.createElement('div');
    modal.className = 'error-modal';
    
    // Header
    const header = document.createElement('div');
    header.className = 'error-modal-header';
    
    const iconElement = document.createElement('span');
    iconElement.className = 'error-modal-icon';
    iconElement.textContent = icon;
    
    const titleElement = document.createElement('h3');
    titleElement.className = 'error-modal-title';
    titleElement.textContent = title;
    
    header.appendChild(iconElement);
    header.appendChild(titleElement);
    
    // Message
    const messageElement = document.createElement('div');
    messageElement.className = 'error-modal-message';
    messageElement.textContent = message;
    
    // Solution
    const solutionElement = document.createElement('div');
    solutionElement.className = 'error-modal-solution';
    solutionElement.innerHTML = `<strong>Solution:</strong> ${solution}`;
    
    // Code
    const codeElement = document.createElement('div');
    codeElement.className = 'error-modal-code';
    codeElement.textContent = `Code: ${code}`;
    
    // Actions
    const actions = document.createElement('div');
    actions.className = 'error-modal-actions';
    
    const closeButton = document.createElement('button');
    closeButton.className = 'btn btn-primary';
    closeButton.textContent = 'Compris';
    closeButton.onclick = () => {
      document.body.removeChild(overlay);
    };
    
    actions.appendChild(closeButton);
    
    // Assemble modal
    modal.appendChild(header);
    modal.appendChild(messageElement);
    modal.appendChild(solutionElement);
    modal.appendChild(codeElement);
    modal.appendChild(actions);
    
    overlay.appendChild(modal);
    
    // Close on overlay click
    overlay.onclick = (e) => {
      if (e.target === overlay) {
        document.body.removeChild(overlay);
      }
    };
    
    document.body.appendChild(overlay);
    
    // Focus the close button
    setTimeout(() => closeButton.focus(), 100);
  }

  /**
   * Create a custom error
   * @param {string} title
   * @param {string} message
   * @param {string} solution
   * @param {string} severity - 'error', 'warning', 'info'
   */
  function showCustomError(title, message, solution, severity = 'error') {
    showError('CUSTOM', {
      customTitle: title,
      customMessage: message,
      customSolution: solution
    });
  }

  // Export to global object
  window.ErrorHandler = {
    show: showError,
    showCustom: showCustomError,
    codes: ERROR_CATALOG
  };

})(window);
