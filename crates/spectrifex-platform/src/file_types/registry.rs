//! The registry of the current user. No administrator is needed.

use std::path::Path;

use spectrifex_domain::media_files::video_extensions;
use spectrifex_domain::ports::FileTypes;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegDeleteTreeW, RegSetKeyValueW,
};
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

use super::{APP, CAPABILITIES, Entry, PROG_ID, PROG_ID_KEY, REGISTERED, entries, open_with};

/// The page of Settings where the user chooses the default programs, at ours.
const CHOOSE: PCWSTR = w!("ms-settings:defaultapps?registeredAppUser=Spectrifex");

/// The file types of the current user.
pub struct UserFileTypes;

impl FileTypes for UserFileTypes {
    fn register(&self) -> Result<(), String> {
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        write(&program, "")?;
        announce();
        show_the_choice()
    }

    fn unregister(&self) -> Result<(), String> {
        remove("")?;
        announce();
        Ok(())
    }
}

/// Writes the entries under `root`: empty for the real places, a scratch branch
/// in tests.
fn write(program: &Path, root: &str) -> Result<(), String> {
    entries(program).iter().try_for_each(|e| set(root, e))
}

fn set(root: &str, entry: &Entry) -> Result<(), String> {
    let key = HSTRING::from(format!("{root}{}", entry.key));
    let name = HSTRING::from(entry.name.as_str());
    let text: Vec<u16> = entry.text.encode_utf16().chain([0]).collect();
    let bytes = u32::try_from(text.len() * 2).map_err(|e| e.to_string())?;
    // SAFETY: the strings end in zero and outlive the call, and `bytes` is the
    // size of `text`.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &key,
            &name,
            REG_SZ.0,
            Some(text.as_ptr().cast()),
            bytes,
        )
    };
    done(status, &entry.key)
}

/// Deletes our own keys, and only our value from the shared ones.
fn remove(root: &str) -> Result<(), String> {
    for key in [PROG_ID_KEY, CAPABILITIES] {
        let path = HSTRING::from(format!("{root}{key}"));
        // SAFETY: the string ends in zero and outlives the call.
        gone(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &path) }, key)?;
    }
    remove_value(root, REGISTERED, APP)?;
    video_extensions().try_for_each(|extension| remove_value(root, &open_with(extension), PROG_ID))
}

fn remove_value(root: &str, key: &str, name: &str) -> Result<(), String> {
    let path = HSTRING::from(format!("{root}{key}"));
    let name = HSTRING::from(name);
    // SAFETY: both strings end in zero and outlive the call.
    let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &path, &name) };
    gone(status, key)
}

fn done(status: WIN32_ERROR, key: &str) -> Result<(), String> {
    if status == ERROR_SUCCESS {
        return Ok(());
    }
    Err(format!("registro, {key}: error {}", status.0))
}

/// As [`done`], but what was not there is as good as deleted.
fn gone(status: WIN32_ERROR, key: &str) -> Result<(), String> {
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    done(status, key)
}

/// Explorer reads the file types again.
fn announce() {
    // SAFETY: this event takes no items.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

fn show_the_choice() -> Result<(), String> {
    // SAFETY: constant strings, no window to own it.
    let opened = unsafe { ShellExecuteW(None, w!("open"), CHOOSE, None, None, SW_SHOWNORMAL) };
    // Above 32 means it was opened.
    if opened.0 as usize > 32 {
        return Ok(());
    }
    Err("registrado, pero no se pudo abrir Configuración".into())
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Registry::{RRF_RT_REG_SZ, RegGetValueW};

    use super::*;

    fn exists(root: &str, key: &str, name: &str) -> bool {
        let path = HSTRING::from(format!("{root}{key}"));
        let name = HSTRING::from(name);
        // SAFETY: both strings end in zero; nothing is asked back.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &path,
                &name,
                RRF_RT_REG_SZ,
                None,
                None,
                None,
            )
        };
        status == ERROR_SUCCESS
    }

    #[test]
    #[ignore = "writes a scratch branch of the registry"]
    fn what_is_registered_is_taken_back_and_no_more() {
        let scratch = format!(r"Software\SpectrifexTest\{}\", std::process::id());
        let other = Entry {
            key: open_with("mp4"),
            name: "Other.Video".into(),
            text: String::new(),
        };
        // Computed first, cleaned up, then asserted.
        let registered = set(&scratch, &other)
            .and_then(|()| write(Path::new("s.exe"), &scratch))
            .map(|()| exists(&scratch, &open_with("mp4"), PROG_ID));
        let removed = remove(&scratch).map(|()| {
            (
                exists(&scratch, &open_with("mp4"), PROG_ID),
                exists(&scratch, REGISTERED, APP),
                exists(&scratch, &other.key, &other.name),
            )
        });
        let branch = HSTRING::from(r"Software\SpectrifexTest");
        // SAFETY: the string ends in zero; the branch is only the tests'.
        let cleaned = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &branch) };
        assert_eq!(registered, Ok(true));
        assert_eq!(removed, Ok((false, false, true)));
        assert_eq!(cleaned, ERROR_SUCCESS);
    }
}
