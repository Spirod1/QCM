// QCM Exam Integrity System - Multi-layer Anti-Cheating
// Priority 5: 4-5 filters per question

(function() {
  "use strict";

  const ExamIntegrity = {
    attemptId: null,
    hmacKey: null,
    violations: [],
    warningCount: 0,
    maxWarnings: 3,
    alertEndpoint: '/api/alerts',
    
    // ═══════════════════════════════════════════════════════════
    // INITIALIZE
    // ═══════════════════════════════════════════════════════════
    init(attemptId, hmacKey) {
      this.attemptId = attemptId;
      this.hmacKey = hmacKey;
      this.violations = [];
      this.warningCount = 0;
      
      // Initialize all filters
      this.filters.pauseMonitor.init();
      this.mouseMonitor.init();
      
      // Start heartbeat
      this.startHeartbeat();
      
      console.log('[Integrity] Initialized with', attemptId);
    },
    
    // ═══════════════════════════════════════════════════════════
    // FILTERS MULTI-COUCHES (4-5 par question)
    // ═══════════════════════════════════════════════════════════
    
    filters: {
      // FILTRE 1: Pause Monitor - Becomes visible if debugger active
      pauseMonitor: {
        element: null,
        lastCheck: 0,
        interval: null,
        
        init() {
          // Create invisible overlay
          this.element = document.createElement('div');
          this.element.id = 'pm-' + crypto.randomUUID().slice(0,8);
          this.element.style.cssText = `
            position:fixed; top:0; left:0; width:100vw; height:100vh;
            background:red; z-index:999999; display:none;
            justify-content:center; align-items:center;
          `;
          this.element.innerHTML = `
            <div style="text-align:center;color:white;">
              <h1>⚠️ VIOLATION CRITIQUE</h1>
              <p>Debugger détecté - Examen annulé</p>
            </div>
          `;
          document.body.appendChild(this.element);
          
          // Continuous verification - gap > 150ms = pause/debugger
          this.lastCheck = performance.now();
          this.interval = setInterval(() => {
            const now = performance.now();
            const gap = now - this.lastCheck;
            if (gap > 150) {
              // PAUSE DETECTED
              this.trigger();
            }
            this.lastCheck = now;
          }, 30);
          
          // Observer if element is removed from DOM
          const observer = new MutationObserver(() => {
            if (!document.getElementById(this.element.id)) {
              ExamIntegrity.purgeAll('pause_monitor_removed');
            }
          });
          observer.observe(document.body, { childList: true, subtree: true });
        },
        
        trigger() {
          this.element.style.display = 'flex';
          ExamIntegrity.purgeAll('debugger_detected');
        }
      },
      
      // FILTRE 2: Interleaved text - Removing filter makes text disappear
      interleavedText: {
        wrap(text, questionId) {
          const chars = text.split('');
          let result = '';
          const prefix = 'itf-' + questionId.slice(0,8) + '-';
          
          for (let i = 0; i < chars.length; i++) {
            if (i % 3 === 0 && chars[i] !== ' ') {
              // Character IN the filter span - if removed, text incomplete
              result += `<span class="qf" data-f="${prefix}${i}">${chars[i]}</span>`;
            } else {
              result += chars[i];
            }
          }
          return result;
        },
        
        verify(questionId) {
          const prefix = 'itf-' + questionId.slice(0,8);
          return document.querySelectorAll(`[data-f^="${prefix}"]`).length > 0;
        }
      },
      
      // FILTRE 3: Anti-OCR - Zero-width characters disrupt captures
      antiOCR: {
        chars: ['\u200B', '\u200C', '\u200D', '\uFEFF', '\u2060', '\u00AD'],
        
        inject(text) {
          let result = '';
          for (let i = 0; i < text.length; i++) {
            result += text[i];
            // Insert random invisible character
            if (Math.random() > 0.5 && text[i] !== ' ') {
              result += this.chars[Math.floor(Math.random() * this.chars.length)];
            }
          }
          return result;
        }
      },
      
      // FILTRE 4: Invisible CSS watermark
      invisibleWatermark: {
        apply(container, attemptId) {
          const wm = document.createElement('div');
          wm.className = 'wm-' + attemptId.slice(0,8);
          wm.style.cssText = `
            position:absolute; top:0; left:0; right:0; bottom:0;
            pointer-events:none; z-index:1;
            background: repeating-linear-gradient(
              45deg,
              rgba(255,255,255,0.002) 0px,
              rgba(255,255,255,0.002) 1px,
              transparent 1px,
              transparent 8px
            );
          `;
          // Encode attempt_id (detectable on screenshot)
          wm.dataset.sig = btoa(attemptId + ':' + Date.now());
          container.style.position = 'relative';
          container.appendChild(wm);
        }
      },
      
      // FILTRE 5: Random position in DOM
      randomPosition: {
        insert(element, container) {
          const positions = ['prepend', 'append'];
          const pos = positions[Math.floor(Math.random() * positions.length)];
          container[pos](element);
        }
      }
    },
    
    // ═══════════════════════════════════════════════════════════
    // APPLY ALL FILTERS TO A QUESTION
    // ═══════════════════════════════════════════════════════════
    
    applyFiltersToQuestion(questionElement, questionId, questionText) {
      // 1. Interleaved text with filters
      const processedText = this.filters.interleavedText.wrap(questionText, questionId);
      
      // 2. Anti-OCR
      const antiOcrText = this.filters.antiOCR.inject(processedText);
      
      // 3. Inject into element
      questionElement.innerHTML = antiOcrText;
      
      // 4. Invisible watermark
      this.filters.invisibleWatermark.apply(questionElement, this.attemptId);
      
      // 5. Random position of protection elements
      const protectionDiv = document.createElement('div');
      protectionDiv.className = 'qp-' + questionId.slice(0,8);
      protectionDiv.style.cssText = 'position:absolute;width:1px;height:1px;overflow:hidden;';
      this.filters.randomPosition.insert(protectionDiv, questionElement);
    },
    
    // ═══════════════════════════════════════════════════════════
    // SUSPICIOUS MOUSE DETECTION
    // ═══════════════════════════════════════════════════════════
    
    mouseMonitor: {
      alerts: [],
      threshold: 50, // Pixels from edge
      
      init() {
        document.addEventListener('mousemove', (e) => {
          // Suspicious zones: edges (DevTools)
          const nearLeft = e.clientX < this.threshold;
          const nearRight = e.clientX > window.innerWidth - this.threshold;
          const nearTop = e.clientY < this.threshold;
          
          if (nearLeft || nearRight || nearTop) {
            this.record(e.clientX, e.clientY);
          }
        });
      },
      
      record(x, y) {
        this.alerts.push({ x, y, ts: Date.now() });
        
        // If too many recent alerts → notify admin
        const recent = this.alerts.filter(a => Date.now() - a.ts < 5000);
        if (recent.length >= 10) {
          ExamIntegrity.notifyAdmin('suspicious_mouse', { count: recent.length });
          this.alerts = [];
        }
      }
    },
    
    // ═══════════════════════════════════════════════════════════
    // VIOLATION HANDLING
    // ═══════════════════════════════════════════════════════════
    
    notifyAdmin(type, data) {
      if (!this.attemptId) return;
      
      fetch(this.alertEndpoint, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          attempt_id: this.attemptId,
          alert_type: type,
          data: data || {}
        })
      }).catch(err => console.error('[Integrity] Alert failed:', err));
    },
    
    purgeAll(reason) {
      console.error('[Integrity] PURGE ALL:', reason);
      this.notifyAdmin(reason, { timestamp: Date.now() });
      
      // Clear all exam data
      document.body.innerHTML = `
        <div style="text-align:center;padding:50px;font-family:sans-serif;">
          <h1 style="color:red;">⚠️ EXAMEN TERMINÉ</h1>
          <p>Violation de sécurité détectée</p>
          <p style="color:#666;">Code: ${reason}</p>
        </div>
      `;
    },
    
    // ═══════════════════════════════════════════════════════════
    // HEARTBEAT
    // ═══════════════════════════════════════════════════════════
    
    startHeartbeat() {
      setInterval(() => {
        if (this.attemptId) {
          this.sendHeartbeat();
        }
      }, 15000); // Every 15 seconds
    },
    
    sendHeartbeat() {
      // Placeholder - integrate with existing heartbeat system
      // This would normally send violations count, etc.
    }
  };

  // Export to global scope
  window.ExamIntegrity = ExamIntegrity;

})();
