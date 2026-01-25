// Form Validation - Client-side validation with Apple-style feedback
(function(window) {
  'use strict';

  /**
   * Form Validation
   */
  const FormValidation = {
    /**
     * Validate form
     * @param {HTMLFormElement} form
     * @returns {boolean} true if valid
     */
    validate(form) {
      if (!form) return false;

      let isValid = true;
      const fields = form.querySelectorAll('[data-validate]');

      fields.forEach(field => {
        if (!this.validateField(field)) {
          isValid = false;
        }
      });

      return isValid;
    },

    /**
     * Validate single field
     * @param {HTMLElement} field
     * @returns {boolean} true if valid
     */
    validateField(field) {
      const rules = field.dataset.validate.split('|');
      const value = field.value.trim();

      // Clear previous errors
      this.clearFieldError(field);

      for (const rule of rules) {
        const [ruleName, ...params] = rule.split(':');
        const param = params.join(':');

        const result = this.validateRule(value, ruleName, param);
        
        if (!result.valid) {
          this.showFieldError(field, result.message);
          return false;
        }
      }

      this.showFieldSuccess(field);
      return true;
    },

    /**
     * Validate rule
     * @param {string} value
     * @param {string} ruleName
     * @param {string} param
     * @returns {object} {valid: boolean, message: string}
     */
    validateRule(value, ruleName, param) {
      const rules = {
        required: () => {
          return value.length > 0 
            ? { valid: true }
            : { valid: false, message: 'Ce champ est requis' };
        },

        email: () => {
          const emailRegex = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
          return emailRegex.test(value)
            ? { valid: true }
            : { valid: false, message: 'Email invalide' };
        },

        min: (minValue) => {
          return value.length >= parseInt(minValue)
            ? { valid: true }
            : { valid: false, message: `Minimum ${minValue} caractères` };
        },

        max: (maxValue) => {
          return value.length <= parseInt(maxValue)
            ? { valid: true }
            : { valid: false, message: `Maximum ${maxValue} caractères` };
        },

        minValue: (minValue) => {
          return parseFloat(value) >= parseFloat(minValue)
            ? { valid: true }
            : { valid: false, message: `Valeur minimale: ${minValue}` };
        },

        maxValue: (maxValue) => {
          return parseFloat(value) <= parseFloat(maxValue)
            ? { valid: true }
            : { valid: false, message: `Valeur maximale: ${maxValue}` };
        },

        numeric: () => {
          return !isNaN(value)
            ? { valid: true }
            : { valid: false, message: 'Doit être un nombre' };
        },

        alpha: () => {
          return /^[a-zA-ZÀ-ÿ\s]+$/.test(value)
            ? { valid: true }
            : { valid: false, message: 'Lettres uniquement' };
        },

        alphanumeric: () => {
          return /^[a-zA-Z0-9À-ÿ\s]+$/.test(value)
            ? { valid: true }
            : { valid: false, message: 'Lettres et chiffres uniquement' };
        },

        url: () => {
          try {
            new URL(value);
            return { valid: true };
          } catch {
            return { valid: false, message: 'URL invalide' };
          }
        },

        phone: () => {
          const phoneRegex = /^[0-9\s\-\+\(\)]{10,}$/;
          return phoneRegex.test(value)
            ? { valid: true }
            : { valid: false, message: 'Numéro de téléphone invalide' };
        },

        password: () => {
          // At least 8 chars, 1 uppercase, 1 lowercase, 1 number
          const hasLength = value.length >= 8;
          const hasUpper = /[A-Z]/.test(value);
          const hasLower = /[a-z]/.test(value);
          const hasNumber = /[0-9]/.test(value);

          if (!hasLength) {
            return { valid: false, message: 'Au moins 8 caractères requis' };
          }
          if (!hasUpper) {
            return { valid: false, message: 'Au moins une majuscule requise' };
          }
          if (!hasLower) {
            return { valid: false, message: 'Au moins une minuscule requise' };
          }
          if (!hasNumber) {
            return { valid: false, message: 'Au moins un chiffre requis' };
          }

          return { valid: true };
        },

        match: (matchFieldId) => {
          const matchField = document.getElementById(matchFieldId);
          if (!matchField) {
            return { valid: true };
          }

          return value === matchField.value.trim()
            ? { valid: true }
            : { valid: false, message: 'Les champs ne correspondent pas' };
        }
      };

      const ruleFunc = rules[ruleName];
      if (!ruleFunc) {
        console.warn(`Unknown validation rule: ${ruleName}`);
        return { valid: true };
      }

      return ruleFunc(param);
    },

    /**
     * Show field error
     * @param {HTMLElement} field
     * @param {string} message
     */
    showFieldError(field, message) {
      field.classList.add('field-error');
      field.style.borderColor = 'var(--apple-red)';

      // Create or update error message
      let errorEl = field.parentNode.querySelector('.error-inline');
      
      if (!errorEl) {
        errorEl = document.createElement('div');
        errorEl.className = 'error-inline';
        field.parentNode.appendChild(errorEl);
      }

      errorEl.innerHTML = `
        <span class="error-inline-icon">⚠️</span>
        <span class="error-inline-text">${message}</span>
      `;

      // Shake animation
      if (window.AppleInteractions) {
        window.AppleInteractions.shake(field);
        window.AppleInteractions.hapticFeedback('heavy');
      }
    },

    /**
     * Show field success
     * @param {HTMLElement} field
     */
    showFieldSuccess(field) {
      field.classList.remove('field-error');
      field.classList.add('field-success');
      field.style.borderColor = 'var(--apple-green)';

      // Remove error message
      const errorEl = field.parentNode.querySelector('.error-inline');
      if (errorEl) {
        errorEl.remove();
      }
    },

    /**
     * Clear field error
     * @param {HTMLElement} field
     */
    clearFieldError(field) {
      field.classList.remove('field-error', 'field-success');
      field.style.borderColor = '';

      const errorEl = field.parentNode.querySelector('.error-inline');
      if (errorEl) {
        errorEl.remove();
      }
    },

    /**
     * Initialize live validation on form
     * @param {HTMLFormElement} form
     */
    initLiveValidation(form) {
      if (!form) return;

      const fields = form.querySelectorAll('[data-validate]');

      fields.forEach(field => {
        // Validate on blur
        field.addEventListener('blur', () => {
          this.validateField(field);
        });

        // Clear error on input
        field.addEventListener('input', () => {
          if (field.classList.contains('field-error')) {
            this.clearFieldError(field);
          }
        });
      });

      // Validate on submit
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        
        if (this.validate(form)) {
          // Form is valid, can submit
          if (form.dataset.onValidSubmit) {
            const handler = window[form.dataset.onValidSubmit];
            if (typeof handler === 'function') {
              handler(form);
            }
          } else {
            form.submit();
          }
        } else {
          // Scroll to first error
          const firstError = form.querySelector('.field-error');
          if (firstError) {
            firstError.scrollIntoView({ behavior: 'smooth', block: 'center' });
            firstError.focus();
          }

          if (window.AppleInteractions) {
            window.AppleInteractions.showToast(
              'Veuillez corriger les erreurs dans le formulaire',
              'error',
              4000
            );
          }
        }
      });
    },

    /**
     * Get form data as object
     * @param {HTMLFormElement} form
     * @returns {object}
     */
    getFormData(form) {
      const formData = new FormData(form);
      const data = {};

      for (const [key, value] of formData.entries()) {
        // Handle multiple values (checkboxes, multi-select)
        if (data[key]) {
          if (Array.isArray(data[key])) {
            data[key].push(value);
          } else {
            data[key] = [data[key], value];
          }
        } else {
          data[key] = value;
        }
      }

      return data;
    },

    /**
     * Reset form and clear errors
     * @param {HTMLFormElement} form
     */
    resetForm(form) {
      if (!form) return;

      form.reset();
      
      form.querySelectorAll('.field-error, .field-success').forEach(field => {
        this.clearFieldError(field);
      });
    },

    /**
     * Set field value and validate
     * @param {string} fieldId
     * @param {string} value
     */
    setFieldValue(fieldId, value) {
      const field = document.getElementById(fieldId);
      if (field) {
        field.value = value;
        if (field.dataset.validate) {
          this.validateField(field);
        }
      }
    },

    /**
     * Disable form
     * @param {HTMLFormElement} form
     */
    disableForm(form) {
      if (!form) return;

      form.querySelectorAll('input, select, textarea, button').forEach(el => {
        el.disabled = true;
      });
    },

    /**
     * Enable form
     * @param {HTMLFormElement} form
     */
    enableForm(form) {
      if (!form) return;

      form.querySelectorAll('input, select, textarea, button').forEach(el => {
        el.disabled = false;
      });
    }
  };

  // Export to global
  window.FormValidation = FormValidation;

})(window);
