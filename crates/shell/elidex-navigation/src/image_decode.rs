//! Image decoding and pixel ownership. See the PR 2a plan §§1.2 and 4.1.
mod header;
#[cfg(test)]
mod tests;

use std::io::Cursor;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};

use elidex_ecs::{Blob, ImageData};
use image::codecs::{gif::GifDecoder, jpeg::JpegDecoder, png::PngDecoder, webp::WebPDecoder};
use image::error::{LimitError, LimitErrorKind};
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageResult};

use header::Header;

const MIB: u64 = 1 << 20;
const MAX_IMAGE_BYTES: u64 = 512 * MIB;

struct Limits {
    image: u64,
    process: u64,
    header: u64,
    scratch: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            image: MAX_IMAGE_BYTES,
            process: 2048 * MIB,
            header: 16 * MIB,
            scratch: 512 * MIB,
        }
    }
}

#[derive(Default)]
struct Budget {
    bytes: AtomicU64,
    limits: Limits,
}

fn exhausted() -> ImageError {
    ImageError::Limits(LimitError::from_kind(LimitErrorKind::InsufficientMemory))
}

impl Budget {
    fn reserve(self: &Arc<Self>, size: u64) -> ImageResult<Reservation> {
        // Only the byte count is shared. Publishing pixels uses the owner's
        // completion channel, independently of this atomic.
        self.bytes
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                n.checked_add(size)
                    .filter(|&total| total <= self.limits.process)
            })
            .map_err(|_| exhausted())?;
        Ok(Reservation {
            budget: Arc::clone(self),
            size,
        })
    }
}

struct Reservation {
    budget: Arc<Budget>,
    size: u64,
}

impl Drop for Reservation {
    fn drop(&mut self) {
        self.budget.bytes.fetch_sub(self.size, Ordering::Relaxed);
    }
}

struct Pixels {
    data: Vec<u8>,
    _reservation: Reservation,
}

impl AsRef<[u8]> for Pixels {
    fn as_ref(&self) -> &[u8] {
        &self.data
    }
}

pub(super) fn decode_image(bytes: &mut [u8]) -> ImageResult<ImageData> {
    static BUDGET: LazyLock<Arc<Budget>> = LazyLock::new(Arc::default);
    decode(bytes, &BUDGET)
}

fn decode(bytes: &mut [u8], budget: &Arc<Budget>) -> ImageResult<ImageData> {
    let info = header::inspect(bytes)
        .ok_or_else(|| ImageError::IoError(std::io::ErrorKind::InvalidData.into()))?;
    if !info.fits(&budget.limits) {
        return Err(exhausted());
    }
    let reader = Cursor::new(&bytes[..info.len]);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(budget.limits.header);
    match info.format {
        ImageFormat::Png => convert(PngDecoder::with_limits(reader, limits)?, &info, budget),
        ImageFormat::Jpeg => convert(JpegDecoder::new(reader)?, &info, budget),
        ImageFormat::Gif => convert(GifDecoder::new(reader)?, &info, budget),
        ImageFormat::WebP => convert(WebPDecoder::new(reader)?, &info, budget),
        _ => Err(ImageError::IoError(std::io::ErrorKind::InvalidData.into())),
    }
}

fn convert(
    mut decoder: impl ImageDecoder,
    info: &Header,
    budget: &Arc<Budget>,
) -> ImageResult<ImageData> {
    let intermediate = if decoder.color_type() == image::ColorType::Rgba8 {
        0
    } else {
        decoder.total_bytes()
    };
    let available = if info.format == ImageFormat::Png {
        budget.limits.scratch.saturating_sub(info.scratch)
    } else {
        // Other probes already include the intermediate plane.
        budget.limits.scratch
    };
    if decoder.dimensions() != (info.width, info.height) || intermediate > available {
        return Err(exhausted());
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(budget.limits.scratch);
    decoder.set_limits(limits)?;
    let reservation = budget.reserve(info.output)?;
    let rgba = DynamicImage::from_decoder(decoder)?.into_rgba8();
    if rgba.dimensions() != (info.width, info.height) || rgba.len() as u64 != reservation.size {
        return Err(exhausted());
    }
    let owner = Pixels {
        data: rgba.into_raw(),
        _reservation: reservation,
    };
    Ok(ImageData {
        pixels: Blob::new(Arc::new(owner)),
        width: info.width,
        height: info.height,
    })
}
