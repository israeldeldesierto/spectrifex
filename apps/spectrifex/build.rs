//! Puts the icon and the version information into `spectrifex.exe`.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    // The build script runs on the host; only a Windows target gets resources.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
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
