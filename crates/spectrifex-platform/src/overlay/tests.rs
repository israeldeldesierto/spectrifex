//! The overlay on a real graphics card, drawn on a texture and read back to
//! look at its pixels. Reading a texture back is something only these tests do.
//! They need the card, so they are `#[ignore]`: `cargo test -p
//! spectrifex-platform overlay -- --ignored`.

use std::sync::Arc;

use fx_ui::draw::{DrawList, Rect, Rgba};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};

use super::Overlay;
use crate::gpu::{Gpu, Target};

const ICONS: &[u8] = include_bytes!("../../../spectrifex-ui/assets/fonts/lucide.ttf");
const BEHIND: [f32; 4] = [0.2, 0.2, 0.2, 1.0];

/// A texture like the window's back buffer, and what is behind the overlay.
struct Screen {
    gpu: Arc<Gpu>,
    target: Target,
    texture: ID3D11Texture2D,
}

/// BGRA, a row after another with no padding.
struct Pixels {
    width: u32,
    bgra: Vec<u8>,
}

impl Pixels {
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = (y * self.width + x) as usize * 4;
        [
            self.bgra[i],
            self.bgra[i + 1],
            self.bgra[i + 2],
            self.bgra[i + 3],
        ]
    }
}

impl Screen {
    fn new(size: (u32, u32)) -> Self {
        Self::on(Arc::new(Gpu::new().expect("a graphics card")), size)
    }

    fn on(gpu: Arc<Gpu>, size: (u32, u32)) -> Self {
        let description = D3D11_TEXTURE2D_DESC {
            Width: size.0,
            Height: size.1,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            ..Default::default()
        };
        let mut texture = None;
        // SAFETY: the description and the output live through the call.
        unsafe {
            gpu.device
                .CreateTexture2D(&description, None, Some(&mut texture))
        }
        .expect("a texture");
        let texture = texture.expect("a texture");
        let target = Target::new(texture.clone(), size);
        Self {
            gpu,
            target,
            texture,
        }
    }

    /// Fills it with one colour, as what the video would be.
    fn fill(&self, color: [f32; 4]) {
        let mut view = None;
        // SAFETY: a render target of this device and a live output.
        unsafe {
            self.gpu
                .device
                .CreateRenderTargetView(&self.texture, None, Some(&mut view))
        }
        .expect("a view");
        // SAFETY: the view just made, and a colour that lives through it.
        unsafe {
            self.gpu
                .context
                .ClearRenderTargetView(&view.expect("a view"), &color)
        };
    }

    fn overlay(&self) -> Overlay {
        Overlay::new(Arc::clone(&self.gpu), ICONS).expect("an overlay")
    }

    fn read(&self) -> Pixels {
        let (width, height) = self.target.size;
        let description = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..Default::default()
        };
        let mut staging = None;
        let context = &self.gpu.context;
        // SAFETY: the description and the output live through the call.
        unsafe {
            self.gpu
                .device
                .CreateTexture2D(&description, None, Some(&mut staging))
        }
        .expect("a staging texture");
        let staging: ID3D11Texture2D = staging.expect("a staging texture");
        // SAFETY: two textures of this device, of the same size and format.
        unsafe { context.CopyResource(&staging, &self.texture) };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: a staging texture mapped for reading; `mapped` lives through it.
        unsafe { context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }.expect("map");
        let mut bgra = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height as usize {
            // SAFETY: each row has `width` pixels of four bytes, `RowPitch`
            // apart, in memory that stays mapped until the `Unmap` below.
            let line = unsafe {
                std::slice::from_raw_parts(
                    mapped
                        .pData
                        .cast::<u8>()
                        .add(row * mapped.RowPitch as usize),
                    width as usize * 4,
                )
            };
            bgra.extend_from_slice(line);
        }
        // SAFETY: mapped above.
        unsafe { context.Unmap(&staging, 0) };
        Pixels { width, bgra }
    }
}

/// An opaque square and, away from it, one half see through.
fn sample() -> DrawList {
    let mut list = DrawList::default();
    let red = Rgba {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    list.fill(Rect::new(20, 20, 100, 60), red);
    list.fill(Rect::new(200, 20, 100, 60), red.with_alpha(128));
    list
}

fn near(pixel: [u8; 4], rgb: [i32; 3]) -> bool {
    let [b, g, r, _] = pixel.map(i32::from);
    [r, g, b].iter().zip(rgb).all(|(a, b)| (a - b).abs() <= 2)
}

#[test]
#[ignore = "needs a graphics card"]
fn what_the_list_covers_is_painted_and_the_rest_is_left_as_it_was() {
    let screen = Screen::new((400, 160));
    screen.fill(BEHIND);
    let mut overlay = screen.overlay();
    overlay.set(sample());
    overlay.put_over(&screen.target).expect("it draws");
    let pixels = screen.read();
    assert!(near(pixels.at(2, 2), [51, 51, 51]));
    assert!(near(pixels.at(390, 150), [51, 51, 51]));
    assert!(near(pixels.at(60, 50), [255, 0, 0]));
    assert!(
        near(pixels.at(250, 50), [153, 26, 26]),
        "{:?}",
        pixels.at(250, 50)
    );
}

#[test]
#[ignore = "needs a graphics card"]
fn the_same_picture_again_is_put_over_without_painting_it_again() {
    let screen = Screen::new((400, 160));
    let mut overlay = screen.overlay();
    overlay.set(sample());
    for _ in 0..2 {
        screen.fill(BEHIND);
        overlay.put_over(&screen.target).expect("it draws");
        assert!(!overlay.dirty);
        assert!(near(screen.read().at(60, 50), [255, 0, 0]));
    }
    overlay.set(DrawList::default());
    screen.fill(BEHIND);
    overlay.put_over(&screen.target).expect("it draws");
    assert!(near(screen.read().at(60, 50), [51, 51, 51]));
}
