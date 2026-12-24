//! The player inside the window: what it is told and what it shows.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use spectrifex_app::Core;
use spectrifex_domain::action::Action;
use spectrifex_domain::events::AppEvent;
use spectrifex_domain::media::MediaTime;
use spectrifex_domain::{log_error, texts};
use spectrifex_ui::pointer::Pointer;
use spectrifex_ui::scene::Target;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::ModifiersState;
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::Window;

use super::overlay::Overlay;
use super::{APP_NAME, keys, pixels};

/// The window and the player in it. Fields drop in this order: the player lets
/// go of the screen before the window goes.
pub(super) struct Player {
    pub(super) core: Core,
    pub(super) window: Arc<Window>,
    pub(super) pointer: Pointer,
    /// The bar of the card the button is down on.
    pub(super) dragging: Option<Target>,
    pub(super) last_picture_press: Option<Instant>,
    pub(super) overlay: Overlay,
    /// Why the last file could not be opened. It goes in the title until the
    /// interface draws it (task 5.4).
    failure: Option<String>,
    title: String,
}

impl Player {
    pub(super) fn new(core: Core, window: Arc<Window>, overlay: Overlay) -> Self {
        Self {
            core,
            window,
            pointer: Pointer::default(),
            dragging: None,
            last_picture_press: None,
            overlay,
            failure: None,
            title: APP_NAME.into(),
        }
    }

    /// Takes the size and pace of the window, and the file it was given.
    pub(super) fn start(&mut self, file: Option<PathBuf>) {
        let size = pixels(self.window.inner_size());
        let scale = self.window.scale_factor() as f32;
        self.core.resize(size, scale);
        self.follow_monitor();
        if let Some(file) = file {
            self.apply(Action::Open(file));
        }
    }

    pub(super) fn apply(&mut self, action: Action) {
        if matches!(action, Action::Open(_)) {
            self.failure = None;
        }
        self.core.apply(action);
    }

    /// The pace of the screen the window is on.
    pub(super) fn follow_monitor(&mut self) {
        let rate = self
            .window
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz())
            .filter(|rate| *rate > 0);
        if let Some(rate) = rate {
            let period = MediaTime::from_secs_f64(1_000.0 / f64::from(rate));
            self.core.set_refresh(period);
        }
    }

    /// Takes the news and says when to be woken again.
    pub(super) fn tick(&mut self, now: MediaTime) -> Option<MediaTime> {
        let wake = self.core.tick_at(now);
        for event in self.core.take_events() {
            let AppEvent::OpenFailed { name, reason } = event;
            let failure = format!("{}: {reason}", texts::cannot_open(&name));
            log_error!("{failure}");
            self.failure = Some(failure);
        }
        self.name_window();
        wake
    }

    fn name_window(&mut self) {
        let file = &self.core.model().title;
        let shown = match &self.failure {
            Some(failure) => failure,
            None => file,
        };
        let title = Some(shown)
            .filter(|shown| !shown.is_empty())
            .map_or_else(|| APP_NAME.to_string(), |s| format!("{s} · {APP_NAME}"));
        if title != self.title {
            self.window.set_title(&title);
            self.title = title;
        }
    }

    pub(super) fn key(&mut self, event: &KeyEvent, modifiers: ModifiersState) {
        if event.state != ElementState::Pressed {
            return;
        }
        let written = event.key_without_modifiers();
        let Some(key) = keys::key(&written, event.physical_key) else {
            return;
        };
        if !(event.repeat && keys::acts_once(key)) {
            self.core.on_key(key, keys::mods(modifiers));
        }
    }
}
