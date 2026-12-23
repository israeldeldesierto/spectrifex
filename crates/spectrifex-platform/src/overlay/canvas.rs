//! The card's own texture, the same size as the window.

use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};

use super::d3d::{created, failed};

pub struct Canvas {
    pub size: (u32, u32),
    pub texture: ID3D11Texture2D,
    pub view: ID3D11ShaderResourceView,
}

impl Canvas {
    pub fn new(device: &ID3D11Device, size: (u32, u32)) -> Result<Self, String> {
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
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            ..Default::default()
        };
        // MUT: the call writes its answer here.
        let mut texture = None;
        // SAFETY: the description and the output live through the call.
        unsafe { device.CreateTexture2D(&description, None, Some(&mut texture)) }
            .map_err(failed("CreateTexture2D"))?;
        let texture: ID3D11Texture2D = created(texture)?;
        // MUT: the call writes its answer here.
        let mut view = None;
        // SAFETY: the texture is of this device and the output lives through
        // the call.
        unsafe { device.CreateShaderResourceView(&texture, None, Some(&mut view)) }
            .map_err(failed("CreateShaderResourceView"))?;
        Ok(Self {
            size,
            texture,
            view: created(view)?,
        })
    }
}
