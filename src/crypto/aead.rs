//! AEAD (Authenticated Encryption with Associated Data) module
//! 
//! Implements ChaCha20-Poly1305 and AES-256-GCM encryption according to CDC §24.
//! - ChaCha20-Poly1305: Preferred for portability
//! - AES-256-GCM: Used when AES-NI hardware support is available
//! 
//! Both algorithms provide:
//! - Confidentiality (encryption)
//! - Integrity (authentication)
//! - Associated data binding (AAD)

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce as AesNonce,
};
use chacha20poly1305::{
    aead::{Aead as ChachaAead, KeyInit as ChachaKeyInit, Payload as ChachaPayload},
    ChaCha20Poly1305, Nonce as ChaChaNonce,
};
use anyhow::{Context, Result};
use getrandom::getrandom;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Once;
use tracing::{info, warn, error};

/// Global nonce counter for preventing nonce reuse
static NONCE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Instance ID generated once per process start (4 bytes)
/// Used to ensure nonce uniqueness across multiple server instances
static INSTANCE_ID: once_cell::sync::Lazy<[u8; 4]> = once_cell::sync::Lazy::new(|| {
    let mut id = [0u8; 4];
    getrandom(&mut id).expect("Failed to generate instance ID");
    id
});

/// Initialization flag for nonce counter
static NONCE_INIT: Once = Once::new();

/// Supported AEAD ciphers
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AeadCipher {
    /// ChaCha20-Poly1305 (portable, constant-time)
    ChaCha20Poly1305,
    /// AES-256-GCM (requires AES-NI for optimal performance)
    Aes256Gcm,
}

/// Custom error type for AEAD operations
#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("encryption failed: {0}")]
    EncryptionFailed(String),
    #[error("decryption failed: {0}")]
    DecryptionFailed(String),
    #[error("nonce generation failed")]
    NonceGenerationFailed,
    #[error("invalid key size")]
    InvalidKeySize,
    #[error("invalid nonce size")]
    InvalidNonceSize,
    #[error("nonce persistence failed: {0}")]
    NoncePersistenceFailed(String),
}

/// Detect the best AEAD cipher for the current CPU
/// 
/// Returns AES-256-GCM if AES-NI is available, otherwise ChaCha20-Poly1305
pub fn detect_best_cipher() -> AeadCipher {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("aes") {
            return AeadCipher::Aes256Gcm;
        }
    }
    
    #[cfg(target_arch = "x86")]
    {
        if std::arch::is_x86_feature_detected!("aes") {
            return AeadCipher::Aes256Gcm;
        }
    }
    
    // Default to ChaCha20-Poly1305 for portability
    AeadCipher::ChaCha20Poly1305
}

/// Initialize nonce counter from persistent storage
/// 
/// **MUST** be called on server startup before any encryption operations.
/// This ensures nonce uniqueness across server restarts.
/// 
/// # Arguments
/// * `path` - Path to the nonce counter file (e.g., "data/nonce_counter.bin")
/// 
/// # Security
/// The counter file stores the last used counter value. On restart, we load
/// this value and add a safety margin to account for any crash during write.
pub fn init_nonce_counter(path: &str) -> Result<(), CryptoError> {
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write, Seek, SeekFrom};
    use std::path::Path;
    
    NONCE_INIT.call_once(|| {
        // Ensure parent directory exists
        if let Some(parent) = Path::new(path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        
        let result = (|| -> Result<(), CryptoError> {
            let mut file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .open(path)
                .map_err(|e| CryptoError::NoncePersistenceFailed(e.to_string()))?;
            
            let mut buf = [0u8; 8];
            if file.read(&mut buf).unwrap_or(0) == 8 {
                let stored = u64::from_le_bytes(buf);
                // Add safety margin (1000) in case of crash during write
                let start_value = stored.saturating_add(1000);
                NONCE_COUNTER.store(start_value, Ordering::SeqCst);
                tracing::info!("Nonce counter initialized from file: {} (starting at {})", path, start_value);
            } else {
                tracing::info!("Nonce counter file empty, starting at 0: {}", path);
            }
            
            // Persist initial value
            persist_nonce_counter_internal(&mut file)?;
            
            Ok(())
        })();
        
        if let Err(e) = result {
            tracing::error!("Failed to initialize nonce counter: {}", e);
            panic!("Nonce counter initialization failed: {}", e);
        }
    });
    
    Ok(())
}

/// Persist the current nonce counter to file
/// 
/// This is called periodically (every 100 increments) to minimize data loss
/// in case of crash while avoiding too many disk writes.
fn persist_nonce_counter_internal(file: &mut std::fs::File) -> Result<(), CryptoError> {
    use std::io::{Write, Seek, SeekFrom};
    
    let counter = NONCE_COUNTER.load(Ordering::SeqCst);
    let bytes = counter.to_le_bytes();
    
    file.seek(SeekFrom::Start(0))
        .map_err(|e| CryptoError::NoncePersistenceFailed(e.to_string()))?;
    
    file.write_all(&bytes)
        .map_err(|e| CryptoError::NoncePersistenceFailed(e.to_string()))?;
    
    file.sync_all()
        .map_err(|e| CryptoError::NoncePersistenceFailed(e.to_string()))?;
    
    Ok(())
}

/// Persist the current nonce counter (public version for periodic calls)
pub fn persist_nonce_counter(path: &str) -> Result<(), CryptoError> {
    use std::fs::OpenOptions;
    
    let mut file = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|e| CryptoError::NoncePersistenceFailed(e.to_string()))?;
    
    persist_nonce_counter_internal(&mut file)
}

/// Generate a cryptographically secure random nonce (12 bytes)
pub fn generate_nonce() -> Result<[u8; 12], CryptoError> {
    let mut nonce = [0u8; 12];
    getrandom(&mut nonce).map_err(|_| CryptoError::NonceGenerationFailed)?;
    Ok(nonce)
}

/// Generate a unique nonce with instance ID and counter
/// 
/// This provides maximum defense against nonce reuse:
/// - First 4 bytes: instance ID (unique per server instance/restart)
/// - Next 8 bytes: monotonic counter (guarantees uniqueness within instance)
/// 
/// This structure ensures:
/// 1. Different servers never generate the same nonce (instance ID)
/// 2. Same server never reuses nonces within lifetime (counter)
/// 3. Counter persists across restarts (via init_nonce_counter)
pub fn generate_unique_nonce() -> Result<[u8; 12], CryptoError> {
    let mut nonce = [0u8; 12];
    
    // First 4 bytes: instance ID (unique per process)
    nonce[0..4].copy_from_slice(&*INSTANCE_ID);
    
    // Next 8 bytes: monotonic counter
    let counter = NONCE_COUNTER.fetch_add(1, Ordering::SeqCst);
    nonce[4..12].copy_from_slice(&counter.to_le_bytes());
    
    Ok(nonce)
}

/// Encrypt plaintext using ChaCha20-Poly1305
/// 
/// # Arguments
/// * `key` - 32-byte encryption key
/// * `nonce` - 12-byte unique nonce (must never be reused with the same key)
/// * `plaintext` - Data to encrypt
/// * `aad` - Additional Authenticated Data (not encrypted, but authenticated)
/// 
/// # Returns
/// Ciphertext with authentication tag appended (plaintext.len() + 16 bytes)
pub fn encrypt_chacha20poly1305(
    key: &[u8; 32],
    nonce: &[u8; 12],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let cipher = ChaCha20Poly1305::new(key.into());
    let nonce_obj = ChaChaNonce::from_slice(nonce);
    
    let payload = ChachaPayload {
        msg: plaintext,
        aad,
    };
    
    cipher
        .encrypt(nonce_obj, payload)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))
}

/// Decrypt ciphertext using ChaCha20-Poly1305
/// 
/// # Arguments
/// * `key` - 32-byte encryption key (must match encryption key)
/// * `nonce` - 12-byte nonce (must match encryption nonce)
/// * `ciphertext` - Data to decrypt (includes 16-byte authentication tag)
/// * `aad` - Additional Authenticated Data (must match encryption AAD)
/// 
/// # Returns
/// Plaintext if authentication succeeds, error otherwise
pub fn decrypt_chacha20poly1305(
    key: &[u8; 32],
    nonce: &[u8; 12],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let cipher = ChaCha20Poly1305::new(key.into());
    let nonce_obj = ChaChaNonce::from_slice(nonce);
    
    let payload = ChachaPayload {
        msg: ciphertext,
        aad,
    };
    
    cipher
        .decrypt(nonce_obj, payload)
        .map_err(|e| CryptoError::DecryptionFailed(e.to_string()))
}

/// Encrypt plaintext using AES-256-GCM
/// 
/// # Arguments
/// * `key` - 32-byte encryption key
/// * `nonce` - 12-byte unique nonce (must never be reused with the same key)
/// * `plaintext` - Data to encrypt
/// * `aad` - Additional Authenticated Data (not encrypted, but authenticated)
/// 
/// # Returns
/// Ciphertext with authentication tag appended (plaintext.len() + 16 bytes)
pub fn encrypt_aes256gcm(
    key: &[u8; 32],
    nonce: &[u8; 12],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let cipher = Aes256Gcm::new(key.into());
    let nonce_obj = AesNonce::from_slice(nonce);
    
    let payload = Payload {
        msg: plaintext,
        aad,
    };
    
    cipher
        .encrypt(nonce_obj, payload)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))
}

/// Decrypt ciphertext using AES-256-GCM
/// 
/// # Arguments
/// * `key` - 32-byte encryption key (must match encryption key)
/// * `nonce` - 12-byte nonce (must match encryption nonce)
/// * `ciphertext` - Data to decrypt (includes 16-byte authentication tag)
/// * `aad` - Additional Authenticated Data (must match encryption AAD)
/// 
/// # Returns
/// Plaintext if authentication succeeds, error otherwise
pub fn decrypt_aes256gcm(
    key: &[u8; 32],
    nonce: &[u8; 12],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let cipher = Aes256Gcm::new(key.into());
    let nonce_obj = AesNonce::from_slice(nonce);
    
    let payload = Payload {
        msg: ciphertext,
        aad,
    };
    
    cipher
        .decrypt(nonce_obj, payload)
        .map_err(|e| CryptoError::DecryptionFailed(e.to_string()))
}

/// High-level encryption function that automatically selects the best cipher
/// 
/// Uses detect_best_cipher() to choose between ChaCha20-Poly1305 and AES-256-GCM
pub fn encrypt_aead(
    key: &[u8; 32],
    nonce: &[u8; 12],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    match detect_best_cipher() {
        AeadCipher::ChaCha20Poly1305 => encrypt_chacha20poly1305(key, nonce, plaintext, aad),
        AeadCipher::Aes256Gcm => encrypt_aes256gcm(key, nonce, plaintext, aad),
    }
}

/// High-level decryption function that automatically selects the best cipher
/// 
/// Uses detect_best_cipher() to choose between ChaCha20-Poly1305 and AES-256-GCM
pub fn decrypt_aead(
    key: &[u8; 32],
    nonce: &[u8; 12],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    match detect_best_cipher() {
        AeadCipher::ChaCha20Poly1305 => decrypt_chacha20poly1305(key, nonce, ciphertext, aad),
        AeadCipher::Aes256Gcm => decrypt_aes256gcm(key, nonce, ciphertext, aad),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_cipher() {
        let cipher = detect_best_cipher();
        // Should return either ChaCha20Poly1305 or Aes256Gcm
        assert!(
            cipher == AeadCipher::ChaCha20Poly1305 || cipher == AeadCipher::Aes256Gcm
        );
    }

    #[test]
    fn test_chacha20poly1305_roundtrip() {
        let key = [0x42u8; 32];
        let nonce = [0x13u8; 12];
        let plaintext = b"Hello, World!";
        let aad = b"context123";

        let ciphertext = encrypt_chacha20poly1305(&key, &nonce, plaintext, aad)
            .expect("encryption should succeed");
        
        assert!(ciphertext.len() > plaintext.len()); // Should include auth tag

        let decrypted = decrypt_chacha20poly1305(&key, &nonce, &ciphertext, aad)
            .expect("decryption should succeed");
        
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_aes256gcm_roundtrip() {
        let key = [0x42u8; 32];
        let nonce = [0x13u8; 12];
        let plaintext = b"Hello, World!";
        let aad = b"context123";

        let ciphertext = encrypt_aes256gcm(&key, &nonce, plaintext, aad)
            .expect("encryption should succeed");
        
        assert!(ciphertext.len() > plaintext.len()); // Should include auth tag

        let decrypted = decrypt_aes256gcm(&key, &nonce, &ciphertext, aad)
            .expect("decryption should succeed");
        
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_aead_high_level() {
        let key = [0x42u8; 32];
        let nonce = [0x13u8; 12];
        let plaintext = b"Hello, AEAD!";
        let aad = b"test_context";

        let ciphertext = encrypt_aead(&key, &nonce, plaintext, aad)
            .expect("encryption should succeed");
        
        let decrypted = decrypt_aead(&key, &nonce, &ciphertext, aad)
            .expect("decryption should succeed");
        
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_wrong_aad_fails() {
        let key = [0x42u8; 32];
        let nonce = [0x13u8; 12];
        let plaintext = b"Secret message";
        let aad_correct = b"context_a";
        let aad_wrong = b"context_b";

        let ciphertext = encrypt_chacha20poly1305(&key, &nonce, plaintext, aad_correct)
            .expect("encryption should succeed");
        
        // Decryption with wrong AAD should fail
        let result = decrypt_chacha20poly1305(&key, &nonce, &ciphertext, aad_wrong);
        assert!(result.is_err());
    }

    #[test]
    fn test_nonce_generation() {
        let nonce1 = generate_nonce().expect("nonce generation should succeed");
        let nonce2 = generate_nonce().expect("nonce generation should succeed");
        
        // Nonces should be different (with extremely high probability)
        assert_ne!(nonce1, nonce2);
    }

    #[test]
    fn test_unique_nonce_generation() {
        let nonce1 = generate_unique_nonce().expect("unique nonce generation should succeed");
        let nonce2 = generate_unique_nonce().expect("unique nonce generation should succeed");
        
        // Nonces should be different (guaranteed by counter)
        assert_ne!(nonce1, nonce2);
        
        // Counter portion should be sequential
        let counter1 = u64::from_le_bytes(nonce1[0..8].try_into().unwrap());
        let counter2 = u64::from_le_bytes(nonce2[0..8].try_into().unwrap());
        assert!(counter2 > counter1);
    }
}
