//! Everything on screen that belongs to one device, made and dropped together:
//! the swapchain, the video painter and the card.

use std::sync::Arc;

use fx_ui::draw::DrawList;
use spectrifex_domain::layout::{PixelSize, Rect, fit};
use spectrifex_domain::log_error;

use super::swapchain::Swapchain;
use crate::gpu::{Gpu, Picture, VideoPainter};
use crate::overlay::Overlay;
use crate::session::{DecodedFrame, Shared};

pub struct Drawing {
    pub gpu: Arc<Gpu>,
    swapchain: Swapchain,
    painter: VideoPainter,
    /// The title bar and the card; `None` if they could not be made.
    overlay: Option<Overlay>,
}

impl Drawing {
    pub fn new(
        gpu: Arc<Gpu>,
        window: isize,
        size: PixelSize,
        icons: &'static [u8],
    ) -> Result<Self, String> {
        let swapchain = Swapchain::new(&gpu, window, (size.width, size.height))?;
        // Without it the video still plays, only without the card.
        let overlay = Overlay::new(Arc::clone(&gpu), icons)
            .map_err(|error| log_error!("the card cannot be drawn: {error}"))
            .ok();
        Ok(Self {
            painter: VideoPainter::new(Arc::clone(&gpu)),
            gpu,
            swapchain,
            overlay,
        })
    }

    /// Destroys the swapchain now: Direct3D puts destruction off, and the
    /// window takes no other one while this one lasts.
    // MUT: the painters are emptied before they are dropped.
    pub fn release(mut self) {
        self.painter.forget_targets();
        if let Some(overlay) = &mut self.overlay {
            overlay.let_go();
        }
        let gpu = Arc::clone(&self.gpu);
        drop(self);
        // SAFETY: a plain call on a live context.
        unsafe {
            gpu.context.ClearState();
            gpu.context.Flush();
        }
    }

    pub fn show(&mut self, list: DrawList) {
        if let Some(overlay) = &mut self.overlay {
            overlay.set(list);
        }
    }

    /// Lets go of what was made for the video shown until now.
    pub fn forget_video(&mut self) {
        self.painter = VideoPainter::new(Arc::clone(&self.gpu));
    }

    pub fn resize(&mut self, size: PixelSize) {
        if self.swapchain.size() == (size.width, size.height) {
            return;
        }
        self.painter.forget_targets();
        if let Some(overlay) = &mut self.overlay {
            overlay.let_go();
        }
        if let Err(error) = self.swapchain.resize((size.width, size.height)) {
            log_error!("{error}");
        }
        if let Some(overlay) = &mut self.overlay {
            overlay.resized();
        }
    }

    /// Draws and presents: the picture as large as it fits in `room` (the
    /// whole window until it is said), over black, and the card over it.
    pub fn present(
        &mut self,
        video: Option<(&DecodedFrame, &Shared)>,
        room: Option<Rect>,
    ) -> Result<(), String> {
        self.swapchain.wait_for_room();
        self.draw(video, room)?;
        self.swapchain.present()
    }

    fn draw(
        &mut self,
        video: Option<(&DecodedFrame, &Shared)>,
        room: Option<Rect>,
    ) -> Result<(), String> {
        let (width, height) = self.swapchain.size();
        let room = room.unwrap_or(Rect {
            x: 0,
            y: 0,
            width,
            height,
        });
        match video {
            Some((frame, source)) => {
                let visible = PixelSize {
                    width: frame.size.0,
                    height: frame.size.1,
                };
                let look = &source.look;
                let area = fit(visible, look.sample_aspect, look.rotation, room);
                let (texture, slice) = frame.surface();
                let picture = Picture {
                    texture,
                    slice,
                    size: frame.size,
                    color: look.color,
                    rotation: look.rotation,
                    interlaced: frame.interlaced,
                };
                let target = self.swapchain.back_buffer()?;
                self.painter.paint(&picture, target, area)?;
            }
            None => self.swapchain.clear_black(&self.gpu)?,
        }
        let Some(overlay) = &mut self.overlay else {
            return Ok(());
        };
        overlay.put_over(self.swapchain.back_buffer()?)
    }
}
