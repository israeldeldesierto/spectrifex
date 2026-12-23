//! The speed button: it says the speed and each press goes to the next one.

use fx_ui::draw::{AccessState, Frame, Measure, Role, TextRun};
use fx_ui::tokens::DATA;
use spectrifex_domain::texts;

use crate::layout::Layout;
use crate::scene::{Input, Target};
use crate::transport::state_of;

pub fn draw(f: &mut Frame<Target>, _m: &dyn Measure, layout: &Layout, input: &Input<'_>) {
    let (area, theme) = (layout.speed, &layout.theme);
    if area.is_empty() {
        return;
    }
    if state_of(input, area).hover {
        f.list.fill(area, theme.palette.panel2);
    }
    let run = TextRun::new(theme.font(DATA.tabular()), theme.palette.text).center();
    f.list.text(area, &input.model.speed.label(), run);
    f.hit(area, Target::Speed);
    f.announce(area, Role::Button, texts::SPEED, AccessState::default());
}
