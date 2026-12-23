//! With no file: the mark, how to open one and, while a file is dragged over
//! the window, a frame that says it can be dropped.

use fx_ui::draw::{Frame, Measure, Rect, TextRun};
use fx_ui::tokens::{BODY, scale};
use spectrifex_domain::texts;

use crate::layout::Layout;
use crate::logo::MARK;
use crate::pointer::Pointer;
use crate::scene::Target;

const LOGO_HEIGHT: f32 = 96.0;

pub fn draw(f: &mut Frame<Target>, _m: &dyn Measure, layout: &Layout, pointer: &Pointer) {
    let (theme, body) = (&layout.theme, layout.slots.body);
    f.list.fill(body, theme.palette.background);
    if pointer.file_over {
        let inner = body.inset(theme.px(scale::SPACE_2));
        f.list.outline(
            inner,
            theme.px(scale::STROKE_MARK),
            theme.palette.accent_text,
        );
    }
    let height = theme.px(LOGO_HEIGHT);
    let width = MARK.width(theme, height);
    let top = body.y + body.h / 2 - height;
    MARK.draw(f, theme, body.x + (body.w - width) / 2, top, height);
    let line = Rect::new(
        body.x,
        top + height + theme.px(scale::SPACE_2),
        body.w,
        theme.px(scale::HEIGHT_STATUS),
    );
    let run = TextRun::new(theme.font(BODY), theme.palette.text_secondary).center();
    f.list.text(line, texts::DROP_HINT, run);
}
