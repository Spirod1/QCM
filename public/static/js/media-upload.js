// Media Upload with Drag & Drop
(function(window) {
  'use strict';

  // Supported formats and size limits
  const FORMATS = {
    image: {
      extensions: ['jpg', 'jpeg', 'png', 'gif', 'webp'],
      mimeTypes: ['image/jpeg', 'image/png', 'image/gif', 'image/webp'],
      maxSize: 10 * 1024 * 1024 // 10MB
    },
    video: {
      extensions: ['mp4', 'webm'],
      mimeTypes: ['video/mp4', 'video/webm'],
      maxSize: 100 * 1024 * 1024 // 100MB
    },
    audio: {
      extensions: ['mp3', 'wav', 'ogg'],
      mimeTypes: ['audio/mpeg', 'audio/mp3', 'audio/wav', 'audio/ogg'],
      maxSize: 20 * 1024 * 1024 // 20MB
    }
  };

  /**
   * Validate file format and size
   * @param {File} file
   * @returns {object} { valid: boolean, error: string|null, type: string|null }
   */
  function validateFile(file) {
    let fileType = null;
    let maxSize = 0;
    
    // Determine file type
    for (const [type, config] of Object.entries(FORMATS)) {
      if (config.mimeTypes.some(mime => file.type.startsWith(mime.split('/')[0]))) {
        fileType = type;
        maxSize = config.maxSize;
        break;
      }
    }
    
    if (!fileType) {
      return {
        valid: false,
        error: 'MEDIA_001',
        type: null
      };
    }
    
    // Check size
    if (file.size > maxSize) {
      return {
        valid: false,
        error: 'MEDIA_002',
        type: fileType
      };
    }
    
    return {
      valid: true,
      error: null,
      type: fileType
    };
  }

  /**
   * Create media upload zone
   * @param {HTMLElement} container - Container element
   * @param {object} options - Configuration options
   * @returns {object} Upload zone API
   */
  function createUploadZone(container, options = {}) {
    const {
      onFileSelect = null,
      onUploadProgress = null,
      onUploadComplete = null,
      onError = null,
      allowedTypes = ['image', 'video', 'audio']
    } = options;

    // Create upload zone HTML
    container.innerHTML = `
      <div class="media-upload-zone">
        <div class="media-upload-icon">📎</div>
        <div class="media-upload-text">Glissez un fichier ici</div>
        <div class="media-upload-hint">ou cliquez pour parcourir</div>
        <div class="media-upload-hint">JPG, PNG, GIF, WebP, MP4, WebM, MP3, WAV, OGG</div>
      </div>
      <div class="media-preview hidden"></div>
      <div class="upload-progress hidden">
        <div class="progress-bar">
          <div class="progress-fill" style="width: 0%"></div>
        </div>
      </div>
    `;

    const uploadZone = container.querySelector('.media-upload-zone');
    const previewDiv = container.querySelector('.media-preview');
    const progressDiv = container.querySelector('.upload-progress');
    const progressFill = container.querySelector('.progress-fill');

    // File input (hidden)
    const fileInput = document.createElement('input');
    fileInput.type = 'file';
    fileInput.style.display = 'none';
    fileInput.accept = Object.values(FORMATS)
      .flatMap(f => f.mimeTypes)
      .join(',');
    container.appendChild(fileInput);

    // Prevent default drag behaviors
    ['dragenter', 'dragover', 'dragleave', 'drop'].forEach(eventName => {
      uploadZone.addEventListener(eventName, (e) => {
        e.preventDefault();
        e.stopPropagation();
      });
    });

    // Highlight drop zone when dragging over
    ['dragenter', 'dragover'].forEach(eventName => {
      uploadZone.addEventListener(eventName, () => {
        uploadZone.classList.add('dragging');
      });
    });

    ['dragleave', 'drop'].forEach(eventName => {
      uploadZone.addEventListener(eventName, () => {
        uploadZone.classList.remove('dragging');
      });
    });

    // Handle dropped files
    uploadZone.addEventListener('drop', (e) => {
      const files = e.dataTransfer.files;
      if (files.length > 0) {
        handleFile(files[0]);
      }
    });

    // Handle click to browse
    uploadZone.addEventListener('click', () => {
      fileInput.click();
    });

    fileInput.addEventListener('change', (e) => {
      if (e.target.files.length > 0) {
        handleFile(e.target.files[0]);
      }
    });

    /**
     * Handle file selection
     */
    function handleFile(file) {
      // Validate file
      const validation = validateFile(file);
      
      if (!validation.valid) {
        if (onError) {
          onError(validation.error);
        } else if (window.ErrorHandler) {
          window.ErrorHandler.show(validation.error);
        }
        return;
      }

      // Show preview
      showPreview(file, validation.type);

      // Callback
      if (onFileSelect) {
        onFileSelect(file, validation.type);
      }
    }

    /**
     * Show file preview
     */
    function showPreview(file, type) {
      previewDiv.classList.remove('hidden');
      previewDiv.innerHTML = '';

      if (type === 'image') {
        const img = document.createElement('img');
        img.src = URL.createObjectURL(file);
        img.onload = () => URL.revokeObjectURL(img.src);
        previewDiv.appendChild(img);
      } else if (type === 'video') {
        const video = document.createElement('video');
        video.src = URL.createObjectURL(file);
        video.controls = true;
        video.onload = () => URL.revokeObjectURL(video.src);
        previewDiv.appendChild(video);
      } else if (type === 'audio') {
        const audio = document.createElement('audio');
        audio.src = URL.createObjectURL(file);
        audio.controls = true;
        audio.onload = () => URL.revokeObjectURL(audio.src);
        previewDiv.appendChild(audio);
      }
    }

    /**
     * Upload file to server
     */
    async function uploadFile(file, endpoint = '/media/upload') {
      progressDiv.classList.remove('hidden');
      progressFill.style.width = '0%';

      const formData = new FormData();
      formData.append('file', file);

      try {
        const xhr = new XMLHttpRequest();

        // Progress tracking
        xhr.upload.addEventListener('progress', (e) => {
          if (e.lengthComputable) {
            const percentComplete = (e.loaded / e.total) * 100;
            progressFill.style.width = percentComplete + '%';
            if (onUploadProgress) {
              onUploadProgress(percentComplete);
            }
          }
        });

        // Complete
        xhr.addEventListener('load', () => {
          if (xhr.status >= 200 && xhr.status < 300) {
            const response = JSON.parse(xhr.responseText);
            progressDiv.classList.add('hidden');
            if (window.Toast) {
              window.Toast.success('Fichier uploadé avec succès');
            }
            if (onUploadComplete) {
              onUploadComplete(response);
            }
          } else {
            throw new Error('Upload failed');
          }
        });

        // Error
        xhr.addEventListener('error', () => {
          progressDiv.classList.add('hidden');
          if (onError) {
            onError('MEDIA_003');
          } else if (window.ErrorHandler) {
            window.ErrorHandler.show('MEDIA_003');
          }
        });

        xhr.open('POST', endpoint);
        xhr.send(formData);

      } catch (error) {
        console.error('Upload error:', error);
        progressDiv.classList.add('hidden');
        if (onError) {
          onError('MEDIA_003');
        } else if (window.ErrorHandler) {
          window.ErrorHandler.show('MEDIA_003');
        }
      }
    }

    /**
     * Reset the upload zone
     */
    function reset() {
      previewDiv.classList.add('hidden');
      previewDiv.innerHTML = '';
      progressDiv.classList.add('hidden');
      progressFill.style.width = '0%';
      fileInput.value = '';
    }

    return {
      uploadFile,
      reset
    };
  }

  // Export to global object
  window.MediaUpload = {
    createUploadZone,
    validateFile,
    FORMATS
  };

})(window);
