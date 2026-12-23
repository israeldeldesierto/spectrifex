//! What goes over the video: the title bar, the card and the texts. The
//! interface hands a list of things to draw; fexarium-kit paints it on a
//! texture of its own only when it changes, and the parts of that texture that
//! have something are put over the picture each frame.

mod buffer;
mod canvas;
mod compositor;
mod d3d;
mod regions;
mod shader;

use std::sync::Arc;

use fx_ui::draw::{DrawList, Rgba};
use fx_win::Painter;
use windows::Win32::Graphics::Direct3D11::ID3D11RenderTargetView;
use windows::core::Interface;

use self::buffer::Instance;
use self::canvas::Canvas;
use self::compositor::Compositor;
use self::d3d::{created, failed};
use crate::gpu::{Gpu, Target};

pub struct Overlay {
    gpu: Arc<Gpu>,
    painter: Painter,
    compositor: Compositor,
    list: DrawList,
    canvas: Option<Canvas>,
    /// The parts of the window that have something, once painted.
    regions: Vec<Instance>,
    /// The list is not on the texture yet.
    dirty: bool,
    /// The view of the back buffer last drawn on, and which one it was.
    back: Option<(usize, ID3D11RenderTargetView)>,
}

// SAFETY: its objects belong to a free threaded device and to the shared
// DirectWrite factory; the Direct2D factory is single threaded, and after it is
// made only the present thread, its single owner, uses it.
unsafe impl Send for Overlay {}

impl Overlay {
    /// `icons` is the bytes of the icon font, which live as long as the
    /// program.
    pub fn new(gpu: Arc<Gpu>, icons: &'static [u8]) -> Result<Self, String> {
        Ok(Self {
            painter: Painter::new(&gpu.device, Some(icons))?,
            compositor: Compositor::new(&gpu.device)?,
            list: DrawList::default(),
            canvas: None,
            regions: Vec::new(),
            dirty: false,
            back: None,
            gpu,
        })
    }

    /// What to show from now on; an empty list takes it away.
    pub fn set(&mut self, list: DrawList) {
        self.list = list;
        self.dirty = true;
    }

    /// The window has another size: what was painted no longer fits.
    pub fn resized(&mut self) {
        self.painter.release_target();
        self.canvas = None;
        self.dirty = true;
    }

    /// Lets go of everything bound to the context and of the views of the
    /// back buffer: needed before the swapchain can be resized.
    pub fn let_go(&mut self) {
        self.back = None;
        // SAFETY: a plain call on a live context.
        unsafe { self.gpu.context.ClearState() };
    }

    /// Puts the overlay over what is drawn on `back`, which is `size` pixels.
    pub fn put_over(&mut self, back: &Target) -> Result<(), String> {
        if self.list.items().next().is_none() {
            return Ok(());
        }
        let size = back.size;
        if self.dirty || self.canvas.as_ref().is_none_or(|c| c.size != size) {
            self.paint(size)?;
        }
        if self.regions.is_empty() {
            return Ok(());
        }
        let target = self.back_view(back)?;
        let Some(canvas) = &self.canvas else {
            return Ok(());
        };
        self.compositor.draw(
            (&self.gpu.device, &self.gpu.context),
            &target,
            &canvas.view,
            size,
            &self.regions,
        )
    }

    /// Paints the list on the texture, and notes which parts have something.
    fn paint(&mut self, size: (u32, u32)) -> Result<(), String> {
        if self.canvas.as_ref().is_none_or(|c| c.size != size) {
            self.painter.release_target();
            self.canvas = Some(Canvas::new(&self.gpu.device, size)?);
        }
        let Some(canvas) = &self.canvas else {
            return Ok(());
        };
        self.painter
            .paint(&self.list, &canvas.texture, Some(Rgba::default()))?;
        self.regions = regions::merge(&regions::areas(&self.list), size)
            .iter()
            .map(|r| [r.x as f32, r.y as f32, r.width as f32, r.height as f32])
            .collect();
        self.dirty = false;
        Ok(())
    }

    /// The view to draw on the back buffer, made again only when it is
    /// another texture.
    fn back_view(&mut self, back: &Target) -> Result<ID3D11RenderTargetView, String> {
        let texture = back.texture();
        let id = texture.as_raw() as usize;
        if let Some((same, view)) = &self.back
            && *same == id
        {
            return Ok(view.clone());
        }
        // MUT: the call writes its answer here.
        let mut view = None;
        // SAFETY: the texture is a render target of this device and the output
        // lives through the call.
        unsafe {
            self.gpu
                .device
                .CreateRenderTargetView(texture, None, Some(&mut view))
        }
        .map_err(failed("CreateRenderTargetView"))?;
        let view = created(view)?;
        self.back = Some((id, view.clone()));
        Ok(view)
    }
}

#[cfg(test)]
mod tests;
