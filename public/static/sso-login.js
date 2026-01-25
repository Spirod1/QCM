/**
 * SSO Login UI - Dynamic SSO provider buttons and LDAP modal
 */

(function() {
    'use strict';

    // Configuration
    const SSO_PROVIDERS_ENDPOINT = '/sso/providers';
    
    /**
     * Fetch available SSO providers from backend
     */
    async function fetchSSOProviders() {
        try {
            const response = await fetch(SSO_PROVIDERS_ENDPOINT);
            if (!response.ok) {
                console.error('Failed to fetch SSO providers:', response.status);
                return [];
            }
            return await response.json();
        } catch (error) {
            console.error('Error fetching SSO providers:', error);
            return [];
        }
    }

    /**
     * Create SSO button element
     */
    function createSSOButton(provider) {
        const button = document.createElement('button');
        button.className = 'sso-button';
        button.dataset.protocol = provider.protocol;
        button.dataset.providerId = provider.provider_id;
        
        // Apply custom button color if provided
        if (provider.button_color) {
            button.style.backgroundColor = provider.button_color;
        }
        
        // Add icon if provided
        if (provider.icon_url) {
            const icon = document.createElement('img');
            icon.src = provider.icon_url;
            icon.className = 'sso-icon';
            icon.alt = '';
            button.appendChild(icon);
        }
        
        // Add display name
        const text = document.createElement('span');
        text.textContent = provider.display_name;
        button.appendChild(text);
        
        // Add click handler based on protocol
        button.addEventListener('click', () => handleSSOLogin(provider));
        
        return button;
    }

    /**
     * Handle SSO login based on protocol
     */
    function handleSSOLogin(provider) {
        const providerId = provider.provider_id;
        
        switch (provider.protocol.toUpperCase()) {
            case 'CAS':
                window.location.href = `/sso/cas/${providerId}/login`;
                break;
            case 'SAML':
                window.location.href = `/sso/saml/${providerId}/login`;
                break;
            case 'OIDC':
                window.location.href = `/sso/oidc/${providerId}/login`;
                break;
            case 'LDAP':
                showLDAPModal(providerId, provider.display_name);
                break;
            default:
                console.error('Unknown SSO protocol:', provider.protocol);
        }
    }

    /**
     * Show LDAP authentication modal
     */
    function showLDAPModal(providerId, displayName) {
        // Create modal overlay
        const overlay = document.createElement('div');
        overlay.className = 'sso-modal-overlay';
        overlay.id = 'ldap-modal-overlay';
        
        // Create modal
        const modal = document.createElement('div');
        modal.className = 'sso-modal';
        modal.innerHTML = `
            <div class="sso-modal-header">
                <h3>${displayName}</h3>
                <button class="sso-modal-close" aria-label="Close">&times;</button>
            </div>
            <form class="sso-modal-form" id="ldap-login-form">
                <div class="sso-form-group">
                    <label for="ldap-username">Username</label>
                    <input type="text" id="ldap-username" name="username" required autocomplete="username" />
                </div>
                <div class="sso-form-group">
                    <label for="ldap-password">Password</label>
                    <input type="password" id="ldap-password" name="password" required autocomplete="current-password" />
                </div>
                <div class="sso-form-error" id="ldap-error" style="display: none;"></div>
                <div class="sso-form-actions">
                    <button type="button" class="sso-btn-secondary" id="ldap-cancel">Cancel</button>
                    <button type="submit" class="sso-btn-primary">Sign In</button>
                </div>
            </form>
        `;
        
        overlay.appendChild(modal);
        document.body.appendChild(overlay);
        
        // Focus username field
        document.getElementById('ldap-username').focus();
        
        // Event listeners
        document.querySelector('.sso-modal-close').addEventListener('click', closeLDAPModal);
        document.getElementById('ldap-cancel').addEventListener('click', closeLDAPModal);
        overlay.addEventListener('click', (e) => {
            if (e.target === overlay) closeLDAPModal();
        });
        
        document.getElementById('ldap-login-form').addEventListener('submit', async (e) => {
            e.preventDefault();
            await handleLDAPSubmit(providerId);
        });
        
        // Escape key to close
        document.addEventListener('keydown', handleEscapeKey);
    }

    /**
     * Close LDAP modal
     */
    function closeLDAPModal() {
        const overlay = document.getElementById('ldap-modal-overlay');
        if (overlay) {
            overlay.remove();
            document.removeEventListener('keydown', handleEscapeKey);
        }
    }

    /**
     * Handle escape key
     */
    function handleEscapeKey(e) {
        if (e.key === 'Escape') {
            closeLDAPModal();
        }
    }

    /**
     * Handle LDAP form submission
     */
    async function handleLDAPSubmit(providerId) {
        const username = document.getElementById('ldap-username').value;
        const password = document.getElementById('ldap-password').value;
        const errorDiv = document.getElementById('ldap-error');
        const submitBtn = document.querySelector('#ldap-login-form button[type="submit"]');
        
        // Clear previous error
        errorDiv.style.display = 'none';
        errorDiv.textContent = '';
        
        // Disable submit button
        submitBtn.disabled = true;
        submitBtn.textContent = 'Signing in...';
        
        try {
            const response = await fetch(`/sso/ldap/${providerId}/auth`, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                },
                body: JSON.stringify({ username, password }),
            });
            
            if (response.ok) {
                // Successful authentication - redirect to dashboard
                window.location.href = '/';
            } else {
                // Failed authentication
                const error = await response.json().catch(() => ({ error: 'Authentication failed' }));
                errorDiv.textContent = error.message || error.error || 'Authentication failed';
                errorDiv.style.display = 'block';
                
                // Re-enable submit button
                submitBtn.disabled = false;
                submitBtn.textContent = 'Sign In';
                
                // Clear password field
                document.getElementById('ldap-password').value = '';
                document.getElementById('ldap-password').focus();
            }
        } catch (error) {
            console.error('LDAP authentication error:', error);
            errorDiv.textContent = 'Network error. Please try again.';
            errorDiv.style.display = 'block';
            
            submitBtn.disabled = false;
            submitBtn.textContent = 'Sign In';
        }
    }

    /**
     * Initialize SSO buttons on login page
     */
    async function initializeSSOButtons() {
        const container = document.getElementById('sso-providers-container');
        if (!container) {
            // Not on login page or container not found
            return;
        }
        
        // Show loading state
        container.innerHTML = '<div class="sso-loading">Loading SSO options...</div>';
        
        // Fetch providers
        const providers = await fetchSSOProviders();
        
        if (providers.length === 0) {
            container.innerHTML = '';
            return;
        }
        
        // Clear loading state
        container.innerHTML = '';
        
        // Add divider if there are providers
        const divider = document.createElement('div');
        divider.className = 'sso-divider';
        divider.innerHTML = '<span>Or sign in with</span>';
        container.appendChild(divider);
        
        // Create buttons container
        const buttonsContainer = document.createElement('div');
        buttonsContainer.className = 'sso-buttons-container';
        
        // Create button for each provider
        providers.forEach(provider => {
            const button = createSSOButton(provider);
            buttonsContainer.appendChild(button);
        });
        
        container.appendChild(buttonsContainer);
    }

    // Initialize when DOM is ready
    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', initializeSSOButtons);
    } else {
        initializeSSOButtons();
    }
})();
