#ifndef QCM_NATIVE_H
#define QCM_NATIVE_H

#include <stddef.h>
#include <stdint.h>

// =====================
// Compiler compatibility macros
// =====================
#if defined(_MSC_VER)
    // Microsoft Visual C++
    #define QCM_NOINLINE __declspec(noinline)
    #define QCM_MEMORY_BARRIER() _ReadWriteBarrier()
    #include <intrin.h>
#elif defined(__GNUC__) || defined(__clang__)
    // GCC / Clang
    #define QCM_NOINLINE __attribute__((noinline))
    #define QCM_MEMORY_BARRIER() __asm__ __volatile__("" ::: "memory")
#else
    #define QCM_NOINLINE
    #define QCM_MEMORY_BARRIER() ((void)0)
#endif

#ifdef __cplusplus
extern "C" {
#endif

// Return codes for qcm_b64_std_decode_32.
#define QCM_B64_OK 0
#define QCM_B64_BAD_LEN 1
#define QCM_B64_INVALID_CHAR 2
#define QCM_B64_BAD_PADDING 3

// Strict standard Base64 decode producing exactly 32 bytes.
// No allocations. Returns 0 on success, non-zero error code otherwise.
int qcm_b64_std_decode_32(const char* in, size_t in_len, uint8_t out32[32]);

// Constant-time compare (32 bytes). Returns 1 if equal, 0 otherwise.
int qcm_ct_eq_32(const uint8_t* a, const uint8_t* b);

// Constant-time comparison for arbitrary length bytes
int ct_compare_bytes(const uint8_t* a, const uint8_t* b, size_t len);

// Constant-time comparison for 32-byte values (optimized)
int ct_compare_32(const uint8_t* a, const uint8_t* b);

// Secure memory zeroing (cannot be optimized away)
void secure_zero_c(uint8_t* ptr, size_t len);

// Bloom filter for anti-replay (nonce deduplication)
int bloom_check_and_set(const uint8_t* nonce, size_t len);
void bloom_reset(void);

// =====================
// CPU feature detection
// =====================
#include <stdbool.h>

// Detect CPU SIMD features (called automatically, but can be called explicitly)
void qcm_detect_cpu_features(void);

// Check for AVX2 support
bool qcm_cpu_has_avx2(void);

// Check for AVX-512 support (F, VL, BW extensions)
bool qcm_cpu_has_avx512(void);

// =====================
// ASM implementations (when available)
// =====================
#ifdef QCM_NATIVE_ASM
// AVX2 implementation of constant-time 32-byte comparison
int qcm_ct_eq_32_avx2(const uint8_t* a, const uint8_t* b);

// AVX-512 implementation of constant-time 32-byte comparison
int qcm_ct_eq_32_avx512(const uint8_t* a, const uint8_t* b);

// AVX2 implementation of Base64 decode (32 bytes output)
int qcm_b64_decode_32_avx2(const char* in, size_t in_len, uint8_t out32[32]);

// AVX2 constant-time token comparison (up to 64 bytes)
int simd_ct_cmp_token_64(const uint8_t* a, const uint8_t* b, size_t len);

// AVX2 secure memory zeroing
void simd_secure_zero(uint8_t* ptr, size_t len);

// AVX2 HMAC verification (32 bytes)
int simd_hmac_verify_32(const uint8_t* computed_hmac, const uint8_t* provided_tag);
#endif

// =====================
// EXPK v1 parsing / extraction (no allocations)
// Return codes for qcm_expk_extract_block.
#define QCM_EXPK_OK 0
#define QCM_EXPK_BAD_MAGIC 1
#define QCM_EXPK_BAD_LEN 2
#define QCM_EXPK_OUT_OF_RANGE 3
#define QCM_EXPK_MALFORMED 4

// Extract block metadata for EXPK v1 packs.
// - Validates bounds strictly.
// - Does not return pointers; returns ciphertext offset+len so Rust can slice.
// Returns 0 on success, non-zero error code otherwise.
int qcm_expk_extract_block(
    const uint8_t* pack, size_t pack_len,
    uint32_t block_index,
    uint8_t out_nonce12[12],
    uint64_t* out_ct_off,
    uint32_t* out_ct_len
);

#ifdef __cplusplus
} // extern "C"
#endif

#endif // QCM_NATIVE_H
