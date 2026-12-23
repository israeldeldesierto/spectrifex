//! When each frame goes on screen: what is due now and how long until more.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use spectrifex_domain::media::MediaTime;
use spectrifex_domain::ports::SessionEvent;
use spectrifex_domain::presentation::{Head, Moment, NextStep, next_step};

use super::{Presenter, SHORTEST_SLEEP};
use crate::session::{FrameItem, Shared, lock};

impl Presenter {
    /// Does everything that is due and says how long until more is; `None`
    /// when only something happening brings more.
    pub(super) fn advance(&mut self) -> Option<Duration> {
        let source = Arc::clone(self.source.as_ref()?);
        self.take_steps(&source);
        loop {
            let control = &source.control;
            let serial = control.serial();
            let clock = control.clock.read(control.now());
            let moment = Moment {
                playing: control.playing(),
                arrived: control.arrived_at(serial),
                clock,
                refresh: self.refresh,
                last_ends: self.last_ends,
            };
            match next_step(head(&source, serial), &moment) {
                NextStep::Wait => return None,
                NextStep::ShowFirst => self.show_next(&source, true),
                NextStep::Show => self.show_next(&source, false),
                NextStep::Drop => {
                    source.frames.pop();
                    lock(&source.control.stats).dropped += 1;
                }
                NextStep::NothingToShow => source.picture_arrived(serial),
                NextStep::SleepUntil(time) => {
                    let wait = (time - clock).as_secs_f64() / control.clock.speed();
                    return Some(Duration::from_secs_f64(wait.max(0.0)).max(SHORTEST_SLEEP));
                }
                NextStep::Finish => {
                    self.finish(&source, serial);
                    return None;
                }
            }
        }
    }

    /// Takes the next frame, puts it on screen and says it arrived.
    fn show_next(&mut self, source: &Shared, first: bool) {
        let Some(FrameItem::Frame(frame)) = source.frames.pop() else {
            return;
        };
        // A seek may have come in between.
        let serial = source.control.serial();
        if frame.serial != serial {
            return;
        }
        let pts = frame.pts;
        self.last_ends = pts + source.look.frame_time;
        self.current = Some(frame);
        self.paint();
        source.shown.store(pts.as_micros(), Ordering::SeqCst);
        lock(&source.control.stats).shown += 1;
        if first {
            source.picture_arrived(serial);
        }
    }

    /// One frame forward for each step asked while paused.
    fn take_steps(&mut self, source: &Shared) {
        let steps = source.steps.swap(0, Ordering::SeqCst);
        if steps == 0 || source.control.playing() {
            return;
        }
        for _ in 0..steps {
            self.show_next(source, false);
        }
        let shown = source.shown.load(Ordering::SeqCst);
        source.control.clock.set(MediaTime::from_micros(shown));
    }

    /// Says once that the video is over. The end stays in the queue, so a
    /// later play of the same stretch finds it again.
    fn finish(&mut self, source: &Shared, serial: u64) {
        if self.ended != Some(serial) {
            self.ended = Some(serial);
            source.control.tell(SessionEvent::Ended);
        }
    }
}

/// The head of the queue, dropping what a seek made stale.
fn head(source: &Shared, serial: u64) -> Head {
    loop {
        let first = source.frames.peek(|item| match item {
            FrameItem::Frame(frame) => (frame.serial, Head::Frame { pts: frame.pts }),
            FrameItem::End { serial } => (*serial, Head::End),
        });
        match first {
            None => return Head::Nothing,
            Some((of, head)) if of == serial => return head,
            Some(_) => {
                source.frames.pop();
            }
        }
    }
}
