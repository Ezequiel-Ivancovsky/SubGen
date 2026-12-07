fn main() {
    println!("cargo:rerun-if-env-changed=SUBSGEN_NATIVE_PREFIX");
    if std::env::var_os("CARGO_FEATURE_TRANSLATION").is_none() {
        return;
    }
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    if os == "windows" {
        return;
    }
    let prefix = std::env::var_os("SUBSGEN_NATIVE_PREFIX")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
                .join("../../.tools/native")
        });
    println!(
        "cargo:rustc-link-arg=-Wl,-rpath,{}",
        prefix.join("lib").display()
    );
    if os == "macos" {
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
    } else {
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/../lib");
    }
}
