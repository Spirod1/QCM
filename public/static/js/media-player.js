// Media Players (Audio & Video)
(function(window) {
  'use strict';

  /**
   * Format time in MM:SS
   */
  function formatTime(seconds) {
    if (!isFinite(seconds)) return '00:00';
    const mins = Math.floor(seconds / 60);
    const secs = Math.floor(seconds % 60);
    return `${mins.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`;
  }

  /**
   * Create audio player
   * @param {HTMLElement} container - Container element
   * @param {string} src - Audio source URL
   * @param {object} options - Configuration options
   */
  function createAudioPlayer(container, src, options = {}) {
    const { autoplay = false, loop = false } = options;

    container.innerHTML = `
      <div class="audio-player">
        <audio style="display: none;">
          <source src="${src}" type="audio/mpeg">
          Votre navigateur ne supporte pas l'audio HTML5.
        </audio>
        <div class="player-controls">
          <button class="player-button play-pause" aria-label="Lecture">▶</button>
          <div class="player-progress">
            <div class="player-progress-fill"></div>
          </div>
          <div class="player-time">00:00 / 00:00</div>
        </div>
      </div>
    `;

    const audio = container.querySelector('audio');
    const playPauseBtn = container.querySelector('.play-pause');
    const progressBar = container.querySelector('.player-progress');
    const progressFill = container.querySelector('.player-progress-fill');
    const timeDisplay = container.querySelector('.player-time');

    audio.loop = loop;

    // Play/Pause
    playPauseBtn.addEventListener('click', () => {
      if (audio.paused) {
        audio.play();
        playPauseBtn.textContent = '⏸';
        playPauseBtn.setAttribute('aria-label', 'Pause');
      } else {
        audio.pause();
        playPauseBtn.textContent = '▶';
        playPauseBtn.setAttribute('aria-label', 'Lecture');
      }
    });

    // Update progress
    audio.addEventListener('timeupdate', () => {
      const progress = (audio.currentTime / audio.duration) * 100;
      progressFill.style.width = progress + '%';
      timeDisplay.textContent = `${formatTime(audio.currentTime)} / ${formatTime(audio.duration)}`;
    });

    // Seek
    progressBar.addEventListener('click', (e) => {
      const rect = progressBar.getBoundingClientRect();
      const percent = (e.clientX - rect.left) / rect.width;
      audio.currentTime = percent * audio.duration;
    });

    // Auto-reset when ended
    audio.addEventListener('ended', () => {
      if (!loop) {
        playPauseBtn.textContent = '▶';
        playPauseBtn.setAttribute('aria-label', 'Lecture');
        progressFill.style.width = '0%';
      }
    });

    if (autoplay) {
      audio.play();
      playPauseBtn.textContent = '⏸';
      playPauseBtn.setAttribute('aria-label', 'Pause');
    }

    return {
      play: () => audio.play(),
      pause: () => audio.pause(),
      stop: () => {
        audio.pause();
        audio.currentTime = 0;
      },
      setVolume: (vol) => {
        audio.volume = Math.max(0, Math.min(1, vol));
      }
    };
  }

  /**
   * Create video player
   * @param {HTMLElement} container - Container element
   * @param {string} src - Video source URL
   * @param {object} options - Configuration options
   */
  function createVideoPlayer(container, src, options = {}) {
    const { autoplay = false, loop = false, controls = true } = options;

    container.innerHTML = `
      <div class="video-player">
        <video ${controls ? 'controls' : ''} ${autoplay ? 'autoplay' : ''} ${loop ? 'loop' : ''}>
          <source src="${src}" type="video/mp4">
          Votre navigateur ne supporte pas la vidéo HTML5.
        </video>
      </div>
    `;

    const video = container.querySelector('video');

    // Add custom controls if needed
    if (!controls) {
      const controlsDiv = document.createElement('div');
      controlsDiv.className = 'player-controls';
      controlsDiv.innerHTML = `
        <button class="player-button play-pause" aria-label="Lecture">▶</button>
        <div class="player-progress">
          <div class="player-progress-fill"></div>
        </div>
        <div class="player-time">00:00 / 00:00</div>
        <button class="player-button fullscreen" aria-label="Plein écran">⛶</button>
      `;
      container.querySelector('.video-player').appendChild(controlsDiv);

      const playPauseBtn = controlsDiv.querySelector('.play-pause');
      const progressBar = controlsDiv.querySelector('.player-progress');
      const progressFill = controlsDiv.querySelector('.player-progress-fill');
      const timeDisplay = controlsDiv.querySelector('.player-time');
      const fullscreenBtn = controlsDiv.querySelector('.fullscreen');

      // Play/Pause
      playPauseBtn.addEventListener('click', () => {
        if (video.paused) {
          video.play();
          playPauseBtn.textContent = '⏸';
          playPauseBtn.setAttribute('aria-label', 'Pause');
        } else {
          video.pause();
          playPauseBtn.textContent = '▶';
          playPauseBtn.setAttribute('aria-label', 'Lecture');
        }
      });

      // Update progress
      video.addEventListener('timeupdate', () => {
        const progress = (video.currentTime / video.duration) * 100;
        progressFill.style.width = progress + '%';
        timeDisplay.textContent = `${formatTime(video.currentTime)} / ${formatTime(video.duration)}`;
      });

      // Seek
      progressBar.addEventListener('click', (e) => {
        const rect = progressBar.getBoundingClientRect();
        const percent = (e.clientX - rect.left) / rect.width;
        video.currentTime = percent * video.duration;
      });

      // Fullscreen
      fullscreenBtn.addEventListener('click', () => {
        if (video.requestFullscreen) {
          video.requestFullscreen();
        } else if (video.webkitRequestFullscreen) {
          video.webkitRequestFullscreen();
        } else if (video.msRequestFullscreen) {
          video.msRequestFullscreen();
        }
      });

      // Auto-reset when ended
      video.addEventListener('ended', () => {
        if (!loop) {
          playPauseBtn.textContent = '▶';
          playPauseBtn.setAttribute('aria-label', 'Lecture');
          progressFill.style.width = '0%';
        }
      });
    }

    return {
      play: () => video.play(),
      pause: () => video.pause(),
      stop: () => {
        video.pause();
        video.currentTime = 0;
      },
      setVolume: (vol) => {
        video.volume = Math.max(0, Math.min(1, vol));
      },
      fullscreen: () => {
        if (video.requestFullscreen) {
          video.requestFullscreen();
        }
      }
    };
  }

  // Export to global object
  window.MediaPlayer = {
    createAudioPlayer,
    createVideoPlayer
  };

})(window);
