//! Small pieces of Windows the engine's threads wait on.

mod event;
mod timer;

pub use event::{Event, wait_any};
pub use timer::Timer;
