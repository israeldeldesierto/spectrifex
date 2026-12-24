//! The size and shape of the window around a video: it takes the shape of the
//! picture, so that nothing around it is empty.

use crate::layout::{PixelSize, Rect, Rotation};

/// How much of the monitor the window may take when it opens, in percent.
const MOST_OF_THE_MONITOR: u64 = 90;

/// The shape of a video on screen: its stored size stretched by the shape of
/// its pixels and turned upright.
pub fn display_size(stored: PixelSize, sample_aspect: (u32, u32), rotation: Rotation) -> PixelSize {
    let (across, down) = match sample_aspect {
        (0, _) | (_, 0) => (1, 1),
        shape => shape,
    };
    let width = scaled(stored.width, across, down);
    let size = PixelSize {
        width,
        height: stored.height,
    };
    match rotation {
        Rotation::None | Rotation::Half => size,
        Rotation::Clockwise90 | Rotation::Clockwise270 => PixelSize {
            width: size.height,
            height: size.width,
        },
    }
}

/// The window a video opens in: half its size, never wider than `narrowest`
/// allows the controls to be, never larger than most of the monitor, and always
/// in the shape of the video.
pub fn opening_size(video: PixelSize, monitor: PixelSize, narrowest: u32) -> PixelSize {
    if video.width == 0 || video.height == 0 {
        return monitor;
    }
    let most = |side: u32| (u64::from(side) * MOST_OF_THE_MONITOR / 100) as u32;
    let wanted = (video.width / 2).max(narrowest);
    let widest = most(monitor.width).min(scaled(most(monitor.height), video.width, video.height));
    let width = wanted.min(widest).max(1);
    PixelSize {
        width,
        height: scaled(width, video.height, video.width),
    }
}

/// The edges of the window being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dragged {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

/// What a window being resized to `asked` has to measure for what is inside its
/// `frame` to keep the shape of `video`. The edges not dragged stay put.
pub fn keep_shape(asked: Rect, frame: PixelSize, video: PixelSize, dragged: Dragged) -> Rect {
    if video.width == 0 || video.height == 0 {
        return asked;
    }
    let inside = PixelSize {
        width: asked.width.saturating_sub(frame.width),
        height: asked.height.saturating_sub(frame.height),
    };
    // Dragging only the top or the bottom, the height leads.
    let by_height = !dragged.left && !dragged.right;
    let led_by_height = by_height.then(|| {
        let width = scaled(inside.height, video.width, video.height);
        (width, inside.height)
    });
    let (width, height) = led_by_height.unwrap_or_else(|| {
        let height = scaled(inside.width, video.height, video.width);
        (inside.width, height)
    });
    let (width, height) = (width + frame.width, height + frame.height);
    let moved = |pulled: bool, start: i32, before: u32, after: u32| {
        start + i32::from(pulled) * (before as i32 - after as i32)
    };
    Rect {
        x: moved(dragged.left, asked.x, asked.width, width),
        y: moved(dragged.top, asked.y, asked.height, height),
        width,
        height,
    }
}

/// `length * to / from` to the nearest pixel.
fn scaled(length: u32, to: u32, from: u32) -> u32 {
    let from = u64::from(from).max(1);
    let pixels = (u64::from(length) * u64::from(to) + from / 2) / from;
    u32::try_from(pixels).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: PixelSize = PixelSize {
        width: 2560,
        height: 1440,
    };

    fn size(width: u32, height: u32) -> PixelSize {
        PixelSize { width, height }
    }

    #[test]
    fn a_video_is_shown_stretched_by_its_pixels_and_turned() {
        let anamorphic = display_size(size(720, 576), (16, 15), Rotation::None);
        assert_eq!(anamorphic, size(768, 576));
        let turned = display_size(size(1920, 1080), (1, 1), Rotation::Clockwise90);
        assert_eq!(turned, size(1080, 1920));
    }

    #[test]
    fn a_window_opens_at_half_the_video() {
        assert_eq!(opening_size(size(1920, 1080), MONITOR, 480), size(960, 540));
        assert_eq!(
            opening_size(size(3840, 2160), MONITOR, 480),
            size(1920, 1080)
        );
    }

    #[test]
    fn a_small_video_still_leaves_room_for_the_controls() {
        assert_eq!(opening_size(size(640, 360), MONITOR, 480), size(480, 270));
    }

    #[test]
    fn a_huge_or_tall_video_stays_inside_the_monitor() {
        assert_eq!(
            opening_size(size(7680, 4320), MONITOR, 480),
            size(2304, 1296)
        );
        assert_eq!(
            opening_size(size(2160, 3840), MONITOR, 480),
            size(729, 1296)
        );
    }

    #[test]
    fn resizing_keeps_the_shape_from_the_edge_that_is_dragged() {
        let asked = Rect {
            x: 100,
            y: 100,
            width: 1000,
            height: 700,
        };
        let video = size(1920, 1080);
        let none = PixelSize::default();
        let right = Dragged {
            right: true,
            ..Dragged::default()
        };
        let got = keep_shape(asked, none, video, right);
        assert_eq!((got.x, got.y, got.width, got.height), (100, 100, 1000, 563));
        let top = Dragged {
            top: true,
            ..Dragged::default()
        };
        let got = keep_shape(asked, none, video, top);
        assert_eq!((got.width, got.height, got.y), (1244, 700, 100));
        let corner = Dragged {
            top: true,
            left: true,
            ..Dragged::default()
        };
        let got = keep_shape(asked, size(2, 2), video, corner);
        assert_eq!((got.width, got.height), (1000, 563));
        assert_eq!((got.x, got.y), (100, 237));
    }
}
