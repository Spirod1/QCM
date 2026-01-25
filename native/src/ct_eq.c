#include "qcm_native.h"

static int qcm_ct_eq_32_c(const uint8_t* a, const uint8_t* b) {
    if (!a || !b) return 0;
    uint8_t diff = 0;
    for (size_t i = 0; i < 32; i++) {
        diff |= (uint8_t)(a[i] ^ b[i]);
    }
    return diff == 0 ? 1 : 0;
}

#ifdef QCM_NATIVE_ASM
// Implemented in Rust via asm!/#[no_mangle] (Rust -> C -> ASM chain).
extern int qcm_ct_eq_32_asm(const uint8_t* a, const uint8_t* b);
#endif

int qcm_ct_eq_32(const uint8_t* a, const uint8_t* b) {
#ifdef QCM_NATIVE_ASM
    return qcm_ct_eq_32_asm(a, b);
#else
    return qcm_ct_eq_32_c(a, b);
#endif
}
