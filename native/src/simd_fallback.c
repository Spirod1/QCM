// native/src/simd_fallback.c
// Portable C fallback for non-Windows or non-AVX2 systems

#include <stddef.h>
#include <stdint.h>

#ifdef __AVX2__
#include <immintrin.h>
#endif

// Constant-time memory comparison (crypto-safe)
int simd_constant_time_compare(const void* s1, const void* s2, size_t n) {
    const uint8_t* p1 = (const uint8_t*)s1;
    const uint8_t* p2 = (const uint8_t*)s2;
    uint8_t result = 0;
    
    for (size_t i = 0; i < n; i++) {
        result |= p1[i] ^ p2[i];
    }
    
    return result;
}

// SIMD-optimized memcmp (non-constant-time, for non-crypto use)
int simd_memcmp_avx2(const void* s1, const void* s2, size_t n) {
#ifdef __AVX2__
    const uint8_t* p1 = (const uint8_t*)s1;
    const uint8_t* p2 = (const uint8_t*)s2;
    
    // Process 32-byte chunks
    while (n >= 32) {
        __m256i v1 = _mm256_loadu_si256((const __m256i*)p1);
        __m256i v2 = _mm256_loadu_si256((const __m256i*)p2);
        __m256i cmp = _mm256_cmpeq_epi8(v1, v2);
        int mask = _mm256_movemask_epi8(cmp);
        
        if (mask != (int)0xFFFFFFFF) {
            return 1;  // Not equal
        }
        
        p1 += 32;
        p2 += 32;
        n -= 32;
    }
    
    // Process remaining bytes
    for (size_t i = 0; i < n; i++) {
        if (p1[i] != p2[i]) return 1;
    }
    
    return 0;
#else
    // Scalar fallback
    const uint8_t* p1 = (const uint8_t*)s1;
    const uint8_t* p2 = (const uint8_t*)s2;
    
    for (size_t i = 0; i < n; i++) {
        if (p1[i] != p2[i]) return 1;
    }
    
    return 0;
#endif
}

// SIMD XOR operation
void simd_xor_avx2(void* dst, const void* src, size_t n) {
#ifdef __AVX2__
    uint8_t* d = (uint8_t*)dst;
    const uint8_t* s = (const uint8_t*)src;
    
    // Process 32-byte chunks
    while (n >= 32) {
        __m256i vd = _mm256_loadu_si256((const __m256i*)d);
        __m256i vs = _mm256_loadu_si256((const __m256i*)s);
        __m256i result = _mm256_xor_si256(vd, vs);
        _mm256_storeu_si256((__m256i*)d, result);
        
        d += 32;
        s += 32;
        n -= 32;
    }
    
    // Process remaining bytes
    for (size_t i = 0; i < n; i++) {
        d[i] ^= s[i];
    }
#else
    uint8_t* d = (uint8_t*)dst;
    const uint8_t* s = (const uint8_t*)src;
    
    for (size_t i = 0; i < n; i++) {
        d[i] ^= s[i];
    }
#endif
}

// Check if AVX2 is available at runtime
int simd_has_avx2(void) {
#if defined(__AVX2__)
    return 1;
#elif defined(_MSC_VER)
    int cpuInfo[4];
    __cpuidex(cpuInfo, 7, 0);
    return (cpuInfo[1] & (1 << 5)) != 0;  // AVX2 bit
#elif defined(__GNUC__) || defined(__clang__)
    return __builtin_cpu_supports("avx2");
#else
    return 0;
#endif
}
