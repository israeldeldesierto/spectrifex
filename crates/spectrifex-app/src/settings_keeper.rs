//! The settings and when they are written: a while after the last change, not on
//! every step of the mouse wheel.

use spectrifex_domain::log_warn;
use spectrifex_domain::media::MediaTime;
use spectrifex_domain::ports::SettingsStore;
use spectrifex_domain::settings::Settings;

const SAVE_DELAY: MediaTime = MediaTime::from_micros(1_000_000);

pub struct SettingsKeeper {
    store: Box<dyn SettingsStore>,
    current: Settings,
    /// What the store has, as far as this keeper knows.
    saved: Settings,
    save_at: Option<MediaTime>,
}

impl SettingsKeeper {
    pub fn new(store: Box<dyn SettingsStore>) -> Self {
        let current = store.load();
        Self {
            store,
            current,
            saved: current,
            save_at: None,
        }
    }

    pub fn current(&self) -> Settings {
        self.current
    }

    /// Takes new settings and says whether they differ from the ones there were.
    pub fn change(&mut self, settings: Settings, now: MediaTime) -> bool {
        if settings == self.current {
            return false;
        }
        self.current = settings;
        self.save_at = Some(now + SAVE_DELAY);
        true
    }

    /// When the settings have to be written, if they are waiting.
    pub fn due(&self) -> Option<MediaTime> {
        self.save_at
    }

    pub fn save_if_due(&mut self, now: MediaTime) {
        if self.save_at.is_some_and(|at| now >= at) {
            self.save();
        }
    }

    pub fn save(&mut self) {
        self.save_at = None;
        if self.current == self.saved {
            return;
        }
        match self.store.save(&self.current) {
            Ok(()) => self.saved = self.current,
            Err(error) => log_warn!("the settings were not saved: {error}"),
        }
    }
}
