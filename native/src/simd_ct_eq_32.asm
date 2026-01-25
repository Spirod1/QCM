; =============================================================================
; Constant-time 32-byte comparison - AVX2 and AVX-512 implementations
; Author: QCM Project
; License: MIT
; =============================================================================

default rel

; Mark stack as non-executable (security)
section .note.GNU-stack noalloc noexec nowrite progbits

section .text

; -----------------------------------------------------------------------------
; AVX2 implementation (256-bit)
; int qcm_ct_eq_32_avx2(const uint8_t* a, const uint8_t* b)
; Arguments: rdi = a, rsi = b (System V AMD64 ABI)
; Returns: 1 if equal, 0 otherwise (constant-time)
; -----------------------------------------------------------------------------
global qcm_ct_eq_32_avx2
qcm_ct_eq_32_avx2:
    ; Null pointer check (not constant-time, but security requirement)
    test rdi, rdi
    jz .return_zero
    test rsi, rsi
    jz .return_zero
    
    ; Load 32 bytes from each array (single AVX2 load)
    vmovdqu ymm0, [rdi]
    vmovdqu ymm1, [rsi]
    
    ; XOR to find differences (0 = same, non-zero = different)
    vpxor ymm2, ymm0, ymm1
    
    ; Test if all zeros - sets ZF if ymm2 AND ymm2 == 0
    vptest ymm2, ymm2
    
    ; Convert ZF to return value (1 if equal, 0 if different)
    setz al
    movzx eax, al
    
    ; Clean up upper YMM bits (AVX/SSE transition penalty)
    vzeroupper
    ret

.return_zero:
    xor eax, eax
    ret

; -----------------------------------------------------------------------------
; AVX-512 implementation (512-bit, but we only need 256-bit for 32 bytes)
; Uses AVX-512VL for better performance on smaller data
; int qcm_ct_eq_32_avx512(const uint8_t* a, const uint8_t* b)
; -----------------------------------------------------------------------------
global qcm_ct_eq_32_avx512
qcm_ct_eq_32_avx512:
    test rdi, rdi
    jz .avx512_return_zero
    test rsi, rsi
    jz .avx512_return_zero
    
    ; Load and compare in one operation using AVX-512
    vmovdqu ymm0, [rdi]
    vmovdqu ymm1, [rsi]
    
    ; Compare bytes, result in mask register
    vpcmpeqb k1, ymm0, ymm1
    
    ; Check if all 32 bytes matched (k1 should be 0xFFFFFFFF)
    kmovd eax, k1
    cmp eax, 0xFFFFFFFF
    sete al
    movzx eax, al
    
    vzeroupper
    ret

.avx512_return_zero:
    xor eax, eax
    ret
