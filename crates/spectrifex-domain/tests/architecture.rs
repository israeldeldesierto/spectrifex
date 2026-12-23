//! Guards of the architecture (see `ARCHITECTURE.md`). They fail when
//! someone breaks a rule the design depends on, so the rules do not rot.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{Source, before_the_tests_module, code_of, product_files, workspace};

/// The raw FFmpeg API: only the platform may use it.
const FFMPEG_SYS: &str = "spectrifex-ffmpeg-sys";

/// The program's own system calls (the DLL search of D18 now, the window later).
const PROGRAM_OS: &str = "apps/spectrifex/src/os/windows.rs";

/// Where a crate lives: the libraries under `crates/`, the programs under `apps/`.
fn crate_dir(krate: &str) -> PathBuf {
    let app = workspace().join("apps").join(krate);
    if app.is_dir() {
        app
    } else {
        workspace().join("crates").join(krate)
    }
}

/// Names of the crates a manifest depends on (all `[*dependencies]` tables).
fn dependencies_of(krate: &str) -> Vec<String> {
    let manifest = crate_dir(krate).join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let mut in_dependencies = false;
    let mut names = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            let table = line.trim_matches(|c| c == '[' || c == ']');
            in_dependencies = table == "dependencies"
                || table == "build-dependencies"
                || table.ends_with(".dependencies");
        } else if in_dependencies && !line.starts_with('#') {
            let is_entry = line.contains('=') && !line.starts_with('"') && !line.starts_with(' ');
            if let (true, Some(name)) = (is_entry, line.split(['=', '.', ' ']).next())
                && !name.is_empty()
                && !name.starts_with("Win32_")
            {
                names.push(name.to_string());
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

/// The part of a file's lines that is code, numbered from 1.
fn code_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().map(|(n, l)| (n + 1, code_of(l)))
}

#[test]
fn each_crate_depends_only_on_what_the_layers_allow() {
    // crate -> every dependency it may have. Dependencies go only downward:
    // domain <- platform, app <- the binary. A new one is added here with a reason.
    let allowed: [(&str, &[&str]); 5] = [
        ("spectrifex-domain", &["serde", "serde_json"]),
        (
            "spectrifex-platform",
            // fx-ui and fx-win: the family's interface and its Direct2D painter.
            &[
                "spectrifex-domain",
                FFMPEG_SYS,
                "windows",
                "fx-ui",
                "fx-win",
            ],
        ),
        ("spectrifex-app", &["spectrifex-domain"]),
        // The look: the domain and the portable half of fexarium-kit, so it
        // cannot reach the system.
        ("spectrifex-ui", &["spectrifex-domain", "fx-ui"]),
        (
            "spectrifex",
            // `windows` only for what src/os/windows.rs asks of the system;
            // `winit` is the window and its events.
            &[
                "spectrifex-domain",
                "spectrifex-platform",
                "spectrifex-app",
                "spectrifex-ui",
                "windows",
                "winit",
                // The build script embeds the icon.
                "winresource",
            ],
        ),
    ];
    for (krate, may) in allowed {
        assert!(
            !dependencies_of(krate).is_empty(),
            "no dependencies read for {krate}: the parser is broken"
        );
        for dep in dependencies_of(krate) {
            assert!(
                may.contains(&dep.as_str()),
                "{krate} must not depend on {dep} (allowed: {may:?})"
            );
        }
    }
}

/// Every crate of the workspace, by the name of its folder.
fn crates() -> Vec<String> {
    ["crates", "apps"]
        .iter()
        .flat_map(|folder| fs::read_dir(workspace().join(folder)).unwrap().flatten())
        .filter(|entry| entry.path().join("Cargo.toml").is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn only_the_platform_depends_on_the_ffmpeg_bindings() {
    let crates = crates();
    assert!(crates.iter().any(|c| c == FFMPEG_SYS), "{crates:?}");
    for krate in crates.iter().filter(|c| *c != "spectrifex-platform") {
        assert!(
            !dependencies_of(krate).iter().any(|d| d == FFMPEG_SYS),
            "{krate} must not depend on {FFMPEG_SYS}: FFmpeg stays behind the platform"
        );
    }
    assert!(
        dependencies_of(FFMPEG_SYS).is_empty(),
        "{FFMPEG_SYS} is only declarations"
    );
}

/// Files from before the limit of 250 lines. The list only shrinks: a file
/// that fits and is still here fails the test.
const TOO_BIG: &[&str] = &[
    "crates/spectrifex-platform/src/gpu/painter.rs",
    "crates/spectrifex-platform/src/screen/presenter.rs",
    "crates/spectrifex-platform/src/session/audio.rs",
    "crates/spectrifex-platform/src/session/live.rs",
    "apps/spectrifex/src/window/mod.rs",
];

const LIMIT: usize = 250;
const TESTS_LIMIT: usize = 1000;

/// The lines a file is judged by and the most it may have.
fn size_of(file: &Source) -> (usize, usize) {
    let lines = |text: &str| text.lines().filter(|l| !l.trim().is_empty()).count();
    if file.shown.ends_with("/tests.rs") {
        return (lines(&file.text), TESTS_LIMIT);
    }
    (lines(before_the_tests_module(&file.text)), LIMIT)
}

#[test]
fn no_source_file_is_too_big() {
    let too_big: Vec<String> = product_files()
        .iter()
        .filter(|file| !TOO_BIG.contains(&file.shown.as_str()))
        .filter_map(|file| {
            let (count, limit) = size_of(file);
            (count > limit).then(|| format!("{} has {count} lines (limit {limit})", file.shown))
        })
        .collect();
    assert!(
        too_big.is_empty(),
        "split these files:\n{}",
        too_big.join("\n")
    );
}

#[test]
fn what_is_listed_as_too_big_still_is() {
    let files = product_files();
    let fits: Vec<&&str> = TOO_BIG
        .iter()
        .filter(|path| {
            !files.iter().any(|file| {
                let (count, limit) = size_of(file);
                file.shown == **path && count > limit
            })
        })
        .collect();
    assert!(fits.is_empty(), "take these out of TOO_BIG: {fits:?}");
}

/// Where the program may print straight to the console, and why. Every other
/// message goes through the log (`log_info!`, `log_warn!`, `log_error!`).
const PRINT_EXCEPTIONS: [(&str, &str); 4] = [
    (
        "apps/spectrifex/build.rs",
        "a build script talks to cargo through its standard output",
    ),
    (
        "crates/spectrifex-ffmpeg-sys/build.rs",
        "a build script talks to cargo through its standard output",
    ),
    (
        "apps/spectrifex/src/main.rs",
        "the output of an order is the program's output: it goes to the standard output",
    ),
    (
        "crates/spectrifex-platform/src/log_console.rs",
        "the log's own sink writes to the standard error stream",
    ),
];

#[test]
fn production_code_logs_instead_of_printing() {
    let mut offenders = Vec::new();
    for Source { shown, text } in product_files() {
        if shown.ends_with("/tests.rs") || PRINT_EXCEPTIONS.iter().any(|(p, _)| shown.ends_with(p))
        {
            continue;
        }
        for (number, code) in code_lines(before_the_tests_module(&text)) {
            if ["println!(", "eprintln!(", "print!(", "eprint!("]
                .iter()
                .any(|p| code.contains(p))
            {
                offenders.push(format!("{shown}:{number}"));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "use log_info!/log_warn!/log_error! instead of printing (or add an exception with its reason):\n{}",
        offenders.join("\n")
    );
}

#[test]
fn unsafe_lives_only_in_platform() {
    let mut offenders = Vec::new();
    for Source { shown, text } in product_files() {
        if shown.starts_with("crates/spectrifex-platform/") || shown == PROGRAM_OS {
            continue;
        }
        for (number, code) in code_lines(&text) {
            if ["unsafe {", "unsafe fn", "unsafe impl", "unsafe extern"]
                .iter()
                .any(|p| code.contains(p))
            {
                offenders.push(format!("{shown}:{number}"));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "unsafe code belongs in spectrifex-platform, behind a port (or in {PROGRAM_OS}):\n{}",
        offenders.join("\n")
    );
}

#[test]
fn only_the_tests_module_ends_the_production_code() {
    let file = "fn a() {}\n#[cfg(test)]\nmod testing;\nfn b() {}\n#[cfg(test)]\nmod tests {\nfn c() {}\n}\n";
    let production = before_the_tests_module(file);
    assert!(production.contains("fn b()"));
    assert!(!production.contains("fn c()"));
    assert_eq!(before_the_tests_module("fn only() {}"), "fn only() {}");
}
