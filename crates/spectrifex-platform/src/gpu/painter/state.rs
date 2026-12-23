//! What the video processor is told about the one picture it draws: its
//! colours, its fields, how it is turned and where it goes.

use spectrifex_domain::color::ColorSpaceId;
use spectrifex_domain::layout::{Rect, Rotation};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::{FieldOrder, Picture};
use crate::gpu::Gpu;

pub fn set(gpu: &Gpu, processor: &ID3D11VideoProcessor, picture: &Picture<'_>, area: Rect) {
    let context = &gpu.video_context;
    let visible = RECT {
        left: 0,
        top: 0,
        right: picture.size.0 as i32,
        bottom: picture.size.1 as i32,
    };
    let destination = RECT {
        left: area.x,
        top: area.y,
        right: area.x + area.width as i32,
        bottom: area.y + area.height as i32,
    };
    let turned = picture.rotation != Rotation::None;
    // SAFETY: the state of our own processor, from values that live through
    // each call.
    unsafe {
        context.VideoProcessorSetStreamColorSpace1(processor, 0, color_space(picture.color));
        context.VideoProcessorSetStreamFrameFormat(processor, 0, frame_format(picture.interlaced));
        context.VideoProcessorSetStreamRotation(processor, 0, turned, rotation(picture.rotation));
        context.VideoProcessorSetStreamSourceRect(processor, 0, true, Some(&visible));
        context.VideoProcessorSetStreamDestRect(processor, 0, true, Some(&destination));
    }
}

/// Interlaced pictures are put together again by the processor.
pub fn frame_format(interlaced: Option<FieldOrder>) -> D3D11_VIDEO_FRAME_FORMAT {
    match interlaced {
        None => D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
        Some(FieldOrder::TopFirst) => D3D11_VIDEO_FRAME_FORMAT_INTERLACED_TOP_FIELD_FIRST,
        Some(FieldOrder::BottomFirst) => D3D11_VIDEO_FRAME_FORMAT_INTERLACED_BOTTOM_FIELD_FIRST,
    }
}

fn rotation(rotation: Rotation) -> D3D11_VIDEO_PROCESSOR_ROTATION {
    match rotation {
        Rotation::None => D3D11_VIDEO_PROCESSOR_ROTATION_IDENTITY,
        Rotation::Clockwise90 => D3D11_VIDEO_PROCESSOR_ROTATION_90,
        Rotation::Half => D3D11_VIDEO_PROCESSOR_ROTATION_180,
        Rotation::Clockwise270 => D3D11_VIDEO_PROCESSOR_ROTATION_270,
    }
}

/// What DXGI calls each colour space. It has no full range for HDR10.
fn color_space(color: ColorSpaceId) -> DXGI_COLOR_SPACE_TYPE {
    use ColorSpaceId as Id;
    match color {
        Id::Bt601Limited => DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601,
        Id::Bt601Full => DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P601,
        Id::Bt709Limited => DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709,
        Id::Bt709Full => DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P709,
        Id::Bt2020Limited => DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P2020,
        Id::Bt2020Full => DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P2020,
        Id::Bt2020PqLimited | Id::Bt2020PqFull => DXGI_COLOR_SPACE_YCBCR_STUDIO_G2084_LEFT_P2020,
    }
}
