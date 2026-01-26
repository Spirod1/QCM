// Apple Interactions - Micro-interactions and Haptic Feedback
(function(window) {
  'use strict';

  /**
   * Apple-style micro-interactions
   */
  const AppleInteractions = {
    /**
     * Initialize all interactions on the page
     */
    init() {
      this.initHoverEffects();
      this.initRippleEffects();
      this.initTouchFeedback();
      this.initSmoothScrolling();
    },

    /**
     * Add hover scale effects
     */
    initHoverEffects() {
      document.querySelectorAll('.hover-scale, .card-interactive').forEach(el => {
        el.addEventListener('mouseenter', () => {
          el.style.transform = 'scale(1.02)';
        });
        el.addEventListener('mouseleave', () => {
          el.style.transform = 'scale(1)';
        });
      });
    },

    /**
     * Add ripple effect to buttons
     */
    initRippleEffects() {
      document.querySelectorAll('.btn, .ripple').forEach(button => {
        button.addEventListener('click', function(e) {
          const ripple = document.createElement('span');
          const rect = this.getBoundingClientRect();
          const size = Math.max(rect.width, rect.height);
          const x = e.clientX - rect.left - size / 2;
          const y = e.clientY - rect.top - size / 2;

          ripple.style.cssText = `
            position: absolute;
            width: ${size}px;
            height: ${size}px;
            top: ${y}px;
            left: ${x}px;
            background: rgba(255, 255, 255, 0.5);
            border-radius: 50%;
            pointer-events: none;
            animation: ripple-animation 0.6s ease-out;
          `;

          this.style.position = 'relative';
          this.style.overflow = 'hidden';
          this.appendChild(ripple);

          setTimeout(() => ripple.remove(), 600);
        });
      });

      // Add CSS animation if not exists
      if (!document.getElementById('ripple-animation-style')) {
        const style = document.createElement('style');
        style.id = 'ripple-animation-style';
        style.textContent = `
          @keyframes ripple-animation {
            from {
              transform: scale(0);
              opacity: 1;
            }
            to {
              transform: scale(4);
              opacity: 0;
            }
          }
        `;
        document.head.appendChild(style);
      }
    },

    /**
     * Add touch feedback for mobile
     */
    initTouchFeedback() {
      if ('ontouchstart' in window) {
        document.querySelectorAll('.btn, .card-interactive, .list-item-interactive').forEach(el => {
          el.addEventListener('touchstart', function() {
            this.style.transform = 'scale(0.98)';
          });
          el.addEventListener('touchend', function() {
            this.style.transform = 'scale(1)';
          });
        });
      }
    },

    /**
     * Initialize smooth scrolling
     */
    initSmoothScrolling() {
      document.querySelectorAll('a[href^="#"]').forEach(anchor => {
        anchor.addEventListener('click', function(e) {
          const href = this.getAttribute('href');
          if (href === '#') return;

          e.preventDefault();
          const target = document.querySelector(href);
          if (target) {
            target.scrollIntoView({
              behavior: 'smooth',
              block: 'start'
            });
          }
        });
      });
    },

    /**
     * Animate element entrance
     * @param {HTMLElement} element
     * @param {string} animation - 'fade-in', 'slide-in-bottom', 'scale-in', etc.
     */
    animateIn(element, animation = 'fade-in') {
      if (!element) return;
      
      element.classList.add(animation);
      element.addEventListener('animationend', () => {
        element.classList.remove(animation);
      }, { once: true });
    },

    /**
     * Animate element exit
     * @param {HTMLElement} element
     * @param {string} animation - 'fade-out', 'slide-out-bottom', 'scale-out', etc.
     * @param {Function} callback - Called after animation completes
     */
    animateOut(element, animation = 'fade-out', callback) {
      if (!element) return;
      
      element.classList.add(animation);
      element.addEventListener('animationend', () => {
        element.classList.remove(animation);
        if (callback) callback();
      }, { once: true });
    },

    /**
     * Show loading spinner
     * @param {HTMLElement} container
     * @returns {HTMLElement} spinner element
     */
    showSpinner(container) {
      const spinner = document.createElement('div');
      spinner.className = 'spinner';
      spinner.setAttribute('role', 'status');
      spinner.setAttribute('aria-label', 'Chargement');
      
      if (container) {
        container.appendChild(spinner);
      }
      
      return spinner;
    },

    /**
     * Hide and remove spinner
     * @param {HTMLElement} spinner
     */
    hideSpinner(spinner) {
      if (spinner && spinner.parentNode) {
        spinner.remove();
      }
    },

    /**
     * Add shake animation to element (for errors)
     * @param {HTMLElement} element
     */
    shake(element) {
      if (!element) return;
      
      element.classList.add('shake');
      element.addEventListener('animationend', () => {
        element.classList.remove('shake');
      }, { once: true });
    },

    /**
     * Add pulse animation to element
     * @param {HTMLElement} element
     * @param {number} duration - Duration in ms (0 = infinite)
     */
    pulse(element, duration = 0) {
      if (!element) return;
      
      element.classList.add('pulse');
      
      if (duration > 0) {
        setTimeout(() => {
          element.classList.remove('pulse');
        }, duration);
      }
    },

    /**
     * Success checkmark animation
     * @param {HTMLElement} container
     */
    showSuccessCheckmark(container) {
      if (!container) return;

      const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
      svg.setAttribute('class', 'success-checkmark');
      svg.setAttribute('viewBox', '0 0 52 52');
      
      svg.innerHTML = `
        <circle class="success-checkmark__circle" cx="26" cy="26" r="25" fill="none"/>
        <path class="success-checkmark__check" fill="none" d="M14.1 27.2l7.1 7.2 16.7-16.8"/>
      `;
      
      container.appendChild(svg);
      
      return svg;
    },

    /**
     * Haptic feedback (for supported devices)
     * @param {string} type - 'light', 'medium', 'heavy'
     */
    hapticFeedback(type = 'medium') {
      if (navigator.vibrate) {
        const patterns = {
          light: 10,
          medium: 20,
          heavy: 30
        };
        navigator.vibrate(patterns[type] || 20);
      }
    },

    /**
     * Observe elements for entrance animations
     * @param {string} selector - CSS selector for elements to observe
     * @param {string} animation - Animation class to add
     * @param {object} options - IntersectionObserver options
     */
    observeForAnimation(selector, animation = 'fade-in', options = {}) {
      const defaultOptions = {
        threshold: 0.1,
        rootMargin: '0px 0px -50px 0px',
        ...options
      };

      const observer = new IntersectionObserver((entries) => {
        entries.forEach(entry => {
          if (entry.isIntersecting) {
            entry.target.classList.add(animation);
            observer.unobserve(entry.target);
          }
        });
      }, defaultOptions);

      document.querySelectorAll(selector).forEach(el => {
        observer.observe(el);
      });
    },

    /**
     * Create and show toast notification
     * @param {string} message
     * @param {string} type - 'success', 'error', 'warning', 'info'
     * @param {number} duration - Duration in ms (0 = permanent)
     */
    showToast(message, type = 'info', duration = 5000) {
      const icons = {
        success: '✓',
        error: '⚠️',
        warning: '⚠️',
        info: 'ℹ️'
      };

      const toast = document.createElement('div');
      toast.className = `error-toast toast-${type} toast-enter`;
      toast.innerHTML = `
        <div class="error-toast-icon">${icons[type]}</div>
        <div class="error-toast-content">
          <div class="error-toast-title">${message}</div>
        </div>
        <button class="error-toast-close" aria-label="Fermer">×</button>
      `;

      document.body.appendChild(toast);

      // Close button
      toast.querySelector('.error-toast-close').addEventListener('click', () => {
        this.removeToast(toast);
      });

      // Auto-remove
      if (duration > 0) {
        setTimeout(() => {
          this.removeToast(toast);
        }, duration);
      }

      // Haptic feedback
      this.hapticFeedback('light');

      return toast;
    },

    /**
     * Remove toast with animation
     * @param {HTMLElement} toast
     */
    removeToast(toast) {
      if (!toast || !toast.parentNode) return;
      
      toast.classList.remove('toast-enter');
      toast.classList.add('toast-exit');
      
      setTimeout(() => {
        if (toast.parentNode) {
          toast.remove();
        }
      }, 300);
    },

    /**
     * Skeleton loading state
     * @param {HTMLElement} container
     * @param {number} lines - Number of skeleton lines
     */
    showSkeleton(container, lines = 3) {
      if (!container) return;

      container.innerHTML = '';
      container.classList.add('skeleton-container');

      for (let i = 0; i < lines; i++) {
        const line = document.createElement('div');
        line.className = 'skeleton skeleton-text';
        container.appendChild(line);
      }
    },

    /**
     * Create loading state overlay
     * @param {HTMLElement} container
     * @param {string} message
     */
    showLoadingOverlay(container, message = 'Chargement...') {
      if (!container) return;

      const overlay = document.createElement('div');
      overlay.className = 'loading-overlay';
      overlay.style.cssText = `
        position: absolute;
        top: 0;
        left: 0;
        right: 0;
        bottom: 0;
        background: rgba(255, 255, 255, 0.9);
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: var(--space-md);
        z-index: 100;
        border-radius: inherit;
      `;

      overlay.innerHTML = `
        <div class="spinner"></div>
        <div style="font-size: var(--font-body); color: var(--text-secondary);">${message}</div>
      `;

      container.style.position = 'relative';
      container.appendChild(overlay);

      return overlay;
    },

    /**
     * Hide loading overlay
     * @param {HTMLElement} overlay
     */
    hideLoadingOverlay(overlay) {
      if (overlay && overlay.parentNode) {
        this.animateOut(overlay, 'fade-out', () => overlay.remove());
      }
    }
  };

  // Auto-initialize when DOM is ready
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => AppleInteractions.init());
  } else {
    AppleInteractions.init();
  }

  // Export to global
  window.AppleInteractions = AppleInteractions;

})(window);
