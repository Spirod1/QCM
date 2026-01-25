; native/src/simd_memcmp.asm
; SIMD-optimized memory comparison using AVX2
; For Windows x64 calling convention

.code

; int simd_memcmp_avx2(const void* s1, const void* s2, size_t n)
; Arguments: rcx = s1, rdx = s2, r8 = n
; Returns: 0 if equal, non-zero if different
simd_memcmp_avx2 PROC
    ; Check if AVX2 is available (caller should verify)
    ; Check minimum size for SIMD (32 bytes)
    cmp r8, 32
    jl .scalar_compare
    
    ; Save non-volatile registers
    push rbx
    push rsi
    push rdi
    
    mov rsi, rcx        ; s1
    mov rdi, rdx        ; s2
    mov rcx, r8         ; n
    
    ; Process 32-byte chunks with AVX2
.avx2_loop:
    cmp rcx, 32
    jl .avx2_remainder
    
    vmovdqu ymm0, [rsi]
    vmovdqu ymm1, [rdi]
    vpcmpeqb ymm2, ymm0, ymm1
    vpmovmskb eax, ymm2
    cmp eax, 0FFFFFFFFh
    jne .not_equal
    
    add rsi, 32
    add rdi, 32
    sub rcx, 32
    jmp .avx2_loop

.avx2_remainder:
    ; Process remaining bytes (< 32)
    test rcx, rcx
    jz .equal
    
.remainder_loop:
    mov al, [rsi]
    cmp al, [rdi]
    jne .not_equal
    inc rsi
    inc rdi
    dec rcx
    jnz .remainder_loop

.equal:
    xor eax, eax
    vzeroupper
    pop rdi
    pop rsi
    pop rbx
    ret

.not_equal:
    mov eax, 1
    vzeroupper
    pop rdi
    pop rsi
    pop rbx
    ret

.scalar_compare:
    ; Fallback for small buffers (< 32 bytes)
    test r8, r8
    jz .scalar_equal
    
.scalar_loop:
    mov al, [rcx]
    cmp al, [rdx]
    jne .scalar_not_equal
    inc rcx
    inc rdx
    dec r8
    jnz .scalar_loop

.scalar_equal:
    xor eax, eax
    ret

.scalar_not_equal:
    mov eax, 1
    ret
simd_memcmp_avx2 ENDP


; void simd_xor_avx2(void* dst, const void* src, size_t n)
; XOR two buffers using AVX2
; Arguments: rcx = dst, rdx = src, r8 = n
simd_xor_avx2 PROC
    cmp r8, 32
    jl .xor_scalar
    
.xor_avx2_loop:
    cmp r8, 32
    jl .xor_remainder
    
    vmovdqu ymm0, [rcx]
    vmovdqu ymm1, [rdx]
    vpxor ymm2, ymm0, ymm1
    vmovdqu [rcx], ymm2
    
    add rcx, 32
    add rdx, 32
    sub r8, 32
    jmp .xor_avx2_loop

.xor_remainder:
    test r8, r8
    jz .xor_done
    
.xor_remainder_loop:
    mov al, [rdx]
    xor [rcx], al
    inc rcx
    inc rdx
    dec r8
    jnz .xor_remainder_loop

.xor_done:
    vzeroupper
    ret

.xor_scalar:
    test r8, r8
    jz .xor_scalar_done
    
.xor_scalar_loop:
    mov al, [rdx]
    xor [rcx], al
    inc rcx
    inc rdx
    dec r8
    jnz .xor_scalar_loop

.xor_scalar_done:
    ret
simd_xor_avx2 ENDP


; int simd_constant_time_compare(const void* s1, const void* s2, size_t n)
; Constant-time comparison (no early exit) for crypto
; Arguments: rcx = s1, rdx = s2, r8 = n
simd_constant_time_compare PROC
    push rbx                 ; Save rbx (callee-saved)
    xor eax, eax             ; result accumulator
    test r8, r8
    jz .ct_done
    
.ct_loop:
    movzx ebx, byte ptr [rcx]
    xor bl, [rdx]
    or al, bl
    inc rcx
    inc rdx
    dec r8
    jnz .ct_loop

.ct_done:
    ; Return 0 if equal, non-zero otherwise
    pop rbx                  ; Restore rbx
    ret
simd_constant_time_compare ENDP

END
