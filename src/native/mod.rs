//! Native (C/ASM) hot-path primitives.
//!
//! CDC guardrails: no business logic here; Rust decides accept/reject. C/ASM only provides
//! strict decode and constant-time compare, with portable fallback.

pub mod fallback;
pub mod simd;

use core::sync::atomic::{AtomicU64, Ordering};
use thiserror::Error;

static CT_EQ32_NATIVE_CALLS: AtomicU64 = AtomicU64::new(0);
static EXPK_NATIVE_CALLS: AtomicU64 = AtomicU64::new(0);

/// Total calls routed through the native (C/ASM) ct_eq_32 wrapper.
pub fn ct_eq_32_calls_total() -> u64 {
    CT_EQ32_NATIVE_CALLS.load(Ordering::Relaxed)
}

/// Total calls routed through the native (C) EXPK extract wrapper.
pub fn expk_extract_calls_total() -> u64 {
    EXPK_NATIVE_CALLS.load(Ordering::Relaxed)
}

#[cfg(test)]
pub fn reset_ct_eq_32_calls_total_for_test() {
    CT_EQ32_NATIVE_CALLS.store(0, Ordering::Relaxed);
}

#[cfg(test)]
pub fn reset_expk_extract_calls_total_for_test() {
    EXPK_NATIVE_CALLS.store(0, Ordering::Relaxed);
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum B64Decode32ErrorKind {
    BadLen,
    InvalidChar,
    BadPadding,
    NativeFailed,
}

#[derive(Debug, Error)]
#[error("b64_decode_32 failed: {kind:?}")]
pub struct B64Decode32Error {
    pub kind: B64Decode32ErrorKind,
}

impl B64Decode32Error {
    fn new(kind: B64Decode32ErrorKind) -> Self {
        Self { kind }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpkErrorKind {
    BadMagic,
    BadLen,
    OutOfRange,
    Malformed,
    NativeFailed,
}

#[derive(Debug, Error)]
#[error("native expk failed: {kind:?}")]
pub struct NativeError {
    pub kind: ExpkErrorKind,
}

impl NativeError {
    fn new(kind: ExpkErrorKind) -> Self {
        Self { kind }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpkBlockRef {
    pub nonce: [u8; 12],
    pub ct_off: usize,
    pub ct_len: usize,
}

/// Extracts EXPK v1 block `idx` (nonce + ciphertext offset/len).
///
/// In normal builds (feature `native_c`), calls the C hot-path via FFI.
/// Fallback Rust parser is mandatory and used when `native_c` is disabled, or when the
/// native parser reports MALFORMED (compatibility guard).
pub fn expk_extract_block(pack: &[u8], idx: u32) -> Result<ExpkBlockRef, NativeError> {
    const MIN_HEADER_LEN: usize = 8 + 2 + 2 + 4 + 4;

    if pack.len() < MIN_HEADER_LEN {
        return Err(NativeError::new(ExpkErrorKind::BadLen));
    }

    #[cfg(feature = "native_c")]
    {
        let mut nonce = [0u8; 12];
        let mut ct_off: u64 = 0;
        let mut ct_len: u32 = 0;

        // SAFETY: pointers are valid for the duration of the call; outputs are valid mutable
        // storage. Rust revalidates ranges before slicing.
        let rc = unsafe {
            ffi::qcm_expk_extract_block(
                pack.as_ptr(),
                pack.len(),
                idx,
                nonce.as_mut_ptr(),
                &mut ct_off,
                &mut ct_len,
            )
        };

        match rc {
            0 => {
                let ct_off_usize = ct_off as usize;
                let ct_len_usize = ct_len as usize;
                if ct_off_usize > pack.len()
                    || ct_len_usize > pack.len().saturating_sub(ct_off_usize)
                {
                    return Err(NativeError::new(ExpkErrorKind::Malformed));
                }

                EXPK_NATIVE_CALLS.fetch_add(1, Ordering::Relaxed);
                return Ok(ExpkBlockRef {
                    nonce,
                    ct_off: ct_off_usize,
                    ct_len: ct_len_usize,
                });
            }
            1 => return Err(NativeError::new(ExpkErrorKind::BadMagic)),
            2 => return Err(NativeError::new(ExpkErrorKind::BadLen)),
            3 => return Err(NativeError::new(ExpkErrorKind::OutOfRange)),
            4 => {
                // Native considered the pack malformed; try the Rust fallback for compatibility.
                match fallback::expk_extract_block(pack, idx) {
                    Ok(r) => return Ok(r),
                    Err(k) => return Err(NativeError::new(k)),
                }
            }
            _ => return Err(NativeError::new(ExpkErrorKind::NativeFailed)),
        }
    }

    #[cfg(not(feature = "native_c"))]
    {
        fallback::expk_extract_block(pack, idx).map_err(NativeError::new)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NativeConfig {
    pub native_c: bool,
    pub native_asm: bool,
    pub arch: &'static str,
}

pub fn native_config() -> NativeConfig {
    NativeConfig {
        native_c: cfg!(qcm_native_c_enabled) && cfg!(feature = "native_c"),
        native_asm: cfg!(qcm_native_asm_enabled)
            && cfg!(feature = "native_asm")
            && cfg!(target_arch = "x86_64"),
        arch: std::env::consts::ARCH,
    }
}

pub fn log_native_config() {
    let c = native_config();
    tracing::info!(
        target: "qcm_native",
        native_c = c.native_c,
        native_asm = c.native_asm,
        arch = c.arch,
        "native primitives config"
    );
}

#[cfg(feature = "native_c")]
mod ffi {
    use core::ffi::{c_char, c_int};

    extern "C" {
        pub fn qcm_b64_std_decode_32(in_ptr: *const c_char, in_len: usize, out32: *mut u8)
            -> c_int;
        pub fn qcm_ct_eq_32(a: *const u8, b: *const u8) -> c_int;
        pub fn qcm_expk_extract_block(
            pack: *const u8,
            pack_len: usize,
            block_index: u32,
            out_nonce12: *mut u8,
            out_ct_off: *mut u64,
            out_ct_len: *mut u32,
        ) -> c_int;
    }
}

/// Strict standard base64 decode that must produce exactly 32 bytes.
///
/// - Validates input before any FFI call.
/// - Uses C (no allocation) when `native_c` is enabled, otherwise a Rust fallback.
pub fn b64_decode_32(s: &str) -> Result<[u8; 32], B64Decode32Error> {
    // Pre-validation (CDC).
    if s.len() != 44 {
        return Err(B64Decode32Error::new(B64Decode32ErrorKind::BadLen));
    }
    if !s.is_ascii() {
        return Err(B64Decode32Error::new(B64Decode32ErrorKind::InvalidChar));
    }
    if !s.ends_with('=') || s[..43].contains('=') {
        return Err(B64Decode32Error::new(B64Decode32ErrorKind::BadPadding));
    }

    #[cfg(feature = "native_c")]
    {
        let mut out = [0u8; 32];
        let rc = unsafe {
            ffi::qcm_b64_std_decode_32(s.as_ptr() as *const _, s.len(), out.as_mut_ptr())
        };
        return match rc {
            0 => Ok(out),
            1 => Err(B64Decode32Error::new(B64Decode32ErrorKind::BadLen)),
            2 => Err(B64Decode32Error::new(B64Decode32ErrorKind::InvalidChar)),
            3 => Err(B64Decode32Error::new(B64Decode32ErrorKind::BadPadding)),
            _ => Err(B64Decode32Error::new(B64Decode32ErrorKind::NativeFailed)),
        };
    }

    #[cfg(not(feature = "native_c"))]
    {
        fallback::b64_decode_32_strict(s).map_err(|e| {
            let kind = match e {
                fallback::B64Decode32Error::BadLen => B64Decode32ErrorKind::BadLen,
                fallback::B64Decode32Error::InvalidChar => B64Decode32ErrorKind::InvalidChar,
                fallback::B64Decode32Error::BadPadding => B64Decode32ErrorKind::BadPadding,
            };
            B64Decode32Error::new(kind)
        })
    }
}

/// Constant-time compare 32 bytes.
///
/// Uses C wrapper (which calls ASM when enabled on x86_64), otherwise Rust fallback.
pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    #[cfg(feature = "native_c")]
    unsafe {
        CT_EQ32_NATIVE_CALLS.fetch_add(1, Ordering::Relaxed);
        return ffi::qcm_ct_eq_32(a.as_ptr(), b.as_ptr()) != 0;
    }

    #[cfg(not(feature = "native_c"))]
    {
        fallback::ct_eq_32(a, b)
    }
}

#[cfg(all(feature = "native_asm", target_arch = "x86_64"))]
#[no_mangle]
pub unsafe extern "C" fn qcm_ct_eq_32_asm(a: *const u8, b: *const u8) -> i32 {
    // Branchless: always reads 32 bytes, OR-reduces XORs, then setz.
    let mut _t0: u64;
    let mut _t1: u64;
    let mut _t2: u64;
    let mut _t3: u64;
    let eq: u8;
    core::arch::asm!(
        "mov {t0}, [{a} + 0]",
        "xor {t0}, [{b} + 0]",
        "mov {t1}, [{a} + 8]",
        "xor {t1}, [{b} + 8]",
        "or {t0}, {t1}",
        "mov {t2}, [{a} + 16]",
        "xor {t2}, [{b} + 16]",
        "or {t0}, {t2}",
        "mov {t3}, [{a} + 24]",
        "xor {t3}, [{b} + 24]",
        "or {t0}, {t3}",
        "test {t0}, {t0}",
        "setz {eq}",
        a = in(reg) a,
        b = in(reg) b,
        t0 = lateout(reg) _t0,
        t1 = lateout(reg) _t1,
        t2 = lateout(reg) _t2,
        t3 = lateout(reg) _t3,
        eq = lateout(reg_byte) eq,
        options(nostack),
    );
    eq as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus() -> Vec<[u8; 32]> {
        let mut v = Vec::new();
        // Deterministic vectors.
        let mut a = [0u8; 32];
        for i in 0..32 {
            a[i] = i as u8;
        }
        v.push(a);

        let mut b = [0u8; 32];
        for i in 0..32 {
            b[i] = (255 - i as u8);
        }
        v.push(b);

        let mut c = [0u8; 32];
        c[0] = 0x01;
        c[31] = 0xFF;
        v.push(c);

        v
    }

    #[test]
    fn base64_32_ok_and_errors() {
        use base64::Engine;

        for bytes in corpus() {
            let enc = base64::engine::general_purpose::STANDARD.encode(bytes);
            assert_eq!(enc.len(), 44);
            let dec = b64_decode_32(&enc).unwrap();
            assert_eq!(dec, bytes);

            // Equivalence vs fallback.
            let dec_fb = fallback::b64_decode_32_strict(&enc).unwrap();
            assert_eq!(dec_fb, bytes);
        }

        // Bad length.
        assert!(matches!(
            b64_decode_32(""),
            Err(B64Decode32Error {
                kind: B64Decode32ErrorKind::BadLen
            })
        ));

        // Bad padding (missing '=').
        let mut bytes = [7u8; 32];
        let mut enc = base64::engine::general_purpose::STANDARD.encode(bytes);
        enc.pop();
        enc.push('A'); // last char not '='
        assert!(matches!(
            b64_decode_32(&enc),
            Err(B64Decode32Error {
                kind: B64Decode32ErrorKind::BadPadding
            })
        ));

        // Invalid char.
        let mut enc2 = base64::engine::general_purpose::STANDARD.encode(bytes);
        enc2.replace_range(0..1, "!");
        assert!(matches!(
            b64_decode_32(&enc2),
            Err(B64Decode32Error {
                kind: B64Decode32ErrorKind::InvalidChar | B64Decode32ErrorKind::NativeFailed
            })
        ));
    }

    #[test]
    fn ct_eq_32_equiv() {
        for a in corpus() {
            let mut b = a;
            assert!(ct_eq_32(&a, &b));
            assert!(fallback::ct_eq_32(&a, &b));

            for i in [0usize, 1, 7, 15, 31] {
                b = a;
                b[i] ^= 0x01;
                let n = ct_eq_32(&a, &b);
                let fb = fallback::ct_eq_32(&a, &b);
                assert_eq!(n, fb);
                assert!(!n);
            }
        }
    }

    #[test]
    fn verify_hmac_sha256_b64_basic() {
        let key = b"k";
        let msg = b"hello";
        let good = crate::crypto::hmac_sha256_b64(key, msg);
        assert!(crate::crypto::verify_hmac_sha256_b64(key, msg, &good).unwrap());

        // Wrong (but still valid base64).
        let mut bad = good.clone().into_bytes();
        bad[0] = if bad[0] == b'A' { b'B' } else { b'A' };
        let bad = String::from_utf8(bad).unwrap();
        assert!(!crate::crypto::verify_hmac_sha256_b64(key, msg, &bad).unwrap());
    }

    #[test]
    fn verify_hmac_sha256_b64_32b_path_increments_native_counter() {
        let key = b"key";
        let msg = b"m";
        let provided = crate::crypto::hmac_sha256_b64(key, msg);
        assert_eq!(provided.len(), 44);

        reset_ct_eq_32_calls_total_for_test();
        let before = ct_eq_32_calls_total();
        let ok = crate::crypto::verify_hmac_sha256_b64(key, msg, &provided).unwrap();
        assert!(ok);
        let after = ct_eq_32_calls_total();

        if cfg!(feature = "native_c") {
            assert!(
                after > before,
                "expected native ct_eq_32 counter to increase"
            );
        } else {
            assert_eq!(after, before);
        }
    }
    fn build_expk_pack(
        blocks: &Vec<([u8; 12], Vec<u8>)>,
        manifest_len: usize,
        good_magic: bool,
    ) -> Vec<u8> {
        let mut v = Vec::new();
        if good_magic {
            v.extend_from_slice(b"EXPKv1\0\0");
        } else {
            v.extend_from_slice(b"BADMAGC!");
        }
        v.extend_from_slice(&1u16.to_le_bytes()); // version
        v.extend_from_slice(&0u16.to_le_bytes()); // reserved
        v.extend_from_slice(&(manifest_len as u32).to_le_bytes());
        v.extend_from_slice(&(blocks.len() as u32).to_le_bytes());
        v.extend(std::iter::repeat(0u8).take(manifest_len));
        for (nonce, ct) in blocks.iter() {
            v.extend_from_slice(nonce);
            v.extend_from_slice(&(ct.len() as u32).to_le_bytes());
            v.extend_from_slice(ct);
        }
        v
    }

    #[test]
    fn expk_extract_block_equivalence_rust_vs_native() {
        let blocks = vec![
            ([1u8; 12], vec![10u8, 11, 12]),
            ([2u8; 12], vec![20u8; 32]),
            ([3u8; 12], (0..64u8).collect()),
        ];
        let pack = build_expk_pack(&blocks, 16, true);

        for (i, (_n, ct)) in blocks.iter().enumerate() {
            let idx = i as u32;
            let r_rust = fallback::expk_extract_block(&pack, idx).unwrap();
            let r_native = expk_extract_block(&pack, idx).unwrap();

            assert_eq!(r_native.nonce, r_rust.nonce);
            let ct_rust = &pack[r_rust.ct_off..r_rust.ct_off + r_rust.ct_len];
            let ct_native = &pack[r_native.ct_off..r_native.ct_off + r_native.ct_len];
            assert_eq!(ct_native, ct_rust);
            assert_eq!(ct_native, ct.as_slice());
        }
    }

    #[test]
    fn expk_extract_block_out_of_range() {
        let blocks = vec![([9u8; 12], vec![1u8; 1])];
        let pack = build_expk_pack(&blocks, 0, true);
        let err = expk_extract_block(&pack, 1).unwrap_err();
        assert_eq!(err.kind, ExpkErrorKind::OutOfRange);
    }

    #[test]
    fn expk_extract_block_bad_magic() {
        let blocks = vec![([9u8; 12], vec![1u8; 1])];
        let pack = build_expk_pack(&blocks, 0, false);
        let err = expk_extract_block(&pack, 0).unwrap_err();
        assert_eq!(err.kind, ExpkErrorKind::BadMagic);
    }

    #[test]
    fn expk_extract_block_native_counter_increases_when_enabled() {
        let blocks = vec![([7u8; 12], vec![42u8; 8])];
        let pack = build_expk_pack(&blocks, 4, true);

        reset_expk_extract_calls_total_for_test();
        let before = expk_extract_calls_total();
        let _ = expk_extract_block(&pack, 0).unwrap();
        let after = expk_extract_calls_total();

        if cfg!(feature = "native_c") {
            assert!(
                after > before,
                "expected expk native calls counter to increase"
            );
        } else {
            assert_eq!(after, before);
        }
    }
}
