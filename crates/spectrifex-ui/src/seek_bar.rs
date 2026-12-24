//! The progress bar: what has been played, the handle and the time under the
//! pointer.

use fx_ui::draw::{Frame, Measure, Rect, TextRun};
use fx_ui::tokens::{DATA, scale};
use spectrifex_domain::media::MediaTime;
use spectrifex_domain::timecode::format_position;

use crate::layout::Layout;
use crate::scene::{Input, Target};

const HANDLE_WIDTH: f32 = 8.0;
const HANDLE_HEIGHT: f32 = 18.0;
const TRACK_HEIGHT: f32 = 4.0;
/// How much taller both get under the pointer.
const GROWTH: f32 = 4.0;

/// Draws it and gives the line it runs along.
pub fn draw(f: &mut Frame<Target>, m: &dyn Measure, layout: &Layout, input: &Input<'_>) -> Rect {
    let (theme, reach) = (&layout.theme, layout.seek);
    let palette = theme.palette;
    let grown = GROWTH * input.motion.bar();
    let (handle_w, handle_h) = (theme.px(HANDLE_WIDTH), theme.px(HANDLE_HEIGHT + grown));
    let height = theme.px(TRACK_HEIGHT + grown);
    let track = Rect::new(
        reach.x + handle_w / 2,
        reach.y + (reach.h - height) / 2,
        reach.w - handle_w,
        height,
    );
    let progress = input.model.progress.clamp(0.0, 1.0);
    let done = (f64::from(track.w) * progress).round() as i32;
    let (full, empty) = track.split_left(done);
    f.list.fill(empty, palette.panel2);
    f.list.fill(full, palette.accent_text);
    let handle = Rect::new(
        full.right() - handle_w / 2,
        reach.y + (reach.h - handle_h) / 2,
        handle_w,
        handle_h,
    );
    f.list.fill(handle, palette.text);
    f.hit(reach, Target::Seek);
    moment_under_pointer(f, m, layout, input, track);
    track
}

fn moment_under_pointer(
    f: &mut Frame<Target>,
    m: &dyn Measure,
    layout: &Layout,
    input: &Input<'_>,
    track: Rect,
) {
    let under = |&(x, y): &(i32, i32)| layout.seek.contains(x, y);
    let Some((x, _)) = input.pointer.position.filter(under) else {
        return;
    };
    let duration = input.model.duration_secs;
    if duration <= 0.0 {
        return;
    }
    let part = f64::from(fx_ui::arena::value_at(track, x));
    let moment = MediaTime::from_secs_f64(part * duration);
    let label = format_position(moment, None, false);
    let theme = &layout.theme;
    let font = theme.font(DATA.tabular());
    let width = m.width(&label, font) + 2 * theme.px(scale::SPACE_1);
    let height = theme.px(scale::HEIGHT_STATUS);
    let area = Rect::new(
        x - width / 2,
        layout.card.y - height - theme.px(scale::SPACE_0_5),
        width,
        height,
    );
    f.list.fill(area, theme.palette.panel);
    f.list.text(
        area,
        &label,
        TextRun::new(font, theme.palette.text).center(),
    );
}
