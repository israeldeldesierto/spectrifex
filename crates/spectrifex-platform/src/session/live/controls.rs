//! What a session is asked while it plays.

use std::sync::atomic::Ordering;

use spectrifex_domain::media::{MediaInfo, MediaTime, PlaybackStats};
use spectrifex_domain::ports::{MediaSession, SessionEvent};
use spectrifex_domain::speed::Speed;

use super::FfmpegSession;
use crate::session::audio::AudioOrder;
use crate::session::control::lock;

impl MediaSession for FfmpegSession {
    fn info(&self) -> &MediaInfo {
        &self.info
    }

    fn play(&mut self) {
        if std::mem::take(&mut self.stepped) {
            self.seek(self.position(), true);
        }
        let control = &self.shared.control;
        control.set_playing(true);
        match &self.audio {
            Some(audio) => audio.send(AudioOrder::Play),
            // Without a picture yet, the picture will start the clock.
            None if control.arrived_at(control.serial()) => control.clock.start(control.now()),
            None => {}
        }
        self.shared.frames_bell.set();
    }

    fn pause(&mut self) {
        self.shared.control.set_playing(false);
        match &self.audio {
            Some(audio) => audio.send(AudioOrder::Pause),
            None => {
                let control = &self.shared.control;
                control.clock.stop(control.now());
            }
        }
        self.shared.frames_bell.set();
    }

    fn seek(&mut self, target: MediaTime, exact: bool) {
        self.stepped = false;
        let control = &self.shared.control;
        // The serial first: whoever the next lines wake sees the new one.
        control.request_seek(target, exact);
        // Stopped at the target until the sound, or the first picture, is there.
        control.clock.set(target);
        self.shared
            .shown
            .store(target.as_micros(), Ordering::SeqCst);
        self.packets.interrupt();
        self.shared.frames.flush();
        self.tell_audio(AudioOrder::Seek);
    }

    fn set_volume(&mut self, gain: f32, muted: bool) {
        self.tell_audio(AudioOrder::Volume(gain, muted));
    }

    /// The clock takes the new pace; with sound, the stretch is made again
    /// from where it is, so the card only holds samples of one speed.
    fn set_speed(&mut self, speed: Speed) {
        let position = self.position();
        let control = &self.shared.control;
        control.set_speed(speed);
        if self.audio.is_some() {
            self.seek(position, true);
        }
    }

    /// Forward is the next frame decoded; back has to seek.
    fn step_frame(&mut self, forward: bool) {
        if !self.has_video {
            return;
        }
        if forward {
            self.stepped = true;
            self.shared.steps.fetch_add(1, Ordering::SeqCst);
            self.shared.frames_bell.set();
            return;
        }
        let before = self.position() - self.shared.look.frame_time;
        self.seek(before.max(MediaTime::ZERO), true);
    }

    fn position(&self) -> MediaTime {
        if self.has_video {
            return MediaTime::from_micros(self.shared.shown.load(Ordering::SeqCst));
        }
        let control = &self.shared.control;
        control.clock.read(control.now()).max(MediaTime::ZERO)
    }

    fn stats(&self) -> PlaybackStats {
        lock(&self.shared.control.stats).clone()
    }

    fn drain_events(&mut self) -> Vec<SessionEvent> {
        self.shared.control.take_news()
    }
}
