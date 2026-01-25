const RunsManager = {
    runs: [],
    filters: { status: '', exam_id: '', cohort_id: '' },
    
    async init() {
        await this.loadRuns();
        this.render();
    },
    
    async loadRuns() {
        const params = new URLSearchParams(this.filters);
        const resp = await fetch(`/admin/runs?${params}`);
        this.runs = await resp.json();
    },
    
    render() {
        const container = document.getElementById('runs-container');
        container.innerHTML = `
            <div class="runs-header">
                <h2>📅 Sessions d'examen</h2>
                <button class="btn btn-primary" onclick="RunsManager.openCreateModal()">
                    + Nouvelle session
                </button>
            </div>
            
            <div class="runs-filters">
                <select id="filter-status" onchange="RunsManager.applyFilters()">
                    <option value="">Tous les statuts</option>
                    <option value="scheduled">📅 Programmé</option>
                    <option value="open">🟢 Ouvert</option>
                    <option value="closed">🔴 Fermé</option>
                    <option value="cancelled">❌ Annulé</option>
                </select>
                <select id="filter-exam" onchange="RunsManager.applyFilters()">
                    <option value="">Tous les examens</option>
                    ${this.exams?.map(e => `<option value="${e.id}">${escapeHtml(e.title)}</option>`).join('') || ''}
                </select>
            </div>
            
            <div class="runs-list">
                ${this.runs.map(run => this.renderRunCard(run)).join('')}
            </div>
        `;
    },
    
    renderRunCard(run) {
        const statusBadge = {
            'scheduled': '<span class="badge badge-info">📅 Programmé</span>',
            'open': '<span class="badge badge-success">🟢 Ouvert</span>',
            'closed': '<span class="badge badge-secondary">🔴 Fermé</span>',
            'cancelled': '<span class="badge badge-danger">❌ Annulé</span>',
        }[run.status] || '';
        
        const startDate = new Date(run.scheduled_start_ms).toLocaleString('fr-FR');
        const endDate = new Date(run.scheduled_end_ms).toLocaleString('fr-FR');
        
        return `
            <div class="run-card" data-run-id="${run.run_id}">
                <div class="run-card-header">
                    <h3>${escapeHtml(run.title)}</h3>
                    ${statusBadge}
                </div>
                <div class="run-card-body">
                    <p><strong>Examen:</strong> ${escapeHtml(run.exam_title || 'N/A')}</p>
                    <p><strong>Cohorte:</strong> ${escapeHtml(run.cohort_name || 'N/A')}</p>
                    <p><strong>Début:</strong> ${startDate}</p>
                    <p><strong>Fin:</strong> ${endDate}</p>
                    <p><strong>Participants:</strong> ${run.participant_count || 0}</p>
                </div>
                <div class="run-card-actions">
                    ${run.status === 'scheduled' ? `
                        <button class="btn btn-sm btn-success" onclick="RunsManager.openRun('${run.run_id}')">▶ Ouvrir</button>
                        <button class="btn btn-sm btn-secondary" onclick="RunsManager.editRun('${run.run_id}')">✏️ Modifier</button>
                        <button class="btn btn-sm btn-danger" onclick="RunsManager.deleteRun('${run.run_id}')">🗑️ Supprimer</button>
                    ` : ''}
                    ${run.status === 'open' ? `
                        <button class="btn btn-sm btn-warning" onclick="RunsManager.closeRun('${run.run_id}')">⏹ Fermer</button>
                        <button class="btn btn-sm btn-danger" onclick="RunsManager.cancelRun('${run.run_id}')">❌ Annuler</button>
                    ` : ''}
                    <button class="btn btn-sm btn-info" onclick="RunsManager.viewDetails('${run.run_id}')">📊 Détails</button>
                </div>
            </div>
        `;
    },
    
    openCreateModal() {
        const modal = document.createElement('div');
        modal.className = 'modal-overlay';
        modal.innerHTML = `
            <div class="modal runs-modal">
                <div class="modal-header">
                    <h2>📅 Nouvelle session d'examen</h2>
                    <button class="modal-close" onclick="RunsManager.closeModal()">×</button>
                </div>
                <div class="modal-body">
                    <div class="form-group">
                        <label>Titre de la session *</label>
                        <input type="text" id="run-title" placeholder="Ex: Session Janvier 2026" required>
                    </div>
                    <div class="form-group">
                        <label>Examen *</label>
                        <select id="run-exam" required>
                            <option value="">Sélectionner un examen</option>
                        </select>
                    </div>
                    <div class="form-group">
                        <label>Cohorte *</label>
                        <select id="run-cohort" required>
                            <option value="">Sélectionner une cohorte</option>
                        </select>
                    </div>
                    <div class="form-row">
                        <div class="form-group">
                            <label>Date/heure de début *</label>
                            <input type="datetime-local" id="run-start" required>
                        </div>
                        <div class="form-group">
                            <label>Date/heure de fin *</label>
                            <input type="datetime-local" id="run-end" required>
                        </div>
                    </div>
                    <div class="form-group">
                        <label>Options</label>
                        <div class="checkbox-group">
                            <label class="checkbox-label">
                                <input type="checkbox" id="run-auto-open" checked>
                                Ouvrir automatiquement à l'heure de début
                            </label>
                            <label class="checkbox-label">
                                <input type="checkbox" id="run-auto-close" checked>
                                Fermer automatiquement à l'heure de fin
                            </label>
                            <label class="checkbox-label">
                                <input type="checkbox" id="run-late-start" checked>
                                Autoriser les retardataires
                            </label>
                        </div>
                    </div>
                    <div class="form-group" id="late-grace-group">
                        <label>Délai de grâce pour retardataires (minutes)</label>
                        <input type="number" id="run-late-grace" value="15" min="0" max="60">
                    </div>
                </div>
                <div class="modal-footer">
                    <button class="btn btn-secondary" onclick="RunsManager.closeModal()">Annuler</button>
                    <button class="btn btn-primary" onclick="RunsManager.createRun()">Créer la session</button>
                </div>
            </div>
        `;
        document.body.appendChild(modal);
        this.loadExamsAndCohorts();
    },
    
    async createRun() {
        const data = {
            title: document.getElementById('run-title').value,
            exam_version_id: document.getElementById('run-exam').value,
            cohort_id: document.getElementById('run-cohort').value,
            scheduled_start_ms: new Date(document.getElementById('run-start').value).getTime(),
            scheduled_end_ms: new Date(document.getElementById('run-end').value).getTime(),
            auto_open: document.getElementById('run-auto-open').checked,
            auto_close: document.getElementById('run-auto-close').checked,
            allow_late_start: document.getElementById('run-late-start').checked,
            late_start_grace_ms: parseInt(document.getElementById('run-late-grace').value) * 60000,
        };
        
        const resp = await fetch('/admin/runs', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
                'X-CSRF-Token': getCsrfToken(),
            },
            body: JSON.stringify(data),
        });
        
        if (resp.ok) {
            showToast('✅ Session créée');
            this.closeModal();
            this.init();
        } else {
            const err = await resp.json();
            showToast(`❌ ${err.message}`, 'error');
        }
    },
    
    async openRun(runId) {
        if (!confirm('Ouvrir cette session maintenant ?')) return;
        await this.runAction(runId, 'open');
    },
    
    async closeRun(runId) {
        if (!confirm('Fermer cette session ?')) return;
        await this.runAction(runId, 'close');
    },
    
    async cancelRun(runId) {
        if (!confirm('Annuler cette session ? Les participants en cours seront interrompus.')) return;
        await this.runAction(runId, 'cancel');
    },
    
    async runAction(runId, action) {
        const resp = await fetch(`/admin/runs/${runId}/${action}`, {
            method: 'POST',
            headers: { 'X-CSRF-Token': getCsrfToken() },
        });
        
        if (resp.ok) {
            showToast(`✅ Session ${action === 'open' ? 'ouverte' : action === 'close' ? 'fermée' : 'annulée'}`);
            this.init();
        } else {
            showToast('❌ Erreur', 'error');
        }
    },
    
    closeModal() {
        document.querySelector('.modal-overlay')?.remove();
    }
};
