//! What the interface draws over the video, handed to the screen when it is
//! not what it was.

use std::time::{Duration, Instant};

use spectrifex_platform::{Card, Measurer};
use spectrifex_ui::DrawList;
use spectrifex_ui::motion::{Goal, Motion};
use spectrifex_ui::scene::{Input, Scene};

use super::{Player, pixels};

/// The interface as it is now and what was last handed to the screen.
pub struct Overlay {
    card: Card,
    measurer: Measurer,
    pub scene: Scene,
    shown: DrawList,
    motion: Motion,
    /// When the last step of a movement was drawn; `None` at rest.
    moved_at: Option<Instant>,
}

/// What the first step of a movement is taken to have lasted.
const FIRST_STEP: Duration = Duration::from_millis(16);

impl Overlay {
    pub fn new(card: Card) -> Result<Self, String> {
        Ok(Self {
            card,
            measurer: Measurer::new()?,
            scene: Scene::default(),
            shown: DrawList::default(),
            motion: Motion::default(),
            moved_at: None,
        })
    }
}

impl Player {
    /// Draws the interface for what the model and the mouse are now, and hands
    /// it to the screen if that changed. Says whether something is still moving.
    pub fn refresh_overlay(&mut self) -> bool {
        let goal = Goal::of(self.core.model(), &self.overlay.scene.layout, &self.pointer);
        let passed = self.overlay.moved_at.map_or(FIRST_STEP, |at| at.elapsed());
        let motion = self.overlay.motion.toward(goal, passed);
        let moving = motion != Motion::at(goal);
        self.overlay.motion = motion;
        self.overlay.moved_at = moving.then(Instant::now);
        let input = Input {
            model: self.core.model(),
            window: pixels(self.window.inner_size()),
            scale: self.window.scale_factor() as f32,
            pointer: &self.pointer,
            maximized: self.window.is_maximized(),
            motion,
        };
        let overlay = &mut self.overlay;
        overlay.scene.rebuild(&input, &overlay.measurer);
        overlay.measurer.end_frame();
        let list = &overlay.scene.frame.list;
        if *list != overlay.shown {
            overlay.shown.clone_from(list);
            overlay.card.show(list.clone());
        }
        moving
    }
}
