//! The device in use. A driver that restarts, or a card that goes away, takes
//! it with it: the next one who asks gets another.

use std::sync::{Arc, Mutex};

use spectrifex_domain::log_warn;

use super::Gpu;
use crate::session::lock;

/// Shared by the screen and by what opens files, so both use the same device.
#[derive(Default)]
pub struct GpuSlot(Mutex<Option<Arc<Gpu>>>);

impl GpuSlot {
    /// The device, made the first time and again after it was lost.
    pub fn current(&self) -> Result<Arc<Gpu>, String> {
        // MUT: the new device is kept here.
        let mut held = lock(&self.0);
        if let Some(gpu) = held.as_ref().filter(|gpu| !gpu.lost()) {
            return Ok(Arc::clone(gpu));
        }
        if held.is_some() {
            log_warn!("the graphics device was lost: making another");
        }
        let gpu = Arc::new(Gpu::new()?);
        *held = Some(Arc::clone(&gpu));
        Ok(gpu)
    }
}
