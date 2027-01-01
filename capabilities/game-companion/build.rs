fn main() {
    // Keep per-build digests out of tracked release inputs.
    println!("cargo:rerun-if-env-changed=SERVANT_STAGED_PINS");
    let mode = std::env::var("SERVANT_STAGED_PINS").unwrap_or_default();
    for name in ["service-pins.txt", "kit-pins.txt"] {
        let staged = mode == "full" || (mode == "arcade" && name == "service-pins.txt");
        let root = if staged { "target/pins" } else { "src" };
        println!("cargo:rerun-if-changed={root}/{name}");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        std::fs::copy(format!("{root}/{name}"), out.join(name)).expect("missing release pins");
    }
    // Request native themed buttons, edit controls and checkbox focus cues.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // Keep PE timestamps and CodeView IDs stable when the same target is relinked.
        println!("cargo:rustc-link-arg-bins=/Brepro");
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
}
