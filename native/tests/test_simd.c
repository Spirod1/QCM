#include <stdio.h>
#include <string.h>
#include <assert.h>
#include "../include/qcm_native.h"

void test_ct_eq_32(void) {
    uint8_t a[32], b[32];
    
    // Test equal
    memset(a, 0x42, 32);
    memset(b, 0x42, 32);
    assert(qcm_ct_eq_32(a, b) == 1);
    printf("  ✓ Equal arrays test passed\n");
    
    // Test different (single bit)
    b[15] ^= 0x01;
    assert(qcm_ct_eq_32(a, b) == 0);
    printf("  ✓ Different arrays test passed\n");
    
    // Reset for next test
    b[15] ^= 0x01;
    assert(qcm_ct_eq_32(a, b) == 1);
    
    // Test different at start
    a[0] = 0x00;
    assert(qcm_ct_eq_32(a, b) == 0);
    a[0] = 0x42;
    
    // Test different at end
    a[31] = 0x00;
    assert(qcm_ct_eq_32(a, b) == 0);
    a[31] = 0x42;
    
    // Test null pointers
    assert(qcm_ct_eq_32(NULL, b) == 0);
    assert(qcm_ct_eq_32(a, NULL) == 0);
    printf("  ✓ Null pointer test passed\n");
    
    printf("✓ All ct_eq_32 tests passed\n");
}

void test_cpu_detection(void) {
    qcm_detect_cpu_features();
    printf("CPU Features:\n");
    printf("  AVX2:     %s\n", qcm_cpu_has_avx2() ? "yes" : "no");
    printf("  AVX-512:  %s\n", qcm_cpu_has_avx512() ? "yes" : "no");
    
    // Run detection again to test caching
    qcm_detect_cpu_features();
    printf("  (Repeated detection works)\n");
}

void test_base64_decode(void) {
    // Test with valid 44-char input (32 bytes output)
    const char* input = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    uint8_t output[32];
    
    int result = qcm_b64_std_decode_32(input, 44, output);
    assert(result == QCM_B64_OK);
    
    // All zeros should decode to all zeros
    for (int i = 0; i < 32; i++) {
        assert(output[i] == 0x00);
    }
    printf("✓ Base64 decode test passed\n");
}

int main(void) {
    printf("=================================\n");
    printf("QCM Native SIMD Test Suite\n");
    printf("=================================\n\n");
    
    test_cpu_detection();
    printf("\n");
    
    test_ct_eq_32();
    printf("\n");
    
    test_base64_decode();
    printf("\n");
    
    printf("=================================\n");
    printf("All SIMD tests passed!\n");
    printf("=================================\n");
    return 0;
}
