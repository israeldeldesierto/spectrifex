//! Minimise, maximise and close, floating over the picture at the top right:
//! there is no title bar. The buttons are the kit's.

use fx_ui::arena::{IconButton, IconKind, WindowButton};
use fx_ui::draw::{Frame, Measure, Rect};
use spectrifex_domain::texts;

use crate::layout::Layout;
use crate::scene::{Input, Target};
use crate::transport::state_of;

pub fn draw(f: &mut Frame<Target>, m: &dyn Measure, layout: &Layout, input: &Input<'_>) {
    let [first, _, last] = layout.buttons;
    if first.is_empty() {
        return;
    }
    let behind = Rect::new(first.x, first.y, last.right() - first.x, first.h);
    let palette = layout.theme.palette;
    f.list.fill(behind, palette.panel.with_alpha(235));
    let middle = middle(input.maximized);
    let kinds = [WindowButton::Minimize, middle, WindowButton::Close];
    let targets = [Target::Minimize, Target::Maximize, Target::Close];
    let pieces = layout.buttons.into_iter().zip(kinds).zip(targets);
    for (((area, kind), target), name) in pieces.zip(texts::WINDOW_BUTTONS) {
        let button = IconButton {
            kind: IconKind::Window(kind),
            name,
            target,
        };
        button.draw(f, m, &layout.theme, area, state_of(input, area));
    }
}

/// The second button says what pressing it does.
fn middle(maximized: bool) -> WindowButton {
    if maximized {
        return WindowButton::Restore;
    }
    WindowButton::Maximize
}
