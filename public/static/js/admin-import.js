// QCM Import/Export Module
// Handles drag & drop import of JSON/CSV files and export functionality

const QcmImport = {
    dropZone: null,
    pendingImport: null,
    
    init() {
        this.createDropZone();
        this.bindEvents();
    },
    
    createDropZone() {
        // Zone de drag & drop stylée
        const container = document.getElementById('import-container');
        if (!container) return;
        
        const html = `
            <div id="import-dropzone" class="dropzone">
                <div class="dropzone-content">
                    <svg class="dropzone-icon" width="64" height="64" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path>
                        <polyline points="17 8 12 3 7 8"></polyline>
                        <line x1="12" y1="3" x2="12" y2="15"></line>
                    </svg>
                    <p>Glissez un fichier JSON ou CSV ici</p>
                    <p class="dropzone-hint">ou cliquez pour sélectionner</p>
                    <input type="file" id="import-file" accept=".json,.csv" hidden>
                </div>
                <div id="import-preview" class="hidden">
                    <h3>Aperçu de l'import</h3>
                    <div id="preview-stats"></div>
                    <div id="preview-errors"></div>
                    <div id="preview-questions"></div>
                    
                    <div class="import-metadata">
                        <h4>Métadonnées de l'examen</h4>
                        <div class="form-group">
                            <label for="import-title">Titre *</label>
                            <input type="text" id="import-title" class="form-control" required placeholder="Titre de l'examen">
                        </div>
                        <div class="form-group">
                            <label for="import-description">Description</label>
                            <textarea id="import-description" class="form-control" rows="2" placeholder="Description optionnelle"></textarea>
                        </div>
                        <div class="form-group">
                            <label for="import-duration">Durée (minutes) *</label>
                            <input type="number" id="import-duration" class="form-control" required min="1" value="30" placeholder="30">
                        </div>
                        <div class="form-group">
                            <label for="import-mode">Mode</label>
                            <select id="import-mode" class="form-control">
                                <option value="standard">Standard</option>
                                <option value="training">Entraînement</option>
                            </select>
                        </div>
                    </div>
                    
                    <button id="confirm-import" class="btn btn-primary">Confirmer l'import</button>
                    <button id="cancel-import" class="btn btn-secondary">Annuler</button>
                </div>
                <div id="import-progress" class="hidden">
                    <div class="progress-bar"><div class="progress-fill"></div></div>
                    <p id="progress-text">Import en cours...</p>
                </div>
            </div>
        `;
        container.innerHTML = html;
    },
    
    bindEvents() {
        const dropzone = document.getElementById('import-dropzone');
        if (!dropzone) return;
        
        // Drag events
        dropzone.addEventListener('dragover', (e) => {
            e.preventDefault();
            dropzone.classList.add('dragover');
        });
        
        dropzone.addEventListener('dragleave', () => {
            dropzone.classList.remove('dragover');
        });
        
        dropzone.addEventListener('drop', (e) => {
            e.preventDefault();
            dropzone.classList.remove('dragover');
            const file = e.dataTransfer.files[0];
            this.handleFile(file);
        });
        
        // Click to select
        dropzone.addEventListener('click', (e) => {
            if (e.target.id === 'confirm-import' || e.target.id === 'cancel-import') return;
            document.getElementById('import-file').click();
        });
        
        document.getElementById('import-file').addEventListener('change', (e) => {
            this.handleFile(e.target.files[0]);
        });
        
        // Confirm/Cancel buttons
        document.addEventListener('click', (e) => {
            if (e.target.id === 'confirm-import') {
                this.confirmImport();
            } else if (e.target.id === 'cancel-import') {
                this.cancelImport();
            }
        });
    },
    
    async handleFile(file) {
        if (!file) return;
        
        // Detect format
        const format = file.name.endsWith('.csv') ? 'csv' : 'json';
        
        // Read file
        const content = await file.text();
        
        // Store raw content for sending to server
        this.rawFileContent = content;
        this.fileFormat = format;
        
        // Parse and validate for preview
        const result = format === 'csv' 
            ? this.parseCSV(content) 
            : this.parseJSON(content);
        
        // Show preview
        this.showPreview(result);
    },
    
    parseCSV(content) {
        const lines = content.split('\n');
        const questions = [];
        const errors = [];
        
        // Skip header line
        for (let i = 1; i < lines.length; i++) {
            if (!lines[i].trim()) continue;
            
            try {
                const values = this.parseCSVLine(lines[i]);
                const question = {
                    qtype: values[0],
                    stem: values[1],
                    choices: [
                        { id: 'a', label: values[2] },
                        { id: 'b', label: values[3] },
                        { id: 'c', label: values[4] },
                        { id: 'd', label: values[5] },
                    ].filter(c => c.label),
                    correct: { scq_choice_id: values[6] },
                    explanation: values[7] || '',
                    tags: (values[8] || '').split(';').filter(t => t),
                    weight_milli: parseInt(values[9]) || 1000
                };
                questions.push(question);
            } catch (e) {
                errors.push({ line: i + 1, error: e.message });
            }
        }
        
        return { questions, errors, format: 'csv' };
    },
    
    parseCSVLine(line) {
        const values = [];
        let current = '';
        let inQuotes = false;
        
        for (let i = 0; i < line.length; i++) {
            const char = line[i];
            const nextChar = line[i + 1];
            
            if (char === '"') {
                if (inQuotes && nextChar === '"') {
                    current += '"';
                    i++;
                } else {
                    inQuotes = !inQuotes;
                }
            } else if (char === ',' && !inQuotes) {
                values.push(current);
                current = '';
            } else {
                current += char;
            }
        }
        values.push(current);
        
        return values;
    },
    
    parseJSON(content) {
        try {
            const data = JSON.parse(content);
            return { 
                questions: data.questions || [], 
                errors: [], 
                format: 'json',
                metadata: {
                    title: data.title,
                    description: data.description,
                    duration_minutes: data.duration_minutes,
                    mode: data.mode
                }
            };
        } catch (e) {
            return { questions: [], errors: [{ line: 1, error: 'JSON invalide: ' + e.message }], format: 'json' };
        }
    },
    
    showPreview(result) {
        document.querySelector('.dropzone-content').classList.add('hidden');
        document.getElementById('import-preview').classList.remove('hidden');
        
        // Pre-fill metadata if from JSON
        if (result.metadata) {
            if (result.metadata.title) {
                document.getElementById('import-title').value = result.metadata.title;
            }
            if (result.metadata.description) {
                document.getElementById('import-description').value = result.metadata.description;
            }
            if (result.metadata.duration_minutes) {
                document.getElementById('import-duration').value = result.metadata.duration_minutes;
            }
            if (result.metadata.mode) {
                document.getElementById('import-mode').value = result.metadata.mode;
            }
        }
        
        // Stats
        document.getElementById('preview-stats').innerHTML = `
            <p>✅ ${result.questions.length} questions détectées</p>
            <p>📄 Format: ${result.format.toUpperCase()}</p>
            ${result.metadata && result.metadata.title ? `<p>📝 Titre: ${result.metadata.title}</p>` : ''}
        `;
        
        // Errors
        if (result.errors.length > 0) {
            document.getElementById('preview-errors').innerHTML = `
                <div class="errors">
                    <h4>⚠️ ${result.errors.length} erreurs</h4>
                    ${result.errors.map(e => `<p>Ligne ${e.line}: ${e.error}</p>`).join('')}
                </div>
            `;
        } else {
            document.getElementById('preview-errors').innerHTML = '';
        }
        
        // Questions preview (first 5)
        document.getElementById('preview-questions').innerHTML = `
            <h4>Aperçu des questions:</h4>
            ${result.questions.slice(0, 5).map((q, i) => `
                <div class="preview-question">
                    <strong>Q${i + 1}:</strong> ${this.escapeHtml(q.stem.substring(0, 100))}${q.stem.length > 100 ? '...' : ''}
                </div>
            `).join('')}
            ${result.questions.length > 5 ? `<p>... et ${result.questions.length - 5} autres</p>` : ''}
        `;
        
        // Store for import
        this.pendingImport = result;
    },
    
    async confirmImport() {
        if (!this.rawFileContent) return;
        
        // Get metadata from form
        const title = document.getElementById('import-title').value.trim();
        const description = document.getElementById('import-description').value.trim();
        const durationMinutes = parseInt(document.getElementById('import-duration').value);
        const mode = document.getElementById('import-mode').value;
        
        // Validate required fields
        if (!title || !durationMinutes || durationMinutes < 1) {
            this.showError('Veuillez remplir tous les champs requis');
            return;
        }
        
        document.getElementById('import-preview').classList.add('hidden');
        document.getElementById('import-progress').classList.remove('hidden');
        
        try {
            const response = await fetch('/admin/qcm/import', {
                method: 'POST',
                headers: { 
                    'Content-Type': 'application/json',
                    'X-CSRF-Token': window.csrfToken || ''
                },
                body: JSON.stringify({
                    title: title,
                    description: description || null,
                    duration_ms: durationMinutes * 60000,
                    mode: mode,
                    format: this.fileFormat,
                    data: this.rawFileContent
                })
            });
            
            const result = await response.json();
            
            if (response.ok && result.success) {
                this.showSuccess(`✅ QCM créé avec succès ! ${result.questions_imported} questions importées.`);
                // Redirect after a delay
                setTimeout(() => {
                    if (result.exam_version_id) {
                        window.location.href = `/admin/exam/${result.exam_version_id}/draft`;
                    } else {
                        window.location.href = '/admin/exams';
                    }
                }, 2000);
            } else {
                if (result.errors && result.errors.length > 0) {
                    this.showImportErrors(result.errors);
                } else {
                    this.showError(result.error || 'Erreur lors de l\'import');
                }
            }
        } catch (e) {
            this.showError('Erreur réseau: ' + e.message);
        }
    },
    
    showImportErrors(errors) {
        document.getElementById('import-progress').classList.add('hidden');
        document.getElementById('import-preview').classList.remove('hidden');
        
        const errorsHtml = errors.map(err => 
            `<div class="error-item">Ligne ${err.line}, champ ${err.field}: ${err.message}</div>`
        ).join('');
        
        document.getElementById('preview-errors').innerHTML = `
            <div class="errors">
                <h4>⚠️ ${errors.length} erreur(s) détectée(s)</h4>
                ${errorsHtml}
            </div>
        `;
    },
    
    cancelImport() {
        document.getElementById('import-preview').classList.add('hidden');
        document.querySelector('.dropzone-content').classList.remove('hidden');
        this.pendingImport = null;
    },
    
    showSuccess(message) {
        document.getElementById('import-progress').innerHTML = `
            <div class="alert ok">${message}</div>
            <button onclick="location.reload()" class="btn">OK</button>
        `;
    },
    
    showError(message) {
        document.getElementById('import-progress').innerHTML = `
            <div class="alert danger">Erreur: ${message}</div>
            <button onclick="QcmImport.cancelImport()" class="btn">Retour</button>
        `;
    },
    
    escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    },
    
    showError(message) {
        const toast = document.createElement('div');
        toast.className = 'toast toast-error';
        toast.textContent = 'Erreur: ' + message;
        document.body.appendChild(toast);
        
        setTimeout(() => {
            toast.classList.add('show');
        }, 10);
        
        setTimeout(() => {
            toast.classList.remove('show');
            setTimeout(() => toast.remove(), 300);
        }, 5000);
    }
};

// Export Module
const QcmExport = {
    async export(examVersionId, options = {}) {
        const format = options.format || 'json';
        const includeExplanations = options.includeExplanations !== false;
        
        const url = `/admin/qcm/${examVersionId}/export?format=${format}&explanations=${includeExplanations}`;
        
        try {
            const response = await fetch(url);
            const blob = await response.blob();
            
            // Download
            const a = document.createElement('a');
            a.href = URL.createObjectURL(blob);
            a.download = `qcm_${examVersionId}.${format}`;
            a.click();
        } catch (e) {
            this.showError(e.message);
        }
    },
    
    showExportModal(examVersionId) {
        const modal = document.createElement('div');
        modal.className = 'modal';
        modal.innerHTML = `
            <div class="modal-content">
                <h2>Exporter le QCM</h2>
                <div class="form-group">
                    <label>Format:</label>
                    <select id="export-format">
                        <option value="json">JSON</option>
                        <option value="csv">CSV</option>
                    </select>
                </div>
                <div class="form-group">
                    <label>
                        <input type="checkbox" id="export-explanations" checked>
                        Inclure les explications
                    </label>
                </div>
                <div class="modal-actions">
                    <button class="btn btn-primary" id="do-export-btn">
                        Télécharger
                    </button>
                    <button class="btn btn-secondary" id="cancel-export-btn">
                        Annuler
                    </button>
                </div>
            </div>
        `;
        
        document.body.appendChild(modal);
        
        document.getElementById('do-export-btn').addEventListener('click', () => {
            const format = document.getElementById('export-format').value;
            const includeExplanations = document.getElementById('export-explanations').checked;
            this.export(examVersionId, { format, includeExplanations });
            modal.remove();
        });
        
        document.getElementById('cancel-export-btn').addEventListener('click', () => {
            modal.remove();
        });
        
        // Close on background click
        modal.addEventListener('click', (e) => {
            if (e.target === modal) {
                modal.remove();
            }
        });
    }
};
