//! The whole player behind the window: it carries out what the user asks and
//! says when it has to be woken again. It decides only what spans the window
//! and the playback; the rest belongs to [`PlaybackService`] and the domain.

use spectrifex_domain::action::Action;
use spectrifex_domain::events::AppEvent;
use spectrifex_domain::keys::{Key, Mods, action_for};
use spectrifex_domain::layout::PixelSize;
use spectrifex_domain::media::MediaTime;
use spectrifex_domain::model::{Model, View};
use spectrifex_domain::playback::{Playback, wants_display_awake};
use spectrifex_domain::ports::{Clock, Host, MediaOpener, SettingsStore, Surface};
use spectrifex_domain::timecode::next_text_change;

use crate::playback_service::PlaybackService;
use crate::view::{Chrome, player_view};

/// How long the card and the cursor stay after the last sign of the user.
const CONTROLS_TIMEOUT: MediaTime = MediaTime::from_micros(2_000_000);

/// The position shown is that of the last frame, a little behind the clock:
/// waking sooner than this would only find the same text again.
const SHORTEST_TEXT_WAIT: MediaTime = MediaTime::from_micros(20_000);

/// One adapter per port.
pub struct Ports {
    pub opener: Box<dyn MediaOpener>,
    pub surface: Box<dyn Surface>,
    pub host: Box<dyn Host>,
    pub settings: Box<dyn SettingsStore>,
    pub clock: Box<dyn Clock>,
}

pub struct Core {
    playback: PlaybackService,
    surface: Box<dyn Surface>,
    host: Box<dyn Host>,
    clock: Box<dyn Clock>,
    chrome: Chrome,
    /// What the window was last told about keeping the screen on.
    awake: bool,
    /// A file was opened and the window has not taken its shape yet.
    fit_pending: bool,
    /// The last time the user moved the mouse, pressed a key or opened a file.
    active_at: MediaTime,
    events: Vec<AppEvent>,
    model: Model,
}

impl Core {
    pub fn new(ports: Ports) -> Self {
        let playback = PlaybackService::new(ports.opener, ports.settings);
        let chrome = Chrome {
            controls_visible: true,
            full_screen: false,
        };
        let model = Model {
            revision: 1,
            ..player_view(&playback, chrome)
        };
        let active_at = ports.clock.monotonic();
        Self {
            playback,
            surface: ports.surface,
            host: ports.host,
            clock: ports.clock,
            chrome,
            awake: false,
            fit_pending: false,
            active_at,
            events: Vec::new(),
            model,
        }
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    /// What happened that the user has to know, since the last call.
    pub fn take_events(&mut self) -> Vec<AppEvent> {
        std::mem::take(&mut self.events)
    }

    /// The window changed its size or its monitor's scale.
    pub fn resize(&mut self, size: PixelSize, scale: f32) {
        self.surface.resize(size, scale);
    }

    /// The time between two refreshes of the window's monitor.
    pub fn set_refresh(&mut self, period: MediaTime) {
        self.surface.set_refresh(period);
    }

    /// A key went down: it shows the controls and may ask for something.
    pub fn on_key(&mut self, key: Key, mods: Mods) {
        self.active_at = self.clock.monotonic();
        match action_for(key, mods) {
            Some(action) => self.apply(action),
            None => self.refresh(self.active_at),
        }
    }

    pub fn apply(&mut self, action: Action) {
        let now = self.clock.monotonic();
        match action {
            Action::Open(path) => {
                self.active_at = now;
                self.fit_pending = true;
                self.events.extend(self.playback.open(&path, true));
            }
            Action::PickFile => {
                if let Some(path) = self.host.pick_file() {
                    return self.apply(Action::Open(path));
                }
            }
            Action::TogglePlay => self.playback.toggle_play(),
            // A drag along the bar asks for many: only the last one counts,
            // and each lands on its exact frame.
            Action::Seek(target) => self.playback.seek(target, true),
            Action::SeekRelative(millis) => self.playback.seek_relative(millis),
            Action::StepFrame(forward) => self.playback.step_frame(forward),
            Action::VolumeDelta(delta) => self.playback.volume_delta(delta, now),
            Action::ToggleMute => self.playback.toggle_mute(now),
            Action::SetSpeed(speed) => self.playback.set_speed(speed),
            Action::SpeedStep(steps) => self.playback.speed_step(steps),
            Action::ToggleFullScreen => self.set_full_screen(!self.chrome.full_screen),
            Action::ExitFullScreen => self.set_full_screen(false),
            Action::PointerMoved => self.active_at = now,
            Action::Close => self.playback.close(),
        }
        self.refresh(now);
    }

    /// Takes the news of the session, hides or shows the controls and says
    /// when it has to be called again by itself; `None` means only when
    /// something happens.
    pub fn tick_at(&mut self, now: MediaTime) -> Option<MediaTime> {
        let news = self.playback.poll(now);
        self.events.extend(news);
        self.refresh(now);
        self.next_wake(now)
    }

    fn next_wake(&self, now: MediaTime) -> Option<MediaTime> {
        let visible = self.chrome.controls_visible;
        let playing = *self.playback.state() == Playback::Playing;
        let hide = (playing && visible).then(|| self.active_at + CONTROLS_TIMEOUT);
        let text = (playing && visible).then(|| self.next_text_wake(now));
        [hide, text.flatten(), self.playback.next_save()]
            .into_iter()
            .flatten()
            .min()
    }

    /// When the written position changes, in the time of the clock.
    fn next_text_wake(&self, now: MediaTime) -> Option<MediaTime> {
        let position = self.playback.position();
        let next = next_text_change(position, false)?;
        let wait = (next - position).as_secs_f64() / self.playback.speed().value();
        Some(now + MediaTime::from_secs_f64(wait).max(SHORTEST_TEXT_WAIT))
    }

    fn set_full_screen(&mut self, on: bool) {
        if self.chrome.full_screen != on {
            self.chrome.full_screen = on;
            self.host.set_full_screen(on);
        }
    }

    fn refresh(&mut self, now: MediaTime) {
        // Only a playing video gets the screen to itself.
        let visible =
            *self.playback.state() != Playback::Playing || now - self.active_at < CONTROLS_TIMEOUT;
        if visible != self.chrome.controls_visible {
            self.chrome.controls_visible = visible;
            self.host.show_cursor(visible);
        }
        let awake = wants_display_awake(self.playback.state());
        if awake != self.awake {
            self.awake = awake;
            self.host.keep_display_awake(awake);
        }
        let model = Model {
            revision: self.model.revision,
            ..player_view(&self.playback, self.chrome)
        };
        if model != self.model {
            self.model = Model {
                revision: model.revision + 1,
                ..model
            };
        }
        self.fit_window();
    }

    /// Once per file, as soon as what it holds is known.
    fn fit_window(&mut self) {
        let known = self.playback.info().is_some() || matches!(self.model.view, View::Error { .. });
        if self.fit_pending && known {
            self.fit_pending = false;
            self.host.fit_video(self.model.video);
        }
    }
}

#[cfg(test)]
mod tests;
