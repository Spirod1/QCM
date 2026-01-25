/**
 * Security Hardening Utilities
 * 
 * Provides constant-time comparisons, integrity checking, and secure memory wiping
 * for the frontend to prevent tampering and reduce attack surface.
 */

(function() {
    'use strict';

    /**
     * Constant-time string comparison in JavaScript (best effort)
     * Note: JavaScript doesn't provide true constant-time guarantees,
     * but this is better than using === for security-sensitive comparisons
     * 
     * @param {string} a - First string
     * @param {string} b - Second string
     * @returns {boolean} - True if equal, false otherwise
     */
    function secureCompare(a, b) {
        if (typeof a !== 'string' || typeof b !== 'string') {
            return false;
        }
        
        if (a.length !== b.length) {
            return false;
        }
        
        let result = 0;
        for (let i = 0; i < a.length; i++) {
            result |= a.charCodeAt(i) ^ b.charCodeAt(i);
        }
        
        return result === 0;
    }

    /**
     * Compute a simple hash of a function's string representation
     * Used for integrity checking to detect tampering
     * 
     * @param {Function} fn - Function to hash
     * @returns {number} - Hash value
     */
    function computeFunctionHash(fn) {
        const str = fn.toString();
        let hash = 0;
        for (let i = 0; i < str.length; i++) {
            hash = ((hash << 5) - hash) + str.charCodeAt(i);
            hash |= 0; // Convert to 32-bit integer
        }
        return hash;
    }

    /**
     * Integrity checking system
     * Stores hashes of critical functions and verifies they haven't been modified
     */
    const INTEGRITY_HASHES = new Map();

    /**
     * Register a function for integrity checking
     * 
     * @param {string} name - Name of the function
     * @param {Function} fn - Function to register
     */
    function registerIntegrity(name, fn) {
        INTEGRITY_HASHES.set(name, computeFunctionHash(fn));
    }

    /**
     * Verify a function's integrity
     * 
     * @param {string} name - Name of the function
     * @param {Function} fn - Function to verify
     * @returns {boolean} - True if integrity check passed
     */
    function verifyIntegrity(name, fn) {
        const expected = INTEGRITY_HASHES.get(name);
        if (expected === undefined) {
            console.warn('No integrity hash registered for:', name);
            return true; // Allow if not registered
        }
        
        const actual = computeFunctionHash(fn);
        if (expected !== actual) {
            // Tampering detected - trigger violation
            console.error('Code tampering detected:', name);
            if (window.integrityModule && window.integrityModule.reportViolation) {
                window.integrityModule.reportViolation('code_tampering', { 
                    function: name 
                });
            }
            return false;
        }
        
        return true;
    }

    /**
     * Secure memory wiping
     * Attempts to overwrite sensitive data in memory
     * 
     * Note: JavaScript strings are immutable, so this has limited effectiveness
     * for strings. Works better with typed arrays.
     * 
     * @param {*} obj - Object to wipe
     */
    function secureWipe(obj) {
        if (obj === null || obj === undefined) {
            return;
        }
        
        if (obj instanceof Uint8Array || obj instanceof ArrayBuffer) {
            // Overwrite with random data, then zeros
            if (obj instanceof ArrayBuffer) {
                obj = new Uint8Array(obj);
            }
            
            if (window.crypto && window.crypto.getRandomValues) {
                try {
                    crypto.getRandomValues(obj);
                } catch (e) {
                    // Fallback: just zero
                }
            }
            
            obj.fill(0);
        } else if (Array.isArray(obj)) {
            // Clear array
            for (let i = 0; i < obj.length; i++) {
                obj[i] = null;
            }
            obj.length = 0;
        } else if (typeof obj === 'object') {
            // Clear object properties
            for (const key in obj) {
                if (obj.hasOwnProperty(key)) {
                    obj[key] = null;
                    delete obj[key];
                }
            }
        }
        // Note: Strings are immutable in JS, we can only dereference them
    }

    /**
     * Generate a cryptographically secure random ID
     * 
     * @param {number} bytes - Number of bytes (default: 16)
     * @returns {string} - Hex encoded random ID
     */
    function generateSecureId(bytes = 16) {
        const array = new Uint8Array(bytes);
        crypto.getRandomValues(array);
        return Array.from(array, b => b.toString(16).padStart(2, '0')).join('');
    }

    /**
     * Timing-safe check if a value is in a set
     * Iterates through the entire set to avoid timing leaks
     * 
     * @param {string} value - Value to check
     * @param {Array<string>} allowedValues - Array of allowed values
     * @returns {boolean} - True if value is in the set
     */
    function timingSafeIncludes(value, allowedValues) {
        let found = false;
        for (let i = 0; i < allowedValues.length; i++) {
            if (secureCompare(value, allowedValues[i])) {
                found = true;
                // Don't break - continue to avoid timing leak
            }
        }
        return found;
    }

    // Export public API
    window.securityHardened = {
        secureCompare,
        registerIntegrity,
        verifyIntegrity,
        secureWipe,
        generateSecureId,
        timingSafeIncludes
    };

    // Register core functions for integrity checking
    registerIntegrity('secureCompare', secureCompare);
    registerIntegrity('verifyIntegrity', verifyIntegrity);
    registerIntegrity('secureWipe', secureWipe);

})();
