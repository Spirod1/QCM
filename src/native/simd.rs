// src/native/simd.rs
// Rust bindings for SIMD assembly functions

use std::sync::OnceLock;

#[cfg(feature = "native_c")]
mod ffi {
    use core::ffi::c_int;
    
    extern "C" {
        pub fn simd_memcmp_avx2(s1: *const u8, s2: *const u8, n: usize) -> c_int;
        pub fn simd_xor_avx2(dst: *mut u8, src: *const u8, n: usize);
        pub fn simd_constant_time_compare(s1: *const u8, s2: *const u8, n: usize) -> c_int;
        #[cfg(not(target_os = "windows"))]
        pub fn simd_has_avx2() -> c_int;
    }
}

static HAS_AVX2: OnceLock<bool> = OnceLock::new();

/// Check if AVX2 is available on this CPU
pub fn has_avx2() -> bool {
    *HAS_AVX2.get_or_init(|| {
        #[cfg(all(feature = "native_c", not(target_os = "windows")))]
        {
            unsafe { ffi::simd_has_avx2() != 0 }
        }
        #[cfg(all(feature = "native_c", target_os = "windows"))]
        {
            // On Windows, check via cpuid
            is_x86_feature_detected!("avx2")
        }
        #[cfg(not(feature = "native_c"))]
        {
            // Fallback: assume AVX2 is available if on x86_64
            cfg!(target_arch = "x86_64") && is_x86_feature_detected!("avx2")
        }
    })
}

/// SIMD-optimized memory comparison
/// Returns true if buffers are equal
/// 
/// # Safety
/// Uses FFI to call native SIMD implementations when available
pub fn memcmp_eq(s1: &[u8], s2: &[u8]) -> bool {
    if s1.len() != s2.len() {
        return false;
    }
    
    if s1.is_empty() {
        return true;
    }
    
    #[cfg(feature = "native_c")]
    {
        if has_avx2() && s1.len() >= 32 {
            unsafe {
                return ffi::simd_memcmp_avx2(s1.as_ptr(), s2.as_ptr(), s1.len()) == 0;
            }
        }
    }
    
    // Fallback to standard comparison
    s1 == s2
}

/// Constant-time memory comparison for cryptographic use
/// Returns true if buffers are equal
pub fn constant_time_eq(s1: &[u8], s2: &[u8]) -> bool {
    if s1.len() != s2.len() {
        return false;
    }
    
    if s1.is_empty() {
        return true;
    }
    
    #[cfg(feature = "native_c")]
    unsafe {
        return ffi::simd_constant_time_compare(s1.as_ptr(), s2.as_ptr(), s1.len()) == 0;
    }
    
    #[cfg(not(feature = "native_c"))]
    {
        // Fallback: constant-time comparison using XOR
        let mut result = 0u8;
        for i in 0..s1.len() {
            result |= s1[i] ^ s2[i];
        }
        result == 0
    }
}

/// SIMD-optimized XOR operation
/// dst = dst XOR src
pub fn xor_buffers(dst: &mut [u8], src: &[u8]) {
    let len = dst.len().min(src.len());
    
    if len == 0 {
        return;
    }
    
    #[cfg(feature = "native_c")]
    {
        if has_avx2() && len >= 32 {
            unsafe {
                ffi::simd_xor_avx2(dst.as_mut_ptr(), src.as_ptr(), len);
            }
            return;
        }
    }
    
    // Fallback: scalar XOR
    for i in 0..len {
        dst[i] ^= src[i];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_memcmp_eq() {
        let a = vec![1u8; 100];
        let b = vec![1u8; 100];
        let c = vec![2u8; 100];
        
        assert!(memcmp_eq(&a, &b));
        assert!(!memcmp_eq(&a, &c));
        assert!(memcmp_eq(&[], &[]));
    }
    
    #[test]
    fn test_constant_time_eq() {
        let a = b"secret_password_123";
        let b = b"secret_password_123";
        let c = b"wrong_password_1234";
        
        assert!(constant_time_eq(a, b));
        assert!(!constant_time_eq(a, c));
    }
    
    #[test]
    fn test_xor_buffers() {
        let mut dst = vec![0xFFu8; 64];
        let src = vec![0xAAu8; 64];
        
        xor_buffers(&mut dst, &src);
        
        assert!(dst.iter().all(|&b| b == 0x55));
    }
    
    #[test]
    fn test_has_avx2() {
        // Just check it doesn't crash
        let _ = has_avx2();
        println!("AVX2 available: {}", has_avx2());
    }
}
