/**
 * admin-analytics.js
 * Analytics Dashboard for QCM Platform
 */

const Analytics = {
    // Current state
    currentExamVersionId: null,
    currentQuestionId: null,
    
    /**
     * Initialize analytics dashboard
     */
    init() {
        console.log('[Analytics] Initializing dashboard');
        this.loadDashboard();
        this.setupEventListeners();
    },
    
    /**
     * Setup event listeners
     */
    setupEventListeners() {
        // Listen for exam selection events if needed
        document.addEventListener('exam-selected', (e) => {
            if (e.detail && e.detail.examVersionId) {
                this.loadExamAnalytics(e.detail.examVersionId);
            }
        });
    },
    
    /**
     * Load global dashboard data
     */
    async loadDashboard() {
        try {
            const resp = await fetch('/admin/analytics/dashboard', {
                headers: {
                    'X-CSRF-Token': this.getCsrfToken()
                }
            });
            
            if (!resp.ok) {
                throw new Error(`HTTP ${resp.status}`);
            }
            
            const data = await resp.json();
            this.renderDashboard(data);
        } catch (error) {
            console.error('[Analytics] Failed to load dashboard:', error);
            this.showError('Failed to load analytics dashboard');
        }
    },
    
    /**
     * Load analytics for a specific exam
     */
    async loadExamAnalytics(examVersionId) {
        this.currentExamVersionId = examVersionId;
        
        try {
            const resp = await fetch(`/admin/analytics/exam/${examVersionId}`, {
                headers: {
                    'X-CSRF-Token': this.getCsrfToken()
                }
            });
            
            if (!resp.ok) {
                throw new Error(`HTTP ${resp.status}`);
            }
            
            const data = await resp.json();
            this.renderExamStats(data);
            this.renderScoreChart(data.score_distribution);
            this.renderViolationStats(data.violation_stats);
            
            // Load heatmap
            await this.loadHeatmap(examVersionId);
        } catch (error) {
            console.error('[Analytics] Failed to load exam analytics:', error);
            this.showError('Failed to load exam analytics');
        }
    },
    
    /**
     * Load heatmap for an exam
     */
    async loadHeatmap(examVersionId) {
        try {
            const resp = await fetch(`/admin/analytics/exam/${examVersionId}/heatmap`, {
                headers: {
                    'X-CSRF-Token': this.getCsrfToken()
                }
            });
            
            if (!resp.ok) {
                throw new Error(`HTTP ${resp.status}`);
            }
            
            const data = await resp.json();
            this.renderHeatmap(data);
        } catch (error) {
            console.error('[Analytics] Failed to load heatmap:', error);
        }
    },
    
    /**
     * Load analytics for a specific question
     */
    async loadQuestionDetails(questionId) {
        this.currentQuestionId = questionId;
        
        try {
            const resp = await fetch(`/admin/analytics/question/${questionId}`, {
                headers: {
                    'X-CSRF-Token': this.getCsrfToken()
                }
            });
            
            if (!resp.ok) {
                throw new Error(`HTTP ${resp.status}`);
            }
            
            const data = await resp.json();
            this.renderQuestionModal(data);
        } catch (error) {
            console.error('[Analytics] Failed to load question analytics:', error);
            this.showError('Failed to load question analytics');
        }
    },
    
    /**
     * Export analytics to CSV
     */
    async exportAnalytics(examVersionId) {
        try {
            const url = `/admin/analytics/exam/${examVersionId}/export?format=csv`;
            window.location.href = url;
        } catch (error) {
            console.error('[Analytics] Failed to export analytics:', error);
            this.showError('Failed to export analytics');
        }
    },
    
    // ============================================================================
    // Rendering Functions
    // ============================================================================
    
    /**
     * Render global dashboard
     */
    renderDashboard(data) {
        const container = document.getElementById('analytics-dashboard');
        if (!container) {
            console.warn('[Analytics] Dashboard container not found');
            return;
        }
        
        container.innerHTML = `
            <div class="analytics-summary">
                <div class="stat-card">
                    <h3>Total Exams</h3>
                    <div class="stat-value">${data.total_exams}</div>
                </div>
                <div class="stat-card">
                    <h3>Total Attempts</h3>
                    <div class="stat-value">${data.total_attempts}</div>
                </div>
                <div class="stat-card">
                    <h3>Total Students</h3>
                    <div class="stat-value">${data.total_students}</div>
                </div>
            </div>
            
            <div class="recent-exams">
                <h2>Recent Exams</h2>
                <table class="analytics-table">
                    <thead>
                        <tr>
                            <th>Title</th>
                            <th>State</th>
                            <th>Attempts</th>
                            <th>Actions</th>
                        </tr>
                    </thead>
                    <tbody>
                        ${data.recent_exams.map(exam => `
                            <tr>
                                <td>${this.escapeHtml(exam.title)}</td>
                                <td><span class="badge badge-${this.escapeHtml(exam.state.toLowerCase())}">${this.escapeHtml(exam.state)}</span></td>
                                <td>${exam.total_attempts}</td>
                                <td>
                                    <button data-exam-id="${this.escapeHtml(exam.exam_version_id)}" class="btn-small btn-view-analytics">
                                        View Analytics
                                    </button>
                                </td>
                            </tr>
                        `).join('')}
                    </tbody>
                </table>
            </div>
        `;
        
        // Add event listeners for view analytics buttons
        container.querySelectorAll('.btn-view-analytics').forEach(btn => {
            btn.addEventListener('click', (e) => {
                const examId = e.target.getAttribute('data-exam-id');
                if (examId) {
                    this.loadExamAnalytics(examId);
                }
            });
        });
    },
    
    /**
     * Render exam statistics
     */
    renderExamStats(data) {
        const container = document.getElementById('exam-analytics');
        if (!container) return;
        
        container.innerHTML = `
            <div class="analytics-header">
                <h2>Exam Analytics</h2>
                <button onclick="Analytics.exportAnalytics('${data.exam_version_id}')" class="btn-export">
                    Export CSV
                </button>
            </div>
            
            <div class="stats-grid">
                <div class="stat-card">
                    <h4>Total Attempts</h4>
                    <div class="stat-value">${data.total_attempts}</div>
                </div>
                <div class="stat-card">
                    <h4>Completed</h4>
                    <div class="stat-value">${data.completed_attempts}</div>
                    <div class="stat-detail">${(data.completion_rate * 100).toFixed(1)}% completion rate</div>
                </div>
                <div class="stat-card">
                    <h4>Average Score</h4>
                    <div class="stat-value">${data.avg_score.toFixed(1)}%</div>
                    <div class="stat-detail">Median: ${data.median_score.toFixed(1)}%</div>
                </div>
                <div class="stat-card">
                    <h4>Score Range</h4>
                    <div class="stat-value">${data.min_score.toFixed(1)}% - ${data.max_score.toFixed(1)}%</div>
                    <div class="stat-detail">Std Dev: ${data.std_deviation.toFixed(2)}</div>
                </div>
                <div class="stat-card">
                    <h4>Average Duration</h4>
                    <div class="stat-value">${this.formatDuration(data.avg_duration_ms)}</div>
                </div>
            </div>
            
            <div id="score-chart-container" class="chart-container">
                <h3>Score Distribution</h3>
                <div id="score-chart"></div>
            </div>
            
            <div id="violation-stats-container" class="stats-container">
                <h3>Violation Statistics</h3>
                <div id="violation-stats"></div>
            </div>
            
            <div id="heatmap-container" class="heatmap-container">
                <h3>Question Difficulty Heatmap</h3>
                <div id="question-heatmap"></div>
            </div>
        `;
    },
    
    /**
     * Render score distribution chart
     */
    renderScoreChart(distribution) {
        const container = document.getElementById('score-chart');
        if (!container) return;
        
        const maxCount = Math.max(...distribution.map(b => b.count), 1);
        
        container.innerHTML = `
            <div class="histogram">
                ${distribution.map(bucket => {
                    const height = (bucket.count / maxCount) * 200;
                    return `
                        <div class="histogram-bar">
                            <div class="bar" style="height: ${height}px" title="${bucket.count} students">
                                <span class="bar-label">${bucket.count}</span>
                            </div>
                            <div class="bar-caption">${bucket.min_score}-${bucket.max_score}%</div>
                        </div>
                    `;
                }).join('')}
            </div>
        `;
    },
    
    /**
     * Render violation statistics
     */
    renderViolationStats(stats) {
        const container = document.getElementById('violation-stats');
        if (!container) return;
        
        container.innerHTML = `
            <div class="violation-stats">
                <div class="stat-item">
                    <span class="stat-label">Total Violations:</span>
                    <span class="stat-value">${stats.total_violations}</span>
                </div>
                <div class="stat-item">
                    <span class="stat-label">Avg per Attempt:</span>
                    <span class="stat-value">${stats.avg_violations_per_attempt.toFixed(2)}</span>
                </div>
                <div class="stat-item">
                    <span class="stat-label">Focus Loss:</span>
                    <span class="stat-value">${stats.focus_loss_count}</span>
                </div>
                <div class="stat-item">
                    <span class="stat-label">Fullscreen Exit:</span>
                    <span class="stat-value">${stats.fullscreen_exit_count}</span>
                </div>
                <div class="stat-item">
                    <span class="stat-label">Copy/Paste:</span>
                    <span class="stat-value">${stats.copy_paste_count}</span>
                </div>
                <div class="stat-item">
                    <span class="stat-label">Multi-tab:</span>
                    <span class="stat-value">${stats.multi_tab_count}</span>
                </div>
            </div>
        `;
    },
    
    /**
     * Render question heatmap
     */
    renderHeatmap(data) {
        const container = document.getElementById('question-heatmap');
        if (!container) return;
        
        container.innerHTML = `
            <div class="heatmap-grid">
                ${data.questions.map(q => `
                    <div class="heatmap-cell" 
                         data-question-id="${this.escapeHtml(q.question_id)}"
                         style="background-color: ${this.escapeHtml(q.color)}"
                         title="Q${q.position + 1}: ${(q.success_rate * 100).toFixed(1)}% success, ${q.avg_time_ms}ms avg">
                        <div class="cell-label">Q${q.position + 1}</div>
                        <div class="cell-success">${(q.success_rate * 100).toFixed(0)}%</div>
                    </div>
                `).join('')}
            </div>
            <div class="heatmap-legend">
                <span>Easy</span>
                <div class="legend-gradient"></div>
                <span>Hard</span>
            </div>
        `;
        
        // Add event listeners for heatmap cells
        container.querySelectorAll('.heatmap-cell').forEach(cell => {
            cell.addEventListener('click', (e) => {
                const questionId = e.currentTarget.getAttribute('data-question-id');
                if (questionId) {
                    this.loadQuestionDetails(questionId);
                }
            });
        });
    },
    
    /**
     * Render question details modal
     */
    renderQuestionModal(data) {
        // Create modal if it doesn't exist
        let modal = document.getElementById('question-modal');
        if (!modal) {
            modal = document.createElement('div');
            modal.id = 'question-modal';
            modal.className = 'modal';
            document.body.appendChild(modal);
        }
        
        modal.innerHTML = `
            <div class="modal-content">
                <span class="modal-close" onclick="Analytics.closeModal()">&times;</span>
                <h2>Question Analytics</h2>
                
                <div class="question-stats-grid">
                    <div class="stat-card">
                        <h4>Total Attempts</h4>
                        <div class="stat-value">${data.total_attempts}</div>
                    </div>
                    <div class="stat-card">
                        <h4>Success Rate</h4>
                        <div class="stat-value">${(data.success_rate * 100).toFixed(1)}%</div>
                    </div>
                    <div class="stat-card">
                        <h4>Difficulty</h4>
                        <div class="stat-value">${(data.difficulty_score * 100).toFixed(1)}%</div>
                    </div>
                    <div class="stat-card">
                        <h4>Discrimination</h4>
                        <div class="stat-value">${data.discrimination_index.toFixed(3)}</div>
                    </div>
                </div>
                
                <div class="answer-breakdown">
                    <h3>Response Breakdown</h3>
                    <div class="response-stats">
                        <div class="response-item correct">
                            <span class="label">Correct:</span>
                            <span class="value">${data.correct_count}</span>
                        </div>
                        <div class="response-item incorrect">
                            <span class="label">Incorrect:</span>
                            <span class="value">${data.incorrect_count}</span>
                        </div>
                        <div class="response-item skipped">
                            <span class="label">Skipped:</span>
                            <span class="value">${data.skip_count}</span>
                        </div>
                    </div>
                </div>
                
                <div class="time-stats">
                    <h3>Response Time</h3>
                    <div class="time-metrics">
                        <div class="time-item">
                            <span class="label">Average:</span>
                            <span class="value">${this.formatTime(data.avg_response_time_ms)}</span>
                        </div>
                        <div class="time-item">
                            <span class="label">Median:</span>
                            <span class="value">${this.formatTime(data.median_response_time_ms)}</span>
                        </div>
                        <div class="time-item">
                            <span class="label">P95:</span>
                            <span class="value">${this.formatTime(data.p95_response_time_ms)}</span>
                        </div>
                        <div class="time-item">
                            <span class="label">P99:</span>
                            <span class="value">${this.formatTime(data.p99_response_time_ms)}</span>
                        </div>
                    </div>
                </div>
                
                <div class="choice-distribution">
                    <h3>Choice Distribution</h3>
                    ${this.renderChoiceChart(data.choice_distribution)}
                </div>
            </div>
        `;
        
        modal.style.display = 'block';
    },
    
    /**
     * Render choice distribution chart
     */
    renderChoiceChart(distribution) {
        const entries = Object.entries(distribution);
        if (entries.length === 0) {
            return '<p>No choice data available</p>';
        }
        
        const total = entries.reduce((sum, [_, count]) => sum + count, 0);
        const maxCount = Math.max(...entries.map(([_, count]) => count), 1);
        
        return `
            <div class="choice-chart">
                ${entries.map(([choiceId, count]) => {
                    const width = (count / maxCount) * 100;
                    const percent = total > 0 ? (count / total * 100).toFixed(1) : 0;
                    return `
                        <div class="choice-bar">
                            <div class="choice-label">${this.escapeHtml(choiceId.substring(0, 8))}...</div>
                            <div class="choice-bar-bg">
                                <div class="choice-bar-fill" style="width: ${width}%">
                                    <span class="choice-bar-text">${count} (${percent}%)</span>
                                </div>
                            </div>
                        </div>
                    `;
                }).join('')}
            </div>
        `;
    },
    
    /**
     * Close modal
     */
    closeModal() {
        const modal = document.getElementById('question-modal');
        if (modal) {
            modal.style.display = 'none';
        }
    },
    
    // ============================================================================
    // Utility Functions
    // ============================================================================
    
    /**
     * Get CSRF token from cookie or meta tag
     */
    getCsrfToken() {
        // Try cookie first
        const cookies = document.cookie.split(';');
        for (let cookie of cookies) {
            const [name, value] = cookie.trim().split('=');
            if (name === 'csrf_token') {
                return value;
            }
        }
        
        // Try meta tag
        const meta = document.querySelector('meta[name="csrf-token"]');
        if (meta) {
            return meta.getAttribute('content');
        }
        
        return '';
    },
    
    /**
     * Format duration in milliseconds to human-readable string
     */
    formatDuration(ms) {
        if (ms < 60000) {
            return `${Math.round(ms / 1000)}s`;
        }
        const minutes = Math.floor(ms / 60000);
        const seconds = Math.round((ms % 60000) / 1000);
        return `${minutes}m ${seconds}s`;
    },
    
    /**
     * Format time in milliseconds
     */
    formatTime(ms) {
        if (ms < 1000) {
            return `${ms}ms`;
        }
        if (ms < 60000) {
            return `${(ms / 1000).toFixed(1)}s`;
        }
        const minutes = Math.floor(ms / 60000);
        const seconds = Math.round((ms % 60000) / 1000);
        return `${minutes}m ${seconds}s`;
    },
    
    /**
     * Escape HTML to prevent XSS
     */
    escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    },
    
    /**
     * Show error message
     */
    showError(message) {
        console.error('[Analytics]', message);
        // If there's a toast/notification system, use it
        if (window.Toast && window.Toast.error) {
            window.Toast.error(message);
        } else {
            alert(message);
        }
    }
};

// Auto-initialize if DOM is ready
if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => Analytics.init());
} else {
    Analytics.init();
}

// Export for use in other scripts
if (typeof module !== 'undefined' && module.exports) {
    module.exports = Analytics;
}
