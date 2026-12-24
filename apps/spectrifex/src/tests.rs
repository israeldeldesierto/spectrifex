//! PNGs of the window in its states, to look at them. They are written to
//! `target/pictures`: `cargo test -p spectrifex pictures -- --ignored`.

use std::path::PathBuf;

use spectrifex_domain::layout::PixelSize;
use spectrifex_domain::model::{Model, View};
use spectrifex_domain::speed::Speed;
use spectrifex_domain::texts;
use spectrifex_platform::{Measurer, Painter, save_png};
use spectrifex_ui::motion::{Goal, Motion};
use spectrifex_ui::pointer::Pointer;
use spectrifex_ui::scene::{Input, Scene};
use spectrifex_ui::{LUCIDE_FONT, Rgba};

/// A grey where the video would be.
const VIDEO: u8 = 96;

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
        ..Model::default()
    }
}

fn states() -> [(&'static str, Model); 4] {
    let error = View::Error {
        title: texts::cannot_open("pelicula.mkv"),
        reason: texts::DAMAGED_FILE.into(),
    };
    [
        ("empty", Model::default()),
        ("video", playing()),
        (
            "error",
            Model {
                view: error,
                ..Model::default()
            },
        ),
        (
            "full_screen",
            Model {
                full_screen: true,
                ..playing()
            },
        ),
    ]
}

fn picture(model: &Model, scale: f32, path: &std::path::Path) -> Result<(), String> {
    let size = PixelSize {
        width: (1280.0 * scale) as u32,
        height: (720.0 * scale) as u32,
    };
    let input = Input {
        model,
        window: size,
        scale,
        pointer: &Pointer::default(),
        maximized: false,
        motion: Motion::at(Goal::default()),
    };
    let mut scene = Scene::default();
    scene.rebuild(&input, &Measurer::new()?);
    let behind = Rgba {
        r: VIDEO,
        g: VIDEO,
        b: VIDEO,
        a: 255,
    };
    let pixels = Painter::offscreen(Some(LUCIDE_FONT))?.snapshot(
        &scene.frame.list,
        size.width,
        size.height,
        behind,
    )?;
    save_png(path, &pixels, size.width, size.height)
}

#[test]
#[ignore = "writes files to look at"]
fn pictures_of_every_state() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
    std::fs::create_dir_all(&folder).expect("the folder");
    for (name, model) in states() {
        for (percent, scale) in [(100, 1.0), (150, 1.5)] {
            let path = folder.join(format!("{name}_{percent}.png"));
            picture(&model, scale, &path).expect("a picture");
        }
    }
}
