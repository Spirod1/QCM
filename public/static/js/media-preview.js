// Media Preview - Display and manage media previews
(function(window) {
  'use strict';

  /**
   * Media Preview Component
   */
  const MediaPreview = {
    /**
     * Render media preview
     * @param {object} media - Media object {id, type, url, filename}
     * @param {object} options - Options {showActions, onView, onRemove, onPlay}
     * @returns {HTMLElement} Preview container
     */
    render(media, options = {}) {
      const {
        showActions = true,
        onView = null,
        onRemove = null,
        onPlay = null
      } = options;

      const container = document.createElement('div');
      container.className = 'media-preview-item';
      container.dataset.mediaId = media.id;
      container.dataset.mediaType = media.type;

      // Render based on type
      switch (media.type) {
        case 'image':
          this.renderImage(container, media);
          break;
        case 'video':
          this.renderVideo(container, media);
          break;
        case 'audio':
          this.renderAudio(container, media);
          break;
        default:
          this.renderFile(container, media);
      }

      // Add overlay with actions
      if (showActions) {
        const overlay = this.createOverlay(media, {onView, onRemove, onPlay});
        container.appendChild(overlay);
      }

      return container;
    },

    /**
     * Render image preview
     */
    renderImage(container, media) {
      const img = document.createElement('img');
      img.src = media.url;
      img.alt = media.filename || 'Image';
      img.loading = 'lazy';
      img.style.cssText = 'max-width: 100%; display: block; border-radius: var(--radius-md);';
      
      // Error handling
      img.onerror = () => {
        img.src = 'data:image/svg+xml,%3Csvg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200"%3E%3Ctext x="50%25" y="50%25" text-anchor="middle" dy=".3em" fill="%23999"%3E❌ Erreur%3C/text%3E%3C/svg%3E';
      };
      
      container.appendChild(img);
    },

    /**
     * Render video preview
     */
    renderVideo(container, media) {
      const video = document.createElement('video');
      video.src = media.url;
      video.preload = 'metadata';
      video.style.cssText = 'max-width: 100%; display: block; border-radius: var(--radius-md);';
      
      // Add poster if available
      if (media.poster) {
        video.poster = media.poster;
      }
      
      container.appendChild(video);
      
      // Add badge
      const badge = document.createElement('div');
      badge.className = 'media-badge';
      badge.textContent = '🎬 Vidéo';
      container.appendChild(badge);
    },

    /**
     * Render audio preview
     */
    renderAudio(container, media) {
      const audioPreview = document.createElement('div');
      audioPreview.className = 'audio-preview';
      
      audioPreview.innerHTML = `
        <span class="audio-icon">🔊</span>
        <span class="audio-name">${this.truncateFilename(media.filename, 30)}</span>
        <audio src="${media.url}" preload="metadata"></audio>
      `;
      
      container.appendChild(audioPreview);
    },

    /**
     * Render generic file preview
     */
    renderFile(container, media) {
      const filePreview = document.createElement('div');
      filePreview.className = 'file-preview';
      filePreview.style.cssText = 'padding: var(--space-lg); text-align: center;';
      
      filePreview.innerHTML = `
        <div style="font-size: 48px; margin-bottom: var(--space-md);">📄</div>
        <div style="font-size: var(--font-subhead); color: var(--text-secondary);">${this.truncateFilename(media.filename, 30)}</div>
      `;
      
      container.appendChild(filePreview);
    },

    /**
     * Create overlay with actions
     */
    createOverlay(media, callbacks) {
      const overlay = document.createElement('div');
      overlay.className = 'media-overlay';
      
      const actions = [];
      
      // View action
      if (callbacks.onView) {
        actions.push(this.createActionButton('👁️', 'Voir', () => callbacks.onView(media)));
      }
      
      // Play action (for video/audio)
      if ((media.type === 'video' || media.type === 'audio') && callbacks.onPlay) {
        actions.push(this.createActionButton('▶️', 'Lire', () => callbacks.onPlay(media)));
      }
      
      // Remove action
      if (callbacks.onRemove) {
        actions.push(this.createActionButton('🗑️', 'Supprimer', () => {
          if (confirm('Supprimer ce média ?')) {
            callbacks.onRemove(media);
          }
        }));
      }
      
      actions.forEach(btn => overlay.appendChild(btn));
      
      return overlay;
    },

    /**
     * Create action button
     */
    createActionButton(icon, title, onClick) {
      const btn = document.createElement('button');
      btn.className = 'btn-icon';
      btn.title = title;
      btn.textContent = icon;
      btn.onclick = (e) => {
        e.stopPropagation();
        onClick();
      };
      return btn;
    },

    /**
     * Render media grid
     * @param {HTMLElement} container
     * @param {Array} mediaList
     * @param {object} options
     */
    renderGrid(container, mediaList, options = {}) {
      if (!container) return;
      
      container.innerHTML = '';
      container.className = 'media-grid';
      
      if (!mediaList || mediaList.length === 0) {
        container.innerHTML = `
          <div class="media-library-empty">
            <div class="media-library-empty-icon">📁</div>
            <div class="media-library-empty-text">Aucun média</div>
          </div>
        `;
        return;
      }
      
      mediaList.forEach(media => {
        const preview = this.render(media, options);
        container.appendChild(preview);
      });
    },

    /**
     * Create media modal viewer
     * @param {object} media
     */
    showModal(media) {
      const modal = document.createElement('div');
      modal.className = 'modal-overlay';
      modal.onclick = (e) => {
        if (e.target === modal) {
          this.closeModal(modal);
        }
      };
      
      const modalContent = document.createElement('div');
      modalContent.className = 'modal';
      modalContent.style.cssText = 'max-width: 1000px;';
      
      // Header
      const header = document.createElement('div');
      header.className = 'modal-header';
      header.innerHTML = `
        <h3 class="modal-title">${media.filename || 'Média'}</h3>
        <button class="modal-close" onclick="this.closest('.modal-overlay').remove()">×</button>
      `;
      modalContent.appendChild(header);
      
      // Body
      const body = document.createElement('div');
      body.className = 'modal-body';
      body.style.cssText = 'text-align: center;';
      
      if (media.type === 'image') {
        body.innerHTML = `<img src="${media.url}" style="max-width: 100%; max-height: 70vh; border-radius: var(--radius-md);" alt="${media.filename}">`;
      } else if (media.type === 'video') {
        body.innerHTML = `<video src="${media.url}" controls style="max-width: 100%; max-height: 70vh; border-radius: var(--radius-md);"></video>`;
      } else if (media.type === 'audio') {
        body.innerHTML = `
          <div style="font-size: 64px; margin-bottom: var(--space-lg);">🔊</div>
          <audio src="${media.url}" controls style="width: 100%;"></audio>
        `;
      }
      
      modalContent.appendChild(body);
      
      // Footer
      const footer = document.createElement('div');
      footer.className = 'modal-footer';
      
      if (media.size) {
        const sizeText = this.formatFileSize(media.size);
        footer.innerHTML = `
          <span style="color: var(--text-tertiary); font-size: var(--font-footnote);">
            ${media.type} • ${sizeText}
          </span>
          <button class="btn btn-primary" onclick="this.closest('.modal-overlay').remove()">Fermer</button>
        `;
      } else {
        footer.innerHTML = `
          <button class="btn btn-primary" onclick="this.closest('.modal-overlay').remove()">Fermer</button>
        `;
      }
      
      modalContent.appendChild(footer);
      modal.appendChild(modalContent);
      document.body.appendChild(modal);
      
      // Animate in
      if (window.AppleInteractions) {
        window.AppleInteractions.animateIn(modal, 'fade-in');
        window.AppleInteractions.animateIn(modalContent, 'scale-in');
      }
      
      return modal;
    },

    /**
     * Close modal
     */
    closeModal(modal) {
      if (window.AppleInteractions) {
        window.AppleInteractions.animateOut(modal, 'fade-out', () => {
          if (modal.parentNode) modal.remove();
        });
      } else {
        modal.remove();
      }
    },

    /**
     * Play media (video/audio)
     * @param {object} media
     */
    playMedia(media) {
      if (media.type === 'video' || media.type === 'audio') {
        // Use media player if available
        if (window.MediaPlayer) {
          window.MediaPlayer.play(media);
        } else {
          // Fallback: show in modal
          this.showModal(media);
        }
      }
    },

    /**
     * Format file size
     * @param {number} bytes
     * @returns {string}
     */
    formatFileSize(bytes) {
      if (bytes === 0) return '0 B';
      const k = 1024;
      const sizes = ['B', 'KB', 'MB', 'GB'];
      const i = Math.floor(Math.log(bytes) / Math.log(k));
      return Math.round((bytes / Math.pow(k, i)) * 100) / 100 + ' ' + sizes[i];
    },

    /**
     * Truncate filename
     * @param {string} filename
     * @param {number} maxLength
     * @returns {string}
     */
    truncateFilename(filename, maxLength = 30) {
      if (!filename || filename.length <= maxLength) return filename;
      
      const extension = filename.split('.').pop();
      const name = filename.substring(0, filename.length - extension.length - 1);
      const truncated = name.substring(0, maxLength - extension.length - 4) + '...';
      
      return truncated + '.' + extension;
    },

    /**
     * Get media icon
     * @param {string} type
     * @returns {string}
     */
    getIcon(type) {
      const icons = {
        image: '📷',
        video: '🎬',
        audio: '🔊',
        file: '📄'
      };
      return icons[type] || icons.file;
    },

    /**
     * Create thumbnail from video
     * @param {string} videoUrl
     * @param {number} time - Time in seconds
     * @returns {Promise<string>} Data URL of thumbnail
     */
    async createVideoThumbnail(videoUrl, time = 1) {
      return new Promise((resolve, reject) => {
        const video = document.createElement('video');
        video.src = videoUrl;
        video.crossOrigin = 'anonymous';
        
        video.addEventListener('loadeddata', () => {
          video.currentTime = Math.min(time, video.duration);
        });
        
        video.addEventListener('seeked', () => {
          const canvas = document.createElement('canvas');
          canvas.width = video.videoWidth;
          canvas.height = video.videoHeight;
          
          const ctx = canvas.getContext('2d');
          ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
          
          resolve(canvas.toDataURL('image/jpeg', 0.8));
        });
        
        video.addEventListener('error', reject);
      });
    }
  };

  // Export to global
  window.MediaPreview = MediaPreview;

})(window);
