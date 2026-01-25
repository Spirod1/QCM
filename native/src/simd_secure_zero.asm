; Secure memory zeroing that cannot be optimized away
; Uses memory barriers to prevent compiler/CPU reordering
; NASM x86-64 Linux ELF64 format

section .text
global simd_secure_zero

; void simd_secure_zero(uint8_t* ptr, size_t len)
; RDI = ptr, RSI = len
simd_secure_zero:
    push rdi
    mov rcx, rsi
    
    ; Zero with AVX2 for large blocks
    cmp rcx, 32
    jl .small
    
    vpxor ymm0, ymm0, ymm0
.loop32:
    vmovdqu [rdi], ymm0
    add rdi, 32
    sub rcx, 32
    cmp rcx, 32
    jge .loop32
    
.small:
    ; Zero remaining bytes
    test rcx, rcx
    jz .done
    xor eax, eax
.loop1:
    mov byte [rdi], al
    inc rdi
    dec rcx
    jnz .loop1

.done:
    ; Memory barrier - ensure writes complete
    mfence
    vzeroupper
    pop rdi
    ret
