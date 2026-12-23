//! The title bar: the brand and the three window buttons, with the kit's
//! header.

use fx_ui::draw::{Frame, Measure, Rect};
use fx_ui::shell::{Header, HeaderPart, Links, WindowButtons};
use spectrifex_domain::texts;

use crate::layout::Layout;
use crate::logo::MARK;
use crate::scene::{Input, Target};

const NAME: &str = "Spectrifex";

pub fn draw(f: &mut Frame<Target>, m: &dyn Measure, layout: &Layout, input: &Input<'_>) {
    let slot = layout.slots.header;
    if slot.is_empty() {
        return;
    }
    let palette = layout.theme.palette;
    // The pieces of the header sit on the window's background, down to the body.
    let behind = Rect::new(slot.x, slot.y, slot.w, layout.slots.body.y - slot.y);
    f.list.fill(behind, palette.background);
    let under = |(x, y): (i32, i32)| {
        layout
            .slots
            .buttons
            .iter()
            .position(|button| button.contains(x, y))
    };
    let header = Header {
        logo: Some(MARK),
        brand: NAME,
        links: Links::Modes(&[]),
        active: 0,
        status: "",
        actions: &[],
        window: Some(WindowButtons {
            names: texts::WINDOW_BUTTONS,
            targets: [Target::Minimize, Target::Maximize, Target::Close],
            maximized: input.maximized,
        }),
        hover: input
            .pointer
            .position
            .and_then(under)
            .map(HeaderPart::Window),
        focus: None,
    };
    header.draw(f, m, &layout.theme, slot);
}
