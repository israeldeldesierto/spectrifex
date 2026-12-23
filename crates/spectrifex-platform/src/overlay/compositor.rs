//! Puts parts of one texture over another: the shaders, how an instance is
//! read and the blending.

use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE,
    D3D11_BLEND_OP_ADD, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_INPUT_ELEMENT_DESC,
    D3D11_INPUT_PER_INSTANCE_DATA, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_USAGE_DEFAULT,
    D3D11_VIEWPORT, ID3D11BlendState, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext,
    ID3D11InputLayout, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11ShaderResourceView,
    ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32G32B32A32_FLOAT;
use windows::core::s;

use super::buffer::{Instance, InstanceBuffer};
use super::d3d::{created, failed};
use super::shader::compile;

pub struct Compositor {
    vertex_shader: ID3D11VertexShader,
    pixel_shader: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    blend: ID3D11BlendState,
    /// The size of what is drawn on, for the vertex shader.
    frame: ID3D11Buffer,
    instances: InstanceBuffer,
}

impl Compositor {
    pub fn new(device: &ID3D11Device) -> Result<Self, String> {
        let vertex_code = compile(s!("vs_main"), s!("vs_5_0"))?;
        let pixel_code = compile(s!("ps_main"), s!("ps_5_0"))?;
        // MUT: the call writes its answer here.
        let mut vertex_shader = None;
        // SAFETY: the code and the output live through the call.
        unsafe { device.CreateVertexShader(vertex_code.bytes(), None, Some(&mut vertex_shader)) }
            .map_err(failed("CreateVertexShader"))?;
        // MUT: the call writes its answer here.
        let mut pixel_shader = None;
        // SAFETY: the same.
        unsafe { device.CreatePixelShader(pixel_code.bytes(), None, Some(&mut pixel_shader)) }
            .map_err(failed("CreatePixelShader"))?;
        Ok(Self {
            vertex_shader: created(vertex_shader)?,
            pixel_shader: created(pixel_shader)?,
            layout: layout(device, vertex_code.bytes())?,
            blend: blend(device)?,
            frame: frame_buffer(device)?,
            instances: InstanceBuffer::default(),
        })
    }

    /// Draws `areas` of `card` over `target`, both `size` pixels. It leaves the
    /// context empty, so `card` can be painted on again.
    pub fn draw(
        &mut self,
        (device, context): (&ID3D11Device, &ID3D11DeviceContext),
        target: &ID3D11RenderTargetView,
        card: &ID3D11ShaderResourceView,
        size: (u32, u32),
        areas: &[Instance],
    ) -> Result<(), String> {
        let count = u32::try_from(areas.len()).map_err(|_| "tarjeta: demasiado que pintar")?;
        // SAFETY: a plain call on a live context: what the painter of the card
        // left set does not reach this draw.
        unsafe { context.ClearState() };
        self.bind(context, target, card, size);
        self.instances.upload(device, context, areas)?;
        // SAFETY: four corners for each instance, and the buffer holds `count`.
        unsafe { context.DrawInstanced(4, count, 0, 0) };
        // SAFETY: as above.
        unsafe { context.ClearState() };
        Ok(())
    }

    fn bind(
        &self,
        context: &ID3D11DeviceContext,
        target: &ID3D11RenderTargetView,
        card: &ID3D11ShaderResourceView,
        size: (u32, u32),
    ) {
        let data = [size.0 as f32, size.1 as f32, 0.0, 0.0];
        let viewport = D3D11_VIEWPORT {
            Width: size.0 as f32,
            Height: size.1 as f32,
            MaxDepth: 1.0,
            ..Default::default()
        };
        // SAFETY: the buffer is of this device and holds four floats, which
        // `data` is and keeps through the call.
        unsafe { context.UpdateSubresource(&self.frame, 0, None, data.as_ptr().cast(), 0, 0) };
        // SAFETY: everything bound is a live object of the context's device.
        unsafe {
            context.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            context.RSSetViewports(Some(&[viewport]));
            context.IASetInputLayout(&self.layout);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            context.VSSetShader(&self.vertex_shader, None);
            context.VSSetConstantBuffers(0, Some(&[Some(self.frame.clone())]));
            context.PSSetShader(&self.pixel_shader, None);
            context.PSSetShaderResources(0, Some(&[Some(card.clone())]));
            context.OMSetBlendState(&self.blend, None, u32::MAX);
        }
    }
}

/// How an instance reaches the vertex shader.
fn layout(device: &ID3D11Device, vertex_code: &[u8]) -> Result<ID3D11InputLayout, String> {
    let elements = [D3D11_INPUT_ELEMENT_DESC {
        SemanticName: s!("AREA"),
        SemanticIndex: 0,
        Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
        InputSlot: 0,
        AlignedByteOffset: 0,
        InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
        InstanceDataStepRate: 1,
    }];
    // MUT: the call writes its answer here.
    let mut layout = None;
    // SAFETY: the elements, their constant names, the code and the output live
    // through the call.
    unsafe { device.CreateInputLayout(&elements, vertex_code, Some(&mut layout)) }
        .map_err(failed("CreateInputLayout"))?;
    created(layout)
}

/// Premultiplied: what is drawn adds its colour and lets through what its
/// alpha does not cover.
fn blend(device: &ID3D11Device) -> Result<ID3D11BlendState, String> {
    let target = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: D3D11_BLEND_ONE,
        DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOp: D3D11_BLEND_OP_ADD,
        SrcBlendAlpha: D3D11_BLEND_ONE,
        DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOpAlpha: D3D11_BLEND_OP_ADD,
        // The four channels fit in its byte.
        RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
    };
    // MUT: the array of targets is filled in place.
    let mut description = D3D11_BLEND_DESC::default();
    description.RenderTarget.fill(target);
    // MUT: the call writes its answer here.
    let mut state = None;
    // SAFETY: the description and the output live through the call.
    unsafe { device.CreateBlendState(&description, Some(&mut state)) }
        .map_err(failed("CreateBlendState"))?;
    created(state)
}

fn frame_buffer(device: &ID3D11Device) -> Result<ID3D11Buffer, String> {
    let description = D3D11_BUFFER_DESC {
        ByteWidth: 16,
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        ..Default::default()
    };
    // MUT: the call writes its answer here.
    let mut buffer = None;
    // SAFETY: the description and the output live through the call.
    unsafe { device.CreateBuffer(&description, None, Some(&mut buffer)) }
        .map_err(failed("CreateBuffer"))?;
    created(buffer)
}
