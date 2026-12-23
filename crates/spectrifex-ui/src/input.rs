//! What a point of the window is and what pressing it asks for.

use fx_ui::arena::value_at;
use fx_ui::draw::hit_at;
pub use fx_ui::shell::Edge;
use fx_ui::shell::{Zone, hit_zone};
use spectrifex_domain::action::{Action, SeekTarget};
use spectrifex_domain::model::Model;

use crate::scene::{Scene, Target};

/// How far each of the seek buttons goes, in milliseconds.
pub const SKIP_MS: i64 = 5_000;
/// How much one notch of the wheel changes the volume.
pub const WHEEL_STEP: i32 = 5;

/// What is under a point of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// An edge or corner to resize from.
    Resize(Edge),
    /// The bar: drag to move, double click to maximize.
    Caption,
    Control(Target),
    /// The picture or the background.
    Nothing,
}

/// A maximized or full screen window has no edges to resize from.
pub fn hit(scene: &Scene, (x, y): (i32, i32), maximized: bool) -> Hit {
    if let Some(target) = hit_at(&scene.frame.hits, x, y) {
        return Hit::Control(target);
    }
    let slots = &scene.layout.slots;
    let fixed = maximized || slots.header.is_empty();
    match hit_zone(slots, x, y) {
        Zone::Resize(edge) if !fixed => Hit::Resize(edge),
        _ if slots.header.contains(x, y) => Hit::Caption,
        _ => Hit::Nothing,
    }
}

/// What pressing `target` at `point` asks of the player. The window buttons are
/// the window's own.
pub fn action(scene: &Scene, model: &Model, target: Target, point: (i32, i32)) -> Option<Action> {
    match target {
        Target::Play => Some(Action::TogglePlay),
        Target::Back => Some(Action::SeekRelative(-SKIP_MS)),
        Target::Forward => Some(Action::SeekRelative(SKIP_MS)),
        Target::Speed => Some(Action::SetSpeed(model.speed.cycled())),
        Target::Mute => Some(Action::ToggleMute),
        Target::FullScreen => Some(Action::ToggleFullScreen),
        Target::Seek | Target::Volume => drag(scene, model, target, point),
        Target::Minimize | Target::Maximize | Target::Close | Target::Panel => None,
    }
}

/// What holding the button down on `target` and moving to `point` asks for:
/// only the two bars follow the pointer.
pub fn drag(scene: &Scene, model: &Model, target: Target, point: (i32, i32)) -> Option<Action> {
    let (x, _) = point;
    match target {
        Target::Seek => {
            let part = f64::from(value_at(scene.seek_track, x));
            Some(Action::Seek(SeekTarget::Fraction(part)))
        }
        Target::Volume => {
            let level = (value_at(scene.volume_track, x) * 100.0).round() as i32;
            Some(Action::VolumeDelta(level - model.volume))
        }
        _ => None,
    }
}

/// One notch of the wheel: up is louder.
pub fn wheel(notches: i32) -> Action {
    Action::VolumeDelta(notches.signum() * WHEEL_STEP)
}
