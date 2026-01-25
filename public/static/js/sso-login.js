/**
 * SSO Login Integration
 * Handles SSO provider buttons and LDAP modal
 */

const SsoLogin = {
    providers: [],
    
    async init() {
        await this.loadProviders();
        this.render();
    },
    
    async loadProviders() {
        try {
            const response = await fetch('/sso/providers');
            if (response.ok) {
                this.providers = await response.json();
            }
        } catch (error) {
            console.error('Failed to load SSO providers:', error);
        }
    },
    
    render() {
        const container = document.getElementById('sso-buttons');
        if (!container || this.providers.length === 0) return;
        
        container.innerHTML = `
            <div class="sso-divider">
                <span>ou connectez-vous avec</span>
            </div>
            <div class="sso-providers">
                ${this.providers.map(p => this.renderProvider(p)).join('')}
            </div>
        `;
        
        this.bindEvents();
    },
    
    renderProvider(provider) {
        const icon = this.getProviderIcon(provider.protocol);
        return `
            <button class="sso-btn sso-btn-${provider.protocol}" 
                    data-provider-id="${provider.provider_id}"
                    data-protocol="${provider.protocol}">
                <span class="sso-icon">${icon}</span>
                <span class="sso-name">${provider.display_name}</span>
            </button>
        `;
    },
    
    getProviderIcon(protocol) {
        const icons = {
            saml: '🏛️',
            cas: '🎓',
            oidc: '🔐',
            ldap: '📁'
        };
        return icons[protocol] || '🔑';
    },
    
    bindEvents() {
        document.querySelectorAll('.sso-btn').forEach(btn => {
            btn.addEventListener('click', (e) => {
                const providerId = e.currentTarget.dataset.providerId;
                const protocol = e.currentTarget.dataset.protocol;
                this.initiateLogin(providerId, protocol);
            });
        });
    },
    
    initiateLogin(providerId, protocol) {
        if (protocol === 'ldap') {
            this.showLdapModal(providerId);
        } else {
            // Redirect for SAML, CAS, OIDC
            window.location.href = `/sso/${protocol}/${providerId}/login`;
        }
    },
    
    showLdapModal(providerId) {
        const modal = document.createElement('div');
        modal.className = 'modal-overlay';
        modal.innerHTML = `
            <div class="modal-content">
                <div class="modal-header">
                    <h2>Connexion LDAP</h2>
                    <button class="modal-close" aria-label="Fermer">&times;</button>
                </div>
                <form id="ldap-form" class="modal-body">
                    <div class="form-group">
                        <label for="ldap-username">Identifiant</label>
                        <input type="text" id="ldap-username" name="username" required autofocus>
                    </div>
                    <div class="form-group">
                        <label for="ldap-password">Mot de passe</label>
                        <input type="password" id="ldap-password" name="password" required>
                    </div>
                    <div id="ldap-error" class="error-message hidden"></div>
                    <div class="modal-footer">
                        <button type="button" class="btn-secondary modal-close">Annuler</button>
                        <button type="submit" class="btn-primary">Se connecter</button>
                    </div>
                </form>
            </div>
        `;
        document.body.appendChild(modal);
        
        modal.querySelector('form').addEventListener('submit', async (e) => {
            e.preventDefault();
            const formData = new FormData(e.target);
            await this.submitLdap(providerId, {
                username: formData.get('username'),
                password: formData.get('password')
            }, modal);
        });
        
        modal.querySelectorAll('.modal-close').forEach(btn => {
            btn.addEventListener('click', () => modal.remove());
        });
        
        modal.addEventListener('click', (e) => {
            if (e.target === modal) modal.remove();
        });
    },
    
    async submitLdap(providerId, credentials, modal) {
        const errorDiv = modal.querySelector('#ldap-error');
        const submitBtn = modal.querySelector('button[type="submit"]');
        errorDiv.classList.add('hidden');
        errorDiv.textContent = '';
        
        submitBtn.disabled = true;
        submitBtn.textContent = 'Connexion...';
        
        try {
            const response = await fetch(`/sso/ldap/${providerId}/auth`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(credentials)
            });
            
            if (response.ok) {
                const data = await response.json();
                // Store token and redirect
                localStorage.setItem('session_token', data.token);
                window.location.href = '/';
            } else {
                const error = await response.json();
                errorDiv.textContent = error.message || 'Identifiants incorrects';
                errorDiv.classList.remove('hidden');
                submitBtn.disabled = false;
                submitBtn.textContent = 'Se connecter';
            }
        } catch (e) {
            errorDiv.textContent = 'Erreur de connexion au serveur';
            errorDiv.classList.remove('hidden');
            submitBtn.disabled = false;
            submitBtn.textContent = 'Se connecter';
        }
    }
};

// Auto-init on page load
if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => {
        if (document.getElementById('sso-buttons')) {
            SsoLogin.init();
        }
    });
} else {
    // DOM already loaded
    if (document.getElementById('sso-buttons')) {
        SsoLogin.init();
    }
}
