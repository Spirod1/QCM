#![allow(dead_code)]

use anyhow::{Context, Result};
use base64::Engine;
use ed25519_dalek::{Signature, Signer, Verifier};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};

pub mod aead;
pub mod ct_compare;
pub mod secure_zero;

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    let out = h.finalize();
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    arr
}

pub fn sha256_b64(data: &[u8]) -> String {
    let b64 = base64::engine::general_purpose::STANDARD;
    b64.encode(sha256_bytes(data))
}

pub fn sha256_hex(data: &[u8]) -> String {
    let bytes = sha256_bytes(data);
    let mut s = String::with_capacity(64);
    for b in bytes.iter() {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    // RFC 2104 HMAC with SHA-256, implemented locally to avoid extra dependencies.
    const BLOCK: usize = 64;
    let mut k0 = [0u8; BLOCK];
    if key.len() > BLOCK {
        k0[..32].copy_from_slice(&sha256_bytes(key));
    } else {
        k0[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0u8; BLOCK];
    let mut opad = [0u8; BLOCK];
    for i in 0..BLOCK {
        ipad[i] = k0[i] ^ 0x36;
        opad[i] = k0[i] ^ 0x5c;
    }

    let mut inner = Sha256::new();
    inner.update(&ipad);
    inner.update(msg);
    let inner_out = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(&opad);
    outer.update(inner_out);
    let out = outer.finalize();

    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    arr
}

pub fn hmac_sha256_b64(key: &[u8], msg: &[u8]) -> String {
    let mac = hmac_sha256(key, msg);
    base64::engine::general_purpose::STANDARD.encode(mac)
}

pub fn verify_hmac_sha256_b64(key: &[u8], msg: &[u8], provided_b64: &str) -> Result<bool> {
    // Fast-path: standard base64 encoding of exactly 32 bytes (len=44, single '=' padding at end, ASCII).
    // This forces Rust → C (strict decode) → ASM (ct_eq) on x86_64 in default builds.
    let looks_like_32 = provided_b64.len() == 44
        && provided_b64.is_ascii()
        && provided_b64.ends_with('=')
        && !provided_b64[..43].contains('=');

    if looks_like_32 {
        let provided = crate::native::b64_decode_32(provided_b64)
            .map_err(|_| anyhow::anyhow!("invalid base64 hmac"))?;
        let expected = hmac_sha256(key, msg);
        return Ok(crate::native::ct_eq_32(&expected, &provided));
    }

    // Fallback: variable-length decode (kept in Rust).
    let provided = base64::engine::general_purpose::STANDARD
        .decode(provided_b64.as_bytes())
        .context("invalid base64 hmac")?;
    let expected = hmac_sha256(key, msg);
    Ok(ct_compare::ct_eq(&expected, &provided))
}

// Legacy constant-time comparison - use ct_compare module for new code
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    ct_compare::ct_eq(a, b)
}

pub fn hkdf32_sha256(ikm: &[u8], salt: &[u8], info: &[u8]) -> Result<[u8; 32]> {
    let hk = Hkdf::<Sha256>::new(Some(salt), ikm);
    let mut okm = [0u8; 32];
    hk.expand(info, &mut okm)
        .map_err(|_| anyhow::anyhow!("hkdf expand failed"))?;
    Ok(okm)
}

pub fn derive_exam_version_key(root_secret: &[u8; 32], exam_version_id: &str) -> Result<[u8; 32]> {
    hkdf32_sha256(
        root_secret,
        exam_version_id.as_bytes(),
        b"exam_version_key_v1",
    )
}

pub fn derive_attempt_key(
    exam_version_key: &[u8; 32],
    attempt_id: &str,
    attempt_seed: &[u8; 32],
) -> Result<[u8; 32]> {
    let mut ikm = Vec::with_capacity(64);
    ikm.extend_from_slice(exam_version_key);
    ikm.extend_from_slice(attempt_seed);
    hkdf32_sha256(&ikm, attempt_id.as_bytes(), b"attempt_key_v1")
}

pub fn derive_window_key(attempt_key: &[u8; 32], window_index: i64) -> Result<[u8; 32]> {
    hkdf32_sha256(attempt_key, &window_index.to_le_bytes(), b"window_key_v1")
}

pub fn derive_block_key(window_key: &[u8; 32], block_index: i64) -> Result<[u8; 32]> {
    hkdf32_sha256(window_key, &block_index.to_le_bytes(), b"block_key_v1")
}

pub fn sign_ed25519_b64(signing: &ed25519_dalek::SigningKey, payload: &[u8]) -> String {
    let sig: Signature = signing.sign(payload);
    base64::engine::general_purpose::STANDARD.encode(sig.to_bytes())
}

pub fn verify_ed25519_b64(
    verifying: &ed25519_dalek::VerifyingKey,
    payload: &[u8],
    sig_b64: &str,
) -> Result<()> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let sig_bytes = b64.decode(sig_b64.as_bytes()).context("decode sig b64")?;
    let sig = Signature::from_slice(&sig_bytes).context("sig from bytes")?;
    verifying
        .verify(payload, &sig)
        .context("verify signature")?;
    Ok(())
}
