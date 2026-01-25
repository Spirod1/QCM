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

/// Global nonce counter for preventing nonce reuse
static NONCE_COUNTER: AtomicU64 = AtomicU64::new(0);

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

/// Generate a cryptographically secure random nonce (12 bytes)
pub fn generate_nonce() -> Result<[u8; 12], CryptoError> {
    let mut nonce = [0u8; 12];
    getrandom(&mut nonce).map_err(|_| CryptoError::NonceGenerationFailed)?;
    Ok(nonce)
}

/// Generate a unique nonce with counter prefix to guarantee uniqueness
/// 
/// This provides defense in depth against nonce reuse:
/// - First 8 bytes: monotonic counter (guarantees uniqueness within process)
/// - Last 4 bytes: random (provides additional entropy)
/// 
/// Even if the same key is used multiple times, nonces will never repeat
/// within the lifetime of the process due to the counter.
pub fn generate_unique_nonce() -> Result<[u8; 12], CryptoError> {
    let mut nonce = [0u8; 12];
    
    // First 8 bytes: monotonic counter
    let counter = NONCE_COUNTER.fetch_add(1, Ordering::SeqCst);
    nonce[0..8].copy_from_slice(&counter.to_le_bytes());
    
    // Last 4 bytes: random
    getrandom(&mut nonce[8..12]).map_err(|_| CryptoError::NonceGenerationFailed)?;
    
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
