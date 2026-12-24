//! One frame of the window: every piece drawn in its place, with what can be
//! pressed on it.

use fx_ui::draw::{Frame, Measure, Rect};
use spectrifex_domain::layout::PixelSize;
use spectrifex_domain::model::{Model, View};

use crate::layout::Layout;
use crate::motion::{Motion, controls_shown};
use crate::pointer::Pointer;
use crate::{empty, fault, seek_bar, speed, transport, volume, window_buttons};

/// What can be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Minimize,
    Maximize,
    Close,
    Seek,
    Volume,
    Play,
    Back,
    Forward,
    Speed,
    Mute,
    FullScreen,
    /// The card itself: a press on it goes no further.
    Panel,
}

/// What the frame is drawn from.
pub struct Input<'a> {
    pub model: &'a Model,
    pub window: PixelSize,
    pub scale: f32,
    pub pointer: &'a Pointer,
    pub maximized: bool,
    pub motion: Motion,
}

/// The last frame drawn.
#[derive(Debug, Default)]
pub struct Scene {
    pub frame: Frame<Target>,
    pub layout: Layout,
    /// The lines the two bars run along; empty while they are not shown.
    pub seek_track: Rect,
    pub volume_track: Rect,
}

impl Scene {
    /// Draws the window again, back to front.
    pub fn rebuild(&mut self, input: &Input<'_>, measure: &dyn Measure) {
        self.frame.clear();
        let full_screen = input.model.full_screen;
        let hidden = input.motion.hidden();
        self.layout = Layout::new(input.window, input.scale, full_screen, hidden);
        self.seek_track = Rect::default();
        self.volume_track = Rect::default();
        match &input.model.view {
            View::Empty => empty::draw(&mut self.frame, measure, &self.layout, input.pointer),
            View::Error { title, reason } => {
                fault::draw(&mut self.frame, measure, &self.layout, title, reason);
            }
            View::Video => {}
        }
        if input.motion.gone() {
            return;
        }
        if input.model.view == View::Video {
            self.card(input, measure);
        }
        window_buttons::draw(&mut self.frame, measure, &self.layout, input);
        // On their way out they are seen and not used.
        if !controls_shown(input.model) {
            self.frame.hits.clear();
            self.seek_track = Rect::default();
            self.volume_track = Rect::default();
        }
    }

    fn card(&mut self, input: &Input<'_>, measure: &dyn Measure) {
        let (frame, layout) = (&mut self.frame, &self.layout);
        let panel = layout.theme.palette.panel.with_alpha(235);
        frame.list.fill(layout.card, panel);
        frame.hit(layout.card, Target::Panel);
        self.seek_track = seek_bar::draw(frame, measure, layout, input);
        transport::draw(frame, measure, layout, input);
        speed::draw(frame, measure, layout, input);
        self.volume_track = volume::draw(frame, measure, layout, input);
    }
}
