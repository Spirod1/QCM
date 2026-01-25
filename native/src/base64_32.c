#include "qcm_native.h"

// Map ASCII char to base64 sextet. 0xFF means invalid.
static uint8_t b64_val(unsigned char c) {
    if (c >= 'A' && c <= 'Z') return (uint8_t)(c - 'A');
    if (c >= 'a' && c <= 'z') return (uint8_t)(26 + (c - 'a'));
    if (c >= '0' && c <= '9') return (uint8_t)(52 + (c - '0'));
    if (c == '+') return 62;
    if (c == '/') return 63;
    return 0xFF;
}

int qcm_b64_std_decode_32(const char* in, size_t in_len, uint8_t out32[32]) {
    if (!in || !out32) return QCM_B64_INVALID_CHAR;

    // 32 bytes => 44 base64 chars with exactly one '=' padding.
    if (in_len != 44) return QCM_B64_BAD_LEN;

    // Must be final '=' only, and no '=' elsewhere.
    if (in[43] != '=') return QCM_B64_BAD_PADDING;
    for (size_t i = 0; i < 43; i++) {
        if (in[i] == '=') return QCM_B64_BAD_PADDING;
    }

    size_t out_i = 0;

    // Decode first 10 full quartets -> 30 bytes.
    for (size_t q = 0; q < 10; q++) {
        size_t i = q * 4;
        uint8_t a = b64_val((unsigned char)in[i + 0]);
        uint8_t b = b64_val((unsigned char)in[i + 1]);
        uint8_t c = b64_val((unsigned char)in[i + 2]);
        uint8_t d = b64_val((unsigned char)in[i + 3]);
        if ((a | b | c | d) == 0xFF) return QCM_B64_INVALID_CHAR;

        out32[out_i + 0] = (uint8_t)((a << 2) | (b >> 4));
        out32[out_i + 1] = (uint8_t)(((b & 0x0F) << 4) | (c >> 2));
        out32[out_i + 2] = (uint8_t)(((c & 0x03) << 6) | d);
        out_i += 3;
    }

    // Last quartet encodes 2 bytes: xxx=
    {
        uint8_t a = b64_val((unsigned char)in[40]);
        uint8_t b = b64_val((unsigned char)in[41]);
        uint8_t c = b64_val((unsigned char)in[42]);
        if ((a | b | c) == 0xFF) return QCM_B64_INVALID_CHAR;

        out32[out_i + 0] = (uint8_t)((a << 2) | (b >> 4));
        out32[out_i + 1] = (uint8_t)(((b & 0x0F) << 4) | (c >> 2));

        // Strict padding: the unused low 2 bits of c must be zero when one '='.
        if ((c & 0x03) != 0) return QCM_B64_BAD_PADDING;
        out_i += 2;
    }

    return (out_i == 32) ? QCM_B64_OK : QCM_B64_BAD_PADDING;
}
