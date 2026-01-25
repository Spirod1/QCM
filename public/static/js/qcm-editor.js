// QCM Editor - Simplified 3-Column Layout
(function(window) {
  'use strict';

  /**
   * Question types
   */
  const QUESTION_TYPES = {
    SINGLE: { id: 'single', label: 'Choix unique', icon: '○' },
    MULTIPLE: { id: 'multiple', label: 'Choix multiple', icon: '☐' },
    FREE: { id: 'free', label: 'Réponse libre', icon: '✎' },
    ORDER: { id: 'order', label: 'Ordonner', icon: '↕' }
  };

  let currentQCM = {
    title: '',
    questions: []
  };

  let activeQuestionIndex = -1;
  let uploadZone = null;

  /**
   * Initialize QCM editor
   * @param {HTMLElement} container
   */
  function init(container) {
    if (!container) return;

    // Create 3-column layout
    container.innerHTML = `
      <div class="qcm-editor">
        <div class="qcm-editor-left">
          <h3>Questions</h3>
          <button class="btn btn-primary" id="add-question-btn" style="width: 100%; margin-bottom: var(--space-md);">➕ Ajouter</button>
          <div id="question-list"></div>
        </div>
        <div class="qcm-editor-center">
          <div id="question-editor">
            <p style="color: var(--apple-gray); text-align: center; padding: var(--space-lg);">
              Sélectionnez ou créez une question
            </p>
          </div>
        </div>
        <div class="qcm-editor-right">
          <h3>Médias</h3>
          <div id="media-upload-container"></div>
          <h3 style="margin-top: var(--space-lg);">Options</h3>
          <div id="question-options"></div>
        </div>
      </div>
    `;

    // Initialize media upload
    const mediaContainer = document.getElementById('media-upload-container');
    if (window.MediaUpload && mediaContainer) {
      uploadZone = window.MediaUpload.createUploadZone(mediaContainer, {
        onFileSelect: handleMediaSelect,
        onUploadComplete: handleMediaUploadComplete,
        onError: (errorCode) => {
          if (window.ErrorHandler) {
            window.ErrorHandler.show(errorCode);
          }
        }
      });
    }

    // Add question button
    document.getElementById('add-question-btn').addEventListener('click', addQuestion);

    renderQuestionList();
  }

  /**
   * Add new question
   */
  function addQuestion() {
    const newQuestion = {
      id: Date.now().toString(),
      type: 'single',
      title: '',
      answers: [
        { id: '1', text: '', correct: false },
        { id: '2', text: '', correct: false }
      ],
      media: null
    };

    currentQCM.questions.push(newQuestion);
    activeQuestionIndex = currentQCM.questions.length - 1;
    
    renderQuestionList();
    renderQuestionEditor();
  }

  /**
   * Render question list
   */
  function renderQuestionList() {
    const listContainer = document.getElementById('question-list');
    if (!listContainer) return;

    listContainer.innerHTML = '';

    if (currentQCM.questions.length === 0) {
      listContainer.innerHTML = '<p style="color: var(--apple-gray); font-size: 12px;">Aucune question</p>';
      return;
    }

    currentQCM.questions.forEach((question, index) => {
      const item = document.createElement('div');
      item.className = 'question-list-item';
      if (index === activeQuestionIndex) {
        item.classList.add('active');
      }

      const title = question.title || `Question ${index + 1}`;
      const typeIcon = QUESTION_TYPES[question.type.toUpperCase()]?.icon || '○';

      item.innerHTML = `
        <div style="display: flex; align-items: center; gap: var(--space-sm);">
          <span style="font-size: 20px;">${typeIcon}</span>
          <span style="flex-grow: 1;">${title}</span>
          <button class="btn-delete" style="background: none; border: none; cursor: pointer; color: var(--apple-red);">✕</button>
        </div>
      `;

      item.addEventListener('click', (e) => {
        if (!e.target.classList.contains('btn-delete')) {
          activeQuestionIndex = index;
          renderQuestionList();
          renderQuestionEditor();
        }
      });

      item.querySelector('.btn-delete').addEventListener('click', (e) => {
        e.stopPropagation();
        deleteQuestion(index);
      });

      listContainer.appendChild(item);
    });
  }

  /**
   * Render question editor
   */
  function renderQuestionEditor() {
    const editorContainer = document.getElementById('question-editor');
    if (!editorContainer || activeQuestionIndex < 0) return;

    const question = currentQCM.questions[activeQuestionIndex];

    editorContainer.innerHTML = `
      <div>
        <label style="display: block; margin-bottom: var(--space-sm); font-weight: 600;">Type de question</label>
        <div class="question-type-selector">
          ${Object.values(QUESTION_TYPES).map(type => `
            <button class="question-type-button ${question.type === type.id ? 'active' : ''}" data-type="${type.id}">
              <div style="font-size: 24px; margin-bottom: var(--space-sm);">${type.icon}</div>
              <div style="font-size: 11px;">${type.label}</div>
            </button>
          `).join('')}
        </div>
      </div>

      <div style="margin-top: var(--space-lg);">
        <label style="display: block; margin-bottom: var(--space-sm); font-weight: 600;">Question</label>
        <input type="text" id="question-title" class="answer-input" style="width: 100%; padding: var(--space-md); border: 1px solid var(--apple-gray); border-radius: var(--radius-md);" placeholder="Entrez la question..." value="${question.title}">
      </div>

      <div style="margin-top: var(--space-lg);">
        <label style="display: block; margin-bottom: var(--space-sm); font-weight: 600;">Réponses</label>
        <div id="answers-container"></div>
        <button class="btn btn-secondary" id="add-answer-btn" style="margin-top: var(--space-sm);">➕ Ajouter une réponse</button>
      </div>
    `;

    // Question title input
    document.getElementById('question-title').addEventListener('input', (e) => {
      question.title = e.target.value;
      renderQuestionList();
    });

    // Type selector buttons
    editorContainer.querySelectorAll('.question-type-button').forEach(btn => {
      btn.addEventListener('click', () => {
        question.type = btn.dataset.type;
        renderQuestionEditor();
      });
    });

    // Add answer button
    document.getElementById('add-answer-btn').addEventListener('click', () => {
      question.answers.push({
        id: Date.now().toString(),
        text: '',
        correct: false
      });
      renderAnswers();
    });

    renderAnswers();
  }

  /**
   * Render answers
   */
  function renderAnswers() {
    const answersContainer = document.getElementById('answers-container');
    if (!answersContainer || activeQuestionIndex < 0) return;

    const question = currentQCM.questions[activeQuestionIndex];
    answersContainer.innerHTML = '';

    question.answers.forEach((answer, index) => {
      const answerItem = document.createElement('div');
      answerItem.className = 'answer-item';

      const inputType = question.type === 'single' ? 'radio' : 'checkbox';
      
      answerItem.innerHTML = `
        <input type="${inputType}" class="answer-checkbox" name="correct-answer-${activeQuestionIndex}" ${answer.correct ? 'checked' : ''}>
        <input type="text" class="answer-input" placeholder="Réponse ${index + 1}" value="${answer.text}">
        <button class="answer-delete">✕</button>
      `;

      // Correct answer checkbox/radio
      answerItem.querySelector('.answer-checkbox').addEventListener('change', (e) => {
        if (question.type === 'single') {
          // Radio: only one correct answer
          question.answers.forEach(a => a.correct = false);
          answer.correct = e.target.checked;
        } else {
          // Checkbox: multiple correct answers
          answer.correct = e.target.checked;
        }
      });

      // Answer text input
      answerItem.querySelector('.answer-input').addEventListener('input', (e) => {
        answer.text = e.target.value;
      });

      // Delete answer
      answerItem.querySelector('.answer-delete').addEventListener('click', () => {
        question.answers.splice(index, 1);
        renderAnswers();
      });

      answersContainer.appendChild(answerItem);
    });
  }

  /**
   * Delete question
   */
  function deleteQuestion(index) {
    if (confirm('Supprimer cette question ?')) {
      currentQCM.questions.splice(index, 1);
      if (activeQuestionIndex >= currentQCM.questions.length) {
        activeQuestionIndex = currentQCM.questions.length - 1;
      }
      renderQuestionList();
      if (activeQuestionIndex >= 0) {
        renderQuestionEditor();
      } else {
        document.getElementById('question-editor').innerHTML = '<p style="color: var(--apple-gray); text-align: center; padding: var(--space-lg);">Sélectionnez ou créez une question</p>';
      }
    }
  }

  /**
   * Handle media selection
   */
  function handleMediaSelect(file, type) {
    console.log('Media selected:', file.name, type);
    if (window.Toast) {
      window.Toast.info('Fichier sélectionné: ' + file.name);
    }
  }

  /**
   * Handle media upload completion
   */
  function handleMediaUploadComplete(response) {
    console.log('Media uploaded:', response);
    if (activeQuestionIndex >= 0) {
      currentQCM.questions[activeQuestionIndex].media = response;
      if (window.Toast) {
        window.Toast.success('Média ajouté à la question');
      }
    }
  }

  /**
   * Validate QCM
   */
  function validate() {
    const errors = [];

    if (currentQCM.questions.length === 0) {
      errors.push({ code: 'QCM_001', message: 'Aucune question créée' });
    }

    currentQCM.questions.forEach((question, index) => {
      if (!question.title.trim()) {
        errors.push({ code: 'QCM_001', message: `Question ${index + 1}: titre manquant` });
      }

      if (question.answers.length < 2) {
        errors.push({ code: 'QCM_001', message: `Question ${index + 1}: au moins 2 réponses requises` });
      }

      const hasCorrectAnswer = question.answers.some(a => a.correct);
      if (!hasCorrectAnswer) {
        errors.push({ code: 'QCM_002', message: `Question ${index + 1}: aucune réponse correcte` });
      }
    });

    return { valid: errors.length === 0, errors };
  }

  /**
   * Get QCM data
   */
  function getData() {
    return currentQCM;
  }

  /**
   * Load QCM data
   */
  function loadData(data) {
    currentQCM = data;
    activeQuestionIndex = currentQCM.questions.length > 0 ? 0 : -1;
    renderQuestionList();
    if (activeQuestionIndex >= 0) {
      renderQuestionEditor();
    }
  }

  // Export to global object
  window.QCMEditor = {
    init,
    validate,
    getData,
    loadData
  };

})(window);
