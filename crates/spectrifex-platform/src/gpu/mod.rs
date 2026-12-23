//! The graphics card: one Direct3D 11 device shared by the decoder and the
//! screen, so a frame never leaves it.

mod device;
mod painter;
mod slot;

pub use device::Gpu;
pub use painter::{FieldOrder, Picture, Target, VideoPainter};
pub use slot::GpuSlot;
