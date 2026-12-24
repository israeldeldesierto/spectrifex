//! Tells the linker where the FFmpeg import libraries are (`tools/get_ffmpeg.ps1`
//! puts them in `vendor/ffmpeg`). The program loads the DLLs next to it, so they
//! are copied beside what cargo builds.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// The libraries used, as `-l` names them and as their DLL is called.
const LIBRARIES: [&str; 5] = ["avformat", "avcodec", "avutil", "swresample", "avfilter"];

fn copy_dlls(from: &Path, to: &Path) {
    let Ok(entries) = fs::read_dir(from) else {
        println!("cargo:warning=no FFmpeg DLLs: run tools/get_ffmpeg.ps1");
        return;
    };
    fs::create_dir_all(to).expect("cannot create the folder for the DLLs");
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "dll") {
            fs::copy(&path, to.join(entry.file_name())).expect("cannot copy a DLL");
        }
    }
}

fn main() {
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/ffmpeg");
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    println!("cargo:rerun-if-changed=build.rs");
    // Another build of FFmpeg: its DLLs have to be copied again.
    println!(
        "cargo:rerun-if-changed={}",
        vendor.join("installed.sha256").display()
    );
    // Searched first, so these win over the ones FFmpeg ships: only they can be
    // loaded late.
    let made = vendor.join("implib");
    if !made.is_dir() {
        println!("cargo:warning=no import libraries: run tools/get_ffmpeg.ps1");
    }
    println!("cargo:rustc-link-search=native={}", made.display());
    println!(
        "cargo:rustc-link-search=native={}",
        vendor.join("lib").display()
    );
    for name in LIBRARIES {
        println!("cargo:rustc-link-lib=dylib={name}");
    }
    // Cargo adds to the search path of the tests it runs only the library folders
    // that are under `target`.
    let dlls = out.join("dlls");
    copy_dlls(&vendor.join("bin"), &dlls);
    println!("cargo:rustc-link-search=native={}", dlls.display());
    // `OUT_DIR` is `target/<profile>/build/<crate>/out`: the program looks for
    // the DLLs in its own folder, the profile's.
    if let Some(profile) = out.ancestors().nth(3) {
        copy_dlls(&vendor.join("bin"), profile);
    }
}
