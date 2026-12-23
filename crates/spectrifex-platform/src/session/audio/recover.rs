//! Another output, or one that stopped answering: the card is opened again and
//! the player is told, so it goes back to where it was.

use spectrifex_domain::log_warn;
use spectrifex_domain::ports::SessionEvent;

use super::{AudioThread, Stretch};
use crate::audio::AudioDevice;
use crate::session::audio_decoder::Resampler;

/// So many failures in a row end the session.
const MOST_FAILURES: u32 = 3;

impl AudioThread {
    /// After a failed turn of the thread: tries the card again.
    pub(super) fn recover(&mut self, reason: String) -> Result<(), String> {
        self.failures += 1;
        if self.failures > MOST_FAILURES {
            return Err(reason);
        }
        log_warn!("{reason}; opening the sound card again");
        self.reopen().map_err(|_| reason)
    }

    pub(super) fn reopen(&mut self) -> Result<(), String> {
        let control = &self.setup.control;
        control.clock.stop(control.now());
        let device = AudioDevice::open()?;
        let (gain, muted) = self.sound;
        device.set_volume(gain, muted)?;
        let position = control.clock.read(control.now());
        let stretch = Stretch::new(&device, control.speed(), self.stretch.serial, position);
        self.stretch = Stretch {
            announced: self.stretch.announced,
            over: self.stretch.over,
            ..stretch
        };
        self.resampler = Resampler::new(device.format);
        self.device = device;
        self.started = false;
        control.tell(SessionEvent::OutputChanged);
        Ok(())
    }
}
