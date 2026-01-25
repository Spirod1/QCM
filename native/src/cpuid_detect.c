#include <stdint.h>
#include <stdbool.h>

typedef struct {
    bool has_avx2;
    bool has_avx512f;
    bool has_avx512vl;
    bool has_avx512bw;
} CpuFeatures;

static CpuFeatures g_cpu_features = {0};
static bool g_cpu_detected = false;

void qcm_detect_cpu_features(void) {
    if (g_cpu_detected) return;
    
    uint32_t eax, ebx, ecx, edx;
    
    // Check for AVX2 (CPUID.07H:EBX.AVX2[bit 5])
    __asm__ __volatile__(
        "cpuid"
        : "=a"(eax), "=b"(ebx), "=c"(ecx), "=d"(edx)
        : "a"(7), "c"(0)
    );
    
    g_cpu_features.has_avx2 = (ebx >> 5) & 1;
    g_cpu_features.has_avx512f = (ebx >> 16) & 1;
    g_cpu_features.has_avx512vl = (ebx >> 31) & 1;
    g_cpu_features.has_avx512bw = (ebx >> 30) & 1;
    
    g_cpu_detected = true;
}

bool qcm_cpu_has_avx2(void) {
    if (!g_cpu_detected) qcm_detect_cpu_features();
    return g_cpu_features.has_avx2;
}

bool qcm_cpu_has_avx512(void) {
    if (!g_cpu_detected) qcm_detect_cpu_features();
    return g_cpu_features.has_avx512f && 
           g_cpu_features.has_avx512vl && 
           g_cpu_features.has_avx512bw;
}
