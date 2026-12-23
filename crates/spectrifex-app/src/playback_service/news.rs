//! What the session says, and what the player does about it.

use spectrifex_domain::action::SeekTarget;
use spectrifex_domain::events::AppEvent;
use spectrifex_domain::media::MediaTime;
use spectrifex_domain::playback::{Playback, PlaybackEvent};
use spectrifex_domain::ports::SessionEvent;
use spectrifex_domain::texts;

use super::PlaybackService;

impl PlaybackService {
    /// Takes the news of the session and writes the settings when it is time.
    pub fn poll(&mut self, now: MediaTime) -> Vec<AppEvent> {
        self.settings.save_if_due(now);
        let news = self
            .session
            .as_mut()
            .map(|s| s.drain_events())
            .unwrap_or_default();
        // The rest of the news of a session that lost its device say nothing.
        if news.contains(&SessionEvent::GpuLost) {
            return self.gpu_lost().into_iter().collect();
        }
        news.into_iter().filter_map(|n| self.on_news(n)).collect()
    }

    /// Opens the file again where it was; the second time it gives up.
    fn gpu_lost(&mut self) -> Option<AppEvent> {
        if self.reopened {
            return Some(self.fail(texts::GPU_LOST.into()));
        }
        let at = self.position();
        let speed = self.speed;
        let play = matches!(
            self.state,
            Playback::Playing | Playback::Seeking { resume: true }
        );
        let path = self.path.clone();
        let failed = self.open(&path, play);
        self.reopened = true;
        self.resume_at = Some((at, speed));
        failed
    }

    fn on_news(&mut self, news: SessionEvent) -> Option<AppEvent> {
        match news {
            SessionEvent::FirstFrame => {
                if self.apply(PlaybackEvent::FirstFrame) && self.play_when_open {
                    self.play();
                }
                // Only now: a seek before the first frame would take its place.
                if let Some((at, speed)) = self.resume_at.take() {
                    self.set_speed(speed);
                    self.seek(SeekTarget::Time(at), true);
                }
            }
            SessionEvent::SeekDone { .. } => {
                if self.apply(PlaybackEvent::SeekDone) {
                    self.seek_to = None;
                }
            }
            SessionEvent::Ended => {
                if self.apply(PlaybackEvent::Ended) {
                    self.seek_to = None;
                    // Nothing more to play: the sound card is let go.
                    if let Some(session) = self.session.as_mut() {
                        session.pause();
                    }
                }
            }
            SessionEvent::GpuLost => return self.gpu_lost(),
            SessionEvent::OutputChanged => {
                self.seek(SeekTarget::Time(self.position()), true);
            }
            SessionEvent::Failed(reason) => return Some(self.fail(reason)),
        }
        None
    }
}
