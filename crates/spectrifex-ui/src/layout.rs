//! Where each piece of the window goes, in physical pixels. The numbers are
//! logical pixels and they live only here; the window frame is the kit's.

use fx_ui::draw::Rect;
use fx_ui::shell::{Parts, ShellSlots, frame};
use fx_ui::tokens::Theme;
use spectrifex_domain::layout::{PixelSize, Rect as Area};

const CARD_MAX_WIDTH: f32 = 1024.0;
const CARD_HEIGHT: f32 = 104.0;
const CARD_LIFT: f32 = 24.0;
const MARGIN: f32 = 16.0;
const SEEK_TOP: f32 = 8.0;
const SEEK_HEIGHT: f32 = 28.0;
const ROW_CENTRE: f32 = 70.0;
const PLAY: f32 = 44.0;
const BUTTON: f32 = 32.0;
const SKIP_DISTANCE: f32 = 44.0;
const SPEED_DISTANCE: f32 = 40.0;
const SPEED_WIDTH: f32 = 64.0;
const TIME_WIDTH: f32 = 140.0;
const VOLUME_WIDTH: f32 = 144.0;
const VOLUME_HEIGHT: f32 = 48.0;
/// Under this width (logical) the speed and the volume bar are hidden.
const NARROW: f32 = 640.0;

/// The pieces of one window. A piece that is not shown is empty.
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    pub theme: Theme,
    pub slots: ShellSlots,
    pub card: Rect,
    /// Where a press counts as being on the progress bar.
    pub seek: Rect,
    pub time: Rect,
    pub play: Rect,
    pub back: Rect,
    pub forward: Rect,
    pub speed: Rect,
    pub mute: Rect,
    pub volume: Rect,
    pub full_screen: Rect,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new(PixelSize::default(), 1.0, false)
    }
}

impl Layout {
    pub fn new(window: PixelSize, scale: f32, full_screen: bool) -> Self {
        let theme = Theme::dark(scale);
        let whole = Rect::new(0, 0, window.width as i32, window.height as i32);
        let parts = Parts {
            header: !full_screen,
            ..Parts::default()
        };
        let slots = frame(whole, &theme, parts);
        let card = card_area(&theme, whole);
        let narrow = (whole.w as f32 / scale) < NARROW;
        let px = |logical: f32| theme.px(logical);
        let centre = card.y + px(ROW_CENTRE);
        let middle = card.x + card.w / 2;
        let row =
            |x: i32, width: i32, height: i32| Rect::new(x, centre - height / 2, width, height);
        let button = |x: i32| row(x, px(BUTTON), px(BUTTON));
        let full_screen = button(card.right() - px(MARGIN) - px(BUTTON));
        let forward = button(middle + px(SKIP_DISTANCE) - px(BUTTON) / 2);
        let speed_at = forward.right() + px(SPEED_DISTANCE) - px(SPEED_WIDTH) / 2;
        let speed = (!narrow).then(|| row(speed_at, px(SPEED_WIDTH), px(BUTTON)));
        let volume_at = full_screen.x - px(VOLUME_WIDTH);
        let volume = (!narrow).then(|| row(volume_at, px(VOLUME_WIDTH), px(VOLUME_HEIGHT)));
        let mute_at = volume.map_or(full_screen.x, |v| v.x) - px(BUTTON);
        Self {
            theme,
            slots,
            card,
            seek: Rect::new(
                card.x + px(MARGIN),
                card.y + px(SEEK_TOP),
                card.w - 2 * px(MARGIN),
                px(SEEK_HEIGHT),
            ),
            time: row(card.x + px(MARGIN), px(TIME_WIDTH), px(BUTTON)),
            play: row(middle - px(PLAY) / 2, px(PLAY), px(PLAY)),
            back: button(middle - px(SKIP_DISTANCE) - px(BUTTON) / 2),
            forward,
            speed: speed.unwrap_or_default(),
            mute: button(mute_at),
            volume: volume.unwrap_or_default(),
            full_screen,
        }
    }

    /// Where the video goes: the window under its header.
    pub fn video(&self) -> Area {
        let body = self.slots.body;
        Area {
            x: body.x,
            y: body.y,
            width: body.w.max(0) as u32,
            height: body.h.max(0) as u32,
        }
    }
}

/// The card, centred above the bottom of the window.
fn card_area(theme: &Theme, window: Rect) -> Rect {
    let logical = window.w as f32 / theme.scale;
    let width = CARD_MAX_WIDTH.min((logical * 0.8).max(logical - 2.0 * MARGIN));
    let (width, height) = (theme.px(width), theme.px(CARD_HEIGHT));
    Rect::new(
        (window.w - width) / 2,
        window.h - theme.px(CARD_LIFT) - height,
        width,
        height,
    )
}
