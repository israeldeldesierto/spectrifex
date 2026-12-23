//! Guards of the style: no `else`, no ternaries, and `mut` only in the
//! platform with its reason. Tests and fakes are free.

mod common;

use common::{Source, before_the_tests_module, code_of, product_files};

/// Files from before these rules that still break one. The list only shrinks: a
/// file that is clean and still here fails the test.
const PENDING: &[&str] = &[
    "apps/spectrifex/src/main.rs",
    "apps/spectrifex/src/os/windows.rs",
    "apps/spectrifex/src/window/mod.rs",
    "apps/spectrifex/src/window/mouse.rs",
    "crates/spectrifex-app/src/command.rs",
    "crates/spectrifex-app/src/core.rs",
    "crates/spectrifex-app/src/playback_service.rs",
    "crates/spectrifex-app/src/rig.rs",
    "crates/spectrifex-app/src/view.rs",
    "crates/spectrifex-domain/src/decode_report.rs",
    "crates/spectrifex-domain/src/layout.rs",
    "crates/spectrifex-domain/src/media_report.rs",
    "crates/spectrifex-domain/src/speed.rs",
    "crates/spectrifex-domain/src/sync.rs",
    "crates/spectrifex-domain/src/tracks.rs",
    "crates/spectrifex-platform/src/audio/wasapi.rs",
    "crates/spectrifex-platform/src/ffmpeg/error.rs",
    "crates/spectrifex-platform/src/ffmpeg/handles.rs",
    "crates/spectrifex-platform/src/ffmpeg/logging.rs",
    "crates/spectrifex-platform/src/ffmpeg/time.rs",
    "crates/spectrifex-platform/src/gpu/device.rs",
    "crates/spectrifex-platform/src/gpu/painter.rs",
    "crates/spectrifex-platform/src/log_file.rs",
    "crates/spectrifex-platform/src/overlay/batch.rs",
    "crates/spectrifex-platform/src/overlay/buffer.rs",
    "crates/spectrifex-platform/src/overlay/letters.rs",
    "crates/spectrifex-platform/src/overlay/mod.rs",
    "crates/spectrifex-platform/src/overlay/pipeline.rs",
    "crates/spectrifex-platform/src/overlay/regions.rs",
    "crates/spectrifex-platform/src/overlay/shader.rs",
    "crates/spectrifex-platform/src/screen/presenter.rs",
    "crates/spectrifex-platform/src/screen/swapchain.rs",
    "crates/spectrifex-platform/src/session/audio.rs",
    "crates/spectrifex-platform/src/session/audio_decoder.rs",
    "crates/spectrifex-platform/src/session/bench.rs",
    "crates/spectrifex-platform/src/session/clock.rs",
    "crates/spectrifex-platform/src/session/control.rs",
    "crates/spectrifex-platform/src/session/decoder.rs",
    "crates/spectrifex-platform/src/session/demux.rs",
    "crates/spectrifex-platform/src/session/frame.rs",
    "crates/spectrifex-platform/src/session/info.rs",
    "crates/spectrifex-platform/src/session/live.rs",
    "crates/spectrifex-platform/src/session/open.rs",
    "crates/spectrifex-platform/src/session/queue.rs",
    "crates/spectrifex-platform/src/session/read_info.rs",
    "crates/spectrifex-platform/src/session/samples.rs",
    "crates/spectrifex-platform/src/session/upload.rs",
    "crates/spectrifex-platform/src/session/video.rs",
    "crates/spectrifex-ui/src/card.rs",
    "crates/spectrifex-ui/src/frame.rs",
    "crates/spectrifex-ui/src/input.rs",
    "crates/spectrifex-ui/src/layout.rs",
];

const PLATFORM: &str = "crates/spectrifex-platform/";

fn is_for_tests(file: &Source) -> bool {
    file.shown.ends_with("/tests.rs") || file.shown.contains("/test")
}

/// `if a { x } else { y }`, or its disguise: a `match` on a `bool`. A
/// `let … else` is an early return, and its `else` does not follow a brace.
fn chooses_with_else(code: &str) -> bool {
    let code = code.trim();
    code.contains("} else") || code.starts_with("true =>") || code.starts_with("false =>")
}

/// `mut` on a name (`let mut a`, `Some(mut a)`), not in a type or a reference
/// (`&mut a`, `*mut T`, `&'a mut T`, `&raw mut a`, `ref mut a`).
fn rebinds(code: &str) -> bool {
    code.match_indices("mut ")
        .map(|(at, _)| code.split_at(at).0)
        .filter(|before| before.ends_with([' ', '(', '|', '[']))
        .map(|before| before.split_whitespace().last().unwrap_or(""))
        .any(|word| !(word.contains('\'') || word.ends_with("raw") || word.ends_with("ref")))
}

fn else_lines(file: &Source) -> Vec<usize> {
    before_the_tests_module(&file.text)
        .lines()
        .enumerate()
        .filter(|(_, line)| chooses_with_else(code_of(line)))
        .map(|(number, _)| number + 1)
        .collect()
}

fn mut_lines(file: &Source) -> Vec<usize> {
    let in_platform = file.shown.starts_with(PLATFORM);
    let lines = || before_the_tests_module(&file.text).lines();
    std::iter::once("")
        .chain(lines())
        .zip(lines())
        .enumerate()
        .filter(|(_, (_, line))| rebinds(code_of(line)))
        .filter(|(_, (above, _))| !(in_platform && above.trim().starts_with("// MUT: ")))
        .map(|(number, _)| number + 1)
        .collect()
}

/// The lines of the files that break a rule and are not pending.
fn offenders(rule: fn(&Source) -> Vec<usize>) -> Vec<String> {
    product_files()
        .iter()
        .filter(|file| !is_for_tests(file) && !PENDING.contains(&file.shown.as_str()))
        .flat_map(|file| {
            rule(file)
                .into_iter()
                .map(|line| format!("{}:{line}", file.shown))
        })
        .collect()
}

#[test]
fn no_ternaries_and_no_else() {
    let found = offenders(else_lines);
    assert!(
        found.is_empty(),
        "return early, or use a match on an enum, map_or or then_some:\n{}",
        found.join("\n")
    );
}

#[test]
fn mut_only_in_platform_and_with_its_reason() {
    let found = offenders(mut_lines);
    assert!(
        found.is_empty(),
        "build the value in one expression (in the platform, `// MUT: why` on the line above):\n{}",
        found.join("\n")
    );
}

#[test]
fn what_is_pending_still_breaks_a_rule() {
    let files = product_files();
    let clean: Vec<&&str> = PENDING
        .iter()
        .filter(|path| {
            !files.iter().any(|file| {
                file.shown == **path && !(else_lines(file).is_empty() && mut_lines(file).is_empty())
            })
        })
        .collect();
    assert!(clean.is_empty(), "take these out of PENDING: {clean:?}");
}

fn source(shown: &str, text: &str) -> Source {
    Source {
        shown: shown.into(),
        text: text.into(),
    }
}

#[test]
fn an_else_is_seen_and_an_early_return_is_not() {
    assert!(chooses_with_else("let a = if b { 1 } else { 2 };"));
    assert!(chooses_with_else("    } else if b {"));
    assert!(chooses_with_else("    true => 1,"));
    assert!(!chooses_with_else("let Some(a) = b else {"));
    assert!(!chooses_with_else("let Ok(a) = b(|x| { x }) else {"));
}

#[test]
fn a_mut_name_is_seen_and_a_mut_reference_is_not() {
    for code in [
        "let mut a = 1;",
        "Some(mut a) => a,",
        "fn a(mut b: u8) {}",
        "let (a, mut b) = c;",
    ] {
        assert!(rebinds(code), "{code}");
    }
    for code in [
        "fn a(&mut self) {}",
        "a: *mut u8,",
        "a: &'a mut u8,",
        "b(&raw mut a)",
        "Some(ref mut a) => a,",
    ] {
        assert!(!rebinds(code), "{code}");
    }
}

#[test]
fn a_mut_needs_its_reason_and_the_platform() {
    let text =
        "fn a() {\n    // MUT: Windows fills it.\n    let mut b = 1;\n    let mut c = 2;\n}\n";
    assert_eq!(
        mut_lines(&source("crates/spectrifex-platform/src/a.rs", text)),
        [4]
    );
    assert_eq!(
        mut_lines(&source("crates/spectrifex-domain/src/a.rs", text)),
        [3, 4]
    );
}
