/**
 * Exam Integrity Module (CDC §11, §12)
 * 
 * Provides anti-cheat functionality for exam sessions:
 * - Focus/visibility monitoring (Page Visibility API)
 * - Fullscreen enforcement
 * - Multi-tab detection (BroadcastChannel API)
 * - Copy/paste prevention
 * - Context menu blocking
 * - DevTools detection
 * - Offline data purge
 * - Signed heartbeat transmission
 */

const ExamIntegrity = (function() {
    'use strict';

    // Configuration
    const config = {
        heartbeatIntervalMs: 30000, // 30 seconds
        maxViolations: 5,
        autoSealOnMaxViolations: true,
        warningSoundEnabled: true,
    };

    // State
    let state = {
        violations: [],
        heartbeatSeq: 0,
        hmacKey: null,
        broadcastChannel: null,
        isActive: false,
        heartbeatInterval: null,
    };

    // ===== Violation Detection =====

    /**
     * Detect focus lost using Page Visibility API
     */
    function detectFocusLost() {
        if (!state.isActive) return;

        document.addEventListener('visibilitychange', () => {
            if (document.hidden) {
                recordViolation('FOCUS_LOST', 'Page became hidden or tab lost focus');
            }
        });

        window.addEventListener('blur', () => {
            recordViolation('WINDOW_BLUR', 'Window lost focus');
        });

        window.addEventListener('focus', () => {
            // Clear warning when focus returns
            clearWarningBanner();
        });
    }

    /**
     * Detect fullscreen exit
     */
    function detectFullscreenExit() {
        if (!state.isActive) return;

        document.addEventListener('fullscreenchange', () => {
            if (!document.fullscreenElement) {
                recordViolation('FULLSCREEN_EXIT', 'Exited fullscreen mode');
                showWarningBanner('error', 'Fullscreen mode required! Please restore fullscreen.');
            }
        });

        // Also listen for other fullscreen APIs (webkit, moz, ms)
        document.addEventListener('webkitfullscreenchange', () => {
            if (!document.webkitFullscreenElement) {
                recordViolation('FULLSCREEN_EXIT', 'Exited fullscreen mode (webkit)');
            }
        });
    }

    /**
     * Detect multi-tab usage using BroadcastChannel API
     */
    function detectMultiTab() {
        if (!state.isActive) return;
        if (!window.BroadcastChannel) {
            console.warn('BroadcastChannel API not available');
            return;
        }

        const channelName = 'qcm_exam_integrity_' + (window.examId || 'default');
        state.broadcastChannel = new BroadcastChannel(channelName);
        
        // Send presence announcement
        state.broadcastChannel.postMessage({ type: 'PRESENCE', timestamp: Date.now() });

        // Listen for other tabs
        state.broadcastChannel.addEventListener('message', (event) => {
            if (event.data.type === 'PRESENCE') {
                recordViolation('MULTI_TAB', 'Multiple tabs detected for this exam');
                showWarningBanner('error', 'Multiple exam tabs detected! Close other tabs immediately.');
            }
        });
    }

    /**
     * Detect copy/paste attempts
     */
    function detectCopyPaste() {
        if (!state.isActive) return;

        document.addEventListener('copy', (e) => {
            e.preventDefault();
            recordViolation('COPY_ATTEMPT', 'Attempted to copy content');
            showWarningBanner('warning', 'Copying is not allowed during the exam');
        });

        document.addEventListener('cut', (e) => {
            e.preventDefault();
            recordViolation('CUT_ATTEMPT', 'Attempted to cut content');
        });

        document.addEventListener('paste', (e) => {
            // Allow paste in answer fields but record it
            const target = e.target;
            if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA') {
                recordViolation('PASTE_DETECTED', 'Pasted content into answer field');
            }
        });
    }

    /**
     * Detect context menu (right-click)
     */
    function detectContextMenu() {
        if (!state.isActive) return;

        document.addEventListener('contextmenu', (e) => {
            e.preventDefault();
            recordViolation('CONTEXT_MENU', 'Attempted to open context menu');
            showWarningBanner('warning', 'Right-click menu is disabled during the exam');
            return false;
        });
    }

    /**
     * Detect DevTools opening
     * Note: This is heuristic-based and not 100% reliable
     */
    function detectDevTools() {
        if (!state.isActive) return;

        // Method 1: Window size difference detection
        let devtoolsOpen = false;
        const threshold = 160;

        setInterval(() => {
            const widthDiff = window.outerWidth - window.innerWidth;
            const heightDiff = window.outerHeight - window.innerHeight;
            
            if (widthDiff > threshold || heightDiff > threshold) {
                if (!devtoolsOpen) {
                    devtoolsOpen = true;
                    recordViolation('DEVTOOLS_DETECTED', 'Developer tools may be open');
                    showWarningBanner('error', 'Developer tools detected! Please close them immediately.');
                }
            } else {
                devtoolsOpen = false;
            }
        }, 1000);

        // Method 2: debugger statement timing
        const detectDebugger = () => {
            const start = performance.now();
            // debugger; // Uncomment in production to actively detect
            const end = performance.now();
            
            if (end - start > 100) {
                recordViolation('DEBUGGER_ACTIVE', 'Debugger detected via timing');
            }
        };

        setInterval(detectDebugger, 5000);
    }

    // ===== Data Purge (CDC §6, §12) =====

    /**
     * Purge all sensitive data when offline
     */
    function purgeOnOffline() {
        window.addEventListener('offline', () => {
            console.warn('Connection lost - purging sensitive data');
            clearDecryptedContent();
            clearCaches();
            recordViolation('OFFLINE', 'Connection lost - data purged');
            showWarningBanner('error', 'Connection lost! Exam data has been cleared for security.');
        });
    }

    /**
     * Clear decrypted content from DOM
     */
    function clearDecryptedContent() {
        // Clear question text
        const questions = document.querySelectorAll('.question-text, .question-content, .exam-question');
        questions.forEach(el => {
            el.textContent = '[CLEARED]';
            el.innerHTML = '';
        });

        // Clear answer choices
        const choices = document.querySelectorAll('.choice-text, .answer-option');
        choices.forEach(el => {
            el.textContent = '[CLEARED]';
            el.innerHTML = '';
        });

        // Clear any cached data in sessionStorage
        sessionStorage.clear();
    }

    /**
     * Clear browser caches using Cache API
     */
    async function clearCaches() {
        if ('caches' in window) {
            try {
                const cacheNames = await caches.keys();
                await Promise.all(
                    cacheNames.map(cacheName => caches.delete(cacheName))
                );
                console.log('All caches cleared');
            } catch (err) {
                console.error('Error clearing caches:', err);
            }
        }
    }

    // ===== Signed Heartbeat (HMAC-SHA256) =====

    /**
     * Send heartbeat with HMAC signature using SubtleCrypto
     */
    async function sendHeartbeat(seq, hmacKey) {
        if (!hmacKey) {
            console.error('HMAC key not initialized');
            return;
        }

        const timestamp = Date.now();
        const payload = JSON.stringify({
            seq,
            timestamp,
            violations: state.violations.length,
        });

        try {
            // Import the HMAC key
            const key = await crypto.subtle.importKey(
                'raw',
                hmacKey,
                { name: 'HMAC', hash: 'SHA-256' },
                false,
                ['sign']
            );

            // Sign the payload
            const signature = await crypto.subtle.sign(
                'HMAC',
                key,
                new TextEncoder().encode(payload)
            );

            // Convert to base64
            const signatureB64 = btoa(String.fromCharCode(...new Uint8Array(signature)));

            // Send to server
            await fetch('/exam/heartbeat', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                },
                body: JSON.stringify({
                    payload,
                    signature: signatureB64,
                }),
            });

        } catch (err) {
            console.error('Heartbeat error:', err);
        }
    }

    /**
     * Start heartbeat interval
     */
    function startHeartbeat() {
        if (state.heartbeatInterval) {
            clearInterval(state.heartbeatInterval);
        }

        state.heartbeatInterval = setInterval(() => {
            state.heartbeatSeq++;
            sendHeartbeat(state.heartbeatSeq, state.hmacKey);
        }, config.heartbeatIntervalMs);

        // Send initial heartbeat
        sendHeartbeat(state.heartbeatSeq, state.hmacKey);
    }

    // ===== Warning System =====

    /**
     * Show warning banner with optional sound
     */
    function showWarningBanner(level, message) {
        // Remove existing banner
        clearWarningBanner();

        const banner = document.createElement('div');
        banner.id = 'exam-warning-banner';
        banner.className = `warning-banner warning-${level}`;
        banner.innerHTML = `
            <div class="warning-content">
                <span class="warning-icon">⚠️</span>
                <span class="warning-text">${message}</span>
                <span class="warning-count">Violations: ${state.violations.length}/${config.maxViolations}</span>
            </div>
        `;

        // Add styles
        banner.style.cssText = `
            position: fixed;
            top: 0;
            left: 0;
            right: 0;
            z-index: 10000;
            padding: 15px;
            text-align: center;
            font-weight: bold;
            background-color: ${level === 'error' ? '#dc3545' : '#ffc107'};
            color: ${level === 'error' ? 'white' : 'black'};
            box-shadow: 0 2px 5px rgba(0,0,0,0.3);
        `;

        document.body.prepend(banner);

        // Play warning sound
        if (config.warningSoundEnabled) {
            playWarningSound();
        }

        // Auto-remove after 5 seconds for warnings (keep errors)
        if (level === 'warning') {
            setTimeout(() => clearWarningBanner(), 5000);
        }
    }

    /**
     * Clear warning banner
     */
    function clearWarningBanner() {
        const banner = document.getElementById('exam-warning-banner');
        if (banner) {
            banner.remove();
        }
    }

    /**
     * Play warning sound using Web Audio API
     */
    function playWarningSound() {
        try {
            const audioContext = new (window.AudioContext || window.webkitAudioContext)();
            const oscillator = audioContext.createOscillator();
            const gainNode = audioContext.createGain();

            oscillator.connect(gainNode);
            gainNode.connect(audioContext.destination);

            oscillator.frequency.value = 800;
            oscillator.type = 'sine';
            gainNode.gain.value = 0.3;

            oscillator.start();
            oscillator.stop(audioContext.currentTime + 0.2);
        } catch (err) {
            console.warn('Could not play warning sound:', err);
        }
    }

    // ===== Violation Management =====

    /**
     * Record a violation
     */
    function recordViolation(type, details) {
        const violation = {
            type,
            details,
            timestamp: Date.now(),
        };

        state.violations.push(violation);
        console.warn('Violation recorded:', violation);

        // Check if max violations reached
        if (state.violations.length >= config.maxViolations) {
            if (config.autoSealOnMaxViolations) {
                triggerAutoSeal('MAX_VIOLATIONS');
            }
        }

        // Send violation to server
        sendViolationToServer(violation);
    }

    /**
     * Send violation to server
     */
    async function sendViolationToServer(violation) {
        try {
            await fetch('/exam/violation', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                },
                body: JSON.stringify(violation),
            });
        } catch (err) {
            console.error('Failed to send violation:', err);
        }
    }

    /**
     * Count violations
     */
    function countViolations() {
        return state.violations.length;
    }

    /**
     * Get violations by type
     */
    function getViolationsByType(type) {
        return state.violations.filter(v => v.type === type);
    }

    // ===== Auto-Seal =====

    /**
     * Trigger automatic exam sealing
     */
    async function triggerAutoSeal(reason) {
        console.error('AUTO-SEAL TRIGGERED:', reason);
        
        showWarningBanner('error', `Exam automatically sealed due to: ${reason}`);
        
        // Notify server
        try {
            await fetch('/exam/auto-seal', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                },
                body: JSON.stringify({
                    reason,
                    violations: state.violations,
                    timestamp: Date.now(),
                }),
            });
        } catch (err) {
            console.error('Failed to trigger auto-seal:', err);
        }

        // Disable all interactions
        document.body.style.pointerEvents = 'none';
        
        // Show modal
        alert('Your exam has been automatically sealed due to integrity violations. Please contact the instructor.');
        
        // Redirect to sealed page
        setTimeout(() => {
            window.location.href = '/exam/sealed';
        }, 2000);
    }

    // ===== Initialization =====

    /**
     * Initialize the exam integrity module
     */
    function init(options = {}) {
        if (state.isActive) {
            console.warn('ExamIntegrity already initialized');
            return;
        }

        // Merge options with defaults
        Object.assign(config, options);

        // Initialize HMAC key
        if (options.hmacKey) {
            if (typeof options.hmacKey === 'string') {
                // Convert base64 to Uint8Array
                state.hmacKey = Uint8Array.from(atob(options.hmacKey), c => c.charCodeAt(0));
            } else {
                state.hmacKey = options.hmacKey;
            }
        }

        state.isActive = true;

        // Enable all detection mechanisms
        detectFocusLost();
        detectFullscreenExit();
        detectMultiTab();
        detectCopyPaste();
        detectContextMenu();
        detectDevTools();
        purgeOnOffline();

        // Start heartbeat
        if (state.hmacKey) {
            startHeartbeat();
        }

        console.log('ExamIntegrity initialized', config);
    }

    /**
     * Shutdown the module
     */
    function shutdown() {
        state.isActive = false;

        if (state.heartbeatInterval) {
            clearInterval(state.heartbeatInterval);
            state.heartbeatInterval = null;
        }

        if (state.broadcastChannel) {
            state.broadcastChannel.close();
            state.broadcastChannel = null;
        }

        clearWarningBanner();
        
        console.log('ExamIntegrity shutdown');
    }

    // Public API
    return {
        init,
        shutdown,
        detectFocusLost,
        detectFullscreenExit,
        detectMultiTab,
        detectCopyPaste,
        detectContextMenu,
        detectDevTools,
        purgeOnOffline,
        clearDecryptedContent,
        clearCaches,
        sendHeartbeat,
        showWarningBanner,
        clearWarningBanner,
        countViolations,
        getViolationsByType,
        triggerAutoSeal,
        getState: () => ({ ...state }),
        getConfig: () => ({ ...config }),
    };
})();

// Export for use in modules
if (typeof module !== 'undefined' && module.exports) {
    module.exports = ExamIntegrity;
}
