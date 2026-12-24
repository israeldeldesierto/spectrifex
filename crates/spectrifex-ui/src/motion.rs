//! The few things that move: the controls slide out of the window and back, the
//! progress bar thickens and the play button grows under the pointer.

use std::time::Duration;

use fx_ui::arena::motion::ease;
use fx_ui::tokens::motion::{HOVER_MS, PANEL_MS};
use spectrifex_domain::model::{Model, View};

use crate::layout::Layout;
use crate::pointer::Pointer;

/// How far along each movement is, from 0 (at rest) to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Motion {
    /// The controls gone.
    hidden: f32,
    /// The progress bar thick.
    bar: f32,
    /// The play button large.
    play: f32,
}

/// Where the movements are heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Goal {
    pub hidden: bool,
    pub bar: bool,
    pub play: bool,
}

/// Whether the controls are there to be used.
pub fn controls_shown(model: &Model) -> bool {
    model.view != View::Video || model.controls_visible
}

impl Goal {
    pub fn of(model: &Model, layout: &Layout, pointer: &Pointer) -> Self {
        let over =
            |area: fx_ui::draw::Rect| pointer.position.is_some_and(|(x, y)| area.contains(x, y));
        Self {
            hidden: !controls_shown(model),
            bar: over(layout.seek),
            play: over(layout.play),
        }
    }
}

fn end(on: bool) -> f32 {
    f32::from(u8::from(on))
}

/// `value` after `passed` of a movement to `on` that takes `whole_ms`.
fn stepped(value: f32, on: bool, passed: Duration, whole_ms: u32) -> f32 {
    let step = passed.as_secs_f32() * 1000.0 / whole_ms as f32;
    let goal = end(on);
    value + (goal - value).clamp(-step, step)
}

impl Motion {
    /// At the goal already: nothing moves.
    pub fn at(goal: Goal) -> Self {
        Self {
            hidden: end(goal.hidden),
            bar: end(goal.bar),
            play: end(goal.play),
        }
    }

    pub fn toward(self, goal: Goal, passed: Duration) -> Self {
        Self {
            hidden: stepped(self.hidden, goal.hidden, passed, PANEL_MS),
            bar: stepped(self.bar, goal.bar, passed, HOVER_MS),
            play: stepped(self.play, goal.play, passed, HOVER_MS),
        }
    }

    pub fn hidden(&self) -> f32 {
        ease(self.hidden)
    }

    pub fn gone(&self) -> bool {
        self.hidden >= 1.0
    }

    pub fn bar(&self) -> f32 {
        ease(self.bar)
    }

    pub fn play(&self) -> f32 {
        ease(self.play)
    }
}
