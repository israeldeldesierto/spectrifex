//! A decoded frame on its way to the screen: a texture of the GPU and its time.

use spectrifex_domain::media::MediaTime;
use spectrifex_ffmpeg_sys as ff;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::core::Interface;

use super::decoder::is_hardware;
use super::upload::{PooledTexture, Uploader};
use crate::ffmpeg::{Frame, time::pts_to_media_time};
use crate::gpu::{FieldOrder, Gpu};

/// How the times of a stream become media times.
#[derive(Debug, Clone, Copy)]
pub struct Timeline {
    /// Seconds per tick, as a fraction.
    pub time_base: (i32, i32),
    /// Where the file starts: media times count from here.
    pub start: MediaTime,
}

impl Timeline {
    pub fn media_time(&self, ticks: i64) -> Option<MediaTime> {
        let (num, den) = self.time_base;
        pts_to_media_time(ticks, num, den).map(|t| t - self.start)
    }
}

enum Picture {
    /// A slice of the decoder's texture array; the frame keeps it from being
    /// decoded over.
    Hardware { _frame: Frame, slice: u32 },
    /// A copy of ours.
    Software(PooledTexture),
}

pub struct DecodedFrame {
    pub pts: MediaTime,
    /// The seek it was decoded after.
    pub serial: u64,
    /// The visible size; the texture may be larger.
    pub size: (u32, u32),
    /// `AV_FRAME_FLAG_*` of interlacing.
    pub interlaced: Option<FieldOrder>,
    texture: ID3D11Texture2D,
    picture: Picture,
}

// SAFETY: the texture belongs to a free threaded device, and the frame and the
// loan have this value as their only owner.
unsafe impl Send for DecodedFrame {}

impl DecodedFrame {
    /// Takes a frame out of the decoder, uploading it if it is in memory.
    pub fn new(
        frame: Frame,
        pts: MediaTime,
        serial: u64,
        gpu: &Gpu,
        uploader: &mut Uploader,
    ) -> Result<Self, String> {
        // SAFETY: a decoded frame we own.
        let raw = unsafe { &*frame.as_ptr() };
        let size = (raw.width.unsigned_abs(), raw.height.unsigned_abs());
        let interlaced = field_order(raw.flags);
        let (texture, picture) = picture_of(frame, gpu, uploader)?;
        Ok(Self {
            pts,
            serial,
            size,
            interlaced,
            texture,
            picture,
        })
    }

    /// The texture and the slice of it that holds the picture.
    pub fn surface(&self) -> (&ID3D11Texture2D, u32) {
        match &self.picture {
            Picture::Hardware { slice, .. } => (&self.texture, *slice),
            Picture::Software(_) => (&self.texture, 0),
        }
    }
}

fn field_order(flags: i32) -> Option<FieldOrder> {
    if flags & ff::AV_FRAME_FLAG_INTERLACED as i32 == 0 {
        return None;
    }
    if flags & ff::AV_FRAME_FLAG_TOP_FIELD_FIRST as i32 != 0 {
        return Some(FieldOrder::TopFirst);
    }
    Some(FieldOrder::BottomFirst)
}

/// The texture that holds the picture, uploading it if it is in memory.
fn picture_of(
    frame: Frame,
    gpu: &Gpu,
    uploader: &mut Uploader,
) -> Result<(ID3D11Texture2D, Picture), String> {
    if !is_hardware(&frame) {
        let loan = uploader.upload(gpu, &frame)?;
        return Ok((loan.texture().clone(), Picture::Software(loan)));
    }
    // SAFETY: a decoded frame we own.
    let (texture, slice) = surface(unsafe { &*frame.as_ptr() })?;
    let picture = Picture::Hardware {
        _frame: frame,
        slice,
    };
    Ok((texture, picture))
}

/// The texture and slice of a D3D11VA frame.
fn surface(frame: &ff::AVFrame) -> Result<(ID3D11Texture2D, u32), String> {
    let raw = frame.data[0].cast();
    // SAFETY: with AV_PIX_FMT_D3D11, data[0] is the texture, borrowed here.
    let texture = unsafe { ID3D11Texture2D::from_raw_borrowed(&raw) }
        .ok_or("el fotograma D3D11 no tiene textura")?;
    // data[1] is the index of the slice, written as a pointer.
    let slice = u32::try_from(frame.data[1] as usize).map_err(|_| "porción imposible")?;
    Ok((texture.clone(), slice))
}
