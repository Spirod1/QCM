const AccommodationsEditor = {
    currentUserId: null,
    
    async open(userId) {
        this.currentUserId = userId;
        const resp = await fetch(`/admin/users/${userId}/accommodations`);
        const data = await resp.json();
        this.renderModal(data);
    },
    
    renderModal(data) {
        const modal = document.createElement('div');
        modal.className = 'modal-overlay';
        modal.innerHTML = `
            <div class="modal accommodations-modal">
                <div class="modal-header">
                    <h2>⏱️ Aménagements - ${escapeHtml(data.user_name || 'Utilisateur')}</h2>
                    <button class="modal-close" onclick="AccommodationsEditor.close()">×</button>
                </div>
                <div class="modal-body">
                    <div class="form-group">
                        <label>Multiplicateur de temps</label>
                        <input type="range" id="time-multiplier" min="0.5" max="4" step="0.1" 
                               value="${data.time_multiplier || 1.0}">
                        <span class="multiplier-value">${data.time_multiplier || 1.0}x</span>
                        <p class="help-text">1.0x = temps normal, 1.5x = +50% de temps</p>
                    </div>
                    
                    <div class="form-group">
                        <label>Temps supplémentaire (minutes)</label>
                        <input type="number" id="extra-time" min="0" max="120" 
                               value="${(data.extra_time_ms || 0) / 60000}">
                        <p class="help-text">Temps fixe ajouté en plus du multiplicateur</p>
                    </div>
                    
                    <div class="form-group">
                        <label>Options d'accessibilité</label>
                        <div class="checkbox-group">
                            <label class="checkbox-label">
                                <input type="checkbox" id="large-font" ${data.large_font ? 'checked' : ''}>
                                Grande police
                            </label>
                            <label class="checkbox-label">
                                <input type="checkbox" id="high-contrast" ${data.high_contrast ? 'checked' : ''}>
                                Contraste élevé
                            </label>
                            <label class="checkbox-label">
                                <input type="checkbox" id="screen-reader" ${data.screen_reader_optimized ? 'checked' : ''}>
                                Optimisé lecteur d'écran
                            </label>
                        </div>
                    </div>
                    
                    <div class="form-group">
                        <label>Notes (visible admin uniquement)</label>
                        <textarea id="accommodation-notes" rows="3" maxlength="1000"
                                  placeholder="Ex: Dyslexie diagnostiquée, certificat médical fourni...">${data.notes || ''}</textarea>
                    </div>
                </div>
                <div class="modal-footer">
                    <button class="btn btn-secondary" onclick="AccommodationsEditor.close()">Annuler</button>
                    <button class="btn btn-danger" onclick="AccommodationsEditor.remove()">Supprimer</button>
                    <button class="btn btn-primary" onclick="AccommodationsEditor.save()">Enregistrer</button>
                </div>
            </div>
        `;
        document.body.appendChild(modal);
        
        // Slider live update
        const slider = document.getElementById('time-multiplier');
        const valueDisplay = modal.querySelector('.multiplier-value');
        slider.addEventListener('input', () => {
            valueDisplay.textContent = `${slider.value}x`;
        });
    },
    
    async save() {
        const data = {
            time_multiplier: parseFloat(document.getElementById('time-multiplier').value),
            extra_time_ms: parseInt(document.getElementById('extra-time').value) * 60000,
            large_font: document.getElementById('large-font').checked,
            high_contrast: document.getElementById('high-contrast').checked,
            screen_reader_optimized: document.getElementById('screen-reader').checked,
            notes: document.getElementById('accommodation-notes').value,
        };
        
        const resp = await fetch(`/admin/users/${this.currentUserId}/accommodations`, {
            method: 'PUT',
            headers: {
                'Content-Type': 'application/json',
                'X-CSRF-Token': getCsrfToken(),
            },
            body: JSON.stringify(data),
        });
        
        if (resp.ok) {
            showToast('✅ Aménagements enregistrés');
            this.close();
            refreshUserList();
        } else {
            showToast('❌ Erreur lors de l\'enregistrement', 'error');
        }
    },
    
    async remove() {
        if (!confirm('Supprimer tous les aménagements pour cet utilisateur ?')) return;
        
        const resp = await fetch(`/admin/users/${this.currentUserId}/accommodations`, {
            method: 'DELETE',
            headers: { 'X-CSRF-Token': getCsrfToken() },
        });
        
        if (resp.ok) {
            showToast('✅ Aménagements supprimés');
            this.close();
            refreshUserList();
        }
    },
    
    close() {
        document.querySelector('.modal-overlay')?.remove();
        this.currentUserId = null;
    }
};
