//! While an edge of the window is dragged, it keeps the shape of the video, so
//! that nothing around the picture is ever empty. winit does not offer this:
//! the window's messages are watched for it.

use std::sync::atomic::{AtomicU64, Ordering};

use spectrifex_domain::layout::{PixelSize, Rect};
use spectrifex_domain::window_shape::{Dragged, keep_shape};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowRect, WM_SIZING, WMSZ_BOTTOM, WMSZ_BOTTOMLEFT, WMSZ_BOTTOMRIGHT,
    WMSZ_LEFT, WMSZ_RIGHT, WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT,
};

/// The shape to keep, width in the high half; 0 leaves the window free.
static SHAPE: AtomicU64 = AtomicU64::new(0);

/// Our mark among the watchers of the window.
const WATCHER: usize = 1;

/// From now on the window `handle` is resized in the shape of `video`.
pub fn keep_window_shape(handle: isize, video: Option<PixelSize>) -> Result<(), String> {
    let shape = video.map_or(0, |v| (u64::from(v.width) << 32) | u64::from(v.height));
    SHAPE.store(shape, Ordering::Relaxed);
    let window = HWND(handle as *mut std::ffi::c_void);
    // SAFETY: a live window of this thread; the same procedure and mark given
    // twice count once.
    let watched = unsafe { SetWindowSubclass(window, Some(watch), WATCHER, 0) };
    watched
        .as_bool()
        .then_some(())
        .ok_or_else(|| "no se pudo vigilar la ventana".into())
}

/// SAFETY: called by Windows with the messages of the window it watches.
unsafe extern "system" fn watch(
    window: HWND,
    message: u32,
    edge: WPARAM,
    data: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if message == WM_SIZING {
        // SAFETY: with this message `data` points at the rectangle asked for,
        // which may be changed.
        let asked = unsafe { &mut *(data.0 as *mut RECT) };
        reshape(window, edge.0 as u32, asked);
    }
    // SAFETY: the message goes on as it came.
    unsafe { DefSubclassProc(window, message, edge, data) }
}

fn reshape(window: HWND, edge: u32, asked: &mut RECT) {
    let shape = SHAPE.load(Ordering::Relaxed);
    let video = PixelSize {
        width: (shape >> 32) as u32,
        height: shape as u32,
    };
    let Some(frame) = frame_of(window) else {
        return;
    };
    let dragged = Dragged {
        left: [WMSZ_LEFT, WMSZ_TOPLEFT, WMSZ_BOTTOMLEFT].contains(&edge),
        right: [WMSZ_RIGHT, WMSZ_TOPRIGHT, WMSZ_BOTTOMRIGHT].contains(&edge),
        top: [WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT].contains(&edge),
        bottom: [WMSZ_BOTTOM, WMSZ_BOTTOMLEFT, WMSZ_BOTTOMRIGHT].contains(&edge),
    };
    let kept = keep_shape(area(asked), frame, video, dragged);
    *asked = RECT {
        left: kept.x,
        top: kept.y,
        right: kept.x + kept.width as i32,
        bottom: kept.y + kept.height as i32,
    };
}

fn area(of: &RECT) -> Rect {
    Rect {
        x: of.left,
        y: of.top,
        width: (of.right - of.left).max(0) as u32,
        height: (of.bottom - of.top).max(0) as u32,
    }
}

/// How much larger the window is than what is inside it.
fn frame_of(window: HWND) -> Option<PixelSize> {
    // MUT: the two calls write their answers here.
    let (mut outer, mut inner) = (RECT::default(), RECT::default());
    // SAFETY: a live window and out pointers.
    unsafe { GetWindowRect(window, &mut outer) }.ok()?;
    // SAFETY: as above.
    unsafe { GetClientRect(window, &mut inner) }.ok()?;
    let (outer, inner) = (area(&outer), area(&inner));
    Some(PixelSize {
        width: outer.width.saturating_sub(inner.width),
        height: outer.height.saturating_sub(inner.height),
    })
}
