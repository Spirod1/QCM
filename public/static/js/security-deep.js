/**
 * Security Deep - Advanced XSS and Injection Prevention
 * 
 * Provides safe DOM manipulation and URL validation utilities
 * to prevent XSS attacks and other client-side vulnerabilities.
 * 
 * NEVER use innerHTML, eval(), or similar dangerous APIs directly.
 * Always use these safe wrappers.
 */

(function() {
    'use strict';

    /**
     * SafeDOM - XSS-safe DOM manipulation utilities
     * 
     * All methods prevent XSS by:
     * - Using textContent instead of innerHTML
     * - Validating tag names against whitelist
     * - Blocking event handler attributes
     * - Sanitizing URL protocols
     */
    const SafeDOM = {
        /**
         * Create a text node (XSS-safe)
         * 
         * @param {string} content - Text content
         * @returns {Text} Text node
         */
        text(content) {
            return document.createTextNode(String(content));
        },

        /**
         * Create element with safe attributes
         * 
         * @param {string} tag - HTML tag name (must be whitelisted)
         * @param {Object} attributes - Attributes to set
         * @param {Array} children - Child nodes (strings or DOM nodes)
         * @returns {Element} Created element
         * @throws {Error} If tag is not whitelisted or attributes are dangerous
         */
        element(tag, attributes = {}, children = []) {
            // Whitelist of allowed tags
            const ALLOWED_TAGS = [
                'div', 'span', 'p', 'button', 'input', 'label',
                'form', 'ul', 'li', 'ol', 'table', 'tr', 'td', 'th',
                'thead', 'tbody', 'tfoot', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6',
                'a', 'br', 'hr', 'img', 'strong', 'em', 'code', 'pre',
                'select', 'option', 'textarea', 'fieldset', 'legend'
            ];

            if (!ALLOWED_TAGS.includes(tag.toLowerCase())) {
                throw new Error(`Disallowed tag: ${tag}`);
            }

            const el = document.createElement(tag);

            // Safe attribute setting
            for (const [key, value] of Object.entries(attributes)) {
                // Block event handlers (onclick, onload, etc.)
                if (key.toLowerCase().startsWith('on')) {
                    throw new Error(`Event handler attributes not allowed: ${key}`);
                }

                // Sanitize URLs in href and src
                if (key.toLowerCase() === 'href' || key.toLowerCase() === 'src') {
                    // For internal/API URLs, we can allow HTTP in development
                    // For production, consider setting allowHttp: false
                    const safeUrl = SafeURL.validate(String(value), { allowHttp: true });
                    if (!safeUrl) {
                        throw new Error(`Invalid URL in ${key}: ${value}`);
                    }
                    el.setAttribute(key, safeUrl);
                } else {
                    el.setAttribute(key, String(value));
                }
            }

            // Safe children
            for (const child of children) {
                if (typeof child === 'string') {
                    el.appendChild(this.text(child));
                } else if (child instanceof Node) {
                    el.appendChild(child);
                } else {
                    throw new Error('Invalid child type');
                }
            }

            return el;
        },

        /**
         * Escape HTML entities
         * 
         * Converts special characters to HTML entities to prevent XSS
         * 
         * @param {string} str - String to escape
         * @returns {string} Escaped HTML
         */
        escapeHtml(str) {
            const div = document.createElement('div');
            div.appendChild(document.createTextNode(String(str)));
            return div.innerHTML;
        },

        /**
         * Safely set text content
         * 
         * @param {Element} element - Target element
         * @param {string} text - Text content
         */
        setText(element, text) {
            if (!(element instanceof Element)) {
                throw new Error('First argument must be an Element');
            }
            // Clear existing content first
            while (element.firstChild) {
                element.removeChild(element.firstChild);
            }
            element.appendChild(this.text(text));
        },

        /**
         * Safely replace element content with new children
         * 
         * @param {Element} element - Target element
         * @param {Array} children - New children (strings or DOM nodes)
         */
        setChildren(element, children) {
            if (!(element instanceof Element)) {
                throw new Error('First argument must be an Element');
            }
            // Clear existing content
            while (element.firstChild) {
                element.removeChild(element.firstChild);
            }
            // Add new children safely
            for (const child of children) {
                if (typeof child === 'string') {
                    element.appendChild(this.text(child));
                } else if (child instanceof Node) {
                    element.appendChild(child);
                } else {
                    throw new Error('Invalid child type');
                }
            }
        }
    };

    /**
     * SafeURL - URL validation and sanitization
     * 
     * Prevents javascript:, data:, and other dangerous URL schemes
     */
    const SafeURL = {
        // Allowed URL protocols for external links (HTTPS only by default)
        ALLOWED_PROTOCOLS_SECURE: ['https:', 'mailto:', 'tel:'],
        
        // Allowed protocols including HTTP (only for specific contexts)
        ALLOWED_PROTOCOLS_WITH_HTTP: ['https:', 'http:', 'mailto:', 'tel:'],

        /**
         * Validate and sanitize a URL
         * 
         * @param {string} url - URL to validate
         * @param {object} options - Validation options
         * @param {boolean} options.allowHttp - Allow HTTP protocol (default: false)
         * @param {string} options.base - Base URL for relative URLs
         * @returns {string|null} Validated URL or null if invalid
         */
        validate(url, options = {}) {
            if (!url || typeof url !== 'string') {
                return null;
            }

            const allowHttp = options.allowHttp || false;
            const base = options.base || window.location.origin;
            const allowedProtocols = allowHttp 
                ? this.ALLOWED_PROTOCOLS_WITH_HTTP 
                : this.ALLOWED_PROTOCOLS_SECURE;

            try {
                const parsed = new URL(url, base);

                // Check protocol
                if (!allowedProtocols.includes(parsed.protocol)) {
                    console.warn(`Blocked dangerous URL protocol: ${parsed.protocol}`);
                    return null;
                }

                // Block credentials in URL
                if (parsed.username || parsed.password) {
                    console.warn('Blocked URL with embedded credentials');
                    return null;
                }

                return parsed.href;
            } catch (e) {
                console.warn('Invalid URL:', url, e);
                return null;
            }
        },

        /**
         * Check if URL is from same origin
         * 
         * @param {string} url - URL to check
         * @returns {boolean} True if same origin
         */
        isSameOrigin(url) {
            try {
                const parsed = new URL(url, window.location.origin);
                return parsed.origin === window.location.origin;
            } catch (e) {
                return false;
            }
        },

        /**
         * Sanitize URL for display
         * 
         * Truncates very long URLs and escapes HTML
         * 
         * @param {string} url - URL to sanitize
         * @param {number} maxLength - Maximum display length
         * @returns {string} Sanitized URL
         */
        sanitizeForDisplay(url, maxLength = 50) {
            const safe = this.validate(url);
            if (!safe) return '[invalid URL]';

            const escaped = SafeDOM.escapeHtml(safe);
            if (escaped.length <= maxLength) {
                return escaped;
            }

            return escaped.substring(0, maxLength - 3) + '...';
        }
    };

    /**
     * SafeJSON - Safe JSON parsing with validation
     */
    const SafeJSON = {
        /**
         * Parse JSON safely with size limits
         * 
         * @param {string} jsonString - JSON string to parse
         * @param {number} maxSize - Maximum string size (default 1MB)
         * @returns {any|null} Parsed object or null if invalid
         */
        parse(jsonString, maxSize = 1024 * 1024) {
            if (!jsonString || typeof jsonString !== 'string') {
                return null;
            }

            if (jsonString.length > maxSize) {
                console.warn('JSON string exceeds maximum size');
                return null;
            }

            try {
                return JSON.parse(jsonString);
            } catch (e) {
                console.warn('JSON parse error:', e);
                return null;
            }
        }
    };

    /**
     * SafeStorage - Safe localStorage/sessionStorage wrapper
     */
    const SafeStorage = {
        /**
         * Get item from storage with JSON parsing
         * 
         * @param {Storage} storage - localStorage or sessionStorage
         * @param {string} key - Storage key
         * @returns {any|null} Parsed value or null
         */
        getItem(storage, key) {
            try {
                const raw = storage.getItem(String(key));
                if (!raw) return null;
                return SafeJSON.parse(raw);
            } catch (e) {
                console.warn('Storage getItem error:', e);
                return null;
            }
        },

        /**
         * Set item in storage with JSON serialization
         * 
         * @param {Storage} storage - localStorage or sessionStorage
         * @param {string} key - Storage key
         * @param {any} value - Value to store
         * @returns {boolean} Success
         */
        setItem(storage, key, value) {
            try {
                const json = JSON.stringify(value);
                storage.setItem(String(key), json);
                return true;
            } catch (e) {
                console.warn('Storage setItem error:', e);
                return false;
            }
        }
    };

    // Freeze objects to prevent prototype pollution
    Object.freeze(SafeDOM);
    Object.freeze(SafeURL);
    Object.freeze(SafeJSON);
    Object.freeze(SafeStorage);

    // Export to global scope
    window.SafeDOM = SafeDOM;
    window.SafeURL = SafeURL;
    window.SafeJSON = SafeJSON;
    window.SafeStorage = SafeStorage;

    console.log('[Security] SafeDOM, SafeURL, SafeJSON, SafeStorage loaded');
})();
