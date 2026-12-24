//! The look of Spectrifex: what the window shows and what a click means, from
//! the model alone. It builds data with fexarium-kit; the platform paints it.

#![forbid(unsafe_code)]

mod empty;
mod fault;
pub mod icons;
pub mod input;
pub mod layout;
mod logo;
pub mod motion;
pub mod pointer;
pub mod scene;
mod seek_bar;
mod speed;
mod transport;
mod volume;
mod window_buttons;

#[cfg(test)]
mod tests;

pub use fx_ui::draw::{DrawList, Measure, Rgba};

/// The icon font (Lucide, cut down to the icons used): the program hands it to
/// the platform, which keeps it private and never installs it.
pub const LUCIDE_FONT: &[u8] = include_bytes!("../assets/fonts/lucide.ttf");
