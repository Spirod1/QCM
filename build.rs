use std::env;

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
        .opt_level(3)
        .warnings(true);

    // Best-effort C11.
    b.flag_if_supported("-std=c11");
    b.flag_if_supported("/std:c11");

    if native_asm {
        b.define("QCM_NATIVE_ASM", None);
        println!("cargo:rustc-cfg=qcm_native_asm_enabled");
    }

    // Propagate for Rust-side logs.
    println!("cargo:rustc-cfg=qcm_native_c_enabled");

    b.compile("qcm_native");

    // Rebuild triggers.
    println!("cargo:rerun-if-changed=native/include/qcm_native.h");
    println!("cargo:rerun-if-changed=native/src/base64_32.c");
    println!("cargo:rerun-if-changed=native/src/ct_eq.c");
    println!("cargo:rerun-if-changed=native/src/expk.c");
}
