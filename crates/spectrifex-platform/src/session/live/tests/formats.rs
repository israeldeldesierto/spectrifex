//! Every test clip opens, decodes and seeks; a damaged file never brings the
//! program down.

use std::fs;

use spectrifex_domain::media::MediaTime;
use spectrifex_domain::ports::{MediaSession, SessionEvent};

use super::*;

const CLIPS: [&str; 17] = [
    "aac71_1080p24.mkv",
    "anamorphic_576p.mkv",
    "audioonly.flac",
    "av1_1080p30.mkv",
    "h264_1080p24.mp4",
    "h264_1080p30.mp4",
    "h264_1080p60.mp4",
    "hdr10_2160p.mkv",
    "hevc10_2160p30.mkv",
    "long_h264_1080p24.mp4",
    "long_hevc_2160p60.mkv",
    "mpeg2_576i25.ts",
    "mpeg4_480p.avi",
    "noaudio_1080p30.mp4",
    "rot90_1080p.mp4",
    "vfr_1080p.mkv",
    "vp9_1080p30.webm",
];

/// Lets it play, taking the pictures as a screen would.
fn run_for(session: &FfmpegSession, time: Duration) {
    let started = Instant::now();
    while started.elapsed() < time {
        sleep(Duration::from_millis(5));
        take_due_frames(session);
    }
}

fn failure(news: &[SessionEvent]) -> Option<String> {
    news.iter().find_map(|event| match event {
        SessionEvent::Failed(reason) => Some(reason.clone()),
        _ => None,
    })
}

#[test]
#[ignore = "needs bench/media, a GPU and a sound card (tools/media_tests.ps1)"]
fn every_clip_opens_decodes_and_seeks() {
    for name in CLIPS {
        let mut session = open(name);
        session.set_volume(0.0, true);
        session.play();
        run_for(&session, Duration::from_millis(800));
        let at = session.position();
        assert!(at > MediaTime::ZERO, "{name}: it did not move");
        let length = session.info().duration.expect("a duration");
        let target = MediaTime::from_secs_f64(length.as_secs_f64() / 2.0);
        session.seek(target, true);
        run_for(&session, Duration::from_millis(1_500));
        let news = session.drain_events();
        assert_eq!(failure(&news), None, "{name}");
        let seeked = news
            .iter()
            .any(|e| matches!(e, SessionEvent::SeekDone { .. }));
        let off = session.position().as_secs_f64() - target.as_secs_f64();
        eprintln!("{name}: {off:+.3} s from the target after the seek");
        assert!(seeked, "{name}: the seek never arrived");
        assert!((-0.1..3.0).contains(&off), "{name}: {off}");
    }
}

#[test]
#[ignore = "needs bench/media, a GPU and a sound card (tools/media_tests.ps1)"]
fn a_truncated_file_says_it_is_damaged() {
    let error = Opened::new(&sample("truncated.mp4")).err();
    assert_eq!(
        error.as_deref(),
        Some(spectrifex_domain::texts::DAMAGED_FILE)
    );
}

/// Clips of different containers and codecs, small enough to copy many times.
const TO_DAMAGE: [&str; 6] = [
    "h264_1080p30.mp4",
    "mpeg2_576i25.ts",
    "mpeg4_480p.avi",
    "vp9_1080p30.webm",
    "av1_1080p30.mkv",
    "audioonly.flac",
];
const COPIES: usize = 200;
const BYTES_CHANGED: usize = 32;

#[test]
#[ignore = "needs bench/media, a GPU and a sound card (tools/media_tests.ps1)"]
fn damaged_copies_never_close_the_program() {
    let originals = TO_DAMAGE.map(|name| (name, fs::read(sample(name)).unwrap()));
    let folder = std::env::temp_dir().join(format!("spectrifex-damaged-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let gpu = Arc::new(Gpu::new().unwrap());
    let mut places = scattered(COPIES * BYTES_CHANGED);
    let mut values = scattered(COPIES * BYTES_CHANGED).map(|part| (part * 255.0) as u8 + 1);
    let mut opened_count = 0;
    for (copy, (name, bytes)) in originals.iter().cycle().take(COPIES).enumerate() {
        let mut damaged = bytes.clone();
        for (part, flip) in places.by_ref().zip(&mut values).take(BYTES_CHANGED) {
            let at = (part * damaged.len() as f64) as usize;
            let byte = damaged.get_mut(at.min(bytes.len() - 1)).unwrap();
            *byte ^= flip;
        }
        let path = folder.join(format!("{copy}-{name}"));
        fs::write(&path, damaged).unwrap();
        let started = Opened::new(&path).and_then(|opened| {
            let gpu = opened.played.video.map(|_| Arc::clone(&gpu));
            FfmpegSession::start(opened, gpu, Arc::new(|| {}))
        });
        if let Ok(mut session) = started {
            opened_count += 1;
            session.set_volume(0.0, true);
            session.play();
            run_for(&session, Duration::from_millis(150));
            session.seek(MediaTime::from_micros(15_000_000), true);
            run_for(&session, Duration::from_millis(150));
        }
        fs::remove_file(&path).unwrap();
    }
    fs::remove_dir_all(&folder).unwrap();
    eprintln!("{opened_count} of {COPIES} damaged copies opened");
}
