/**
 * Exam Timer Module (CDC §9)
 * 
 * Server-authoritative timer for exam sessions:
 * - Synchronizes with server time
 * - Calculates remaining time based on server clock
 * - Displays countdown in mm:ss format
 * - Triggers callback when time expires
 */

const ExamTimer = (function() {
    'use strict';

    // State
    let state = {
        serverStartMs: null,      // Server timestamp when exam started
        serverNowMs: null,        // Server's current timestamp (from last sync)
        clientSyncMs: null,       // Client timestamp when we synced
        durationMs: null,         // Total exam duration in milliseconds
        timerInterval: null,      // Interval for updating display
        expiredCallback: null,    // Callback when timer expires
        syncInterval: null,       // Interval for periodic sync
    };

    /**
     * Initialize the timer with server data
     * 
     * @param {Object} serverData - Data from server
     * @param {number} serverData.startedAtMs - When exam started (server time)
     * @param {number} serverData.serverNowMs - Current server time
     * @param {number} serverData.durationMs - Total exam duration
     */
    function init(serverData) {
        if (!serverData || !serverData.startedAtMs || !serverData.serverNowMs || !serverData.durationMs) {
            console.error('Invalid server data for ExamTimer:', serverData);
            return;
        }

        state.serverStartMs = serverData.startedAtMs;
        state.serverNowMs = serverData.serverNowMs;
        state.clientSyncMs = Date.now();
        state.durationMs = serverData.durationMs;

        console.log('ExamTimer initialized:', {
            serverStart: new Date(state.serverStartMs).toISOString(),
            serverNow: new Date(state.serverNowMs).toISOString(),
            duration: formatDuration(state.durationMs),
            remaining: formatDuration(getRemainingMs()),
        });

        // Start periodic sync (every 60 seconds)
        startPeriodicSync();
    }

    /**
     * Sync with server time
     * 
     * @param {number} serverNowMs - Current server timestamp
     */
    function sync(serverNowMs) {
        if (!serverNowMs) {
            console.error('Invalid server time for sync');
            return;
        }

        state.serverNowMs = serverNowMs;
        state.clientSyncMs = Date.now();

        console.log('Timer synced with server:', new Date(serverNowMs).toISOString());
    }

    /**
     * Start periodic synchronization with server
     */
    function startPeriodicSync() {
        if (state.syncInterval) {
            clearInterval(state.syncInterval);
        }

        state.syncInterval = setInterval(async () => {
            try {
                const response = await fetch('/exam/time');
                if (response.ok) {
                    const data = await response.json();
                    sync(data.serverNowMs);
                }
            } catch (err) {
                console.error('Failed to sync time:', err);
            }
        }, 60000); // Sync every 60 seconds
    }

    /**
     * Get remaining time in milliseconds
     * 
     * @returns {number} Remaining milliseconds (or 0 if expired)
     */
    function getRemainingMs() {
        if (!state.serverStartMs || !state.durationMs) {
            return 0;
        }

        // Calculate current server time based on client clock drift
        const clientElapsed = Date.now() - state.clientSyncMs;
        const estimatedServerNow = state.serverNowMs + clientElapsed;

        // Calculate elapsed time since exam started
        const elapsedMs = estimatedServerNow - state.serverStartMs;

        // Calculate remaining time
        const remainingMs = state.durationMs - elapsedMs;

        return Math.max(0, remainingMs);
    }

    /**
     * Format duration in mm:ss format
     * 
     * @param {number} ms - Milliseconds
     * @returns {string} Formatted time string
     */
    function formatDuration(ms) {
        const totalSeconds = Math.floor(ms / 1000);
        const minutes = Math.floor(totalSeconds / 60);
        const seconds = totalSeconds % 60;
        return `${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`;
    }

    /**
     * Render timer to DOM element
     * 
     * @param {string} elementId - ID of element to render timer into
     */
    function render(elementId) {
        const element = document.getElementById(elementId);
        if (!element) {
            console.error('Timer element not found:', elementId);
            return;
        }

        // Clear existing interval
        if (state.timerInterval) {
            clearInterval(state.timerInterval);
        }

        // Update display immediately
        updateDisplay(element);

        // Update display every second
        state.timerInterval = setInterval(() => {
            updateDisplay(element);

            // Check if expired
            const remaining = getRemainingMs();
            if (remaining === 0) {
                handleExpiration();
            }
        }, 1000);
    }

    /**
     * Update timer display
     * 
     * @param {HTMLElement} element - Element to update
     */
    function updateDisplay(element) {
        const remainingMs = getRemainingMs();
        const formatted = formatDuration(remainingMs);

        element.textContent = formatted;

        // Add warning class if less than 5 minutes remaining
        if (remainingMs < 5 * 60 * 1000 && remainingMs > 0) {
            element.classList.add('timer-warning');
        } else {
            element.classList.remove('timer-warning');
        }

        // Add critical class if less than 1 minute remaining
        if (remainingMs < 60 * 1000 && remainingMs > 0) {
            element.classList.add('timer-critical');
            element.classList.remove('timer-warning');
        } else {
            element.classList.remove('timer-critical');
        }

        // Add expired class if time is up
        if (remainingMs === 0) {
            element.classList.add('timer-expired');
            element.classList.remove('timer-warning', 'timer-critical');
        }
    }

    /**
     * Handle timer expiration
     */
    function handleExpiration() {
        console.log('Timer expired');

        // Clear interval
        if (state.timerInterval) {
            clearInterval(state.timerInterval);
            state.timerInterval = null;
        }

        // Clear sync interval
        if (state.syncInterval) {
            clearInterval(state.syncInterval);
            state.syncInterval = null;
        }

        // Call callback if set
        if (state.expiredCallback) {
            state.expiredCallback();
        }

        // Show alert
        alert('Time is up! Your exam will now be submitted.');

        // Auto-submit exam
        autoSubmitExam();
    }

    /**
     * Auto-submit exam when time expires
     */
    async function autoSubmitExam() {
        try {
            const response = await fetch('/exam/auto-submit', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                },
                body: JSON.stringify({
                    reason: 'TIME_EXPIRED',
                    timestamp: Date.now(),
                }),
            });

            if (response.ok) {
                console.log('Exam auto-submitted successfully');
                window.location.href = '/exam/submitted';
            } else {
                console.error('Failed to auto-submit exam');
            }
        } catch (err) {
            console.error('Error auto-submitting exam:', err);
        }
    }

    /**
     * Set callback for when timer expires
     * 
     * @param {Function} callback - Function to call when time expires
     */
    function onExpired(callback) {
        if (typeof callback === 'function') {
            state.expiredCallback = callback;
        }
    }

    /**
     * Get current state (for debugging)
     * 
     * @returns {Object} Current state
     */
    function getState() {
        return {
            ...state,
            remainingMs: getRemainingMs(),
            remainingFormatted: formatDuration(getRemainingMs()),
        };
    }

    /**
     * Stop the timer
     */
    function stop() {
        if (state.timerInterval) {
            clearInterval(state.timerInterval);
            state.timerInterval = null;
        }

        if (state.syncInterval) {
            clearInterval(state.syncInterval);
            state.syncInterval = null;
        }

        console.log('ExamTimer stopped');
    }

    // Public API
    return {
        init,
        sync,
        getRemainingMs,
        render,
        onExpired,
        getState,
        stop,
    };
})();

// Export for use in modules
if (typeof module !== 'undefined' && module.exports) {
    module.exports = ExamTimer;
}
