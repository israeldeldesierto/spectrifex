//! How loud it is: what a change of volume or mute leaves in the settings, and
//! how a session is told.

use spectrifex_domain::ports::MediaSession;
use spectrifex_domain::settings::Settings;
use spectrifex_domain::volume::{MAX_PERCENT, gain};

/// Changing the volume also takes the mute off.
pub fn louder(settings: Settings, delta: i32) -> Settings {
    Settings {
        volume: settings.volume.saturating_add(delta).clamp(0, MAX_PERCENT),
        muted: false,
    }
}

pub fn mute_toggled(settings: Settings) -> Settings {
    Settings {
        muted: !settings.muted,
        ..settings
    }
}

pub fn apply(session: &mut dyn MediaSession, settings: Settings) {
    session.set_volume(gain(settings.volume), settings.muted);
}
