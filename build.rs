use std::env;
use std::process::Command;

fn main() {
    // Silence `unexpected cfg` warnings on stable.
    println!("cargo::rustc-check-cfg=cfg(qcm_native_c_enabled)");
    println!("cargo::rustc-check-cfg=cfg(qcm_native_asm_enabled)");

    let native_c = env::var_os("CARGO_FEATURE_NATIVE_C").is_some();
    if !native_c {
        return;
    }

    let target = env::var("TARGET").unwrap_or_default();
    let is_x86_64 = target.contains("x86_64");
    let native_asm = env::var_os("CARGO_FEATURE_NATIVE_ASM").is_some() && is_x86_64;

    let mut b = cc::Build::new();
    b.include("native/include")
        .file("native/src/base64_32.c")
        .file("native/src/ct_eq.c")
        .file("native/src/expk.c")
        .file("native/src/cpuid_detect.c")
        .file("native/src/simd_fallback.c")
        .file("native/src/bloom_filter.c")
        .file("native/src/secure_zero.c")
        .opt_level(3)
        .warnings(true);

    // Best-effort C11.
    b.flag_if_supported("-std=c11");
    b.flag_if_supported("/std:c11");

    // Enable AVX2 intrinsics for simd_fallback.c
    b.flag_if_supported("-mavx2");
    b.flag_if_supported("/arch:AVX2");

    if native_asm {
        let out_dir = env::var("OUT_DIR").unwrap();

        // Handle Windows MASM separately from Unix NASM
        if target.contains("windows") && is_x86_64 {
            // Try to use MASM (ML64) on Windows
            if Command::new("ml64").arg("/?").output().is_ok() {
                b.define("QCM_NATIVE_ASM", None);
                println!("cargo:rustc-cfg=qcm_native_asm_enabled");

                // Assemble simd_memcmp.asm with ML64
                let status = Command::new("ml64")
                    .args([
                        "/c",
                        "/Fo",
                        &format!("{}/simd_memcmp.obj", out_dir),
                        "native/src/simd_memcmp.asm",
                    ])
                    .status()
                    .expect("Failed to run ML64");

                if !status.success() {
                    eprintln!("Warning: ML64 failed to assemble simd_memcmp.asm, using fallback");
                } else {
                    b.object(format!("{}/simd_memcmp.obj", out_dir));
                }
            } else {
                eprintln!("Warning: ML64 (MASM) not found on Windows, using C fallback");
            }
        }

        // Assemble existing NASM files on Unix-like systems
        if !target.contains("windows") && Command::new("nasm").arg("-v").output().is_ok() {
            // Only define QCM_NATIVE_ASM if NASM is available
            b.define("QCM_NATIVE_ASM", None);
            println!("cargo:rustc-cfg=qcm_native_asm_enabled");

            // Assemble simd_ct_eq_32.asm
            let status = Command::new("nasm")
                .args([
                    "-f",
                    "elf64",
                    "-o",
                    &format!("{}/simd_ct_eq_32.o", out_dir),
                    "native/src/simd_ct_eq_32.asm",
                ])
                .status()
                .expect("Failed to run NASM");

            if !status.success() {
                panic!("NASM failed to assemble simd_ct_eq_32.asm");
            }

            // Assemble simd_base64.asm
            let status = Command::new("nasm")
                .args([
                    "-f",
                    "elf64",
                    "-o",
                    &format!("{}/simd_base64.o", out_dir),
                    "native/src/simd_base64.asm",
                ])
                .status()
                .expect("Failed to run NASM");

            if !status.success() {
                panic!("NASM failed to assemble simd_base64.asm");
            }

            // Assemble simd_ct_cmp_token.asm (new)
            let status = Command::new("nasm")
                .args([
                    "-f",
                    "elf64",
                    "-o",
                    &format!("{}/simd_ct_cmp_token.o", out_dir),
                    "native/src/simd_ct_cmp_token.asm",
                ])
                .status()
                .expect("Failed to run NASM");

            if !status.success() {
                panic!("NASM failed to assemble simd_ct_cmp_token.asm");
            }

            // Assemble simd_secure_zero.asm (new)
            let status = Command::new("nasm")
                .args([
                    "-f",
                    "elf64",
                    "-o",
                    &format!("{}/simd_secure_zero.o", out_dir),
                    "native/src/simd_secure_zero.asm",
                ])
                .status()
                .expect("Failed to run NASM");

            if !status.success() {
                panic!("NASM failed to assemble simd_secure_zero.asm");
            }

            // Assemble simd_hmac_verify.asm (new)
            let status = Command::new("nasm")
                .args([
                    "-f",
                    "elf64",
                    "-o",
                    &format!("{}/simd_hmac_verify.o", out_dir),
                    "native/src/simd_hmac_verify.asm",
                ])
                .status()
                .expect("Failed to run NASM");

            if !status.success() {
                panic!("NASM failed to assemble simd_hmac_verify.asm");
            }

            // Link the assembled objects
            println!("cargo:rustc-link-search=native={}", out_dir);
            b.object(format!("{}/simd_ct_eq_32.o", out_dir));
            b.object(format!("{}/simd_base64.o", out_dir));
            b.object(format!("{}/simd_ct_cmp_token.o", out_dir));
            b.object(format!("{}/simd_secure_zero.o", out_dir));
            b.object(format!("{}/simd_hmac_verify.o", out_dir));
        } else if !target.contains("windows") {
            eprintln!("Warning: NASM not found, disabling assembly optimizations");
        }
    }

    // Propagate for Rust-side logs.
    println!("cargo:rustc-cfg=qcm_native_c_enabled");

    b.compile("qcm_native");

    // Rebuild triggers.
    println!("cargo:rerun-if-changed=native/include/qcm_native.h");
    println!("cargo:rerun-if-changed=native/src/base64_32.c");
    println!("cargo:rerun-if-changed=native/src/ct_eq.c");
    println!("cargo:rerun-if-changed=native/src/expk.c");
    println!("cargo:rerun-if-changed=native/src/cpuid_detect.c");
    println!("cargo:rerun-if-changed=native/src/simd_ct_eq_32.asm");
    println!("cargo:rerun-if-changed=native/src/simd_base64.asm");
    println!("cargo:rerun-if-changed=native/src/simd_fallback.c");
    println!("cargo:rerun-if-changed=native/src/simd_memcmp.asm");
    println!("cargo:rerun-if-changed=native/src/bloom_filter.c");
    println!("cargo:rerun-if-changed=native/src/secure_zero.c");
    println!("cargo:rerun-if-changed=native/src/simd_ct_cmp_token.asm");
    println!("cargo:rerun-if-changed=native/src/simd_secure_zero.asm");
    println!("cargo:rerun-if-changed=native/src/simd_hmac_verify.asm");
}
