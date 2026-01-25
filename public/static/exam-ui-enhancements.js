// QCM Platform - UI Enhancements
// Priority 4: Max 2-click interface

(function() {
  "use strict";

  // ═══════════════════════════════════════════════════════════
  // EXAM CARD RENDERING WITH PHASE SUPPORT
  // ═══════════════════════════════════════════════════════════

  window.QCM_UI = window.QCM_UI || {};

  /**
   * Render exam card for students with simplified interface
   * @param {Object} exam - Exam object with schedule info
   * @returns {HTMLElement} - Card element
   */
  function renderExamCardStudent(exam) {
    const card = document.createElement('div');
    card.className = 'exam-card';
    
    const title = document.createElement('h3');
    title.textContent = exam.title;
    card.appendChild(title);

    if (!exam.schedule) {
      // No schedule - not available yet
      const badge = document.createElement('span');
      badge.className = 'badge';
      badge.textContent = 'Pas encore programmé';
      card.appendChild(badge);
      return card;
    }

    const phase = exam.schedule.phase;
    
    if (phase === 'NotYet') {
      // Scheduled but not started
      card.classList.add('scheduled');
      const dateP = document.createElement('p');
      dateP.textContent = `Programmé : ${formatDateTime(exam.schedule.start_datetime_ms)}`;
      card.appendChild(dateP);
      
      const durationP = document.createElement('p');
      durationP.textContent = `Durée : ${formatDuration(exam.schedule.duration_ms)}`;
      card.appendChild(durationP);
      
      const badge = document.createElement('span');
      badge.className = 'badge';
      badge.textContent = 'À venir';
      card.appendChild(badge);
    }
    else if (phase === 'Lobby') {
      // Lobby phase - accumulating students
      card.classList.add('lobby');
      const countdownP = document.createElement('p');
      countdownP.className = 'countdown';
      countdownP.textContent = `Début dans ${formatCountdown(exam.schedule.start_datetime_ms)}`;
      card.appendChild(countdownP);
      
      const lobbyP = document.createElement('p');
      lobbyP.textContent = `${exam.schedule.lobby_count || 0} étudiants en attente`;
      card.appendChild(lobbyP);
      
      const waitBtn = document.createElement('button');
      waitBtn.className = 'btn btn-primary btn-large pulse';
      waitBtn.textContent = '⏳ EN ATTENTE...';
      waitBtn.disabled = true;
      card.appendChild(waitBtn);
      
      // Auto-refresh countdown
      updateCountdown(countdownP, exam.schedule.start_datetime_ms);
    }
    else if (phase === 'Running' || phase === 'LateJoinAllowed') {
      // Exam is running - ONE CLICK to start
      card.classList.add('ready');
      const timeP = document.createElement('p');
      timeP.textContent = `Temps restant: ${formatTime(exam.schedule.remaining_ms)}`;
      card.appendChild(timeP);
      
      const startBtn = document.createElement('button');
      startBtn.className = 'btn btn-primary btn-large';
      startBtn.textContent = '▶ COMMENCER';
      startBtn.onclick = () => startExam(exam.exam_version_id, exam.schedule.schedule_id);
      card.appendChild(startBtn);
    }
    else if (phase === 'LateJoinClosed') {
      // Exam running but no new joins
      card.classList.add('closed');
      const msg = document.createElement('p');
      msg.textContent = 'Examen en cours - Nouvelles entrées fermées';
      card.appendChild(msg);
      
      const badge = document.createElement('span');
      badge.className = 'badge badge-warning';
      badge.textContent = 'Fermé';
      card.appendChild(badge);
    }
    else if (phase === 'Ended') {
      // Exam ended
      card.classList.add('ended');
      const badge = document.createElement('span');
      badge.className = 'badge';
      badge.textContent = 'Terminé';
      card.appendChild(badge);
    }
    
    return card;
  }

  /**
   * Render exam card for admin with 2-click scheduling
   * @param {Object} exam - Exam object
   * @returns {HTMLElement} - Card element
   */
  function renderExamCardAdmin(exam) {
    const card = document.createElement('div');
    card.className = 'exam-card admin';
    
    const title = document.createElement('h3');
    title.textContent = exam.title;
    card.appendChild(title);
    
    const btnGroup = document.createElement('div');
    btnGroup.className = 'btn-group';
    
    // CLICK 1: Schedule button
    const scheduleBtn = document.createElement('button');
    scheduleBtn.className = 'btn btn-secondary';
    scheduleBtn.textContent = '📅 Programmer';
    scheduleBtn.onclick = () => openScheduleModal(exam);
    btnGroup.appendChild(scheduleBtn);
    
    // OR CLICK 1: Activate now button
    const activateBtn = document.createElement('button');
    activateBtn.className = 'btn btn-primary';
    activateBtn.textContent = '▶ Activer maintenant';
    activateBtn.onclick = () => activateExamNow(exam);
    btnGroup.appendChild(activateBtn);
    
    card.appendChild(btnGroup);
    
    // Show existing schedules
    if (exam.schedules && exam.schedules.length > 0) {
      const scheduleList = document.createElement('ul');
      scheduleList.className = 'schedule-list';
      exam.schedules.forEach(s => {
        const li = document.createElement('li');
        li.textContent = formatDateTime(s.start_datetime_ms);
        scheduleList.appendChild(li);
      });
      card.appendChild(scheduleList);
    }
    
    return card;
  }

  /**
   * Open schedule modal (CLICK 2)
   * @param {Object} exam - Exam to schedule
   */
  function openScheduleModal(exam) {
    const modal = document.createElement('div');
    modal.className = 'modal';
    modal.id = 'schedule-modal';
    
    const content = document.createElement('div');
    content.className = 'modal-content';
    
    const title = document.createElement('h2');
    title.textContent = `Programmer : ${exam.title}`;
    content.appendChild(title);
    
    // Start datetime
    const startGroup = createFormGroup('Date et heure de début', 'datetime-local', 'schedule-start');
    content.appendChild(startGroup);
    
    // End datetime
    const endGroup = createFormGroup('Date et heure de fin stricte', 'datetime-local', 'schedule-end');
    content.appendChild(endGroup);
    
    // Duration (hours and minutes)
    const durationRow = document.createElement('div');
    durationRow.className = 'form-row';
    
    const hoursGroup = createFormGroup('Durée (heures)', 'number', 'schedule-hours', '1');
    hoursGroup.querySelector('input').min = '0';
    hoursGroup.querySelector('input').max = '12';
    durationRow.appendChild(hoursGroup);
    
    const minutesGroup = createFormGroup('Minutes', 'number', 'schedule-minutes', '30');
    minutesGroup.querySelector('input').min = '0';
    minutesGroup.querySelector('input').max = '59';
    durationRow.appendChild(minutesGroup);
    
    content.appendChild(durationRow);
    
    // Advanced options (collapsible)
    const details = document.createElement('details');
    const summary = document.createElement('summary');
    summary.textContent = '⚙️ Options avancées';
    details.appendChild(summary);
    
    const lobbyGroup = createFormGroup('Lobby (minutes avant)', 'number', 'schedule-lobby', '10');
    lobbyGroup.querySelector('input').min = '0';
    lobbyGroup.querySelector('input').max = '60';
    details.appendChild(lobbyGroup);
    
    const lateJoinGroup = createFormGroup('Late join (minutes après)', 'number', 'schedule-latejoin', '15');
    lateJoinGroup.querySelector('input').min = '0';
    lateJoinGroup.querySelector('input').max = '60';
    details.appendChild(lateJoinGroup);
    
    content.appendChild(details);
    
    // Actions
    const actions = document.createElement('div');
    actions.className = 'modal-actions';
    
    const cancelBtn = document.createElement('button');
    cancelBtn.className = 'btn btn-secondary';
    cancelBtn.textContent = 'Annuler';
    cancelBtn.onclick = () => closeModal();
    actions.appendChild(cancelBtn);
    
    const confirmBtn = document.createElement('button');
    confirmBtn.className = 'btn btn-primary';
    confirmBtn.textContent = '✓ Programmer';
    confirmBtn.onclick = () => confirmSchedule(exam.exam_version_id);
    actions.appendChild(confirmBtn);
    
    content.appendChild(actions);
    modal.appendChild(content);
    document.body.appendChild(modal);
  }

  /**
   * Confirm schedule creation
   * @param {string} examId - Exam version ID
   */
  async function confirmSchedule(examId) {
    const start = document.getElementById('schedule-start').value;
    const end = document.getElementById('schedule-end').value;
    const hours = parseInt(document.getElementById('schedule-hours').value) || 0;
    const minutes = parseInt(document.getElementById('schedule-minutes').value) || 0;
    const lobby = parseInt(document.getElementById('schedule-lobby').value) || 10;
    const latejoin = parseInt(document.getElementById('schedule-latejoin').value) || 15;
    
    if (!start || !end) {
      showToast('⚠️ Veuillez remplir les dates de début et fin', 'warning');
      return;
    }
    
    try {
      const response = await fetch(`/admin/exam/${examId}/schedules`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          start_datetime_ms: new Date(start).getTime(),
          end_datetime_ms: new Date(end).getTime(),
          duration_ms: (hours * 60 + minutes) * 60 * 1000,
          lobby_minutes: lobby,
          late_join_minutes: latejoin
        })
      });
      
      if (response.ok) {
        closeModal();
        showToast('✓ Examen programmé avec succès', 'success');
        refreshExamList();
      } else {
        const err = await response.json();
        showToast(`❌ Erreur: ${err.error?.message || 'Erreur inconnue'}`, 'error');
      }
    } catch (err) {
      showToast(`❌ Erreur réseau: ${err.message}`, 'error');
    }
  }

  /**
   * Activate exam immediately
   * @param {Object} exam - Exam to activate
   */
  async function activateExamNow(exam) {
    const now = Date.now();
    const duration = exam.duration_ms || 90 * 60 * 1000; // Default 1.5h
    const end = now + duration + 30 * 60 * 1000; // +30 min buffer
    
    try {
      const response = await fetch(`/admin/exam/${exam.exam_version_id}/schedules`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          start_datetime_ms: now + 5 * 60 * 1000, // Start in 5 min
          end_datetime_ms: end,
          duration_ms: duration,
          lobby_minutes: 5,
          late_join_minutes: 10
        })
      });
      
      if (response.ok) {
        showToast('✓ Examen activé - Démarrage dans 5 minutes', 'success');
        refreshExamList();
      } else {
        const err = await response.json();
        showToast(`❌ Erreur: ${err.error?.message || 'Erreur inconnue'}`, 'error');
      }
    } catch (err) {
      showToast(`❌ Erreur réseau: ${err.message}`, 'error');
    }
  }

  // ═══════════════════════════════════════════════════════════
  // HELPER FUNCTIONS
  // ═══════════════════════════════════════════════════════════

  function createFormGroup(label, type, id, defaultValue) {
    const group = document.createElement('div');
    group.className = 'form-group';
    
    const labelEl = document.createElement('label');
    labelEl.textContent = label;
    labelEl.htmlFor = id;
    group.appendChild(labelEl);
    
    const input = document.createElement('input');
    input.type = type;
    input.id = id;
    input.required = true;
    if (defaultValue) input.value = defaultValue;
    group.appendChild(input);
    
    return group;
  }

  function closeModal() {
    const modal = document.getElementById('schedule-modal');
    if (modal) modal.remove();
  }

  function formatDateTime(ms) {
    const d = new Date(ms);
    return d.toLocaleString('fr-FR', { 
      dateStyle: 'short', 
      timeStyle: 'short' 
    });
  }

  function formatDuration(ms) {
    const hours = Math.floor(ms / 3600000);
    const minutes = Math.floor((ms % 3600000) / 60000);
    if (hours > 0) return `${hours}h${minutes > 0 ? minutes : ''}`;
    return `${minutes} min`;
  }

  function formatTime(ms) {
    if (ms <= 0) return '0 min';
    const minutes = Math.floor(ms / 60000);
    const seconds = Math.floor((ms % 60000) / 1000);
    return `${minutes}:${seconds.toString().padStart(2, '0')}`;
  }

  function formatCountdown(targetMs) {
    const diff = targetMs - Date.now();
    if (diff <= 0) return 'Maintenant !';
    
    const minutes = Math.floor(diff / 60000);
    const seconds = Math.floor((diff % 60000) / 1000);
    
    if (minutes > 0) return `${minutes} min ${seconds} s`;
    return `${seconds} s`;
  }

  function updateCountdown(element, targetMs) {
    const interval = setInterval(() => {
      element.textContent = `Début dans ${formatCountdown(targetMs)}`;
      if (Date.now() >= targetMs) {
        clearInterval(interval);
        element.textContent = 'Début maintenant !';
      }
    }, 1000);
  }

  function startExam(examId, scheduleId) {
    console.log('[UI] Starting exam:', examId, scheduleId);
    // Integration with existing exam start flow
    // This would call the existing preopen/ready flow
  }

  function refreshExamList() {
    console.log('[UI] Refreshing exam list');
    // Trigger a re-render of the exam list
  }

  function showToast(message, type) {
    console.log(`[Toast ${type}]`, message);
    // Could integrate with existing notification system
    alert(message); // Temporary
  }

  // Export to global scope
  window.QCM_UI.renderExamCardStudent = renderExamCardStudent;
  window.QCM_UI.renderExamCardAdmin = renderExamCardAdmin;
  window.QCM_UI.activateExamNow = activateExamNow;

})();
