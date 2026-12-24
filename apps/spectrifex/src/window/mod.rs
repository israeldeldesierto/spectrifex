//! The window: winit's events go to the application, and the real adapters are
//! handed to it. No decisions.

mod keys;
mod mouse;
mod overlay;
mod player;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use spectrifex_app::{Core, Ports};
use spectrifex_domain::action::Action;
use spectrifex_domain::layout::PixelSize;
use spectrifex_domain::media::MediaTime;
use spectrifex_domain::ports::Clock;
use spectrifex_platform::{FileSettingsStore, SystemClock, create_screen};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Icon, Window, WindowId};

use self::player::Player;
use crate::os::WindowHost;

const APP_NAME: &str = "Spectrifex";
/// In logical pixels.
const FIRST_SIZE: LogicalSize<f64> = LogicalSize::new(1280.0, 720.0);
/// How often the interface is drawn while something in it moves.
const FRAME: MediaTime = MediaTime::from_micros(16_000);
const SMALLEST_SIZE: LogicalSize<f64> = LogicalSize::new(480.0, 270.0);

/// What the threads of a session tell the window: that there is news.
#[derive(Debug, Clone, Copy)]
struct Woken;

/// Opens the window, with `file` if one is given, and stays until it is
/// closed.
pub fn run(file: Option<PathBuf>, data_folder: PathBuf) -> Result<(), String> {
    let events = EventLoop::<Woken>::with_user_event()
        .build()
        .map_err(|e| format!("no hay bucle de eventos: {e}"))?;
    let app = &mut App {
        file,
        data_folder,
        proxy: events.create_proxy(),
        clock: SystemClock::new(),
        modifiers: ModifiersState::empty(),
        player: None,
        error: None,
    };
    events
        .run_app(app)
        .map_err(|e| format!("el bucle de eventos se paró: {e}"))?;
    app.error.take().map_or(Ok(()), Err)
}

struct App {
    file: Option<PathBuf>,
    data_folder: PathBuf,
    proxy: EventLoopProxy<Woken>,
    clock: SystemClock,
    /// The keys such as Control that are down.
    modifiers: ModifiersState,
    player: Option<Player>,
    /// Why the window could not be opened.
    error: Option<String>,
}

impl App {
    fn open_player(&self, events: &ActiveEventLoop) -> Result<Player, String> {
        // The resource `build.rs` embeds. Up to 32 px it holds the simplified
        // drawing, the one for the taskbar.
        let icon = Icon::from_resource(1, Some(PhysicalSize::new(32, 32))).ok();
        let attributes = Window::default_attributes()
            .with_window_icon(icon.clone())
            .with_taskbar_icon(icon)
            .with_title(APP_NAME)
            .with_inner_size(FIRST_SIZE)
            .with_min_inner_size(SMALLEST_SIZE)
            // With a file it is seen once it has the shape of its video.
            .with_visible(self.file.is_none())
            // No title bar: the three buttons float over the picture.
            .with_decorations(false)
            .with_undecorated_shadow(true);
        let window = events
            .create_window(attributes)
            .map_err(|e| format!("no se pudo crear la ventana: {e}"))?;
        let window = Arc::new(window);
        let handle = handle(&window)?;
        let proxy = self.proxy.clone();
        let waker = Arc::new(move || {
            // It only fails once the loop is over: nobody is left to tell.
            let _ = proxy.send_event(Woken);
        });
        let size = pixels(window.inner_size());
        let (surface, opener, card) =
            create_screen(handle, size, waker, spectrifex_ui::LUCIDE_FONT)?;
        let core = Core::new(Ports {
            opener: Box::new(opener),
            surface: Box::new(surface),
            host: Box::new(WindowHost::new(Arc::clone(&window), handle)),
            settings: Box::new(FileSettingsStore::new(self.data_folder.clone())),
            clock: Box::new(self.clock),
        });
        Ok(Player::new(core, window, overlay::Overlay::new(card)?))
    }
}

impl ApplicationHandler<Woken> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.player.is_some() {
            return;
        }
        match self.open_player(events) {
            Ok(player) => {
                let file = self.file.take();
                self.player.insert(player).start(file);
            }
            Err(error) => {
                self.error = Some(error);
                events.exit();
            }
        }
    }

    // The news are taken in `about_to_wait`, which follows.
    fn user_event(&mut self, _: &ActiveEventLoop, _: Woken) {}

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(player) = &mut self.player else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => {
                player.apply(Action::Close);
                events.exit();
            }
            WindowEvent::Resized(size) => {
                let scale = player.window.scale_factor() as f32;
                player.core.resize(pixels(size), scale);
            }
            WindowEvent::Moved(_) => player.follow_monitor(),
            WindowEvent::HoveredFile(_) => player.file_over(true),
            WindowEvent::HoveredFileCancelled => player.file_over(false),
            WindowEvent::DroppedFile(path) => {
                player.file_over(false);
                player.apply(Action::Open(path));
            }
            WindowEvent::CursorLeft { .. } => player.pointer_left(),
            WindowEvent::MouseWheel { delta, .. } => player.wheel(delta),
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                if player.mouse_button(button, pressed) {
                    events.exit();
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, .. } => player.key(&event, self.modifiers),
            WindowEvent::CursorMoved { position, .. } => player.pointer_moved(position),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(player) = &mut self.player else {
            return;
        };
        let now = self.clock.monotonic();
        let wake = player.tick(now);
        let moving = player.refresh_overlay();
        let wake = moving.then(|| now + FRAME).or(wake);
        let flow = match wake {
            Some(wake) => {
                let wait = (wake - now).as_secs_f64().max(0.0);
                ControlFlow::WaitUntil(Instant::now() + std::time::Duration::from_secs_f64(wait))
            }
            None => ControlFlow::Wait,
        };
        events.set_control_flow(flow);
    }
}

/// The number Windows knows the window by.
fn handle(window: &Window) -> Result<isize, String> {
    match window.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => Ok(handle.hwnd.get()),
        _ => Err("la ventana no es de Win32".into()),
    }
}

fn pixels(size: PhysicalSize<u32>) -> PixelSize {
    PixelSize {
        width: size.width,
        height: size.height,
    }
}
