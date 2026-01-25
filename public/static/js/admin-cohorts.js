// Cohorts & Runs Management Module
// CRUD operations for cohorts and exam sessions

const CohortsManager = {
    async init() {
        await this.loadCohorts();
        this.bindEvents();
    },
    
    async loadCohorts() {
        try {
            const response = await fetch('/admin/cohorts');
            const cohorts = await response.json();
            this.renderCohortsList(cohorts);
        } catch (e) {
            console.error('Error loading cohorts:', e);
            this.showToast('Erreur lors du chargement des cohortes', 'error');
        }
    },
    
    renderCohortsList(cohorts) {
        const container = document.getElementById('cohorts-list');
        if (!container) return;
        
        container.innerHTML = `
            <div class="cohorts-header">
                <h2>Cohortes</h2>
                <button onclick="CohortsManager.showCreateModal()" class="btn btn-primary">
                    + Nouvelle cohorte
                </button>
            </div>
            <table class="data-table">
                <thead>
                    <tr>
                        <th>Nom</th>
                        <th>Description</th>
                        <th>Membres</th>
                        <th>Actions</th>
                    </tr>
                </thead>
                <tbody>
                    ${cohorts.map(c => `
                        <tr>
                            <td>${this.escapeHtml(c.name)}</td>
                            <td>${this.escapeHtml(c.description || '-')}</td>
                            <td>${c.member_count || 0} étudiants</td>
                            <td>
                                <button onclick="CohortsManager.viewMembers('${c.cohort_id}')" class="btn-sm">
                                    👥 Membres
                                </button>
                                <button onclick="CohortsManager.importCSV('${c.cohort_id}')" class="btn-sm">
                                    📥 Import CSV
                                </button>
                                <button onclick="CohortsManager.edit('${c.cohort_id}')" class="btn-sm">
                                    ✏️ Modifier
                                </button>
                                <button onclick="CohortsManager.delete('${c.cohort_id}')" class="btn-sm btn-danger">
                                    🗑️ Supprimer
                                </button>
                            </td>
                        </tr>
                    `).join('')}
                </tbody>
            </table>
        `;
    },
    
    showCreateModal() {
        const modal = this.createModal('Nouvelle cohorte', `
            <form id="cohort-form">
                <div class="form-group">
                    <label>Nom de la cohorte *</label>
                    <input type="text" name="name" required placeholder="Ex: L3 Informatique 2024">
                </div>
                <div class="form-group">
                    <label>Description</label>
                    <textarea name="description" placeholder="Description optionnelle"></textarea>
                </div>
            </form>
        `, async () => {
            const form = document.getElementById('cohort-form');
            if (!form.checkValidity()) {
                form.reportValidity();
                return;
            }
            const data = Object.fromEntries(new FormData(form));
            await this.createCohort(data);
        });
    },
    
    async createCohort(data) {
        try {
            const response = await fetch('/admin/cohorts', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(data)
            });
            
            if (response.ok) {
                this.closeModal();
                await this.loadCohorts();
                this.showToast('Cohorte créée avec succès');
            } else {
                const error = await response.json();
                this.showToast('Erreur: ' + (error.message || 'Erreur inconnue'), 'error');
            }
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    async importCSV(cohortId) {
        const input = document.createElement('input');
        input.type = 'file';
        input.accept = '.csv';
        input.onchange = async (e) => {
            const file = e.target.files[0];
            if (!file) return;
            
            try {
                const content = await file.text();
                
                const response = await fetch(`/admin/cohorts/${cohortId}/import`, {
                    method: 'POST',
                    headers: { 'Content-Type': 'text/csv' },
                    body: content
                });
                
                const result = await response.json();
                this.showToast(`${result.imported || 0} membres importés`);
                await this.loadCohorts();
            } catch (e) {
                this.showToast('Erreur lors de l\'import: ' + e.message, 'error');
            }
        };
        input.click();
    },
    
    async viewMembers(cohortId) {
        try {
            const response = await fetch(`/admin/cohorts/${cohortId}/members`);
            const members = await response.json();
            
            const modal = this.createModal('Membres de la cohorte', `
                <div class="members-list">
                    ${members.length === 0 ? '<p class="muted">Aucun membre</p>' : ''}
                    <table class="data-table">
                        ${members.length > 0 ? `
                            <thead>
                                <tr>
                                    <th>Nom d'utilisateur</th>
                                    <th>Email</th>
                                    <th>Action</th>
                                </tr>
                            </thead>
                            <tbody>
                                ${members.map(m => `
                                    <tr>
                                        <td>${this.escapeHtml(m.username)}</td>
                                        <td>${this.escapeHtml(m.email || '-')}</td>
                                        <td>
                                            <button class="btn-sm btn-danger remove-member-btn" 
                                                    data-cohort-id="${this.escapeHtml(cohortId)}" 
                                                    data-user-id="${this.escapeHtml(m.user_id)}">
                                                Retirer
                                            </button>
                                        </td>
                                    </tr>
                                `).join('')}
                            </tbody>
                        ` : ''}
                    </table>
                </div>
            `, null);
            
            // Add event delegation for remove buttons
            modal.addEventListener('click', (e) => {
                if (e.target.classList.contains('remove-member-btn')) {
                    const cohortId = e.target.dataset.cohortId;
                    const userId = e.target.dataset.userId;
                    this.removeMember(cohortId, userId);
                }
            });
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    async edit(cohortId) {
        try {
            const response = await fetch(`/admin/cohorts/${cohortId}`);
            const cohort = await response.json();
            
            const modal = this.createModal('Modifier la cohorte', `
                <form id="cohort-edit-form">
                    <div class="form-group">
                        <label>Nom de la cohorte *</label>
                        <input type="text" name="name" required value="${this.escapeHtml(cohort.name)}">
                    </div>
                    <div class="form-group">
                        <label>Description</label>
                        <textarea name="description">${this.escapeHtml(cohort.description || '')}</textarea>
                    </div>
                </form>
            `, async () => {
                const form = document.getElementById('cohort-edit-form');
                if (!form.checkValidity()) {
                    form.reportValidity();
                    return;
                }
                const data = Object.fromEntries(new FormData(form));
                await this.updateCohort(cohortId, data);
            });
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    async updateCohort(cohortId, data) {
        try {
            const response = await fetch(`/admin/cohorts/${cohortId}`, {
                method: 'PUT',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(data)
            });
            
            if (response.ok) {
                this.closeModal();
                await this.loadCohorts();
                this.showToast('Cohorte modifiée avec succès');
            } else {
                const error = await response.json();
                this.showToast('Erreur: ' + (error.message || 'Erreur inconnue'), 'error');
            }
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    async delete(cohortId) {
        if (!confirm('Êtes-vous sûr de vouloir supprimer cette cohorte ?')) {
            return;
        }
        
        try {
            const response = await fetch(`/admin/cohorts/${cohortId}`, {
                method: 'DELETE'
            });
            
            if (response.ok) {
                await this.loadCohorts();
                this.showToast('Cohorte supprimée');
            } else {
                const error = await response.json();
                this.showToast('Erreur: ' + (error.message || 'Erreur inconnue'), 'error');
            }
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    async removeMember(cohortId, userId) {
        if (!confirm('Retirer ce membre de la cohorte ?')) {
            return;
        }
        
        try {
            const response = await fetch(`/admin/cohorts/${cohortId}/members/${userId}`, {
                method: 'DELETE'
            });
            
            if (response.ok) {
                this.closeModal();
                await this.loadCohorts();
                this.showToast('Membre retiré');
            }
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    createModal(title, content, onSave) {
        const modal = document.createElement('div');
        modal.className = 'modal';
        modal.id = 'cohorts-modal';
        modal.innerHTML = `
            <div class="modal-content">
                <h2>${this.escapeHtml(title)}</h2>
                ${content}
                <div class="modal-actions">
                    ${onSave ? '<button id="modal-save" class="btn btn-primary">Enregistrer</button>' : ''}
                    <button id="modal-cancel" class="btn btn-secondary">Fermer</button>
                </div>
            </div>
        `;
        
        document.body.appendChild(modal);
        
        if (onSave) {
            document.getElementById('modal-save').addEventListener('click', onSave);
        }
        
        document.getElementById('modal-cancel').addEventListener('click', () => {
            this.closeModal();
        });
        
        modal.addEventListener('click', (e) => {
            if (e.target === modal) {
                this.closeModal();
            }
        });
        
        return modal;
    },
    
    closeModal() {
        const modal = document.getElementById('cohorts-modal');
        if (modal) {
            modal.remove();
        }
    },
    
    showToast(message, type = 'success') {
        const toast = document.createElement('div');
        toast.className = `toast toast-${type}`;
        toast.textContent = message;
        document.body.appendChild(toast);
        
        setTimeout(() => {
            toast.classList.add('show');
        }, 10);
        
        setTimeout(() => {
            toast.classList.remove('show');
            setTimeout(() => toast.remove(), 300);
        }, 3000);
    },
    
    bindEvents() {
        // Any additional event bindings
    },
    
    escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    }
};

// Runs Manager
const RunsManager = {
    async init() {
        await this.loadRuns();
        this.bindEvents();
    },
    
    bindEvents() {
        // Event delegation for run action buttons
        document.addEventListener('click', (e) => {
            if (e.target.classList.contains('run-action-btn')) {
                const action = e.target.dataset.action;
                const runId = e.target.dataset.runId;
                
                if (action === 'open') {
                    this.openNow(runId);
                } else if (action === 'close') {
                    this.closeNow(runId);
                } else if (action === 'results') {
                    this.viewResults(runId);
                }
            }
        });
    },
    
    async loadRuns() {
        try {
            const response = await fetch('/admin/runs');
            const runs = await response.json();
            this.renderRunsList(runs);
        } catch (e) {
            console.error('Error loading runs:', e);
            this.showToast('Erreur lors du chargement des sessions', 'error');
        }
    },
    
    renderRunsList(runs) {
        const container = document.getElementById('runs-list');
        if (!container) return;
        
        container.innerHTML = `
            <div class="runs-header">
                <h2>Sessions d'examen</h2>
                <button onclick="RunsManager.showCreateModal()" class="btn btn-primary">
                    + Nouvelle session
                </button>
            </div>
            <table class="data-table">
                <thead>
                    <tr>
                        <th>Examen</th>
                        <th>Cohorte</th>
                        <th>Date/Heure</th>
                        <th>Statut</th>
                        <th>Actions</th>
                    </tr>
                </thead>
                <tbody>
                    ${runs.map(r => `
                        <tr>
                            <td>${this.escapeHtml(r.exam_title || r.exam_version_id)}</td>
                            <td>${this.escapeHtml(r.cohort_name || '-')}</td>
                            <td>${this.formatDateTime(r.scheduled_start_ms)}</td>
                            <td>
                                <span class="status-badge status-${r.status.toLowerCase()}">
                                    ${this.getStatusLabel(r.status)}
                                </span>
                            </td>
                            <td>
                                ${r.status === 'SCHEDULED' ? `
                                    <button class="btn-sm btn-success run-action-btn" 
                                            data-action="open" 
                                            data-run-id="${this.escapeHtml(r.run_id)}">
                                        ▶️ Ouvrir maintenant
                                    </button>
                                ` : ''}
                                ${r.status === 'OPEN' ? `
                                    <button class="btn-sm btn-warning run-action-btn" 
                                            data-action="close" 
                                            data-run-id="${this.escapeHtml(r.run_id)}">
                                        ⏹️ Fermer
                                    </button>
                                ` : ''}
                                <button class="btn-sm run-action-btn" 
                                        data-action="results" 
                                        data-run-id="${this.escapeHtml(r.run_id)}">
                                    📊 Résultats
                                </button>
                            </td>
                        </tr>
                    `).join('')}
                </tbody>
            </table>
        `;
    },
    
    async showCreateModal() {
        try {
            // Fetch exams and cohorts for selection
            const [examsRes, cohortsRes] = await Promise.all([
                fetch('/admin/exams'),
                fetch('/admin/cohorts')
            ]);
            
            const exams = await examsRes.json();
            const cohorts = await cohortsRes.json();
            
            const modal = document.createElement('div');
            modal.className = 'modal';
            modal.id = 'runs-modal';
            modal.innerHTML = `
                <div class="modal-content">
                    <h2>Nouvelle session d'examen</h2>
                    <form id="run-form">
                        <div class="form-group">
                            <label>Examen *</label>
                            <select name="exam_version_id" required>
                                <option value="">Sélectionner un examen</option>
                                ${exams.map(e => `
                                    <option value="${e.exam_version_id}">${this.escapeHtml(e.title)}</option>
                                `).join('')}
                            </select>
                        </div>
                        <div class="form-group">
                            <label>Cohorte *</label>
                            <select name="cohort_id" required>
                                <option value="">Sélectionner une cohorte</option>
                                ${cohorts.map(c => `
                                    <option value="${c.cohort_id}">${this.escapeHtml(c.name)}</option>
                                `).join('')}
                            </select>
                        </div>
                        <div class="form-group">
                            <label>Date et heure de début *</label>
                            <input type="datetime-local" name="scheduled_start" required>
                        </div>
                    </form>
                    <div class="modal-actions">
                        <button id="modal-save" class="btn btn-primary">Créer</button>
                        <button id="modal-cancel" class="btn btn-secondary">Annuler</button>
                    </div>
                </div>
            `;
            
            document.body.appendChild(modal);
            
            document.getElementById('modal-save').addEventListener('click', async () => {
                const form = document.getElementById('run-form');
                if (!form.checkValidity()) {
                    form.reportValidity();
                    return;
                }
                
                const formData = Object.fromEntries(new FormData(form));
                const scheduled_start_ms = new Date(formData.scheduled_start).getTime();
                
                await this.createRun({
                    exam_version_id: formData.exam_version_id,
                    cohort_id: formData.cohort_id,
                    scheduled_start_ms
                });
            });
            
            document.getElementById('modal-cancel').addEventListener('click', () => {
                modal.remove();
            });
            
            modal.addEventListener('click', (e) => {
                if (e.target === modal) {
                    modal.remove();
                }
            });
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    async createRun(data) {
        try {
            const response = await fetch('/admin/runs', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(data)
            });
            
            if (response.ok) {
                const modal = document.getElementById('runs-modal');
                if (modal) modal.remove();
                await this.loadRuns();
                this.showToast('Session créée avec succès');
            } else {
                const error = await response.json();
                this.showToast('Erreur: ' + (error.message || 'Erreur inconnue'), 'error');
            }
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    async openNow(runId) {
        if (!confirm('Ouvrir cette session maintenant ?')) {
            return;
        }
        
        try {
            const response = await fetch(`/admin/runs/${runId}/open`, {
                method: 'POST'
            });
            
            if (response.ok) {
                await this.loadRuns();
                this.showToast('Session ouverte');
            } else {
                const error = await response.json();
                this.showToast('Erreur: ' + (error.message || 'Erreur inconnue'), 'error');
            }
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    async closeNow(runId) {
        if (!confirm('Fermer cette session maintenant ?')) {
            return;
        }
        
        try {
            const response = await fetch(`/admin/runs/${runId}/close`, {
                method: 'POST'
            });
            
            if (response.ok) {
                await this.loadRuns();
                this.showToast('Session fermée');
            } else {
                const error = await response.json();
                this.showToast('Erreur: ' + (error.message || 'Erreur inconnue'), 'error');
            }
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    async viewResults(runId) {
        try {
            const response = await fetch(`/admin/runs/${runId}/results`);
            const results = await response.json();
            
            const modal = document.createElement('div');
            modal.className = 'modal';
            modal.innerHTML = `
                <div class="modal-content modal-lg">
                    <h2>Résultats de la session</h2>
                    <div class="results-summary">
                        <p>Participants: ${results.participant_count || 0}</p>
                        <p>Soumissions: ${results.submission_count || 0}</p>
                    </div>
                    <div class="modal-actions">
                        <button onclick="this.closest('.modal').remove()" class="btn btn-secondary">Fermer</button>
                    </div>
                </div>
            `;
            
            document.body.appendChild(modal);
            
            modal.addEventListener('click', (e) => {
                if (e.target === modal) {
                    modal.remove();
                }
            });
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    getStatusLabel(status) {
        const labels = {
            'SCHEDULED': '📅 Programmé',
            'OPEN': '🟢 En cours',
            'CLOSED': '🔴 Terminé'
        };
        return labels[status] || status;
    },
    
    formatDateTime(ms) {
        if (!ms) return '-';
        return new Date(ms).toLocaleString('fr-FR', {
            dateStyle: 'short',
            timeStyle: 'short'
        });
    },
    
    showToast(message, type = 'success') {
        const toast = document.createElement('div');
        toast.className = `toast toast-${type}`;
        toast.textContent = message;
        document.body.appendChild(toast);
        
        setTimeout(() => {
            toast.classList.add('show');
        }, 10);
        
        setTimeout(() => {
            toast.classList.remove('show');
            setTimeout(() => toast.remove(), 300);
        }, 3000);
    },
    
    escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    }
};
