//! The sound: the mute button and the kit's slider.

use fx_ui::arena::Slider;
use fx_ui::draw::{Frame, Measure, Rect};
use spectrifex_domain::model::Model;
use spectrifex_domain::texts;

use crate::icons;
use crate::layout::Layout;
use crate::scene::{Input, Target};
use crate::transport::{button, state_of};

/// Draws them and gives the line the slider runs along.
pub fn draw(f: &mut Frame<Target>, m: &dyn Measure, layout: &Layout, input: &Input<'_>) -> Rect {
    let glyph = speaker(input.model);
    button(
        f,
        m,
        layout,
        input,
        layout.mute,
        glyph,
        texts::MUTE,
        Target::Mute,
    );
    let area = layout.volume;
    if area.is_empty() {
        return Rect::default();
    }
    let shown = audible(input.model);
    let text = format!("{shown} %");
    let slider = Slider {
        label: "",
        value: shown as f32 / 100.0,
        value_text: &text,
        widest: "100 %",
        target: Target::Volume,
    };
    slider.draw(f, m, &layout.theme, area, state_of(input, area));
    slider.parts(m, &layout.theme, area).track
}

/// What is heard: nothing while muted.
fn audible(model: &Model) -> i32 {
    if model.muted {
        return 0;
    }
    model.volume
}

fn speaker(model: &Model) -> char {
    match audible(model) {
        0 => icons::VOLUME_MUTED,
        1..=50 => icons::VOLUME_LOW,
        _ => icons::VOLUME_HIGH,
    }
}
