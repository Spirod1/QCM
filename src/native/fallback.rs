use base64::Engine;

use super::{ExpkBlockRef, ExpkErrorKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum B64Decode32Error {
    BadLen,
    InvalidChar,
    BadPadding,
}

pub fn b64_decode_32_strict(s: &str) -> Result<[u8; 32], B64Decode32Error> {
    // Mirror native strictness: 32 bytes => 44 chars with one '='.
    if s.len() != 44 {
        return Err(B64Decode32Error::BadLen);
    }
    if !s.is_ascii() {
        return Err(B64Decode32Error::InvalidChar);
    }
    if !s.ends_with('=') {
        return Err(B64Decode32Error::BadPadding);
    }
    if s[..43].contains('=') {
        return Err(B64Decode32Error::BadPadding);
    }

    let mut out = [0u8; 32];
    let n = base64::engine::general_purpose::STANDARD
        .decode_slice(s.as_bytes(), &mut out)
        .map_err(|_| B64Decode32Error::InvalidChar)?;
    if n != 32 {
        return Err(B64Decode32Error::BadPadding);
    }
    Ok(out)
}

pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff: u8 = 0;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn read_le_u16(buf: &[u8], off: usize) -> Option<u16> {
    if off + 2 > buf.len() {
        return None;
    }
    Some(u16::from_le_bytes([buf[off], buf[off + 1]]))
}

fn read_le_u32(buf: &[u8], off: usize) -> Option<u32> {
    if off + 4 > buf.len() {
        return None;
    }
    Some(u32::from_le_bytes([
        buf[off],
        buf[off + 1],
        buf[off + 2],
        buf[off + 3],
    ]))
}

pub fn expk_extract_block(pack: &[u8], idx: u32) -> Result<ExpkBlockRef, ExpkErrorKind> {
    const HEADER_LEN: usize = 8 + 2 + 2 + 4 + 4;

    if pack.len() < HEADER_LEN {
        return Err(ExpkErrorKind::BadLen);
    }
    if &pack[0..8] != b"EXPKv1\0\0" {
        return Err(ExpkErrorKind::BadMagic);
    }

    let mut off = 8;
    let _ver = read_le_u16(pack, off).ok_or(ExpkErrorKind::Malformed)?;
    off += 2;
    off += 2; // reserved

    let manifest_len = read_le_u32(pack, off).ok_or(ExpkErrorKind::Malformed)? as usize;
    off += 4;
    let blocks_count = read_le_u32(pack, off).ok_or(ExpkErrorKind::Malformed)? as u32;
    off += 4;

    if idx >= blocks_count {
        return Err(ExpkErrorKind::OutOfRange);
    }

    let manifest_end = off
        .checked_add(manifest_len)
        .ok_or(ExpkErrorKind::Malformed)?;
    if manifest_end > pack.len() {
        return Err(ExpkErrorKind::Malformed);
    }
    off = manifest_end;

    for i in 0..blocks_count {
        if off + 12 + 4 > pack.len() {
            return Err(ExpkErrorKind::Malformed);
        }
        let mut nonce = [0u8; 12];
        nonce.copy_from_slice(&pack[off..off + 12]);
        off += 12;

        let ct_len = read_le_u32(pack, off).ok_or(ExpkErrorKind::Malformed)? as usize;
        off += 4;

        let ct_off = off;
        let ct_end = off.checked_add(ct_len).ok_or(ExpkErrorKind::Malformed)?;
        if ct_end > pack.len() {
            return Err(ExpkErrorKind::Malformed);
        }

        if i == idx {
            return Ok(ExpkBlockRef {
                nonce,
                ct_off,
                ct_len,
            });
        }

        off = ct_end;
    }

    Err(ExpkErrorKind::Malformed)
}
