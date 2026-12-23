//! A file that cannot be played: the kit's banner across the window.

use fx_ui::arena::FaultBanner;
use fx_ui::draw::{Frame, Measure, Rect};

use crate::layout::Layout;
use crate::scene::Target;

pub fn draw(f: &mut Frame<Target>, m: &dyn Measure, layout: &Layout, title: &str, reason: &str) {
    let (theme, body) = (&layout.theme, layout.slots.body);
    f.list.fill(body, theme.palette.background);
    let height = FaultBanner::height(theme);
    let area = Rect::new(body.x, body.y + (body.h - height) / 2, body.w, height);
    let banner = FaultBanner {
        title,
        detail: reason,
        soft: false,
    };
    banner.draw(f, m, theme, area);
}
