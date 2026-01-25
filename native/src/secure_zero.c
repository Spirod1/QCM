#include <stdint.h>
#include <stddef.h>

// Secure memory zeroing that cannot be optimized away
// Uses volatile to prevent compiler optimization
__attribute__((noinline))
void secure_zero_c(uint8_t* ptr, size_t len) {
    if (!ptr) return;
    
    volatile uint8_t* vptr = (volatile uint8_t*)ptr;
    for (size_t i = 0; i < len; i++) {
        vptr[i] = 0;
    }
    
    // Memory barrier hint (compiler fence)
    __asm__ __volatile__("" ::: "memory");
}
