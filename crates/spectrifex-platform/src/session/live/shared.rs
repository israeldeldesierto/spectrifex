//! What a session and whoever shows its frames both see.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU32};

use spectrifex_domain::color::{ColorSpaceId, color_space};
use spectrifex_domain::layout::Rotation;
use spectrifex_domain::media::{MediaInfo, MediaTime, StreamKind};

use super::ring;
use crate::session::control::{Control, Waker};
use crate::session::queue::BoundedQueue;
use crate::session::video::{FRAMES_AHEAD, FrameItem};
use crate::win::Event;

/// What the session and whoever shows its frames share.
pub struct Shared {
    pub control: Arc<Control>,
    /// The decoded frames, when there is video.
    pub frames: Arc<BoundedQueue<FrameItem>>,
    /// Rung when a frame arrives or the queue is emptied.
    pub frames_bell: Arc<Event>,
    /// The time of the frame on screen, in microseconds.
    pub shown: AtomicI64,
    /// How the pictures are to be shown.
    pub look: Look,
    /// Frames asked one at a time while paused, not yet taken.
    pub steps: AtomicU32,
    /// Rings the audio thread; `None` without sound.
    audio_bell: Option<Arc<Event>>,
}

impl Shared {
    /// What a session about to start shares; `audio_bell` is `None` without
    /// sound.
    pub(super) fn new(
        waker: Waker,
        look: Look,
        audio_bell: Option<Arc<Event>>,
    ) -> Result<Self, String> {
        let frames_bell = Arc::new(Event::new()?);
        Ok(Self {
            control: Arc::new(Control::new(waker)),
            frames: Arc::new(BoundedQueue::new(FRAMES_AHEAD, ring(&frames_bell))),
            frames_bell,
            shown: AtomicI64::new(0),
            look,
            steps: AtomicU32::new(0),
            audio_bell,
        })
    }

    /// Whoever shows the video has put up the first picture after the seek of
    /// `serial` (0: after opening). What waited for it can start.
    pub fn picture_arrived(&self, serial: u64) {
        let control = &self.control;
        control.arrived(serial);
        match &self.audio_bell {
            Some(bell) => bell.set(),
            None if control.playing() && control.arrived_at(serial) => {
                control.clock.start(control.now());
            }
            None => {}
        }
    }
}

/// What the whole video of a session has in common.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub color: ColorSpaceId,
    /// The shape of one stored pixel, width to height.
    pub sample_aspect: (u32, u32),
    /// How much the pictures are turned to be seen upright.
    pub rotation: Rotation,
    /// How long a picture stays, on average.
    pub frame_time: MediaTime,
}

/// A video that does not say its pace is taken to have this one.
const USUAL_FRAME_TIME: MediaTime = MediaTime::from_micros(40_000);

impl Look {
    /// That of the video stream of number `index`.
    pub(super) fn of(info: &MediaInfo, index: Option<usize>) -> Self {
        let video = info.streams.iter().find_map(|s| match &s.kind {
            StreamKind::Video(video) if Some(s.index) == index => Some(video.clone()),
            _ => None,
        });
        let video = video.unwrap_or_default();
        let pace = video.fps.filter(|fps| *fps > 0.0);
        Self {
            color: color_space(&video.color, video.size.height),
            sample_aspect: video.sample_aspect,
            rotation: video.rotation,
            frame_time: pace.map_or(USUAL_FRAME_TIME, |fps| MediaTime::from_secs_f64(1.0 / fps)),
        }
    }
}
