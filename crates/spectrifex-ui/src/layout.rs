//! Where each piece of the window goes, in physical pixels. The numbers are
//! logical pixels and they live only here; the window frame is the kit's.

use fx_ui::draw::Rect;
use fx_ui::shell::{Parts, ShellSlots, frame};
use fx_ui::tokens::Theme;
use fx_ui::tokens::scale as sizes;
use spectrifex_domain::layout::PixelSize;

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
    /// The window, as the kit cuts it: all body, with its borders to resize.
    pub slots: ShellSlots,
    pub full_screen_window: bool,
    /// Minimise, maximise and close; empty in full screen.
    pub buttons: [Rect; 3],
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
        Self::new(PixelSize::default(), 1.0, false, 0.0)
    }
}

impl Layout {
    /// `hidden` says how far out of the window the controls are, from 0 to 1.
    pub fn new(window: PixelSize, scale: f32, full_screen: bool, hidden: f32) -> Self {
        let theme = Theme::dark(scale);
        let whole = Rect::new(0, 0, window.width as i32, window.height as i32);
        let slots = frame(whole, &theme, Parts::default());
        let resting = card_area(&theme, whole);
        let sunk = ((whole.h - resting.y) as f32 * hidden).round() as i32;
        let card = Rect::new(resting.x, resting.y + sunk, resting.w, resting.h);
        let buttons = window_buttons(&theme, whole, full_screen, hidden);
        let full_screen_window = full_screen;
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
            full_screen_window,
            buttons,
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
}

/// Side by side at the top right, sliding up out of the window when hidden.
/// Full screen has none: its button is in the card.
fn window_buttons(theme: &Theme, window: Rect, full_screen: bool, hidden: f32) -> [Rect; 3] {
    if full_screen {
        return Default::default();
    }
    let width = theme.px(sizes::WINDOW_BUTTON_WIDTH);
    let height = theme.px(sizes::HEIGHT_STATUS);
    let top = window.y - (height as f32 * hidden).round() as i32;
    [3, 2, 1].map(|from_right| Rect::new(window.right() - from_right * width, top, width, height))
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
