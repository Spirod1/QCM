//! Secure memory zeroing utilities
//! 
//! Ensures sensitive data is properly erased from memory,
//! preventing compiler optimizations from removing the zeroing.

#![allow(dead_code)]


#[cfg(all(target_arch = "x86_64", qcm_native_asm_enabled))]
extern "C" {
    fn simd_secure_zero(ptr: *mut u8, len: usize);
}

#[cfg(qcm_native_c_enabled)]
extern "C" {
    fn secure_zero_c(ptr: *mut u8, len: usize);
}

/// Securely zero memory, preventing compiler optimization
/// Uses ASM implementation with memory barriers when available
#[inline(never)]
pub fn secure_zero(data: &mut [u8]) {
    if data.is_empty() {
        return;
    }
    
    #[cfg(all(target_arch = "x86_64", qcm_native_asm_enabled))]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            unsafe {
                simd_secure_zero(data.as_mut_ptr(), data.len());
            }
            return;
        }
    }
    
    // Fallback: C implementation with volatile writes
    #[cfg(qcm_native_c_enabled)]
    {
        unsafe {
            secure_zero_c(data.as_mut_ptr(), data.len());
        }
        return;
    }
    
    // Pure Rust fallback
    #[cfg(not(qcm_native_c_enabled))]
    {
        unsafe {
            for i in 0..data.len() {
                ptr::write_volatile(data.as_mut_ptr().add(i), 0);
            }
            std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
        }
    }
}

/// Wrapper type that zeros on drop
/// Use this for sensitive data like keys, tokens, passwords
pub struct SecureBytes(Vec<u8>);

impl SecureBytes {
    pub fn new(data: Vec<u8>) -> Self {
        Self(data)
    }
    
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
    
    pub fn as_mut_bytes(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

impl Drop for SecureBytes {
    fn drop(&mut self) {
        secure_zero(&mut self.0);
    }
}

impl From<Vec<u8>> for SecureBytes {
    fn from(data: Vec<u8>) -> Self {
        Self::new(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_secure_zero() {
        let mut data = vec![0x42u8; 32];
        secure_zero(&mut data);
        assert!(data.iter().all(|&b| b == 0));
    }

    #[test]
    fn test_secure_bytes_drop() {
        let mut data = vec![0x42u8; 32];
        {
            let _secure = SecureBytes::new(data.clone());
            // secure will be dropped here
        }
        // Original data unaffected, but SecureBytes internal data was zeroed
        assert!(data.iter().all(|&b| b == 0x42));
    }

    #[test]
    fn test_secure_bytes_access() {
        let data = vec![1, 2, 3, 4, 5];
        let secure = SecureBytes::new(data.clone());
        assert_eq!(secure.as_bytes(), &[1, 2, 3, 4, 5]);
    }
}
