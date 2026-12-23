//! Opening what decodes each stream of a file.

use spectrifex_domain::log_warn;

use crate::gpu::Gpu;
use crate::session::audio_decoder::AudioDecoder;
use crate::session::decoder::VideoDecoder;
use crate::session::frame::Timeline;
use crate::session::open::Opened;

/// The decoders of a file, made before any thread starts, so what cannot be
/// played is an error of opening.
pub(super) struct Decoders {
    pub video: Option<(VideoDecoder, Timeline)>,
    pub audio: Option<(AudioDecoder, Timeline)>,
}

impl Decoders {
    pub fn new(opened: &Opened, gpu: Option<&Gpu>) -> Result<Self, String> {
        let video = match (opened.played.video, gpu) {
            (Some(index), Some(gpu)) => {
                let (parameters, timeline) = opened.stream(index)?;
                Some((VideoDecoder::open(&parameters, gpu, false)?, timeline))
            }
            _ => None,
        };
        let audio = opened.played.audio.map(|index| {
            let (parameters, timeline) = opened.stream(index)?;
            AudioDecoder::open(&parameters).map(|d| (d, timeline))
        });
        let audio = match audio {
            Some(Ok(audio)) => Some(audio),
            // A video whose sound cannot be decoded is still worth watching.
            Some(Err(reason)) if video.is_some() => {
                log_warn!("playing without sound: {reason}");
                None
            }
            Some(Err(reason)) => return Err(reason),
            None => None,
        };
        Ok(Self { video, audio })
    }
}
