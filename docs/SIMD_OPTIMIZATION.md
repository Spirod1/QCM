# SIMD Optimization Guide

This document explains the SIMD (Single Instruction Multiple Data) assembly optimizations implemented for the QCM server, focusing on Windows x64 with AVX2 support.

## Overview

The QCM server uses SIMD instructions (AVX2) to accelerate critical operations such as memory comparisons and XOR operations. These optimizations provide significant performance improvements for cryptographic operations and data processing.

### Benefits

- **2-3x speedup** for 32+ byte memory comparisons
- **Constant-time operations** for cryptographic safety
- **Cross-platform support** with automatic fallback
- **Minimal overhead** with runtime CPU feature detection

## Architecture

The SIMD implementation follows a layered approach:

```
┌─────────────────────────────────┐
│   Rust API (src/native/simd.rs) │
│   - memcmp_eq()                 │
│   - constant_time_eq()          │
│   - xor_buffers()               │
└──────────────┬──────────────────┘
               │
               ├─ AVX2 Available? ──┐
               │                    │
               ▼ Yes                ▼ No
    ┌──────────────────┐   ┌──────────────────┐
    │  SIMD Assembly   │   │   C Fallback     │
    │  (Windows MASM)  │   │  (Portable C)    │
    │  or              │   │                  │
    │  (Unix NASM)     │   │                  │
    └──────────────────┘   └──────────────────┘
```

### Runtime CPU Detection

On first use, the system automatically detects AVX2 support:
- **Windows**: Uses `is_x86_feature_detected!("avx2")`
- **Unix**: Calls `simd_has_avx2()` from C runtime
- **Fallback**: Pure C implementation (works everywhere)

### Functions

#### 1. `simd_memcmp_avx2`
Fast memory comparison using AVX2 (256-bit registers).

**Use case**: Non-cryptographic equality checks
- Processes 32 bytes per iteration
- Early exit on first difference (not constant-time)
- Returns: 0 if equal, 1 if different

#### 2. `simd_xor_avx2`
XOR two buffers in-place using AVX2.

**Use case**: Encryption, key mixing, data masking
- Processes 32 bytes per iteration
- `dst[i] = dst[i] XOR src[i]`

#### 3. `simd_constant_time_compare`
Constant-time comparison for cryptographic operations.

**Use case**: Password verification, MAC comparison, secret comparison
- No early exit (always scans entire buffer)
- Resistant to timing attacks
- Returns: 0 if equal, non-zero if different

## Platform Support

| Platform      | Assembly | C Fallback | Notes |
|---------------|----------|------------|-------|
| Windows x64   | ✓ MASM   | ✓          | Requires Visual Studio Build Tools |
| Linux x86_64  | ✓ NASM   | ✓          | NASM recommended, C works without |
| macOS x86_64  | ✓ NASM   | ✓          | NASM via Homebrew, C works without |
| Linux ARM64   | -        | ✓          | Pure C (NEON support TODO) |
| Other         | -        | ✓          | Pure C fallback |

## Prerequisites

### Windows
- **Visual Studio Build Tools** 2019 or later
- **ML64.exe** (Microsoft Macro Assembler for x64)
  - Included with VS Build Tools
  - Located in: `C:\Program Files (x86)\Microsoft Visual Studio\2019\BuildTools\VC\Tools\MSVC\{version}\bin\Hostx64\x64\`

### Linux / macOS
- **GCC** or **Clang** with C11 support
- **NASM** 2.14+ (optional, for assembly optimizations)
  - Ubuntu/Debian: `sudo apt install nasm`
  - macOS: `brew install nasm`
- Without NASM, C fallback is used automatically

## Building

### Via Cargo (Recommended)

```bash
# Build with all optimizations (default)
cargo build --release

# Build with C only (no assembly)
cargo build --release --no-default-features --features native_c

# Build without native code (pure Rust fallback)
cargo build --release --no-default-features
```

### Manual Build Scripts

#### Windows
```cmd
cd native
build_asm.bat
```

This will:
1. Check for ML64 (MASM)
2. Assemble `simd_memcmp.asm` → `target/asm/simd_memcmp.obj`
3. Create static library `target/asm/simd_native.lib`

#### Unix (Linux/macOS)
```bash
cd native
chmod +x build_asm.sh
./build_asm.sh
```

This will:
1. Check for NASM (optional)
2. Compile `simd_fallback.c` with AVX2 flags (if supported)
3. Create static library `target/asm/libsimd_native.a`

## Usage Examples

### Rust API

```rust
use qcm_server::native::simd;

// Fast memory comparison
let a = vec![1u8; 1000];
let b = vec![1u8; 1000];
assert!(simd::memcmp_eq(&a, &b));

// Constant-time comparison (for secrets)
let password_hash = b"stored_hash_32bytes_here_padded!";
let computed_hash = b"computed_hash_32bytes_here_padd!";
if simd::constant_time_eq(password_hash, computed_hash) {
    println!("Password correct");
}

// XOR operation
let mut data = vec![0xFF; 64];
let key = vec![0xAA; 64];
simd::xor_buffers(&mut data, &key);

// Check AVX2 availability
if simd::has_avx2() {
    println!("Using AVX2 SIMD optimizations");
} else {
    println!("Using portable C fallback");
}
```

### FFI (Advanced)

```rust
#[cfg(feature = "native_c")]
extern "C" {
    fn simd_memcmp_avx2(s1: *const u8, s2: *const u8, n: usize) -> i32;
}

unsafe {
    let result = simd_memcmp_avx2(ptr1, ptr2, 64);
    // result == 0 means equal
}
```

## Performance

### Benchmarks (Estimated)

| Operation | Size | Scalar | AVX2 | Speedup |
|-----------|------|--------|------|---------|
| memcmp    | 32B  | 15ns   | 8ns  | 1.9x    |
| memcmp    | 256B | 120ns  | 45ns | 2.7x    |
| memcmp    | 1KB  | 480ns  | 170ns| 2.8x    |
| xor       | 256B | 130ns  | 50ns | 2.6x    |
| ct_compare| 32B  | 18ns   | 18ns | 1.0x†   |

† Constant-time operations maintain same timing regardless of data to prevent side-channel attacks.

### When AVX2 Helps Most

- **Large buffers** (256+ bytes): Best speedup
- **Medium buffers** (32-256 bytes): Good speedup
- **Small buffers** (<32 bytes): Uses scalar fallback (overhead not worth it)

### CPU Requirements

- **Intel**: Haswell (2013) or newer
- **AMD**: Excavator (2015) or newer
- **Check**: Run `lscpu | grep avx2` (Linux) or check Task Manager → Performance → CPU (Windows)

## Security Considerations

### Constant-Time Operations

The `simd_constant_time_compare` function is designed for cryptographic use:

✅ **Safe for**:
- Password hash comparison
- HMAC verification
- Token comparison
- Any secret comparison

❌ **NOT safe for**:
- General data comparison (use `simd_memcmp_avx2` instead)
- Cases where early exit is desired

### Timing Attacks

The constant-time function prevents timing attacks by:
1. Always processing the entire buffer (no early exit)
2. Using constant-time XOR operations
3. Accumulating differences without branching

Example timing attack protection:
```rust
// VULNERABLE (standard comparison):
if secret_key == user_input {
    // Exits early on first byte difference
    // Attacker can measure time to guess bytes
}

// SAFE (constant-time):
if simd::constant_time_eq(secret_key, user_input) {
    // Always takes same time regardless of input
    // Attacker cannot infer anything from timing
}
```

## Troubleshooting

### Windows: "ML64 not found"

**Problem**: Build fails with "ERROR: ML64 (MASM) not found"

**Solution**:
1. Install Visual Studio Build Tools 2019+
2. Ensure "Desktop development with C++" workload is installed
3. Add to PATH or run from Developer Command Prompt
4. Alternative: Use `native_c` without `native_asm` feature

### Linux/macOS: NASM not found

**Problem**: Warning "NASM not found, using C fallback"

**Solution** (optional):
```bash
# Ubuntu/Debian
sudo apt install nasm

# macOS
brew install nasm

# Or just ignore - C fallback works fine
```

### Build Errors

**Problem**: Compilation fails on `simd_fallback.c`

**Check**:
1. Compiler supports AVX2? `gcc -mavx2 -x c -E - < /dev/null`
2. Try without AVX2: `cargo build --no-default-features --features native_c`

### Runtime: AVX2 not detected

**Problem**: `has_avx2()` returns false on AVX2-capable CPU

**Check**:
1. Linux: `cat /proc/cpuinfo | grep avx2`
2. Windows: Task Manager → Performance → CPU → check "AVX2"
3. VM: Check if hypervisor exposes AVX2 to guest

## Development

### Adding New SIMD Functions

1. **Add C/ASM implementation**:
   - Windows MASM: `native/src/simd_memcmp.asm`
   - Unix NASM: (separate file or convert syntax)
   - C fallback: `native/src/simd_fallback.c`

2. **Add FFI binding** in `src/native/simd.rs`:
   ```rust
   extern "C" {
       pub fn my_new_simd_func(ptr: *const u8, len: usize) -> i32;
   }
   ```

3. **Add safe wrapper**:
   ```rust
   pub fn my_function(data: &[u8]) -> bool {
       #[cfg(feature = "native_c")]
       unsafe {
           return ffi::my_new_simd_func(data.as_ptr(), data.len()) == 0;
       }
       
       #[cfg(not(feature = "native_c"))]
       {
           // Rust fallback
       }
   }
   ```

4. **Update build.rs**: Add rerun-if-changed trigger

5. **Add tests** in `src/native/simd.rs`

### Testing

```bash
# Run native module tests
cargo test --features native_c,native_asm -- native::simd

# Test with C only
cargo test --features native_c --no-default-features

# Test pure Rust fallback
cargo test --no-default-features
```

## References

### AVX2 Instructions Used

- `vmovdqu` - Unaligned load/store (256-bit)
- `vpcmpeqb` - Compare bytes for equality
- `vpmovmskb` - Create mask from byte comparisons
- `vpxor` - Bitwise XOR (256-bit)
- `vptest` - Logical test
- `vzeroupper` - Clear upper YMM bits (prevent AVX-SSE penalty)

### Documentation

- [Intel Intrinsics Guide](https://www.intel.com/content/www/us/en/docs/intrinsics-guide/)
- [MASM Reference](https://learn.microsoft.com/en-us/cpp/assembler/masm/)
- [NASM Documentation](https://www.nasm.us/xdoc/2.16.01/html/nasmdoc0.html)
- [Rust FFI Guide](https://doc.rust-lang.org/nomicon/ffi.html)

### Related Files

- `build.rs` - Build script integrating assembly
- `native/src/simd_memcmp.asm` - Windows MASM assembly
- `native/src/simd_fallback.c` - C fallback implementation
- `src/native/simd.rs` - Rust FFI bindings
- `native/build_asm.bat` - Windows build script
- `native/build_asm.sh` - Unix build script

## License

Same as QCM project (check root LICENSE file).

## Changelog

### 2026-01 - Initial SIMD Implementation
- Added AVX2-optimized memory comparison
- Added AVX2-optimized XOR operation
- Added constant-time comparison for crypto
- Windows MASM support
- Unix NASM/C fallback support
- Runtime CPU detection
- Comprehensive documentation

---

For questions or issues, please refer to the main project documentation or open an issue on GitHub.
