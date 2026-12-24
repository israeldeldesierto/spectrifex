//! The program's own calls to Windows.

use std::path::PathBuf;
use std::sync::Arc;

use spectrifex_domain::layout::PixelSize;
use spectrifex_domain::ports::Host;
use spectrifex_domain::window_shape::opening_size;
use spectrifex_domain::{log_error, log_warn, media_files, texts};
use spectrifex_platform::{DisplayAwake, keep_window_shape};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, SetDefaultDllDirectories,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, IShellItem, SIGDN_FILESYSPATH};
use windows::core::{HSTRING, PCWSTR};
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::window::{Fullscreen, Window};

/// The narrowest the window of a video gets, in logical pixels: under this the
/// controls run into each other.
const NARROWEST: f64 = 480.0;

/// From now on, a DLL loaded by name is looked for in the program's folder and in
/// Windows' own, never in the current folder or the `PATH`: the program runs from
/// wherever it was installed, next to its own DLLs.
pub fn search_dlls_safely() -> Result<(), String> {
    // SAFETY: only a flag is passed; it changes how this process searches for DLLs.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) }
        .map_err(|e| format!("SetDefaultDllDirectories failed: {e}"))
}

/// The program is not a console one, so what it prints is lost when typed in a
/// terminal unless it attaches to it. Output that was redirected stays so.
pub fn attach_console() {
    // SAFETY: only asks for the console of the process that started this one.
    // It fails when there is none, and then there is nothing to write to.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// What the player asks of the window that holds it.
pub struct WindowHost {
    window: Arc<Window>,
    /// The number Windows knows the window by.
    handle: isize,
    /// `None` if Windows would not give a power request.
    awake: Option<DisplayAwake>,
}

impl WindowHost {
    pub fn new(window: Arc<Window>, handle: isize) -> Self {
        let awake = DisplayAwake::new()
            .map_err(|error| log_warn!("the screen may turn off while playing: {error}"))
            .ok();
        Self {
            window,
            handle,
            awake,
        }
    }
}

impl Host for WindowHost {
    fn set_full_screen(&mut self, on: bool) {
        self.window
            .set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
    }

    fn pick_file(&mut self) -> Option<PathBuf> {
        let owner = HWND(self.handle as *mut std::ffi::c_void);
        match ask_for_file(owner) {
            Ok(chosen) => chosen,
            Err(error) => {
                log_error!("the dialog to open a file failed: {error}");
                None
            }
        }
    }

    fn show_cursor(&mut self, on: bool) {
        self.window.set_cursor_visible(on);
    }

    fn keep_display_awake(&mut self, on: bool) {
        if let Some(awake) = &mut self.awake {
            awake.set(on);
        }
    }

    fn fit_video(&mut self, video: Option<PixelSize>) {
        if let Err(error) = keep_window_shape(self.handle, video) {
            log_warn!("{error}");
        }
        let free = !self.window.is_maximized() && self.window.fullscreen().is_none();
        if let Some(video) = video.filter(|_| free) {
            self.take_shape(video);
        }
        // It was made unseen so as not to jump from one size to another.
        self.window.set_visible(true);
    }
}

impl WindowHost {
    /// The size the window of this video opens in, in the middle of its screen.
    fn take_shape(&self, video: PixelSize) {
        let Some(monitor) = self.window.current_monitor() else {
            return;
        };
        let screen = monitor.size();
        let narrowest = (NARROWEST * self.window.scale_factor()).round() as u32;
        let size = opening_size(
            video,
            PixelSize {
                width: screen.width,
                height: screen.height,
            },
            narrowest,
        );
        let least = NARROWEST * f64::from(video.height) / f64::from(video.width.max(1));
        self.window
            .set_min_inner_size(Some(LogicalSize::new(NARROWEST, least)));
        // The answer comes as a resize of the window.
        let _ = self
            .window
            .request_inner_size(PhysicalSize::new(size.width, size.height));
        let corner = monitor.position();
        let margin = |outer: u32, inner: u32| (outer as i32 - inner as i32) / 2;
        self.window.set_outer_position(PhysicalPosition::new(
            corner.x + margin(screen.width, size.width),
            corner.y + margin(screen.height, size.height),
        ));
    }
}

/// The system's dialog to open a file; `None` when the user closes it.
fn ask_for_file(owner: HWND) -> windows::core::Result<Option<PathBuf>> {
    // SAFETY: winit initialized COM on this thread, the window's, for drag and
    // drop.
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }?;
    set_filters(&dialog)?;
    // SAFETY: a live dialog and the live window that owns it.
    if let Err(error) = unsafe { dialog.Show(Some(owner)) } {
        let closed = error.code() == ERROR_CANCELLED.to_hresult();
        return closed.then_some(None).ok_or(error);
    }
    // SAFETY: the dialog closed with a choice.
    let item = unsafe { dialog.GetResult() }?;
    path_of(&item).map(Some)
}

fn set_filters(dialog: &IFileOpenDialog) -> windows::core::Result<()> {
    let names = [
        HSTRING::from(texts::MEDIA_FILTER),
        HSTRING::from(texts::ALL_FILES_FILTER),
    ];
    let patterns = [HSTRING::from(media_files::pattern()), HSTRING::from("*.*")];
    let filters: Vec<COMDLG_FILTERSPEC> = names
        .iter()
        .zip(&patterns)
        .map(|(name, pattern)| COMDLG_FILTERSPEC {
            pszName: PCWSTR(name.as_ptr()),
            pszSpec: PCWSTR(pattern.as_ptr()),
        })
        .collect();
    // SAFETY: the strings outlive the call, which copies them.
    unsafe { dialog.SetFileTypes(&filters) }
}

fn path_of(item: &IShellItem) -> windows::core::Result<PathBuf> {
    // SAFETY: a live item; the string it gives is freed below.
    let name = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }?;
    // SAFETY: a null terminated string.
    let text = unsafe { name.to_string() };
    // SAFETY: allocated by the call above, copied already and freed once.
    unsafe { CoTaskMemFree(Some(name.0 as *const _)) };
    Ok(PathBuf::from(text?))
}
