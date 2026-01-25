// QCM Preview Mode Module
// Fullscreen preview with navigation and simulated timer

const QcmPreview = {
    currentQuestion: 0,
    questions: [],
    metadata: {},
    timerInterval: null,
    
    async open(examVersionId) {
        try {
            // Fetch preview data
            const response = await fetch(`/admin/qcm/${examVersionId}/preview`);
            const data = await response.json();
            
            this.questions = data.questions;
            this.metadata = data.metadata;
            this.currentQuestion = 0;
            
            this.render();
        } catch (e) {
            this.showError('Erreur lors du chargement de l\'aperçu: ' + e.message);
        }
    },
    
    render() {
        // Create fullscreen preview overlay
        const overlay = document.createElement('div');
        overlay.id = 'preview-overlay';
        overlay.innerHTML = `
            <div class="preview-container">
                <!-- Banner -->
                <div class="preview-banner">
                    ⚠️ MODE APERÇU — Les réponses ne sont pas enregistrées
                </div>
                
                <!-- Header -->
                <div class="preview-header">
                    <h1>${this.escapeHtml(this.metadata.title || 'Aperçu QCM')}</h1>
                    <div class="preview-timer">
                        <span id="preview-time">${this.metadata.duration_minutes || 60}:00</span>
                        <span class="timer-label">(simulé)</span>
                    </div>
                    <button onclick="QcmPreview.close()" class="btn-close">✕ Fermer</button>
                </div>
                
                <!-- Progress -->
                <div class="preview-progress">
                    Question <span id="current-q">${this.currentQuestion + 1}</span> / ${this.questions.length}
                    <div class="progress-dots">
                        ${this.questions.map((_, i) => `
                            <span class="dot ${i === this.currentQuestion ? 'active' : ''}" 
                                  onclick="QcmPreview.goTo(${i})"></span>
                        `).join('')}
                    </div>
                </div>
                
                <!-- Question -->
                <div id="preview-question-container">
                    ${this.renderQuestion(this.questions[this.currentQuestion])}
                </div>
                
                <!-- Navigation -->
                <div class="preview-nav">
                    <button onclick="QcmPreview.prev()" ${this.currentQuestion === 0 ? 'disabled' : ''} class="btn">
                        ← Précédent
                    </button>
                    <button onclick="QcmPreview.next()" ${this.currentQuestion === this.questions.length - 1 ? 'disabled' : ''} class="btn">
                        Suivant →
                    </button>
                </div>
            </div>
        `;
        
        document.body.appendChild(overlay);
        
        // Start fake timer
        this.startFakeTimer();
    },
    
    renderQuestion(question) {
        if (!question) return '<div>Question non disponible</div>';
        
        return `
            <div class="question">
                <div class="question-stem">${this.escapeHtml(question.stem)}</div>
                <div class="question-choices">
                    ${question.choices.map(choice => `
                        <label class="choice ${choice.is_correct ? 'preview-correct' : ''}">
                            <input type="${question.qtype === 'MCQ' ? 'checkbox' : 'radio'}" 
                                   name="preview-choice" value="${choice.id}"
                                   ${choice.is_correct ? 'checked' : ''} disabled>
                            <span class="choice-label">
                                ${choice.is_correct ? '✓ ' : ''}${this.escapeHtml(choice.label)}
                            </span>
                        </label>
                    `).join('')}
                </div>
                ${question.explanation ? `
                    <div class="preview-explanation">
                        <strong>📖 Explication :</strong><br>
                        ${this.escapeHtml(question.explanation)}
                    </div>
                ` : ''}
                ${question.tags && question.tags.length ? `
                    <div class="question-tags">
                        <strong>Tags :</strong> ${question.tags.map(t => `<span class="tag">${this.escapeHtml(t)}</span>`).join('')}
                    </div>
                ` : ''}
                <div class="question-metadata">
                    <small>Type: ${question.qtype} | Poids: ${question.weight_milli / 1000} points</small>
                </div>
            </div>
        `;
    },
    
    next() {
        if (this.currentQuestion < this.questions.length - 1) {
            this.currentQuestion++;
            this.updateQuestion();
        }
    },
    
    prev() {
        if (this.currentQuestion > 0) {
            this.currentQuestion--;
            this.updateQuestion();
        }
    },
    
    goTo(index) {
        this.currentQuestion = index;
        this.updateQuestion();
    },
    
    updateQuestion() {
        const container = document.getElementById('preview-question-container');
        if (container) {
            container.innerHTML = this.renderQuestion(this.questions[this.currentQuestion]);
        }
        
        const currentQ = document.getElementById('current-q');
        if (currentQ) {
            currentQ.textContent = this.currentQuestion + 1;
        }
        
        // Update dots
        document.querySelectorAll('.progress-dots .dot').forEach((dot, i) => {
            dot.classList.toggle('active', i === this.currentQuestion);
        });
        
        // Update navigation buttons
        const prevBtn = document.querySelector('.preview-nav button:first-child');
        const nextBtn = document.querySelector('.preview-nav button:last-child');
        if (prevBtn) prevBtn.disabled = this.currentQuestion === 0;
        if (nextBtn) nextBtn.disabled = this.currentQuestion === this.questions.length - 1;
    },
    
    close() {
        const overlay = document.getElementById('preview-overlay');
        if (overlay) {
            overlay.remove();
        }
        if (this.timerInterval) {
            clearInterval(this.timerInterval);
            this.timerInterval = null;
        }
    },
    
    startFakeTimer() {
        let seconds = (this.metadata.duration_minutes || 60) * 60;
        this.timerInterval = setInterval(() => {
            seconds--;
            if (seconds < 0) {
                clearInterval(this.timerInterval);
                return;
            }
            const mins = Math.floor(seconds / 60);
            const secs = seconds % 60;
            const timeEl = document.getElementById('preview-time');
            if (timeEl) {
                timeEl.textContent = `${mins}:${secs.toString().padStart(2, '0')}`;
            }
        }, 1000);
    },
    
    escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    },
    
    showError(message) {
        // Create a toast-like error notification
        const toast = document.createElement('div');
        toast.className = 'toast toast-error';
        toast.textContent = message;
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
