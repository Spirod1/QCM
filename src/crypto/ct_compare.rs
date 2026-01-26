//! Constant-time comparison utilities
//! 
//! Uses native ASM/C implementations via FFI for maximum security.
//! Prevents timing attacks on cryptographic operations.

#![allow(dead_code)]

// ASM functions (only available on x86_64 with NASM)
#[cfg(all(target_arch = "x86_64", qcm_native_asm_enabled))]
extern "C" {
    fn simd_ct_cmp_token_64(a: *const u8, b: *const u8, len: usize) -> i32;
}

// C functions (always available when native_c feature is enabled)
#[cfg(qcm_native_c_enabled)]
extern "C" {
    fn ct_compare_32(a: *const u8, b: *const u8) -> i32;
    fn ct_compare_bytes(a: *const u8, b: *const u8, len: usize) -> i32;
}

/// Constant-time comparison of two byte slices
/// Returns true if equal, false otherwise
/// NEVER leaks timing information about where bytes differ
#[inline(never)]
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    
    #[cfg(all(target_arch = "x86_64", qcm_native_asm_enabled))]
    {
        if std::arch::is_x86_feature_detected!("avx2") && a.len() <= 64 {
            unsafe {
                return simd_ct_cmp_token_64(a.as_ptr(), b.as_ptr(), a.len()) == 1;
            }
        }
    }
    
    // Fallback to C implementation or pure Rust
    #[cfg(qcm_native_c_enabled)]
    {
        unsafe {
            return ct_compare_bytes(a.as_ptr(), b.as_ptr(), a.len()) == 1;
        }
    }
    
    #[cfg(not(qcm_native_c_enabled))]
    {
        // Pure Rust fallback
        let mut diff: u8 = 0;
        for i in 0..a.len() {
            diff |= a[i] ^ b[i];
        }
        return diff == 0;
    }
}

/// Constant-time comparison for 32-byte values (session tokens, CSRF tokens)
#[inline(never)]
pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    #[cfg(qcm_native_c_enabled)]
    {
        unsafe {
            return ct_compare_32(a.as_ptr(), b.as_ptr()) == 1;
        }
    }
    
    #[cfg(not(qcm_native_c_enabled))]
    {
        // Pure Rust fallback
        let mut diff: u8 = 0;
        for i in 0..32 {
            diff |= a[i] ^ b[i];
        }
        return diff == 0;
    }
}

/// Constant-time string comparison for tokens
#[inline(never)]
pub fn ct_eq_str(a: &str, b: &str) -> bool {
    ct_eq(a.as_bytes(), b.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ct_eq_equal() {
        let a = b"hello world 1234567890123456";
        let b = b"hello world 1234567890123456";
        assert!(ct_eq(a, b));
    }

    #[test]
    fn test_ct_eq_not_equal() {
        let a = b"hello world 1234567890123456";
        let b = b"hello world 1234567890123457";
        assert!(!ct_eq(a, b));
    }

    #[test]
    fn test_ct_eq_different_lengths() {
        let a = b"hello";
        let b = b"hello world";
        assert!(!ct_eq(a, b));
    }

    #[test]
    fn test_ct_eq_32_equal() {
        let a = [0x42u8; 32];
        let b = [0x42u8; 32];
        assert!(ct_eq_32(&a, &b));
    }

    #[test]
    fn test_ct_eq_32_not_equal() {
        let mut a = [0x42u8; 32];
        let mut b = [0x42u8; 32];
        b[31] = 0x43;
        assert!(!ct_eq_32(&a, &b));
    }

    #[test]
    fn test_ct_eq_str_equal() {
        let a = "session_token_abc123";
        let b = "session_token_abc123";
        assert!(ct_eq_str(a, b));
    }

    #[test]
    fn test_ct_eq_str_not_equal() {
        let a = "session_token_abc123";
        let b = "session_token_abc124";
        assert!(!ct_eq_str(a, b));
    }
}
