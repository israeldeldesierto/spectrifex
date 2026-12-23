//! Another speed with the same pitch: the samples go through FFmpeg's `atempo`
//! on their way to the sound card.

use std::collections::VecDeque;
use std::ffi::{CString, c_int};
use std::ptr;

use spectrifex_domain::log_warn;
use spectrifex_domain::media::MediaTime;
use spectrifex_domain::speed::Speed;
use spectrifex_ffmpeg_sys as ff;

use super::samples::SampleQueue;
use crate::audio::MixFormat;
use crate::ffmpeg::{END_OF_FILE, FilterGraph, Frame, TRY_AGAIN, check};

/// The filters from the resampled sound to what the card takes.
struct Tempo {
    /// Owns the two filters below.
    _graph: FilterGraph,
    source: *mut ff::AVFilterContext,
    sink: *mut ff::AVFilterContext,
    rate: u32,
    channels: usize,
    /// Frames given so far: the time of the next one.
    given: i64,
}

impl Tempo {
    fn new(format: MixFormat, speed: Speed) -> Result<Self, String> {
        // SAFETY: a plain allocation that nobody else holds.
        let graph = unsafe { FilterGraph::from_raw(ff::avfilter_graph_alloc()) };
        let graph = graph.ok_or("sin memoria")?;
        let (rate, channels) = (format.rate, format.channels);
        let source = add(
            &graph,
            "abuffer",
            &format!(
                "sample_rate={rate}:sample_fmt=flt:channel_layout={channels}c:time_base=1/{rate}"
            ),
        )?;
        // MUT: each filter joins the one before it.
        let mut last = source;
        for factor in speed.tempo_stages() {
            let stage = add(&graph, "atempo", &format!("tempo={factor}"))?;
            join(last, stage)?;
            last = stage;
        }
        let sink = add(&graph, "abuffersink", "")?;
        join(last, sink)?;
        // SAFETY: a graph with all its filters joined.
        let ret = unsafe { ff::avfilter_graph_config(graph.as_ptr(), ptr::null_mut()) };
        check(ret, "avfilter_graph_config")?;
        Ok(Self {
            _graph: graph,
            source,
            sink,
            rate,
            channels: usize::from(channels),
            given: 0,
        })
    }

    /// Gives it `samples`, or the end with `None`, and adds what comes out.
    fn run(&mut self, samples: Option<&[f32]>, out: &mut VecDeque<f32>) -> Result<(), String> {
        let frame = samples.map(|samples| self.frame(samples)).transpose()?;
        let raw = frame.as_ref().map_or(ptr::null_mut(), Frame::as_ptr);
        // SAFETY: a configured source and a frame of our own, or null for the
        // end; the filter takes the reference.
        let ret = unsafe { ff::av_buffersrc_add_frame(self.source, raw) };
        check(ret, "av_buffersrc_add_frame")?;
        self.drain(out)
    }

    /// The samples as a frame the source accepts.
    fn frame(&mut self, samples: &[f32]) -> Result<Frame, String> {
        let frame = Frame::new()?;
        let count = samples.len() / self.channels;
        // SAFETY: an empty frame of our own, described before it gets memory.
        unsafe {
            let raw = frame.as_ptr();
            (*raw).format = ff::AVSampleFormat_AV_SAMPLE_FMT_FLT;
            (*raw).sample_rate = self.rate as c_int;
            (*raw).ch_layout.nb_channels = self.channels as c_int;
            (*raw).nb_samples = count as c_int;
            (*raw).pts = self.given;
        }
        // SAFETY: the frame says its format, channels and length.
        let ret = unsafe { ff::av_frame_get_buffer(frame.as_ptr(), 0) };
        check(ret, "av_frame_get_buffer")?;
        // SAFETY: interleaved floats: one plane with room for `count` frames of
        // `channels` samples, which `samples` holds.
        unsafe {
            let data = (*frame.as_ptr()).extended_data;
            ptr::copy_nonoverlapping(
                samples.as_ptr(),
                (*data).cast::<f32>(),
                count * self.channels,
            );
        }
        self.given += count as i64;
        Ok(frame)
    }

    fn drain(&mut self, out: &mut VecDeque<f32>) -> Result<(), String> {
        loop {
            let frame = Frame::new()?;
            // SAFETY: a configured sink and an empty frame of our own.
            let ret = unsafe { ff::av_buffersink_get_frame(self.sink, frame.as_ptr()) };
            if ret == TRY_AGAIN || ret == END_OF_FILE {
                return Ok(());
            }
            check(ret, "av_buffersink_get_frame")?;
            // SAFETY: a frame the sink filled, interleaved floats as it was
            // configured: `nb_samples` of `channels` in one plane, which lives
            // as long as the frame.
            let samples = unsafe {
                let raw = frame.as_ptr();
                std::slice::from_raw_parts(
                    (*(*raw).extended_data).cast::<f32>(),
                    (*raw).nb_samples as usize * self.channels,
                )
            };
            out.extend(samples);
        }
    }
}

/// A filter of the graph, ready.
fn add(graph: &FilterGraph, name: &str, args: &str) -> Result<*mut ff::AVFilterContext, String> {
    let filter_name = CString::new(name).map_err(|_| "filtro sin nombre")?;
    let args = CString::new(args).map_err(|_| "filtro mal descrito")?;
    // SAFETY: a text ending in zero; returns a static filter or null.
    let filter = unsafe { ff::avfilter_get_by_name(filter_name.as_ptr()) };
    if filter.is_null() {
        return Err(format!("FFmpeg no tiene el filtro {name}"));
    }
    // MUT: FFmpeg writes the new filter here.
    let mut context = ptr::null_mut();
    // SAFETY: a live graph, which owns what it creates, and texts that live
    // through the call.
    let ret = unsafe {
        ff::avfilter_graph_create_filter(
            &mut context,
            filter,
            filter_name.as_ptr(),
            args.as_ptr(),
            ptr::null_mut(),
            graph.as_ptr(),
        )
    };
    check(ret, "avfilter_graph_create_filter")?;
    Ok(context)
}

fn join(from: *mut ff::AVFilterContext, to: *mut ff::AVFilterContext) -> Result<(), String> {
    // SAFETY: two filters of the same graph, each with one input and one output.
    check(
        unsafe { ff::avfilter_link(from, 0, to, 0) },
        "avfilter_link",
    )
    .map(drop)
}

/// The sound ready for the card at the speed asked: what a seek trimmed, and
/// through the filters unless the speed is the usual one.
pub struct Paced {
    queue: SampleQueue,
    tempo: Option<Tempo>,
    speed: Speed,
    /// What came out of the filters.
    ready: VecDeque<f32>,
    channels: usize,
}

impl Paced {
    /// If the filters cannot be made the sound plays at its own speed.
    pub fn new(format: MixFormat, speed: Speed, target: MediaTime) -> Self {
        let tempo = (speed != Speed::NORMAL)
            .then(|| Tempo::new(format, speed))
            .and_then(|made| {
                made.map_err(|error| log_warn!("audio: no speed change: {error}"))
                    .ok()
            });
        Self {
            queue: SampleQueue::new(format.channels, format.rate, target),
            tempo,
            speed,
            ready: VecDeque::new(),
            channels: usize::from(format.channels.max(1)),
        }
    }

    /// How fast what comes out goes through the file.
    pub fn speed(&self) -> f64 {
        self.tempo.as_ref().map_or(1.0, |_| self.speed.value())
    }

    pub fn base(&self) -> MediaTime {
        self.queue.base()
    }

    pub fn frames(&self) -> usize {
        match &self.tempo {
            None => self.queue.frames(),
            Some(_) => self.ready.len() / self.channels,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.frames() == 0
    }

    /// Adds the samples that start at `pts`, at the file's own speed.
    pub fn push(&mut self, pts: MediaTime, samples: &[f32]) -> Result<(), String> {
        self.queue.push(pts, samples);
        let Some(tempo) = &mut self.tempo else {
            return Ok(());
        };
        // MUT: the queue writes the samples here.
        let mut trimmed = vec![0.0; self.queue.frames() * self.channels];
        self.queue.take(&mut trimmed);
        if trimmed.is_empty() {
            return Ok(());
        }
        tempo.run(Some(&trimmed), &mut self.ready)
    }

    /// There is nothing else to add: what the filters hold comes out.
    pub fn finish(&mut self) -> Result<(), String> {
        let Some(tempo) = &mut self.tempo else {
            return Ok(());
        };
        tempo.run(None, &mut self.ready)
    }

    /// Fills `out`, which holds whole frames and no more than there are.
    pub fn take(&mut self, out: &mut [f32]) {
        if self.tempo.is_none() {
            return self.queue.take(out);
        }
        let count = out.len().min(self.ready.len());
        for (to, from) in out.iter_mut().zip(self.ready.drain(..count)) {
            *to = from;
        }
        out.iter_mut().skip(count).for_each(|sample| *sample = 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMAT: MixFormat = MixFormat {
        rate: 48_000,
        channels: 2,
        speakers: 3,
    };

    fn frames_out(speed: Speed) -> usize {
        let mut paced = Paced::new(FORMAT, speed, MediaTime::ZERO);
        let second = vec![0.25; 48_000 * 2];
        for part in 0..4 {
            let at = MediaTime::from_secs_f64(f64::from(part));
            paced.push(at, &second).unwrap();
        }
        paced.finish().unwrap();
        paced.frames()
    }

    #[test]
    fn four_seconds_last_what_the_speed_says() {
        for speed in Speed::all() {
            let expected = 4.0 * 48_000.0 / speed.value();
            let got = frames_out(speed) as f64;
            assert!(
                (got - expected).abs() < 0.03 * expected,
                "{}: {got} frames, expected {expected}",
                speed.label()
            );
        }
    }
}
