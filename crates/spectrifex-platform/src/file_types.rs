//! What is written so that Windows offers Spectrifex for videos: only values of
//! the current user, all with the program's own name.

use std::path::Path;

use spectrifex_domain::media_files::video_extensions;

#[cfg(windows)]
mod registry;
#[cfg(windows)]
pub use registry::UserFileTypes;

/// The name Windows knows a video opened by Spectrifex by.
const PROG_ID: &str = "Spectrifex.Video";
const APP: &str = "Spectrifex";
const PROG_ID_KEY: &str = r"Software\Classes\Spectrifex.Video";
const CAPABILITIES: &str = r"Software\Fexarium\Spectrifex\Capabilities";
const REGISTERED: &str = r"Software\RegisteredApplications";

/// A text value under the user's branch. An empty name is the key's own value.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    key: String,
    name: String,
    text: String,
}

fn entry(key: impl Into<String>, name: impl Into<String>, text: impl Into<String>) -> Entry {
    Entry {
        key: key.into(),
        name: name.into(),
        text: text.into(),
    }
}

fn open_with(extension: &str) -> String {
    format!(r"Software\Classes\.{extension}\OpenWithProgids")
}

/// Everything registering writes, for the program at `program`.
fn entries(program: &Path) -> Vec<Entry> {
    let program = program.display();
    let own = [
        entry(PROG_ID_KEY, "", "Vídeo"),
        entry(
            format!(r"{PROG_ID_KEY}\DefaultIcon"),
            "",
            format!("\"{program}\",0"),
        ),
        entry(
            format!(r"{PROG_ID_KEY}\shell\open\command"),
            "",
            format!("\"{program}\" \"%1\""),
        ),
        entry(CAPABILITIES, "ApplicationName", APP),
        entry(
            CAPABILITIES,
            "ApplicationDescription",
            "El reproductor de vídeo de la familia Fexarium",
        ),
        entry(REGISTERED, APP, CAPABILITIES),
    ];
    let types = video_extensions().flat_map(|extension| {
        [
            entry(open_with(extension), PROG_ID, ""),
            entry(
                format!(r"{CAPABILITIES}\FileAssociations"),
                format!(".{extension}"),
                PROG_ID,
            ),
        ]
    });
    own.into_iter().chain(types).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_is_opened_by_the_program_with_the_path_in_quotes() {
        let written = entries(Path::new(r"C:\my apps\spectrifex.exe"));
        let command = written
            .iter()
            .find(|e| e.key.ends_with(r"shell\open\command"));
        let command = command.map(|e| e.text.as_str());
        assert_eq!(command, Some(r#""C:\my apps\spectrifex.exe" "%1""#));
    }

    #[test]
    fn videos_are_offered_and_audio_is_left_alone() {
        let written = entries(Path::new("s.exe"));
        assert!(written.iter().any(|e| e.key == open_with("mkv")));
        assert!(!written.iter().any(|e| e.key == open_with("mp3")));
    }

    #[test]
    fn nothing_is_written_that_another_program_owns() {
        for e in entries(Path::new("s.exe")) {
            let shared = e.key == REGISTERED || e.key.ends_with("OpenWithProgids");
            let ours = e.key.starts_with(PROG_ID_KEY) || e.key.starts_with(CAPABILITIES);
            assert!(
                ours || (shared && [APP, PROG_ID].contains(&e.name.as_str())),
                "{e:?}"
            );
        }
    }
}
