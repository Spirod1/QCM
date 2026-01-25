; Constant-time token comparison (64 bytes max) using AVX2
; Prevents timing attacks on session tokens, CSRF tokens, HMAC signatures
; NASM x86-64 Linux ELF64 format

section .text
global simd_ct_cmp_token_64

; int simd_ct_cmp_token_64(const uint8_t* a, const uint8_t* b, size_t len)
; Returns 1 if equal, 0 if different
; RDI = ptr1, RSI = ptr2, RDX = len (max 64)
simd_ct_cmp_token_64:
    xor eax, eax          ; result accumulator
    vpxor ymm0, ymm0, ymm0 ; zero accumulator
    
    ; Load and XOR first 32 bytes
    vmovdqu ymm1, [rdi]
    vmovdqu ymm2, [rsi]
    vpxor ymm0, ymm1, ymm2
    
    ; Load and XOR second 32 bytes if len > 32
    cmp rdx, 32
    jle .check
    vmovdqu ymm1, [rdi+32]
    vmovdqu ymm2, [rsi+32]
    vpxor ymm3, ymm1, ymm2
    vpor ymm0, ymm0, ymm3
    
.check:
    ; Reduce to single byte (0 = equal)
    vpmovmskb eax, ymm0
    test eax, eax
    setz al
    movzx eax, al
    vzeroupper
    ret
