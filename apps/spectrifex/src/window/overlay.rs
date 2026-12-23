//! What the interface draws over the video, handed to the screen when it is
//! not what it was.

use spectrifex_domain::layout::Rect;
use spectrifex_platform::{Card, Measurer};
use spectrifex_ui::DrawList;
use spectrifex_ui::scene::{Input, Scene};

use super::{Player, pixels};

/// The interface as it is now and what was last handed to the screen.
pub struct Overlay {
    card: Card,
    measurer: Measurer,
    pub scene: Scene,
    shown: DrawList,
    video: Rect,
}

impl Overlay {
    pub fn new(card: Card) -> Result<Self, String> {
        Ok(Self {
            card,
            measurer: Measurer::new()?,
            scene: Scene::default(),
            shown: DrawList::default(),
            video: Rect::default(),
        })
    }
}

impl Player {
    /// Draws the interface for what the model and the mouse are now, and hands
    /// it to the screen if that changed.
    pub fn refresh_overlay(&mut self) {
        let input = Input {
            model: self.core.model(),
            window: pixels(self.window.inner_size()),
            scale: self.window.scale_factor() as f32,
            pointer: &self.pointer,
            maximized: self.window.is_maximized(),
        };
        let overlay = &mut self.overlay;
        overlay.scene.rebuild(&input, &overlay.measurer);
        overlay.measurer.end_frame();
        let video = overlay.scene.layout.video();
        if video != overlay.video {
            overlay.video = video;
            self.core.set_video_area(video);
        }
        let list = &overlay.scene.frame.list;
        if *list != overlay.shown {
            overlay.shown.clone_from(list);
            overlay.card.show(list.clone());
        }
    }
}
