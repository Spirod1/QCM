# Native hot-paths (C + ASM)

This directory provides minimal, auditable primitives used on the server hot-paths.

Rules (CDC):
- No business logic, no scoring, no auth decisions here.
- C provides strict, allocation-free primitives called via stable ABI (FFI).
- ASM is limited to micro-routines only (x86_64), with portable fallback.

## SIMD Optimizations

The following SIMD implementations are available for performance-critical operations:

| Function | C Fallback | AVX2 | AVX-512 | Speedup |
|----------|------------|------|---------|---------|
| ct_eq_32 | ✓ | ✓ | ✓ | ~2-3x |
| b64_decode_32 | ✓ | ✓ (skeleton) | - | TBD |

### Architecture

The library uses **runtime CPU detection** to automatically select the best implementation:

1. **CPU Detection**: On first use, `qcm_detect_cpu_features()` queries CPUID to detect available SIMD extensions
2. **Runtime Dispatch**: Functions like `qcm_ct_eq_32()` automatically choose:
   - AVX-512 implementation (if available)
   - AVX2 implementation (if available)
   - C fallback (always available)
3. **Constant-Time Guarantee**: All implementations maintain constant-time behavior for cryptographic safety

### CPU Feature Detection

Runtime detection via CPUID:
- **AVX2**: CPUID.07H:EBX[bit 5]
- **AVX-512F**: CPUID.07H:EBX[bit 16]
- **AVX-512VL**: CPUID.07H:EBX[bit 31]
- **AVX-512BW**: CPUID.07H:EBX[bit 30]

Functions:
- `qcm_detect_cpu_features()` - Detect and cache CPU features
- `qcm_cpu_has_avx2()` - Check for AVX2 support
- `qcm_cpu_has_avx512()` - Check for full AVX-512 support (F+VL+BW)

## Building

### With Cargo (Recommended)

```bash
# Build with SIMD optimizations (default)
cargo build --features native_asm

# Build without SIMD (C fallback only)
cargo build --features native_c --no-default-features
```

### Standalone with Make

```bash
cd native

# Build with ASM support (requires NASM)
make ENABLE_ASM=1

# Build without ASM (C only)
make ENABLE_ASM=0

# Build and run tests
make test

# Clean build artifacts
make clean
```

### Requirements

- **GCC/Clang**: C11 compiler
- **NASM**: v2.14+ (for assembly compilation)
- **x86_64 CPU**: Assembly implementations are x86-64 only

## Testing

```bash
# Via Makefile
cd native && make test

# Manual test compilation
gcc -O3 -std=c11 -Iinclude -DQCM_NATIVE_ASM \
    src/*.c tests/test_simd.c \
    simd_ct_eq_32.o simd_base64.o \
    -o test_simd && ./test_simd
```

## Files

```
native/
├── include/
│   └── qcm_native.h          # Public API
├── src/
│   ├── base64_32.c           # Base64 decode (C)
│   ├── ct_eq.c               # Constant-time compare (C + dispatch)
│   ├── expk.c                # EXPK pack parser
│   ├── cpuid_detect.c        # CPU feature detection
│   ├── simd_ct_eq_32.asm     # AVX2/AVX-512 constant-time compare
│   └── simd_base64.asm       # AVX2 Base64 decode (skeleton)
├── tests/
│   └── test_simd.c           # Test suite
├── Makefile                  # Standalone build
└── README.md                 # This file
```

## Platform Support

| Platform | Status | Notes |
|----------|--------|-------|
| Linux x86_64 | ✓ Full | AVX2, AVX-512, C fallback |
| macOS x86_64 | ✓ Full | AVX2, C fallback (AVX-512 rare) |
| Windows x64 | ⚠ Partial | C fallback (MASM support TODO) |
| ARM64 | ✓ C only | No SIMD (NEON support TODO) |

### Windows Support (Future Work)

For Windows x64 with MASM/ML64:
- Create `simd_ct_eq_32_win.asm` with MASM syntax
- Update `build.rs` to detect Windows and use ML64
- Assembly syntax differences:
  - NASM: `section .text`, `global func`
  - MASM: `.CODE`, `PUBLIC func`, `func PROC`

## Performance Notes

- **AVX2** provides ~2-3x speedup for 32-byte operations
- **AVX-512** may not always be faster due to:
  - Frequency scaling (some CPUs downclock with AVX-512)
  - Limited availability (mostly server/HEDT chips)
- **Runtime dispatch** adds negligible overhead (~1-2 cycles)

## Security

All implementations maintain **constant-time** behavior:
- No data-dependent branches
- No data-dependent memory accesses
- Protected against timing side-channels

The assembly code is auditable and minimal (<100 lines per function).

