#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Fuzz target: compare native expk_extract_block vs fallback.
    // We fuzz idx too (derived from bytes) to cover bounds.
    if data.is_empty() { return; }
    let idx = (data[0] as u32) % 64;
    let pack = &data[1..];

    let n = qcm_server::native::expk_extract_block(pack, idx);
    let f = qcm_server::native::fallback::expk_extract_block(pack, idx);

    match (n, f) {
        (Ok(a), Ok(b)) => {
            // Must agree on offsets/lengths; nonce is data from pack.
            assert_eq!(a.ct_off, b.ct_off);
            assert_eq!(a.ct_len, b.ct_len);
            assert_eq!(a.nonce, b.nonce);
        }
        (Err(ne), Err(fe)) => {
            // Both error is OK; kinds should usually agree (but tolerate NativeFailed).
            if ne.kind != qcm_server::native::ExpkErrorKind::NativeFailed {
                assert_eq!(ne.kind, fe);
            }
        }
        (Ok(_), Err(_)) | (Err(_), Ok(_)) => {
            // Divergence indicates a bug (native/fallback mismatch).
            panic!("native/fallback mismatch");
        }
    }
});
