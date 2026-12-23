//! What the guards share: reading the sources of the workspace.

use std::fs;
use std::path::{Path, PathBuf};

/// A Rust file of the product.
pub struct Source {
    /// Its path from the root of the workspace, with `/`.
    pub shown: String,
    pub text: String,
}

/// The root folder of the workspace.
pub fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// The one file written by a tool: nobody edits it by hand, so no rule applies.
pub const GENERATED: &str = "crates/spectrifex-ffmpeg-sys/src/bindings.rs";

/// Every Rust file of the product: not examples nor integration tests.
pub fn product_files() -> Vec<Source> {
    let root = workspace();
    ["crates", "apps"]
        .iter()
        .flat_map(|folder| rust_files(&root.join(folder)))
        .filter_map(|path| source(&root, &path))
        .filter(|file| file.shown != GENERATED)
        .collect()
}

fn source(root: &Path, path: &Path) -> Option<Source> {
    let shown = path
        .strip_prefix(root)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    let outside = shown.contains("/examples/") || shown.contains("/tests/");
    (!outside).then(|| Source {
        shown,
        text: fs::read_to_string(path).unwrap(),
    })
}

pub fn rust_files(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|entry| files_at(entry.path()))
        .collect()
}

fn files_at(path: PathBuf) -> Vec<PathBuf> {
    if path.is_dir() && path.ends_with("target") {
        return Vec::new();
    }
    if path.is_dir() {
        return rust_files(&path);
    }
    let is_rust = path.extension().is_some_and(|extension| extension == "rs");
    is_rust.then_some(path).into_iter().collect()
}

/// The part of a file before its `#[cfg(test)] mod tests`. Other items marked
/// `#[cfg(test)]` (a helper module declared in `lib.rs`) do not end it.
pub fn before_the_tests_module(text: &str) -> &str {
    text.match_indices("#[cfg(test)]")
        .map(|(at, mark)| (at, text.split_at(at + mark.len()).1))
        .find(|(_, after)| after.trim_start().starts_with("mod tests"))
        .map_or(text, |(at, _)| text.split_at(at).0)
}

/// A line without its comment.
pub fn code_of(line: &str) -> &str {
    line.split("//").next().unwrap_or("")
}
