//! Puts the icon and the version information into `spectrifex.exe`, and makes
//! it load FFmpeg only when it is first used.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    // The build script runs on the host; only a Windows target gets resources.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    delay_load_ffmpeg();
    let resource = winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "Spectrifex")
        .set("FileDescription", "Spectrifex")
        .set("LegalCopyright", "MIT License")
        .compile();
    // Without the Windows SDK's resource compiler the program still builds,
    // only with no icon: a contributor should not be blocked by that.
    if let Err(error) = resource {
        println!("cargo:warning=could not embed the icon: {error}");
    }
}

/// The window comes up before FFmpeg is in memory, and the DLLs are looked for
/// after `main` said where they may be: next to the program.
fn delay_load_ffmpeg() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    for dll in [
        "avformat-62.dll",
        "avcodec-62.dll",
        "avutil-60.dll",
        "swresample-6.dll",
        "avfilter-11.dll",
    ] {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
}
