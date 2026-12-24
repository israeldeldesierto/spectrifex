//! Spectrifex: the program. It creates the real adapters, hands them to the
//! application and prints what it returns. The decisions are not here.
//! See `ARCHITECTURE.md`.

// Opening a video must not open a console with it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod os;
#[cfg(all(test, windows))]
mod tests;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    use spectrifex_app::Command;
    use spectrifex_platform::{FfmpegOpener, UserFileTypes, install_stderr_log};

    // Before anything that could load a DLL. What it says waits for the log: only
    // the first one installed counts, and the player's is a file.
    let dlls = os::search_dlls_safely();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = Command::parse(&args);
    if let Ok(Command::Window(file)) = parsed {
        std::process::exit(open_window(file, dlls));
    }
    // What is left answers with text, in the terminal it was typed in.
    os::attach_console();
    install_stderr_log();
    if let Err(error) = dlls {
        spectrifex_domain::log_warn!("{error}");
    }
    let command = match parsed {
        Ok(command) => command,
        Err(error) => {
            spectrifex_domain::log_error!("{error}");
            std::process::exit(2);
        }
    };
    let output = command.run(&FfmpegOpener::new(), &UserFileTypes);
    println!("{}", output.text);
    std::process::exit(i32::from(!output.ok));
}

/// The player: its log goes to a file of its data folder from here on. Gives
/// the exit code.
#[cfg(windows)]
fn open_window(file: Option<std::path::PathBuf>, dlls: Result<(), String>) -> i32 {
    let run = spectrifex_platform::data_folder().and_then(|folder| {
        spectrifex_platform::install_file_log(&folder);
        if let Err(error) = dlls {
            spectrifex_domain::log_warn!("{error}");
        }
        window::run(file, folder)
    });
    match run {
        Ok(()) => 0,
        Err(error) => {
            // In case there was no folder for a file.
            spectrifex_platform::install_stderr_log();
            spectrifex_domain::log_error!("{error}");
            1
        }
    }
}

/// Spectrifex only has its system adapters for Windows so far.
#[cfg(not(windows))]
fn main() {
    spectrifex_platform::install_stderr_log();
    spectrifex_domain::log_error!("Spectrifex does not have an adapter for this system yet.");
    std::process::exit(1);
}
