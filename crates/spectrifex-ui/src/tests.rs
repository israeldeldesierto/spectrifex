//! The window and its clicks, at the sizes and scales the plan asks for.

use std::time::Duration;

use fx_draw::testing::FakeMeasure;
use fx_ui::draw::Rect;
use fx_ui::shell::Edge;
use spectrifex_domain::action::{Action, SeekTarget};
use spectrifex_domain::layout::PixelSize;
use spectrifex_domain::model::{Model, View};
use spectrifex_domain::speed::Speed;
use spectrifex_domain::texts;

use crate::input::{Hit, action, drag, hit, wheel};
use crate::motion::{Goal, Motion};
use crate::pointer::Pointer;
use crate::scene::{Input, Scene, Target};

const WIDTHS: [u32; 3] = [480, 800, 1280];
const SCALES: [f32; 2] = [1.0, 1.5];

fn playing() -> Model {
    Model {
        title: "film.mp4".into(),
        position: "00:12:45".into(),
        duration: "00:32:10".into(),
        progress: 0.4,
        duration_secs: 1930.0,
        playing: true,
        volume: 70,
        speed: Speed::NORMAL,
        controls_visible: true,
        view: View::Video,
        revision: 1,
        ..Model::default()
    }
}

fn scene_of(model: &Model, (width, scale): (u32, f32), pointer: &Pointer) -> Scene {
    let px = |logical: u32| (logical as f32 * scale).round() as u32;
    let mut scene = Scene::default();
    let input = Input {
        model,
        window: PixelSize {
            width: px(width),
            height: px(600),
        },
        scale,
        pointer,
        maximized: false,
        motion: Motion::at(Goal {
            hidden: !crate::motion::controls_shown(model),
            ..Goal::default()
        }),
    };
    scene.rebuild(&input, &FakeMeasure);
    scene
}

fn sizes() -> impl Iterator<Item = (u32, f32)> {
    WIDTHS
        .into_iter()
        .flat_map(|width| SCALES.map(|scale| (width, scale)))
}

fn middle(area: Rect) -> (i32, i32) {
    (area.x + area.w / 2, area.y + area.h / 2)
}

/// What a press in the middle of `area` asks for.
fn pressed(scene: &Scene, model: &Model, area: Rect) -> Option<Action> {
    let point = middle(area);
    match hit(scene, point, false) {
        Hit::Control(target) => action(scene, model, target, point),
        _ => None,
    }
}

#[test]
fn every_button_asks_for_its_action() {
    let model = playing();
    for size in sizes() {
        let scene = scene_of(&model, size, &Pointer::default());
        let layout = scene.layout;
        for (area, expected) in [
            (layout.play, Action::TogglePlay),
            (layout.back, Action::SeekRelative(-5_000)),
            (layout.forward, Action::SeekRelative(5_000)),
            (layout.mute, Action::ToggleMute),
            (layout.full_screen, Action::ToggleFullScreen),
        ] {
            assert_eq!(pressed(&scene, &model, area), Some(expected), "{size:?}");
        }
    }
}

#[test]
fn a_press_on_the_bar_seeks_to_the_point_under_it() {
    let model = playing();
    for size in sizes() {
        let scene = scene_of(&model, size, &Pointer::default());
        let asked = pressed(&scene, &model, scene.layout.seek);
        let Some(Action::Seek(SeekTarget::Fraction(part))) = asked else {
            panic!("{size:?}: {asked:?}");
        };
        assert!((part - 0.5).abs() < 0.01, "{size:?}: {part}");
        let far = drag(&scene, &model, Target::Seek, (9_000, 0));
        assert_eq!(far, Some(Action::Seek(SeekTarget::Fraction(1.0))));
    }
}

#[test]
fn a_wide_window_has_the_speed_and_the_volume_bar_and_a_narrow_one_does_not() {
    let model = playing();
    for size @ (width, _) in sizes() {
        let scene = scene_of(&model, size, &Pointer::default());
        let (speed, volume) = (scene.layout.speed, scene.layout.volume);
        if width < 640 {
            assert!(speed.is_empty() && volume.is_empty(), "{size:?}");
            continue;
        }
        let next = Speed::NORMAL.cycled();
        assert_eq!(pressed(&scene, &model, speed), Some(Action::SetSpeed(next)));
        let level = drag(&scene, &model, Target::Volume, (scene.volume_track.x, 0));
        assert_eq!(level, Some(Action::VolumeDelta(-70)), "{size:?}");
    }
}

#[test]
fn the_controls_do_not_overlap() {
    for size in sizes() {
        let layout = scene_of(&playing(), size, &Pointer::default()).layout;
        let row = [
            layout.time,
            layout.back,
            layout.play,
            layout.forward,
            layout.speed,
            layout.mute,
            layout.volume,
            layout.full_screen,
        ];
        let shown: Vec<Rect> = row.into_iter().filter(|area| !area.is_empty()).collect();
        for pair in shown.windows(2) {
            let [a, b] = pair else { continue };
            assert!(a.right() <= b.x, "{size:?}: {a:?} {b:?}");
        }
    }
}

#[test]
fn the_window_buttons_float_and_the_picture_drags_the_window() {
    let model = playing();
    for size in sizes() {
        let scene = scene_of(&model, size, &Pointer::default());
        let [minimize, maximize, close] = scene.layout.buttons;
        assert_eq!(
            (minimize.y, close.right()),
            (0, scene.layout.slots.window.w)
        );
        for (area, target) in [
            (minimize, Target::Minimize),
            (maximize, Target::Maximize),
            (close, Target::Close),
        ] {
            assert_eq!(hit(&scene, middle(area), false), Hit::Control(target));
        }
        let picture = (
            scene.layout.slots.window.w / 2,
            scene.layout.slots.window.h / 3,
        );
        assert_eq!(hit(&scene, picture, false), Hit::Picture, "{size:?}");
    }
}

#[test]
fn a_maximized_window_has_no_edges_to_resize() {
    let scene = scene_of(&playing(), (1280, 1.0), &Pointer::default());
    assert_eq!(hit(&scene, (0, 300), false), Hit::Resize(Edge::Left));
    assert_eq!(hit(&scene, (0, 300), true), Hit::Picture);
}

#[test]
fn full_screen_has_no_window_buttons() {
    let model = Model {
        full_screen: true,
        ..playing()
    };
    let scene = scene_of(&model, (1280, 1.0), &Pointer::default());
    assert!(scene.layout.buttons.iter().all(|button| button.is_empty()));
    assert_eq!(hit(&scene, (0, 0), false), Hit::Picture);
}

#[test]
fn without_the_controls_nothing_is_drawn_or_answers() {
    let model = Model {
        controls_visible: false,
        ..playing()
    };
    let scene = scene_of(&model, (1280, 1.0), &Pointer::default());
    let play = scene.layout.play;
    assert_eq!(hit(&scene, middle(play), false), Hit::Picture);
    assert!(scene.seek_track.is_empty());
    assert_eq!(scene.frame.list.items().count(), 0);
}

#[test]
fn a_movement_takes_its_time_and_stops_at_its_goal() {
    let goal = Goal {
        hidden: true,
        ..Goal::default()
    };
    let half = Motion::default().toward(goal, Duration::from_millis(110));
    assert!(half.hidden() > 0.0 && !half.gone());
    let done = half.toward(goal, Duration::from_millis(500));
    assert!(done.gone());
    assert_eq!(done, Motion::at(goal));
}

#[test]
fn an_empty_window_says_how_to_open_a_file_and_an_error_says_why() {
    let empty = scene_of(&Model::default(), (800, 1.0), &Pointer::default());
    assert!(empty.frame.list.find_text(texts::DROP_HINT).is_some());
    let broken = Model {
        view: View::Error {
            title: "No se puede abrir a.mkv".into(),
            reason: "El archivo está dañado".into(),
        },
        ..Model::default()
    };
    let scene = scene_of(&broken, (800, 1.0), &Pointer::default());
    let said: Vec<&str> = scene.frame.list.texts().map(|text| text.1).collect();
    assert!(said.contains(&"El archivo está dañado"), "{said:?}");
}

#[test]
fn the_time_under_the_pointer_is_named_over_the_bar() {
    let model = playing();
    let quiet = scene_of(&model, (1280, 1.0), &Pointer::default());
    let (x, y) = middle(quiet.layout.seek);
    let scene = scene_of(&model, (1280, 1.0), &Pointer::at(x, y));
    assert!(scene.frame.list.find_text("00:16:05").is_some());
}

#[test]
fn the_wheel_turns_the_volume() {
    assert_eq!(wheel(3), Action::VolumeDelta(5));
    assert_eq!(wheel(-1), Action::VolumeDelta(-5));
}

#[test]
fn the_interface_writes_no_colour_of_its_own() {
    let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let found = fx_ui::tokens::guard::only_tokens_in(&sources, &[]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn the_empty_window_draws_the_full_logo() {
    let mut frame: fx_draw::Frame<()> = fx_draw::Frame::default();
    let theme = fx_ui::tokens::Theme::dark(1.0);
    crate::logo::MARK.draw(&mut frame, &theme, 0, 0, 32);
    // Two letter pieces and three stripes; the simplified drawing has one stripe.
    assert_eq!(frame.list.base.len(), 5);
}
