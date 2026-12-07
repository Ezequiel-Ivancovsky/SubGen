fn main() {
    println!("cargo:rerun-if-changed=src/lib.rs");
    println!("cargo:rerun-if-changed=src/bridge.cc");
    println!("cargo:rerun-if-changed=include/bridge.h");
    println!("cargo:rerun-if-env-changed=SUBSGEN_NATIVE_PREFIX");
    println!("cargo:rerun-if-env-changed=SENTENCEPIECE_PREFIX");
    if std::env::var_os("CARGO_FEATURE_NATIVE").is_none() {
        return;
    }
    let root = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("../../.tools/native");
    let prefix = std::env::var_os("SUBSGEN_NATIVE_PREFIX")
        .map(std::path::PathBuf::from)
        .unwrap_or(root);
    let sp = std::env::var_os("SENTENCEPIECE_PREFIX")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| prefix.clone());
    let mut build = cxx_build::bridge("src/lib.rs");
    build
        .file("src/bridge.cc")
        .include("include")
        .include(prefix.join("include"))
        .include(sp.join("include"))
        .std("c++17")
        .compile("subsgen-translation-bridge");
    for p in [&prefix, &sp] {
        println!("cargo:rustc-link-search=native={}", p.join("lib").display());
        if std::env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
            println!(
                "cargo:rustc-link-arg=-Wl,-rpath,{}",
                p.join("lib").display()
            );
        }
    }
    println!("cargo:rustc-link-lib=ctranslate2");
    println!("cargo:rustc-link-lib=sentencepiece");
    if sp.join("lib/libabsl_status.dylib").exists() || sp.join("lib/libabsl_status.so").exists() {
        println!("cargo:rustc-link-lib=absl_status");
    }
}
