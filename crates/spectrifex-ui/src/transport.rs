//! The row of the card: the times, play and the jumps, and full screen.

use fx_ui::arena::{IconButton, IconKind, State};
use fx_ui::draw::{AccessState, Frame, Measure, Rect, Role, TextRun};
use fx_ui::tokens::{DATA, scale};
use spectrifex_domain::model::Model;
use spectrifex_domain::texts;

use crate::icons;
use crate::layout::Layout;
use crate::scene::{Input, Target};

/// How far each side of the play button grows.
const PLAY_GROWTH: f32 = 3.0;

pub fn draw(f: &mut Frame<Target>, m: &dyn Measure, layout: &Layout, input: &Input<'_>) {
    times(f, m, layout, input.model);
    play(f, layout, input);
    let full_screen = full_screen_icon(input.model.full_screen);
    for (area, glyph, name, target) in [
        (layout.back, icons::BACK, texts::BACK, Target::Back),
        (
            layout.forward,
            icons::FORWARD,
            texts::FORWARD,
            Target::Forward,
        ),
        (
            layout.full_screen,
            full_screen,
            texts::FULL_SCREEN,
            Target::FullScreen,
        ),
    ] {
        button(f, m, layout, input, area, glyph, name, target);
    }
}

/// A square button with a Lucide icon, lit under the pointer.
#[allow(clippy::too_many_arguments)]
pub fn button(
    f: &mut Frame<Target>,
    m: &dyn Measure,
    layout: &Layout,
    input: &Input<'_>,
    area: Rect,
    glyph: char,
    name: &str,
    target: Target,
) {
    let button = IconButton {
        kind: IconKind::App(glyph),
        name,
        target,
    };
    button.draw(f, m, &layout.theme, area, state_of(input, area));
}

pub fn state_of(input: &Input<'_>, area: Rect) -> State {
    let over = input
        .pointer
        .position
        .is_some_and(|(x, y)| area.contains(x, y));
    if over {
        return State::HOVER;
    }
    State::IDLE
}

fn times(f: &mut Frame<Target>, m: &dyn Measure, layout: &Layout, model: &Model) {
    let theme = &layout.theme;
    let font = theme.font(DATA.tabular());
    let area = layout.time;
    let (position, rest) = area.split_left(m.width(&model.position, font));
    let length = format!(" / {}", model.duration);
    f.list.text(
        position,
        &model.position,
        TextRun::new(font, theme.palette.accent_text),
    );
    f.list.text(
        rest,
        &length,
        TextRun::new(font, theme.palette.text_secondary),
    );
}

/// The main action: filled with the accent, as the selected option of the kit.
fn play(f: &mut Frame<Target>, layout: &Layout, input: &Input<'_>) {
    let theme = &layout.theme;
    let area = layout.play;
    let (glyph, name) = play_face(input.model.playing);
    // Drawn larger under the pointer; what answers to a press does not move.
    let grown = -((theme.px(PLAY_GROWTH) as f32 * input.motion.play()).round() as i32);
    f.list.fill(area.inset(grown), theme.palette.accent);
    f.list.icon(
        area,
        glyph,
        theme.icon(scale::ICON),
        theme.palette.on_accent,
    );
    f.hit(area, Target::Play);
    f.announce(area, Role::Button, name, AccessState::default());
}

fn play_face(playing: bool) -> (char, &'static str) {
    if playing {
        return (icons::PAUSE, texts::PAUSE);
    }
    (icons::PLAY, texts::PLAY)
}

fn full_screen_icon(full_screen: bool) -> char {
    if full_screen {
        return icons::EXIT_FULL_SCREEN;
    }
    icons::FULL_SCREEN
}
