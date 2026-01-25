/**
 * Accessibility Module (CDC §28)
 * 
 * Provides accessibility features for the QCM platform:
 * - Focus management
 * - ARIA live regions
 * - Keyboard navigation
 * - High contrast mode
 * - Font size controls
 * - Skip links
 * - Preferences persistence
 */

const Accessibility = (function() {
    'use strict';

    // State
    let state = {
        focusTrapActive: false,
        focusTrapContainer: null,
        focusableElements: null,
        firstFocusable: null,
        lastFocusable: null,
        liveRegion: null,
        preferences: {
            highContrast: false,
            fontSize: 100, // percentage
            reducedMotion: false,
        },
    };

    // ===== Focus Management =====

    /**
     * Trap focus within a container (for modals, dialogs)
     * 
     * @param {HTMLElement} container - Container to trap focus within
     */
    function trapFocus(container) {
        if (!container) {
            console.error('Container element required for focus trap');
            return;
        }

        state.focusTrapActive = true;
        state.focusTrapContainer = container;

        // Get all focusable elements
        const focusableSelector = 'a[href], button:not([disabled]), textarea:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])';
        state.focusableElements = container.querySelectorAll(focusableSelector);
        
        if (state.focusableElements.length === 0) {
            console.warn('No focusable elements found in container');
            return;
        }

        state.firstFocusable = state.focusableElements[0];
        state.lastFocusable = state.focusableElements[state.focusableElements.length - 1];

        // Add event listener for Tab key
        container.addEventListener('keydown', handleFocusTrap);

        // Focus first element
        state.firstFocusable.focus();

        console.log('Focus trap activated');
    }

    /**
     * Handle Tab key for focus trap
     */
    function handleFocusTrap(e) {
        if (e.key !== 'Tab') return;

        if (e.shiftKey) {
            // Shift+Tab: moving backwards
            if (document.activeElement === state.firstFocusable) {
                e.preventDefault();
                state.lastFocusable.focus();
            }
        } else {
            // Tab: moving forwards
            if (document.activeElement === state.lastFocusable) {
                e.preventDefault();
                state.firstFocusable.focus();
            }
        }
    }

    /**
     * Release focus trap
     */
    function releaseFocus() {
        if (!state.focusTrapActive) return;

        if (state.focusTrapContainer) {
            state.focusTrapContainer.removeEventListener('keydown', handleFocusTrap);
        }

        state.focusTrapActive = false;
        state.focusTrapContainer = null;
        state.focusableElements = null;
        state.firstFocusable = null;
        state.lastFocusable = null;

        console.log('Focus trap released');
    }

    // ===== ARIA Live Regions =====

    /**
     * Create ARIA live region for screen reader announcements
     */
    function createLiveRegion() {
        if (state.liveRegion) return;

        state.liveRegion = document.createElement('div');
        state.liveRegion.id = 'aria-live-region';
        state.liveRegion.setAttribute('aria-live', 'polite');
        state.liveRegion.setAttribute('aria-atomic', 'true');
        state.liveRegion.style.cssText = `
            position: absolute;
            left: -10000px;
            width: 1px;
            height: 1px;
            overflow: hidden;
        `;
        document.body.appendChild(state.liveRegion);
    }

    /**
     * Announce message to screen readers
     * 
     * @param {string} message - Message to announce
     * @param {string} priority - 'polite' or 'assertive'
     */
    function announceToScreenReader(message, priority = 'polite') {
        if (!state.liveRegion) {
            createLiveRegion();
        }

        state.liveRegion.setAttribute('aria-live', priority);
        
        // Clear and set message
        state.liveRegion.textContent = '';
        setTimeout(() => {
            state.liveRegion.textContent = message;
        }, 100);

        console.log('Screen reader announcement:', message);
    }

    // ===== Keyboard Navigation =====

    /**
     * Enable arrow key navigation for a container
     * 
     * @param {HTMLElement} container - Container with navigable items
     */
    function enableArrowNavigation(container) {
        if (!container) {
            console.error('Container element required for arrow navigation');
            return;
        }

        const items = container.querySelectorAll('[role="button"], [role="option"], [role="menuitem"], button, a[href]');
        if (items.length === 0) return;

        let currentIndex = 0;

        container.addEventListener('keydown', (e) => {
            switch (e.key) {
                case 'ArrowDown':
                case 'ArrowRight':
                    e.preventDefault();
                    currentIndex = (currentIndex + 1) % items.length;
                    items[currentIndex].focus();
                    break;

                case 'ArrowUp':
                case 'ArrowLeft':
                    e.preventDefault();
                    currentIndex = (currentIndex - 1 + items.length) % items.length;
                    items[currentIndex].focus();
                    break;

                case 'Home':
                    e.preventDefault();
                    currentIndex = 0;
                    items[currentIndex].focus();
                    break;

                case 'End':
                    e.preventDefault();
                    currentIndex = items.length - 1;
                    items[currentIndex].focus();
                    break;
            }
        });

        console.log('Arrow navigation enabled for container');
    }

    // ===== High Contrast Mode =====

    /**
     * Toggle high contrast mode
     */
    function toggleHighContrast() {
        state.preferences.highContrast = !state.preferences.highContrast;

        if (state.preferences.highContrast) {
            document.body.classList.add('high-contrast');
            announceToScreenReader('High contrast mode enabled');
        } else {
            document.body.classList.remove('high-contrast');
            announceToScreenReader('High contrast mode disabled');
        }

        savePreferences();
        console.log('High contrast:', state.preferences.highContrast);
    }

    // ===== Font Size Controls =====

    /**
     * Increase font size
     */
    function increaseFontSize() {
        state.preferences.fontSize = Math.min(200, state.preferences.fontSize + 10);
        applyFontSize();
        savePreferences();
        announceToScreenReader(`Font size increased to ${state.preferences.fontSize}%`);
    }

    /**
     * Decrease font size
     */
    function decreaseFontSize() {
        state.preferences.fontSize = Math.max(75, state.preferences.fontSize - 10);
        applyFontSize();
        savePreferences();
        announceToScreenReader(`Font size decreased to ${state.preferences.fontSize}%`);
    }

    /**
     * Reset font size to default
     */
    function resetFontSize() {
        state.preferences.fontSize = 100;
        applyFontSize();
        savePreferences();
        announceToScreenReader('Font size reset to default');
    }

    /**
     * Apply font size to document
     */
    function applyFontSize() {
        document.documentElement.style.fontSize = `${state.preferences.fontSize}%`;
    }

    // ===== Skip Links =====

    /**
     * Initialize skip links for keyboard navigation
     */
    function initSkipLinks() {
        const skipLinksContainer = document.createElement('div');
        skipLinksContainer.className = 'skip-links';
        skipLinksContainer.innerHTML = `
            <a href="#main-content" class="skip-link">Skip to main content</a>
            <a href="#navigation" class="skip-link">Skip to navigation</a>
        `;

        // Add styles
        const style = document.createElement('style');
        style.textContent = `
            .skip-links {
                position: absolute;
                top: 0;
                left: 0;
                z-index: 10001;
            }
            .skip-link {
                position: absolute;
                left: -10000px;
                top: auto;
                width: 1px;
                height: 1px;
                overflow: hidden;
                background: #000;
                color: #fff;
                padding: 10px;
                text-decoration: none;
            }
            .skip-link:focus {
                position: static;
                width: auto;
                height: auto;
                overflow: visible;
            }
        `;
        document.head.appendChild(style);

        document.body.insertBefore(skipLinksContainer, document.body.firstChild);

        console.log('Skip links initialized');
    }

    // ===== Preferences Persistence =====

    /**
     * Save preferences to localStorage
     */
    function savePreferences() {
        try {
            localStorage.setItem('qcm_accessibility_prefs', JSON.stringify(state.preferences));
            console.log('Preferences saved:', state.preferences);
        } catch (err) {
            console.error('Failed to save preferences:', err);
        }
    }

    /**
     * Load preferences from localStorage
     */
    function loadPreferences() {
        try {
            const saved = localStorage.getItem('qcm_accessibility_prefs');
            if (saved) {
                const prefs = JSON.parse(saved);
                Object.assign(state.preferences, prefs);
                
                // Apply saved preferences
                if (state.preferences.highContrast) {
                    document.body.classList.add('high-contrast');
                }
                applyFontSize();

                console.log('Preferences loaded:', state.preferences);
            }
        } catch (err) {
            console.error('Failed to load preferences:', err);
        }
    }

    // ===== Initialization =====

    /**
     * Initialize accessibility features
     */
    function init() {
        // Load saved preferences
        loadPreferences();

        // Create live region
        createLiveRegion();

        // Initialize skip links
        initSkipLinks();

        // Check for prefers-reduced-motion
        if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
            state.preferences.reducedMotion = true;
            document.body.classList.add('reduced-motion');
        }

        // Add keyboard shortcut listeners
        document.addEventListener('keydown', (e) => {
            // Ctrl/Cmd + Plus: Increase font size
            if ((e.ctrlKey || e.metaKey) && e.key === '+') {
                e.preventDefault();
                increaseFontSize();
            }

            // Ctrl/Cmd + Minus: Decrease font size
            if ((e.ctrlKey || e.metaKey) && e.key === '-') {
                e.preventDefault();
                decreaseFontSize();
            }

            // Ctrl/Cmd + 0: Reset font size
            if ((e.ctrlKey || e.metaKey) && e.key === '0') {
                e.preventDefault();
                resetFontSize();
            }

            // Ctrl/Cmd + Shift + C: Toggle high contrast
            if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key === 'C') {
                e.preventDefault();
                toggleHighContrast();
            }
        });

        console.log('Accessibility module initialized');
    }

    /**
     * Get current state (for debugging)
     */
    function getState() {
        return {
            ...state,
            preferences: { ...state.preferences },
        };
    }

    // Public API
    return {
        init,
        trapFocus,
        releaseFocus,
        announceToScreenReader,
        enableArrowNavigation,
        toggleHighContrast,
        increaseFontSize,
        decreaseFontSize,
        resetFontSize,
        initSkipLinks,
        savePreferences,
        loadPreferences,
        getState,
    };
})();

// Auto-initialize if DOM is ready
if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => {
        Accessibility.init();
    });
} else {
    Accessibility.init();
}

// Export for use in modules
if (typeof module !== 'undefined' && module.exports) {
    module.exports = Accessibility;
}
