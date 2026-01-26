#include "qcm_native.h"

typedef struct {
    bool has_avx2;
    bool has_avx512f;
    bool has_avx512vl;
    bool has_avx512bw;
} CpuFeatures;

static CpuFeatures g_cpu_features = {0};
static bool g_cpu_detected = false;

#if defined(_MSC_VER)
    #include <intrin.h>
    static void cpuid(int info[4], int leaf, int subleaf) {
        __cpuidex(info, leaf, subleaf);
    }
#elif defined(__GNUC__) || defined(__clang__)
    #include <cpuid.h>
    static void cpuid(int info[4], int leaf, int subleaf) {
        __cpuid_count(leaf, subleaf, info[0], info[1], info[2], info[3]);
    }
#else
    static void cpuid(int info[4], int leaf, int subleaf) {
        (void)leaf; (void)subleaf;
        info[0] = info[1] = info[2] = info[3] = 0;
    }
#endif

void qcm_detect_cpu_features(void) {
    if (g_cpu_detected) return;
    
    int info[4];
    cpuid(info, 7, 0);
    
    int ebx = info[1];
    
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
