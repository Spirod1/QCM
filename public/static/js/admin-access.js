const AccessManager = {
    links: [],
    
    async init() {
        await this.loadLinks();
        this.render();
    },
    
    async loadLinks() {
        const resp = await fetch('/admin/access-links');
        this.links = await resp.json();
    },
    
    render() {
        const container = document.getElementById('access-container');
        container.innerHTML = `
            <div class="access-header">
                <h2>🔗 Liens d'accès</h2>
                <button class="btn btn-primary" onclick="AccessManager.openCreateModal()">
                    + Nouveau lien
                </button>
            </div>
            
            <div class="access-list">
                ${this.links.map(link => this.renderLinkCard(link)).join('')}
            </div>
        `;
    },
    
    renderLinkCard(link) {
        const isExpired = link.expires_at_ms && link.expires_at_ms < Date.now();
        const isMaxed = link.max_uses && link.use_count >= link.max_uses;
        const status = isExpired ? 'expired' : isMaxed ? 'maxed' : 'active';
        
        return `
            <div class="access-card ${status}">
                <div class="access-card-header">
                    <code class="access-code">${link.short_code || link.token.substring(0, 8)}...</code>
                    <span class="badge badge-${status === 'active' ? 'success' : 'secondary'}">
                        ${status === 'active' ? '✓ Actif' : status === 'expired' ? '⏰ Expiré' : '🔢 Max atteint'}
                    </span>
                </div>
                <div class="access-card-body">
                    <p><strong>Cohorte:</strong> ${escapeHtml(link.cohort_name || 'Aucune')}</p>
                    <p><strong>Utilisations:</strong> ${link.use_count}${link.max_uses ? ` / ${link.max_uses}` : ''}</p>
                    <p><strong>Expire:</strong> ${link.expires_at_ms ? new Date(link.expires_at_ms).toLocaleString('fr-FR') : 'Jamais'}</p>
                </div>
                <div class="access-card-actions">
                    <button class="btn btn-sm btn-info" onclick="AccessManager.copyLink('${link.token}')">📋 Copier</button>
                    <button class="btn btn-sm btn-secondary" onclick="AccessManager.showQR('${link.link_id}')">📱 QR Code</button>
                    <button class="btn btn-sm btn-danger" onclick="AccessManager.revokeLink('${link.link_id}')">🗑️ Révoquer</button>
                </div>
            </div>
        `;
    },
    
    openCreateModal() {
        const modal = document.createElement('div');
        modal.className = 'modal-overlay';
        modal.innerHTML = `
            <div class="modal access-modal">
                <div class="modal-header">
                    <h2>🔗 Nouveau lien d'accès</h2>
                    <button class="modal-close" onclick="AccessManager.closeModal()">×</button>
                </div>
                <div class="modal-body">
                    <div class="form-group">
                        <label>Cohorte (optionnel)</label>
                        <select id="link-cohort">
                            <option value="">Aucune cohorte</option>
                        </select>
                        <p class="help-text">Les utilisateurs seront automatiquement ajoutés à cette cohorte</p>
                    </div>
                    <div class="form-group">
                        <label>Nombre max d'utilisations</label>
                        <input type="number" id="link-max-uses" min="0" placeholder="Illimité si vide">
                    </div>
                    <div class="form-group">
                        <label>Date d'expiration</label>
                        <input type="datetime-local" id="link-expires">
                    </div>
                    <div class="form-group">
                        <label class="checkbox-label">
                            <input type="checkbox" id="link-short-code" checked>
                            Générer un code court (6 caractères)
                        </label>
                    </div>
                </div>
                <div class="modal-footer">
                    <button class="btn btn-secondary" onclick="AccessManager.closeModal()">Annuler</button>
                    <button class="btn btn-primary" onclick="AccessManager.createLink()">Créer</button>
                </div>
            </div>
        `;
        document.body.appendChild(modal);
        this.loadCohorts();
    },
    
    async createLink() {
        const expiresInput = document.getElementById('link-expires').value;
        const data = {
            cohort_id: document.getElementById('link-cohort').value || null,
            max_uses: parseInt(document.getElementById('link-max-uses').value) || null,
            expires_at_ms: expiresInput ? new Date(expiresInput).getTime() : null,
            generate_short_code: document.getElementById('link-short-code').checked,
        };
        
        const resp = await fetch('/admin/access-links', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
                'X-CSRF-Token': getCsrfToken(),
            },
            body: JSON.stringify(data),
        });
        
        if (resp.ok) {
            const result = await resp.json();
            showToast('✅ Lien créé');
            this.closeModal();
            this.showCreatedLink(result);
            this.init();
        }
    },
    
    showCreatedLink(link) {
        const url = `${window.location.origin}/join/${link.token}`;
        const modal = document.createElement('div');
        modal.className = 'modal-overlay';
        modal.innerHTML = `
            <div class="modal">
                <div class="modal-header">
                    <h2>✅ Lien créé !</h2>
                </div>
                <div class="modal-body">
                    <div class="created-link-box">
                        <p><strong>Lien complet:</strong></p>
                        <input type="text" readonly value="${url}" id="created-link-url">
                        <button class="btn btn-sm" onclick="navigator.clipboard.writeText('${url}'); showToast('Copié!')">📋</button>
                    </div>
                    ${link.short_code ? `
                        <div class="created-link-box">
                            <p><strong>Code court:</strong></p>
                            <code class="short-code-display">${link.short_code}</code>
                        </div>
                    ` : ''}
                </div>
                <div class="modal-footer">
                    <button class="btn btn-primary" onclick="this.closest('.modal-overlay').remove()">Fermer</button>
                </div>
            </div>
        `;
        document.body.appendChild(modal);
    },
    
    copyLink(token) {
        const url = `${window.location.origin}/join/${token}`;
        navigator.clipboard.writeText(url);
        showToast('📋 Lien copié !');
    },
    
    async showQR(linkId) {
        // Get QR code from our backend
        const resp = await fetch(`/admin/access_link/${linkId}/qr`);
        if (!resp.ok) {
            showToast('❌ Erreur lors de la génération du QR code');
            return;
        }
        
        const svg = await resp.text();
        const url = `${window.location.origin}/code/${linkId}`;
        
        const modal = document.createElement('div');
        modal.className = 'modal-overlay';
        modal.innerHTML = `
            <div class="modal qr-modal">
                <div class="modal-header">
                    <h2>📱 QR Code</h2>
                    <button class="modal-close" onclick="this.closest('.modal-overlay').remove()">×</button>
                </div>
                <div class="modal-body" style="text-align: center; padding: 20px;">
                    <div class="qr-code-container" style="display: inline-block; padding: 20px; background: white; border-radius: 8px; box-shadow: 0 2px 8px rgba(0,0,0,0.1);">
                        ${svg}
                    </div>
                    <p style="margin-top: 16px; font-size: 14px; color: #666;">
                        Scannez ce code QR pour accéder à l'examen
                    </p>
                    <div style="margin-top: 16px; display: flex; gap: 8px; justify-content: center;">
                        <button class="btn btn-sm btn-primary" onclick="AccessManager.downloadQR('${linkId}', 'png')">
                            📥 Télécharger PNG
                        </button>
                        <button class="btn btn-sm btn-secondary" onclick="AccessManager.downloadQR('${linkId}', 'svg')">
                            📥 Télécharger SVG
                        </button>
                    </div>
                </div>
            </div>
        `;
        document.body.appendChild(modal);
    },
    
    async downloadQR(linkId, format = 'svg') {
        const formatParam = format === 'png' ? '?format=png' : '';
        const resp = await fetch(`/admin/access_link/${linkId}/qr${formatParam}`);
        if (!resp.ok) {
            showToast('❌ Erreur lors du téléchargement');
            return;
        }
        
        const blob = await resp.blob();
        const url = URL.createObjectURL(blob);
        
        const a = document.createElement('a');
        a.href = url;
        a.download = `qr-code-${linkId}.${format}`;
        document.body.appendChild(a);
        a.click();
        document.body.removeChild(a);
        URL.revokeObjectURL(url);
        
        showToast(`✅ QR code ${format.toUpperCase()} téléchargé`);
    },
    
    async revokeLink(linkId) {
        if (!confirm('Révoquer ce lien d\'accès ?')) return;
        
        const resp = await fetch(`/admin/access-links/${linkId}`, {
            method: 'DELETE',
            headers: { 'X-CSRF-Token': getCsrfToken() },
        });
        
        if (resp.ok) {
            showToast('✅ Lien révoqué');
            this.init();
        }
    },
    
    closeModal() {
        document.querySelector('.modal-overlay')?.remove();
    }
};
