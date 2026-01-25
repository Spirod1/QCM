#include "qcm_native.h"

// C fallback (constant-time)
static int qcm_ct_eq_32_c(const uint8_t* a, const uint8_t* b) {
    if (!a || !b) return 0;
    uint8_t diff = 0;
    for (size_t i = 0; i < 32; i++) {
        diff |= (uint8_t)(a[i] ^ b[i]);
    }
    return diff == 0 ? 1 : 0;
}

int qcm_ct_eq_32(const uint8_t* a, const uint8_t* b) {
#ifdef QCM_NATIVE_ASM
    // Runtime dispatch based on CPU features
    if (qcm_cpu_has_avx512()) {
        return qcm_ct_eq_32_avx512(a, b);
    }
    if (qcm_cpu_has_avx2()) {
        return qcm_ct_eq_32_avx2(a, b);
    }
#endif
    // Fallback to C implementation
    return qcm_ct_eq_32_c(a, b);
}

// Constant-time comparison for arbitrary length
// Returns 1 if equal, 0 otherwise
__attribute__((noinline))
int ct_compare_bytes(const uint8_t* a, const uint8_t* b, size_t len) {
    if (!a || !b) return 0;
    volatile uint8_t diff = 0;
    for (size_t i = 0; i < len; i++) {
        diff |= a[i] ^ b[i];
    }
    // Convert to 0 or 1 in constant time
    diff |= diff >> 4;
    diff |= diff >> 2;
    diff |= diff >> 1;
    return (diff & 1) ^ 1;
}

// Constant-time comparison for 32-byte values (tokens, hashes)
__attribute__((noinline))
int ct_compare_32(const uint8_t* a, const uint8_t* b) {
    if (!a || !b) return 0;
    volatile uint64_t diff = 0;
    const uint64_t* a64 = (const uint64_t*)a;
    const uint64_t* b64 = (const uint64_t*)b;
    
    diff |= a64[0] ^ b64[0];
    diff |= a64[1] ^ b64[1];
    diff |= a64[2] ^ b64[2];
    diff |= a64[3] ^ b64[3];
    
    // Constant-time zero check
    diff |= diff >> 32;
    diff |= diff >> 16;
    diff |= diff >> 8;
    diff |= diff >> 4;
    diff |= diff >> 2;
    diff |= diff >> 1;
    return ((diff & 1) ^ 1);
}
