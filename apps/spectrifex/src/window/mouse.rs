//! The mouse in the window: what winit says goes to the interface, which says
//! what it means (`spectrifex-ui`). The window only carries it out.

use std::time::{Duration, Instant};

use spectrifex_domain::action::Action;
use spectrifex_ui::input::{self, Edge, Hit};
use spectrifex_ui::scene::Target;
use winit::dpi::PhysicalPosition;
use winit::event::{MouseButton, MouseScrollDelta};
use winit::window::{CursorIcon, ResizeDirection};

use super::Player;

/// Two presses on the bar this close make a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
/// How many pixels of a precise wheel are a notch.
const PIXELS_PER_NOTCH: f64 = 40.0;

fn direction(edge: Edge) -> ResizeDirection {
    match edge {
        Edge::Top => ResizeDirection::North,
        Edge::Bottom => ResizeDirection::South,
        Edge::Right => ResizeDirection::East,
        Edge::Left => ResizeDirection::West,
        Edge::TopRight => ResizeDirection::NorthEast,
        Edge::TopLeft => ResizeDirection::NorthWest,
        Edge::BottomRight => ResizeDirection::SouthEast,
        Edge::BottomLeft => ResizeDirection::SouthWest,
    }
}

/// Whether a point belongs to the title bar, where the right button opens the
/// menu of the window.
fn on_the_bar(hit: Hit) -> bool {
    matches!(
        hit,
        Hit::Caption | Hit::Control(Target::Minimize | Target::Maximize | Target::Close)
    )
}

impl Player {
    fn hit(&self, point: (i32, i32)) -> Hit {
        input::hit(&self.overlay.scene, point, self.window.is_maximized())
    }

    fn drag_to(&mut self, target: Target, point: (i32, i32)) {
        let asked = input::drag(&self.overlay.scene, self.core.model(), target, point);
        if let Some(action) = asked {
            self.apply(action);
        }
    }

    /// Windows also says the mouse moved when it did not.
    pub fn pointer_moved(&mut self, to: PhysicalPosition<f64>) {
        let point = (to.x.round() as i32, to.y.round() as i32);
        if self.pointer.position.replace(point) == Some(point) {
            return;
        }
        self.apply(Action::PointerMoved);
        if let Some(target) = self.dragging {
            return self.drag_to(target, point);
        }
        let icon = match self.hit(point) {
            Hit::Resize(edge) => CursorIcon::from(direction(edge)),
            _ => CursorIcon::Default,
        };
        self.window.set_cursor(icon);
    }

    pub fn pointer_left(&mut self) {
        self.pointer.position = None;
    }

    pub fn file_over(&mut self, over: bool) {
        self.pointer.file_over = over;
    }

    /// Whether the window has to close.
    pub fn mouse_button(&mut self, button: MouseButton, pressed: bool) -> bool {
        let Some(point) = self.pointer.position else {
            return false;
        };
        match (button, pressed) {
            (MouseButton::Left, true) => return self.press(point),
            (MouseButton::Left, false) => self.dragging = None,
            (MouseButton::Right, true) if on_the_bar(self.hit(point)) => {
                self.window
                    .show_window_menu(PhysicalPosition::new(point.0, point.1));
            }
            _ => {}
        }
        false
    }

    fn press(&mut self, point: (i32, i32)) -> bool {
        match self.hit(point) {
            Hit::Resize(edge) => {
                // It can only fail when the window is not in a state to resize.
                let _ = self.window.drag_resize_window(direction(edge));
            }
            Hit::Caption => self.press_bar(),
            Hit::Control(Target::Minimize) => self.window.set_minimized(true),
            Hit::Control(Target::Maximize) => self.toggle_maximized(),
            Hit::Control(Target::Close) => {
                self.apply(Action::Close);
                return true;
            }
            Hit::Control(target) => self.press_control(target, point),
            Hit::Nothing => {}
        }
        false
    }

    fn press_control(&mut self, target: Target, point: (i32, i32)) {
        // The two bars follow the pointer while the button is down.
        self.dragging = matches!(target, Target::Seek | Target::Volume).then_some(target);
        let asked = input::action(&self.overlay.scene, self.core.model(), target, point);
        if let Some(action) = asked {
            self.apply(action);
        }
    }

    /// A press on the bar drags the window; two in a row maximize it.
    fn press_bar(&mut self) {
        let now = Instant::now();
        let double = self
            .last_bar_press
            .is_some_and(|before| now - before <= DOUBLE_CLICK);
        self.last_bar_press = (!double).then_some(now);
        if double {
            return self.toggle_maximized();
        }
        // It can only fail when the window is not in a state to move.
        let _ = self.window.drag_window();
    }

    fn toggle_maximized(&self) {
        self.window.set_maximized(!self.window.is_maximized());
    }

    pub fn wheel(&mut self, delta: MouseScrollDelta) {
        let notches = match delta {
            MouseScrollDelta::LineDelta(_, y) => f64::from(y),
            MouseScrollDelta::PixelDelta(moved) => moved.y / PIXELS_PER_NOTCH,
        };
        let notches = notches.round() as i32;
        if notches != 0 {
            self.apply(input::wheel(notches));
        }
    }
}
