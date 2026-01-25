#!/bin/bash
# native/build_asm.sh
# Build script for SIMD assembly on Linux/macOS

set -e

echo "Building SIMD assembly..."

# Create output directory
mkdir -p target/asm

# Check for nasm
if ! command -v nasm &> /dev/null; then
    echo "ERROR: nasm not found. Install with: apt install nasm / brew install nasm"
    exit 1
fi

# Convert MASM to NASM format would be needed, or use separate .nasm file
# For now, compile the C fallback

echo "Compiling C fallback for non-Windows platforms..."
gcc -O3 -mavx2 -c src/simd_fallback.c -o target/asm/simd_fallback.o 2>/dev/null || \
gcc -O3 -c src/simd_fallback.c -o target/asm/simd_fallback.o

ar rcs target/asm/libsimd_native.a target/asm/simd_fallback.o

echo "Build successful: target/asm/libsimd_native.a"
