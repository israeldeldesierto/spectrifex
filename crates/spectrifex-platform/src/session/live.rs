//! A file being played: its threads, and the orders passed to them. Dropping it
//! stops them all, joins them and only then lets FFmpeg's objects go.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};

use spectrifex_domain::media::{MediaInfo, QueueLimits};
use spectrifex_domain::{log_info, log_warn};

use super::audio::{self, AudioOrder, AudioSetup};
use super::audio_decoder::AudioDecoder;
use super::control::{Waker, lock};
use super::demux::{Demuxer, Played};
use super::open::Opened;
use super::queue::{Bell, PacketQueues};
use super::video::VideoThread;
use crate::ffmpeg::Packet;
use crate::gpu::Gpu;
use crate::win::Event;

/// Where the video of a session is shown.
pub trait Screen: Send + Sync {
    fn attach(&self, session: Arc<Shared>);
    fn detach(&self, session: Arc<Shared>);
}

/// The way to the audio thread.
struct AudioLink {
    orders: Sender<AudioOrder>,
    bell: Arc<Event>,
}

impl AudioLink {
    fn send(&self, order: AudioOrder) {
        // A thread that ended has already said why.
        let _ = self.orders.send(order);
        self.bell.set();
    }
}

pub struct FfmpegSession {
    info: MediaInfo,
    has_video: bool,
    pub(super) shared: Arc<Shared>,
    packets: Arc<PacketQueues<Packet>>,
    audio: Option<AudioLink>,
    /// In the order they are joined in: video, audio, demux.
    threads: Vec<JoinHandle<()>>,
    screen: Option<Arc<dyn Screen>>,
    /// Frames were stepped through, so the sound is no longer where the
    /// picture is.
    stepped: bool,
}

mod controls;
mod decoders;
mod shared;

use self::decoders::Decoders;
pub use self::shared::{Look, Shared};

impl FfmpegSession {
    pub fn start(opened: Opened, gpu: Option<Arc<Gpu>>, waker: Waker) -> Result<Self, String> {
        let decoders = Decoders::new(&opened, gpu.as_deref())?;
        let played = Played {
            video: opened.played.video.filter(|_| decoders.video.is_some()),
            audio: opened.played.audio.filter(|_| decoders.audio.is_some()),
        };
        let audio_bell = Arc::new(Event::new()?);
        let packets = Arc::new(PacketQueues::new(
            QueueLimits::default(),
            played.video.is_some(),
            played.audio.is_some(),
            ring(&audio_bell),
        ));
        let look = Look::of(&opened.info, played.video);
        let sound = played.audio.map(|_| Arc::clone(&audio_bell));
        let shared = Arc::new(Shared::new(waker, look, sound)?);
        // MUT: its threads are added as they start.
        let mut session = Self {
            info: opened.info,
            has_video: played.video.is_some(),
            shared,
            packets,
            audio: None,
            threads: Vec::new(),
            screen: None,
            stepped: false,
        };
        if let (Some((decoder, timeline)), Some(gpu)) = (decoders.video, gpu) {
            session.start_video(VideoThread {
                decoder,
                gpu,
                timeline,
                frames: Arc::clone(&session.shared.frames),
                control: Arc::clone(&session.shared.control),
            })?;
        }
        if let Some((decoder, timeline)) = decoders.audio {
            session.start_audio(decoder, timeline, audio_bell)?;
        }
        let demuxer = Demuxer::new(opened.input, played);
        let (packets, control) = (
            Arc::clone(&session.packets),
            Arc::clone(&session.shared.control),
        );
        session.spawn("demux", move || demuxer.run(&packets, &control))?;
        Ok(session)
    }

    /// Shows its video on `screen` until it is dropped.
    pub fn show_on(&mut self, screen: Arc<dyn Screen>) {
        screen.attach(Arc::clone(&self.shared));
        self.screen = Some(screen);
    }

    fn start_video(&mut self, video: VideoThread) -> Result<(), String> {
        let packets = Arc::clone(&self.packets);
        self.spawn("video", move || video.run(&packets))
    }

    fn start_audio(
        &mut self,
        decoder: AudioDecoder,
        timeline: super::frame::Timeline,
        bell: Arc<Event>,
    ) -> Result<(), String> {
        let (orders, received) = channel();
        let setup = AudioSetup {
            decoder,
            timeline,
            orders: received,
            bell: Arc::clone(&bell),
            control: Arc::clone(&self.shared.control),
            packets: Arc::clone(&self.packets),
            leads: !self.has_video,
        };
        self.audio = Some(AudioLink { orders, bell });
        self.spawn("audio", move || audio::run(setup))
    }

    fn spawn(&mut self, name: &str, run: impl FnOnce() + Send + 'static) -> Result<(), String> {
        let counted = Running::new();
        let thread = thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let _counted = counted;
                run();
            })
            .map_err(|e| format!("no se pudo crear el hilo {name}: {e}"))?;
        self.threads.push(thread);
        Ok(())
    }

    fn tell_audio(&self, order: AudioOrder) {
        if let Some(audio) = &self.audio {
            audio.send(order);
        }
    }
}

/// The threads of all the sessions still running; the tests check they end.
pub static RUNNING_THREADS: AtomicUsize = AtomicUsize::new(0);

/// Counts one thread while it lives.
struct Running;

impl Running {
    fn new() -> Self {
        RUNNING_THREADS.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING_THREADS.fetch_sub(1, Ordering::SeqCst);
    }
}

fn ring(event: &Arc<Event>) -> Bell {
    let event = Arc::clone(event);
    Box::new(move || event.set())
}

impl Drop for FfmpegSession {
    fn drop(&mut self) {
        self.shared.control.stop();
        self.packets.close();
        self.shared.frames.close();
        if let Some(audio) = &self.audio {
            audio.bell.set();
        }
        for thread in self.threads.drain(..) {
            if thread.join().is_err() {
                log_warn!("a thread of the session ended badly");
            }
        }
        if let Some(screen) = &self.screen {
            screen.detach(Arc::clone(&self.shared));
            let stats = lock(&self.shared.control.stats);
            log_info!(
                "video closed: {} frames shown, {} dropped",
                stats.shown,
                stats.dropped
            );
        }
    }
}

#[cfg(test)]
mod tests;
