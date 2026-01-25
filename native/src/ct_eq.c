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
