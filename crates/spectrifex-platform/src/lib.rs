//! The adapters of Spectrifex: they implement the ports of `spectrifex-domain`.
//! Nothing here knows the application. Calls to the system live in
//! `#[cfg(windows)]` modules; decoding what the system returns is plain code,
//! tested everywhere.

#[cfg(windows)]
mod audio;
mod clock;
#[cfg(windows)]
mod data_folder;
mod ffmpeg;
#[cfg(windows)]
mod gpu;
mod log_console;
mod log_file;
#[cfg(windows)]
mod os;
mod overlay;
#[cfg(windows)]
mod screen;
mod session;
mod settings_file;
#[cfg(test)]
mod test_folder;
#[cfg(all(test, windows))]
mod test_media;
#[cfg(windows)]
mod win;

pub use clock::SystemClock;
#[cfg(windows)]
pub use data_folder::data_folder;
#[cfg(windows)]
pub use fx_win::{Measurer, Painter, save_png};
pub use log_console::install_stderr_log;
pub use log_file::install_file_log;
pub use os::power::DisplayAwake;
pub use screen::{Card, D3dSurface, create as create_screen};
#[cfg(windows)]
pub use session::FfmpegOpener;
pub use settings_file::FileSettingsStore;
