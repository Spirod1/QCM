// Accommodations Editor Module
// Manage accessibility accommodations for users

const AccommodationsEditor = {
    async open(userId) {
        try {
            // Fetch current accommodations
            const response = await fetch(`/admin/users/${userId}/accommodations`);
            const data = await response.json();
            
            this.showModal(userId, data);
        } catch (e) {
            this.showToast('Erreur lors du chargement des aménagements: ' + e.message, 'error');
        }
    },
    
    showModal(userId, current) {
        const modal = document.createElement('div');
        modal.className = 'modal';
        modal.id = 'accommodations-modal';
        modal.innerHTML = `
            <div class="modal-content modal-lg">
                <h2>Aménagements pour l'utilisateur</h2>
                
                <form id="accommodations-form">
                    <!-- Temps supplémentaire -->
                    <fieldset>
                        <legend>⏱️ Temps supplémentaire</legend>
                        
                        <div class="form-group">
                            <label>Multiplicateur de temps</label>
                            <div class="range-container">
                                <input type="range" name="time_multiplier" 
                                       min="50" max="400" step="10" 
                                       value="${current.time_multiplier_x100 || 100}"
                                       oninput="this.nextElementSibling.textContent = (this.value/100).toFixed(2) + 'x'">
                                <span class="range-value">${((current.time_multiplier_x100 || 100) / 100).toFixed(2)}x</span>
                            </div>
                            <p class="hint">1.0x = temps normal, 1.33x = tiers-temps, 2.0x = double temps</p>
                        </div>
                        
                        <div class="form-group">
                            <label>Temps supplémentaire fixe (minutes)</label>
                            <input type="number" name="extra_time_minutes" 
                                   min="0" max="120" 
                                   value="${Math.floor((current.extra_time_ms || 0) / 60000)}">
                        </div>
                    </fieldset>
                    
                    <!-- Accessibilité visuelle -->
                    <fieldset>
                        <legend>👁️ Accessibilité visuelle</legend>
                        
                        <label class="checkbox-label">
                            <input type="checkbox" name="large_font" ${current.large_font ? 'checked' : ''}>
                            Police agrandie (150%)
                        </label>
                        
                        <label class="checkbox-label">
                            <input type="checkbox" name="high_contrast" ${current.high_contrast ? 'checked' : ''}>
                            Mode contraste élevé
                        </label>
                        
                        <label class="checkbox-label">
                            <input type="checkbox" name="screen_reader_optimized" ${current.screen_reader_optimized ? 'checked' : ''}>
                            Optimisé lecteur d'écran (ARIA amélioré)
                        </label>
                    </fieldset>
                    
                    <!-- Notes -->
                    <fieldset>
                        <legend>📝 Notes</legend>
                        <textarea name="accommodation_notes" maxlength="1000" 
                                  placeholder="Notes sur les aménagements (visible par les admins uniquement)"
                        >${this.escapeHtml(current.accommodation_notes || '')}</textarea>
                        <p class="hint">Max 1000 caractères</p>
                    </fieldset>
                </form>
                
                <div class="modal-actions">
                    <button onclick="AccommodationsEditor.save('${userId}')" class="btn btn-primary">
                        💾 Enregistrer
                    </button>
                    <button onclick="AccommodationsEditor.closeModal()" class="btn btn-secondary">
                        Annuler
                    </button>
                </div>
            </div>
        `;
        
        document.body.appendChild(modal);
        
        // Close on background click
        modal.addEventListener('click', (e) => {
            if (e.target === modal) {
                this.closeModal();
            }
        });
    },
    
    async save(userId) {
        const form = document.getElementById('accommodations-form');
        if (!form) return;
        
        const formData = new FormData(form);
        
        const data = {
            time_multiplier_x100: parseInt(formData.get('time_multiplier')),
            extra_time_ms: parseInt(formData.get('extra_time_minutes')) * 60000,
            large_font: formData.has('large_font'),
            high_contrast: formData.has('high_contrast'),
            screen_reader_optimized: formData.has('screen_reader_optimized'),
            accommodation_notes: formData.get('accommodation_notes')
        };
        
        try {
            const response = await fetch(`/admin/users/${userId}/accommodations`, {
                method: 'PUT',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(data)
            });
            
            if (response.ok) {
                this.closeModal();
                this.showToast('Aménagements enregistrés');
            } else {
                const error = await response.json();
                this.showToast('Erreur: ' + (error.message || 'Erreur inconnue'), 'error');
            }
        } catch (e) {
            this.showToast('Erreur: ' + e.message, 'error');
        }
    },
    
    closeModal() {
        const modal = document.getElementById('accommodations-modal');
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
    
    escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    }
};
