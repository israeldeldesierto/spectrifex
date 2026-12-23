//! The open file: its session, the state of its playback and the settings that
//! go with it. It gets the time as a parameter.

use std::path::{Path, PathBuf};

use spectrifex_domain::action::SeekTarget;
use spectrifex_domain::events::AppEvent;
use spectrifex_domain::media::{MediaInfo, MediaTime};
use spectrifex_domain::playback::{Playback, PlaybackEvent, next, rewind_target};
use spectrifex_domain::ports::{MediaOpener, MediaSession, SettingsStore};
use spectrifex_domain::settings::Settings;
use spectrifex_domain::speed::Speed;

use crate::settings_keeper::SettingsKeeper;
use crate::sound;

mod news;

pub struct PlaybackService {
    opener: Box<dyn MediaOpener>,
    session: Option<Box<dyn MediaSession>>,
    state: Playback,
    /// The name of the file, for the title and the errors.
    name: String,
    speed: Speed,
    settings: SettingsKeeper,
    /// Where the seek on its way goes: the position shown until it arrives.
    seek_to: Option<MediaTime>,
    /// Play as soon as the first frame is there.
    play_when_open: bool,
    /// The file last opened.
    path: PathBuf,
    /// Where to go once it is open again after a lost device.
    resume_at: Option<(MediaTime, Speed)>,
    /// It was already opened again for a lost device.
    reopened: bool,
}

impl PlaybackService {
    pub fn new(opener: Box<dyn MediaOpener>, store: Box<dyn SettingsStore>) -> Self {
        Self {
            opener,
            session: None,
            state: Playback::Empty,
            name: String::new(),
            speed: Speed::NORMAL,
            settings: SettingsKeeper::new(store),
            seek_to: None,
            play_when_open: false,
            path: PathBuf::new(),
            resume_at: None,
            reopened: false,
        }
    }

    pub fn state(&self) -> &Playback {
        &self.state
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn info(&self) -> Option<&MediaInfo> {
        self.session.as_ref().map(|s| s.info())
    }

    pub fn settings(&self) -> Settings {
        self.settings.current()
    }

    pub fn speed(&self) -> Speed {
        self.speed
    }

    pub fn duration(&self) -> Option<MediaTime> {
        self.info().and_then(|i| i.duration)
    }

    /// Where the playback is; during a seek, where it is going.
    pub fn position(&self) -> MediaTime {
        let shown = || self.session.as_ref().map(|s| s.position());
        self.seek_to.or_else(shown).unwrap_or_default()
    }

    /// Opens a file, closing the one that was open.
    pub fn open(&mut self, path: &Path, play: bool) -> Option<AppEvent> {
        self.session = None;
        self.seek_to = None;
        self.speed = Speed::NORMAL;
        self.path = path.to_path_buf();
        self.reopened = false;
        self.resume_at = None;
        self.name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        self.play_when_open = play;
        self.apply(PlaybackEvent::Open);
        let settings = self.settings();
        match self.opener.open(path) {
            Ok(session) => {
                sound::apply(self.session.insert(session).as_mut(), settings);
                None
            }
            Err(reason) => Some(self.fail(reason)),
        }
    }

    /// Closes the file and writes what is waiting to be saved.
    pub fn close(&mut self) {
        self.session = None;
        self.seek_to = None;
        self.apply(PlaybackEvent::Close);
        self.settings.save();
    }

    pub fn toggle_play(&mut self) {
        match self.state {
            Playback::Playing | Playback::Seeking { resume: true } => self.pause(),
            Playback::Opening => self.play_when_open = !self.play_when_open,
            _ => self.play(),
        }
    }

    pub fn play(&mut self) {
        let rewind = rewind_target(&self.state, &PlaybackEvent::Play);
        if !self.apply(PlaybackEvent::Play) {
            return;
        }
        if let Some(session) = self.session.as_mut() {
            if let Some(target) = rewind {
                self.seek_to = Some(target);
                session.seek(target, true);
            }
            session.play();
        }
    }

    pub fn pause(&mut self) {
        if !self.apply(PlaybackEvent::Pause) {
            return;
        }
        if let Some(session) = self.session.as_mut() {
            session.pause();
        }
    }

    /// Goes to a point of the file, kept inside it.
    pub fn seek(&mut self, target: SeekTarget, exact: bool) {
        let duration = self.duration();
        let time = match (target, duration) {
            (SeekTarget::Time(time), _) => time,
            (SeekTarget::Fraction(part), Some(all)) => {
                MediaTime::from_secs_f64(all.as_secs_f64() * part.clamp(0.0, 1.0))
            }
            (SeekTarget::Fraction(_), None) => return,
        };
        let time = time.max(MediaTime::ZERO);
        let time = duration.map_or(time, |all| time.min(all));
        if self.session.is_none() || !self.apply(PlaybackEvent::Seek) {
            return;
        }
        self.seek_to = Some(time);
        if let Some(session) = self.session.as_mut() {
            session.seek(time, exact);
        }
    }

    pub fn seek_relative(&mut self, millis: i64) {
        let jump = MediaTime::from_micros(millis.saturating_mul(1_000));
        self.seek(SeekTarget::Time(self.position() + jump), true);
    }

    /// One frame forward or back; only while paused.
    pub fn step_frame(&mut self, forward: bool) {
        if self.state != Playback::Paused {
            return;
        }
        if let Some(session) = self.session.as_mut() {
            session.step_frame(forward);
        }
    }

    pub fn set_speed(&mut self, speed: Speed) {
        self.speed = speed;
        if let Some(session) = self.session.as_mut() {
            session.set_speed(speed);
        }
    }

    /// Moves `steps` places along the list of speeds.
    pub fn speed_step(&mut self, steps: i32) {
        let speed =
            (0..steps.unsigned_abs()).fold(self.speed, |speed, _| one_step(speed, steps > 0));
        self.set_speed(speed);
    }

    /// Changing the volume also takes the mute off.
    pub fn volume_delta(&mut self, delta: i32, now: MediaTime) {
        self.change_sound(sound::louder(self.settings(), delta), now);
    }

    pub fn toggle_mute(&mut self, now: MediaTime) {
        self.change_sound(sound::mute_toggled(self.settings()), now);
    }

    fn change_sound(&mut self, settings: Settings, now: MediaTime) {
        if !self.settings.change(settings, now) {
            return;
        }
        if let Some(session) = self.session.as_mut() {
            sound::apply(session.as_mut(), settings);
        }
    }

    /// When the settings have to be written, if they are waiting.
    pub fn next_save(&self) -> Option<MediaTime> {
        self.settings.due()
    }

    fn fail(&mut self, reason: String) -> AppEvent {
        self.apply(PlaybackEvent::Failed(reason.clone()));
        self.session = None;
        self.seek_to = None;
        AppEvent::OpenFailed {
            name: self.name.clone(),
            reason,
        }
    }

    /// Takes the transition if the table allows it, and says whether it did.
    fn apply(&mut self, event: PlaybackEvent) -> bool {
        match next(&self.state, event) {
            Some(state) => {
                self.state = state;
                true
            }
            None => false,
        }
    }
}

fn one_step(speed: Speed, faster: bool) -> Speed {
    if faster {
        return speed.next();
    }
    speed.prev()
}

#[cfg(test)]
mod tests {
    use spectrifex_domain::events::AppEvent;
    use spectrifex_domain::ports::Clock;
    use spectrifex_domain::ports::SessionEvent;
    use spectrifex_domain::texts;

    use super::*;
    use crate::testing::{FakeOpener, FakeSettings, Order};

    fn secs(seconds: i64) -> MediaTime {
        MediaTime::from_micros(seconds * 1_000_000)
    }

    /// A service over fakes, with the handles to what they recorded.
    struct Bench {
        opener: FakeOpener,
        store: FakeSettings,
        service: PlaybackService,
    }

    impl Bench {
        fn new() -> Self {
            let opener = FakeOpener {
                info: MediaInfo {
                    duration: Some(secs(100)),
                    ..MediaInfo::default()
                },
                frames: (0..100).map(secs).collect(),
                ..FakeOpener::default()
            };
            let store = FakeSettings::default();
            let service = PlaybackService::new(Box::new(opener.clone()), Box::new(store.clone()));
            Self {
                opener,
                store,
                service,
            }
        }

        /// What the session says, as if its threads had said it.
        fn news(&mut self, news: SessionEvent) -> Vec<AppEvent> {
            self.opener.events.borrow_mut().push(news);
            self.service.poll(self.opener.clock.monotonic())
        }

        fn opened(play: bool) -> Self {
            let mut bench = Self::new();
            assert_eq!(bench.service.open(Path::new("dir/movie.mkv"), play), None);
            bench.news(SessionEvent::FirstFrame);
            bench.opener.orders.borrow_mut().clear();
            bench
        }

        fn orders(&self) -> Vec<Order> {
            self.opener.orders.borrow().clone()
        }
    }

    #[test]
    fn a_lost_device_reopens_where_it_was_and_the_second_time_fails() {
        let mut bench = Bench::opened(true);
        bench.service.seek(SeekTarget::Time(secs(40)), true);
        bench.news(SessionEvent::SeekDone { ms: 1 });
        bench.opener.orders.borrow_mut().clear();
        bench.opener.orders.borrow_mut().clear();
        assert!(bench.news(SessionEvent::GpuLost).is_empty());
        // Nothing is asked of the new session until it shows its first frame.
        assert!(!bench.orders().iter().any(|o| matches!(o, Order::Seek(..))));
        bench.news(SessionEvent::FirstFrame);
        assert!(bench.orders().contains(&Order::Seek(secs(40), true)));
        assert_eq!(*bench.service.state(), Playback::Seeking { resume: true });
        let failed = bench.news(SessionEvent::GpuLost);
        assert!(matches!(
            failed.as_slice(),
            [AppEvent::OpenFailed { reason, .. }] if reason == texts::GPU_LOST
        ));
    }

    #[test]
    fn another_sound_card_goes_back_to_where_it_was_and_keeps_playing() {
        let mut bench = Bench::opened(true);
        bench.news(SessionEvent::OutputChanged);
        let at = bench.service.position();
        assert_eq!(bench.orders(), [Order::Seek(at, true)]);
        assert_eq!(*bench.service.state(), Playback::Seeking { resume: true });
        bench.news(SessionEvent::SeekDone { ms: 1 });
        assert_eq!(*bench.service.state(), Playback::Playing);
    }

    #[test]
    fn opening_waits_for_the_first_frame_and_stays_paused() {
        let mut bench = Bench::new();
        bench.service.open(Path::new("dir/movie.mkv"), false);
        assert_eq!(*bench.service.state(), Playback::Opening);
        assert_eq!(bench.service.name(), "movie.mkv");
        bench.news(SessionEvent::FirstFrame);
        assert_eq!(*bench.service.state(), Playback::Paused);
        assert!(!bench.orders().contains(&Order::Play));
    }

    #[test]
    fn opening_to_play_starts_at_the_first_frame() {
        let mut bench = Bench::new();
        bench.service.open(Path::new("a.mkv"), true);
        bench.news(SessionEvent::FirstFrame);
        assert_eq!(*bench.service.state(), Playback::Playing);
        assert_eq!(bench.orders().last(), Some(&Order::Play));
    }

    #[test]
    fn play_and_pause_reach_the_session() {
        let mut bench = Bench::opened(false);
        bench.service.toggle_play();
        bench.service.toggle_play();
        assert_eq!(bench.orders(), [Order::Play, Order::Pause]);
        assert_eq!(*bench.service.state(), Playback::Paused);
    }

    #[test]
    fn a_seek_while_paused_shows_where_it_goes_and_stays_paused() {
        let mut bench = Bench::opened(false);
        bench.service.seek(SeekTarget::Fraction(0.5), true);
        assert_eq!(bench.service.position(), secs(50));
        assert_eq!(bench.orders(), [Order::Seek(secs(50), true)]);
        bench.news(SessionEvent::SeekDone { ms: 3 });
        assert_eq!(*bench.service.state(), Playback::Paused);
    }

    #[test]
    fn jumps_add_up_before_the_first_one_arrives_and_stay_inside_the_file() {
        let mut bench = Bench::opened(false);
        bench.service.seek_relative(5_000);
        bench.service.seek_relative(5_000);
        assert_eq!(bench.service.position(), secs(10));
        bench.service.seek_relative(-60_000);
        assert_eq!(bench.service.position(), MediaTime::ZERO);
        bench.service.seek_relative(600_000);
        assert_eq!(bench.service.position(), secs(100));
    }

    #[test]
    fn at_the_end_the_session_stops_playing() {
        let mut bench = Bench::opened(true);
        bench.news(SessionEvent::Ended);
        assert_eq!(bench.orders().last(), Some(&Order::Pause));
    }

    #[test]
    fn after_the_end_play_goes_back_to_zero() {
        let mut bench = Bench::opened(true);
        bench.news(SessionEvent::Ended);
        assert_eq!(*bench.service.state(), Playback::Ended);
        bench.opener.orders.borrow_mut().clear();
        bench.service.toggle_play();
        assert_eq!(
            bench.orders(),
            [Order::Seek(MediaTime::ZERO, true), Order::Play]
        );
        bench.news(SessionEvent::SeekDone { ms: 3 });
        assert_eq!(*bench.service.state(), Playback::Playing);
    }

    #[test]
    fn opening_another_file_closes_the_one_that_was_open() {
        let mut bench = Bench::opened(false);
        bench.service.open(Path::new("other.mp4"), false);
        assert_eq!(bench.orders()[0], Order::Close);
        assert_eq!(bench.orders()[1], Order::Open("other.mp4".into()));
        assert_eq!(bench.service.name(), "other.mp4");
    }

    #[test]
    fn a_broken_file_fails_with_its_name_and_reason() {
        let mut bench = Bench::new();
        *bench.opener.failure.borrow_mut() = Some("broken".into());
        let event = bench.service.open(Path::new("dir/bad.mp4"), true);
        let expected = AppEvent::OpenFailed {
            name: "bad.mp4".into(),
            reason: "broken".into(),
        };
        assert_eq!(event, Some(expected));
        assert_eq!(*bench.service.state(), Playback::Failed("broken".into()));
    }

    #[test]
    fn a_session_that_fails_later_is_closed_and_told() {
        let mut bench = Bench::opened(true);
        let events = bench.news(SessionEvent::Failed("gone".into()));
        assert_eq!(events.len(), 1);
        assert_eq!(bench.orders().last(), Some(&Order::Close));
    }

    #[test]
    fn ten_steps_of_the_wheel_save_the_volume_once_a_second_later() {
        let mut bench = Bench::opened(false);
        let start = bench.opener.clock.monotonic();
        for step in 0..10 {
            let now = start + MediaTime::from_micros(step * 50_000);
            bench.service.volume_delta(-5, now);
            bench.service.poll(now);
        }
        assert!(bench.store.saves.borrow().is_empty());
        let due = bench.service.next_save().unwrap();
        bench.service.poll(due);
        bench.service.poll(due + secs(5));
        let saved = Settings {
            volume: 50,
            muted: false,
        };
        assert_eq!(*bench.store.saves.borrow(), [saved]);
        assert_eq!(bench.service.next_save(), None);
    }

    #[test]
    fn closing_saves_what_was_waiting() {
        let mut bench = Bench::opened(false);
        bench.service.toggle_mute(MediaTime::ZERO);
        bench.service.close();
        assert_eq!(bench.store.saves.borrow().len(), 1);
        assert_eq!(*bench.service.state(), Playback::Empty);
    }

    #[test]
    fn frame_steps_only_happen_while_paused() {
        let mut bench = Bench::opened(true);
        bench.service.step_frame(true);
        assert!(bench.orders().is_empty());
        bench.service.pause();
        bench.service.step_frame(true);
        assert_eq!(bench.orders().last(), Some(&Order::Step(true)));
    }

    #[test]
    fn the_speed_moves_along_its_list() {
        let mut bench = Bench::opened(false);
        bench.service.speed_step(2);
        assert_eq!(bench.service.speed().value(), 1.5);
        bench.service.speed_step(-20);
        assert_eq!(bench.service.speed().value(), 0.25);
    }
}
