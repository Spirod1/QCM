#include "qcm_native.h"
#include <string.h>

static uint16_t read_le_u16(const uint8_t* p) {
    return (uint16_t)p[0] | ((uint16_t)p[1] << 8);
}

static uint32_t read_le_u32(const uint8_t* p) {
    return (uint32_t)p[0]
        | ((uint32_t)p[1] << 8)
        | ((uint32_t)p[2] << 16)
        | ((uint32_t)p[3] << 24);
}

static int checked_add_size(size_t a, size_t b, size_t* out) {
    if (a > (SIZE_MAX - b)) return 0;
    *out = a + b;
    return 1;
}

int qcm_expk_extract_block(
    const uint8_t* pack, size_t pack_len,
    uint32_t block_index,
    uint8_t out_nonce12[12],
    uint64_t* out_ct_off,
    uint32_t* out_ct_len
) {
    if (!pack || !out_nonce12 || !out_ct_off || !out_ct_len) {
        return QCM_EXPK_MALFORMED;
    }

    const size_t header_len = 8 + 2 + 2 + 4 + 4; // 20 bytes
    if (pack_len < header_len) {
        return QCM_EXPK_BAD_LEN;
    }

    // MAGIC "EXPKv1\0\0"
    static const uint8_t magic[8] = {'E','X','P','K','v','1',0,0};
    if (memcmp(pack, magic, 8) != 0) {
        return QCM_EXPK_BAD_MAGIC;
    }

    size_t off = 8;
    // version (u16), reserved (u16)
    (void)read_le_u16(pack + off);
    off += 2;
    off += 2;

    uint32_t manifest_len_u32 = read_le_u32(pack + off);
    off += 4;
    uint32_t blocks_count_u32 = read_le_u32(pack + off);
    off += 4;

    size_t manifest_len = (size_t)manifest_len_u32;
    size_t blocks_count = (size_t)blocks_count_u32;
    (void)blocks_count;  // Suppress unused variable warning

    if (block_index >= blocks_count_u32) {
        return QCM_EXPK_OUT_OF_RANGE;
    }

    size_t manifest_end = 0;
    if (!checked_add_size(off, manifest_len, &manifest_end)) {
        return QCM_EXPK_MALFORMED;
    }
    if (manifest_end > pack_len) {
        return QCM_EXPK_MALFORMED;
    }
    off = manifest_end;

    // Iterate blocks sequentially (no allocations).
    for (uint32_t i = 0; i < blocks_count_u32; i++) {
        size_t need = 0;
        if (!checked_add_size(off, 12 + 4, &need)) {
            return QCM_EXPK_MALFORMED;
        }
        if (need > pack_len) {
            return QCM_EXPK_MALFORMED;
        }

        const uint8_t* nonce = pack + off;
        off += 12;

        uint32_t ct_len_u32 = read_le_u32(pack + off);
        off += 4;

        size_t ct_len = (size_t)ct_len_u32;
        size_t ct_end = 0;
        if (!checked_add_size(off, ct_len, &ct_end)) {
            return QCM_EXPK_MALFORMED;
        }
        if (ct_end > pack_len) {
            return QCM_EXPK_MALFORMED;
        }

        if (i == block_index) {
            memcpy(out_nonce12, nonce, 12);
            *out_ct_off = (uint64_t)off;
            *out_ct_len = (uint32_t)ct_len_u32;
            return QCM_EXPK_OK;
        }

        off = ct_end;
    }

    return QCM_EXPK_MALFORMED;
}
