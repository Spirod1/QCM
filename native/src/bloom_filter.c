#include <stdint.h>
#include <string.h>

#define BLOOM_SIZE (1 << 20)  // 1M bits = 128KB
#define BLOOM_HASHES 7

static uint8_t bloom_filter[BLOOM_SIZE / 8] = {0};

// MurmurHash3 finalizer for bloom hashing
static inline uint32_t murmur_finalize(uint32_t h) {
    h ^= h >> 16;
    h *= 0x85ebca6b;
    h ^= h >> 13;
    h *= 0xc2b2ae35;
    h ^= h >> 16;
    return h;
}

// Check if nonce was seen (and mark it)
// Returns 1 if DEFINITELY new, 0 if POSSIBLY seen
int bloom_check_and_set(const uint8_t* nonce, size_t len) {
    if (!nonce) return 0;
    
    uint32_t h1 = 0x12345678;
    uint32_t h2 = 0x87654321;
    
    // Simple hash of nonce
    for (size_t i = 0; i < len; i++) {
        h1 = h1 * 31 + nonce[i];
        h2 = h2 * 37 + nonce[i];
    }
    
    int all_set = 1;
    
    for (int i = 0; i < BLOOM_HASHES; i++) {
        uint32_t hash = murmur_finalize(h1 + i * h2);
        uint32_t idx = hash % BLOOM_SIZE;
        uint32_t byte_idx = idx / 8;
        uint8_t bit_mask = 1 << (idx % 8);
        
        if (!(bloom_filter[byte_idx] & bit_mask)) {
            all_set = 0;
        }
        bloom_filter[byte_idx] |= bit_mask;
    }
    
    return !all_set;  // 1 if new, 0 if possibly seen
}

// Reset bloom filter (call periodically)
void bloom_reset(void) {
    memset(bloom_filter, 0, sizeof(bloom_filter));
}
