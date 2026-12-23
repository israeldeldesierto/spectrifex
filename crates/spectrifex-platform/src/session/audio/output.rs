//! What goes to the sound card, and what its clock and silence say.

use spectrifex_domain::ports::SessionEvent;
use spectrifex_domain::sync::audio_clock;

use super::AudioThread;

impl AudioThread {
    /// Gives the card what fits, starts it when wanted and reads its clock.
    pub(super) fn feed(&mut self) -> Result<(), String> {
        let frames = self
            .device
            .free_frames()?
            .min(self.stretch.samples.frames());
        let samples = &mut self.stretch.samples;
        self.device.write(frames, |out| samples.take(out))?;
        let queued = self.device.padding()?;
        // The sound waits for the picture that goes with it.
        let ready = self.setup.leads || self.setup.control.arrived_at(self.stretch.serial);
        if self.playing && ready && !self.started && queued > 0 {
            self.device.start()?;
            self.started = true;
            self.setup.control.clock.start(self.setup.control.now());
        }
        if self.playing && ready && !self.started && self.stretch.drained {
            // Nothing left to hear from here: the clock goes on by itself.
            self.setup.control.clock.start(self.setup.control.now());
        }
        // With nothing queued the clock runs by itself: that carries a video
        // past the end of its sound.
        if self.started && queued > 0 {
            self.publish()?;
        }
        Ok(())
    }

    fn publish(&self) -> Result<(), String> {
        let played = self.device.played_frames()?;
        let control = &self.setup.control;
        // A seek that arrived meanwhile has already set the clock.
        if control.serial() == self.stretch.serial {
            let at = audio_clock(
                self.stretch.samples.base(),
                played,
                self.device.format.rate,
                self.stretch.samples.speed(),
            );
            control.clock.publish(at, control.now());
        }
        Ok(())
    }

    pub(super) fn announce(&mut self) {
        if !self.setup.leads {
            return;
        }
        let ready = !self.stretch.samples.is_empty()
            || self.stretch.drained
            || self.device.padding().is_ok_and(|p| p > 0);
        if ready && !self.stretch.announced {
            self.stretch.announced = true;
            self.setup.control.arrived(self.stretch.serial);
        }
        let silent = self.stretch.drained
            && self.stretch.samples.is_empty()
            && self.device.padding().is_ok_and(|p| p == 0);
        if self.playing && silent && !self.stretch.over {
            self.stretch.over = true;
            self.setup.control.clock.stop(self.setup.control.now());
            self.setup.control.tell(SessionEvent::Ended);
        }
    }
}
