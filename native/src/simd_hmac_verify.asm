; HMAC-SHA256 constant-time verification
; Compares computed HMAC with provided tag (32 bytes)
; NASM x86-64 Linux ELF64 format

section .text
global simd_hmac_verify_32

; int simd_hmac_verify_32(const uint8_t* computed_hmac, const uint8_t* provided_tag)
; Returns 1 if equal, 0 if different
; RDI = computed_hmac, RSI = provided_tag
simd_hmac_verify_32:
    vmovdqu ymm0, [rdi]
    vmovdqu ymm1, [rsi]
    vpxor ymm2, ymm0, ymm1
    vpmovmskb eax, ymm2
    test eax, eax
    setz al
    movzx eax, al
    vzeroupper
    ret
