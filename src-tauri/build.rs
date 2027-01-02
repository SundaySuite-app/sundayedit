fn main() {
    // `onnx`: this build has ONNX Runtime (second listener, speaker separation).
    // Intel Macs have no prebuilt runtime, so they run with one listener.
    println!("cargo:rustc-check-cfg=cfg(onnx)");
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    let intel_mac =
        var("CARGO_CFG_TARGET_OS") == "macos" && var("CARGO_CFG_TARGET_ARCH") == "x86_64";
    if std::env::var_os("CARGO_FEATURE_WHISPER").is_some() && !intel_mac {
        println!("cargo:rustc-cfg=onnx");
    }
    tauri_build::build()
}
