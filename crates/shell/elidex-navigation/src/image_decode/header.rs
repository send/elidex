//! Allocation-free container checks. Byte terms follow the PR 2a plan §4.1.
//! Strip unused metadata in the owned response before invoking the codec.

mod webp;

use image::ImageFormat;

use super::{Limits, MIB};

#[derive(Debug)]
pub(super) struct Header {
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
    pub len: usize,
    pub output: u64,
    pub preparation: u64,
    pub scratch: u64,
}

#[derive(Clone, Copy)]
struct Size {
    width: u32,
    height: u32,
}

impl Size {
    fn pixels(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    fn row(self) -> u64 {
        u64::from(self.width).next_multiple_of(32)
    }

    fn check(self) -> Option<Self> {
        (self.pixels() != 0 && self.pixels() <= 1 << 48).then_some(self)
    }
}

impl Header {
    fn new(format: ImageFormat, size: Size, len: usize, extra: u64, work: u64) -> Option<Self> {
        let preparation = MIB.checked_add(extra)?;
        // The JPEG adapter retains one encoded copy in preparation.
        // The other formats include two compressed lengths in scratch.
        let compressed = if format == ImageFormat::Jpeg {
            0
        } else {
            (len as u64).checked_mul(2)?
        };
        Some(Self {
            format,
            width: size.width,
            height: size.height,
            len,
            output: size.pixels().checked_mul(4)?,
            preparation,
            scratch: preparation.checked_add(work)?.checked_add(compressed)?,
        })
    }

    pub fn fits(&self, limits: &Limits) -> bool {
        self.preparation <= limits.header
            && self.scratch <= limits.scratch
            && self.output <= limits.image
    }
}

pub(super) fn inspect(data: &mut [u8]) -> Option<Header> {
    // Size::check bounds each area to 2^48 (the full WebP canvas range) before the row, plane and
    // coefficient multipliers below. Lengths enter through checked addition
    // in Header::new, even when the encoded body dwarfs the output.
    match image::guess_format(data).ok()? {
        ImageFormat::Png => png(data),
        ImageFormat::Gif => gif(data),
        ImageFormat::Jpeg => jpeg(data),
        ImageFormat::WebP => webp::inspect(data),
        _ => None,
    }
}

fn take<'a>(data: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (part, rest) = data.split_at_checked(n)?;
    *data = rest;
    Some(part)
}

fn be(data: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(data.try_into().ok()?))
}

fn le16(data: &[u8]) -> Option<u32> {
    Some(u16::from_le_bytes(data.try_into().ok()?).into())
}

fn png(data: &mut [u8]) -> Option<Header> {
    let ihdr = data.get(8..33)?;
    if ihdr[..8] != *b"\0\0\0\rIHDR" {
        return None;
    }
    let size = Size {
        width: be(&ihdr[8..12])?,
        height: be(&ihdr[12..16])?,
    }
    .check()?;
    let (mut read, mut write) = (33, 33);
    // The PNG reader can finish the first image without IEND. Only
    // compact complete chunks and leave any incomplete suffix untouched.
    while let Some(chunk) = data[read..].get(..8) {
        let len = usize::try_from(be(&chunk[..4])?).ok()?;
        let tag = &chunk[4..];
        let Some(end) = read
            .checked_add(12)
            .and_then(|start| start.checked_add(len))
            .filter(|&end| end <= data.len())
        else {
            break;
        };
        let done = tag == b"IEND";
        if !matches!(tag, b"iCCP" | b"iTXt" | b"tEXt" | b"zTXt" | b"eXIf") {
            data.copy_within(read..end, write);
            write += end - read;
        }
        read = end;
        if done {
            break;
        }
    }
    data.copy_within(read.., write);
    write += data.len() - read;
    // The decoder may ignore an invalid tRNS chunk. Charge its actual
    // expanded color type in convert, before allocating the plane.
    Header::new(
        ImageFormat::Png,
        size,
        write,
        16 * size.row(),
        128 * size.row(),
    )
}

fn palette(flags: u8) -> usize {
    if flags & 128 == 0 {
        0
    } else {
        6 << (flags & 7)
    }
}

// gif 0.14 defaults to allow_unknown_blocks(false). Leave unknown
// extensions in place so the codec sees the same block sequence.
fn gif(data: &mut [u8]) -> Option<Header> {
    let screen = data.get(..13)?;
    let size = Size {
        width: le16(&screen[6..8])?,
        height: le16(&screen[8..10])?,
    }
    .check()?;
    let mut read = 13 + palette(screen[10]);
    let mut write = read;
    loop {
        let mut rest = data.get(read..)?;
        match take(&mut rest, 1)?[0] {
            0x21 => {
                let extension = take(&mut rest, 1)?[0];
                loop {
                    let n = take(&mut rest, 1)?[0];
                    if n == 0 {
                        break;
                    }
                    take(&mut rest, n.into())?;
                }
                let end = data.len() - rest.len();
                if !matches!(extension, 0x01 | 0xfe | 0xff) {
                    data.copy_within(read..end, write);
                    write += end - read;
                }
                read = end;
            }
            0x2c => {
                let frame = take(&mut rest, 9)?;
                let left = le16(&frame[..2])?;
                let top = le16(&frame[2..4])?;
                let bounds = Size {
                    width: le16(&frame[4..6])?,
                    height: le16(&frame[6..8])?,
                }
                .check()?;
                take(&mut rest, palette(frame[8]))?;
                let plane = if left == 0
                    && bounds.width == size.width
                    && top + bounds.height <= size.height
                {
                    0
                } else {
                    4 * bounds.pixels()
                };
                let row = size.row().max(bounds.row());
                let len = write + (data.len() - read);
                data.copy_within(read.., write);
                return Header::new(ImageFormat::Gif, size, len, 4 * row, 8 * row + plane);
            }
            _ => return None,
        }
    }
}

fn jpeg(data: &mut [u8]) -> Option<Header> {
    let (mut read, mut write) = (2, 2);
    let mut frame = None;
    loop {
        let mut rest = data.get(read..)?;
        // zune-jpeg skips stray bytes between markers in non-strict mode.
        let prefix = rest.iter().position(|&byte| byte == 0xff)?;
        take(&mut rest, prefix)?;
        while rest.first() == Some(&0xff) {
            take(&mut rest, 1)?;
        }
        let tag = take(&mut rest, 1)?[0];
        let len = usize::from(u16::from_be_bytes(take(&mut rest, 2)?.try_into().ok()?));
        let segment = take(&mut rest, len.checked_sub(2)?)?;
        let end = data.len() - rest.len();
        match tag {
            0xc0..=0xc2 if frame.is_none() => {
                frame = Some((tag, write + (end - read), segment.len()));
            }
            0xda => {
                let (kind, finish, sof_len) = frame?;
                let scan = *segment.first()?;
                let sof = &data[finish - sof_len..finish];
                let (size, work) = jpeg_work(sof, kind == 0xc2, scan)?;
                let total = write + (data.len() - read);
                // APP2 after the first SOS can outlive a scan. The adapter
                // requests pixels only, so zune copies each ICC payload once
                // and never assembles the profile. Include the chunk vector
                // even for a stream of tiny APP2 segments (plan §4.1).
                let markers = data[end..]
                    .windows(2)
                    .filter(|pair| *pair == [0xff, 0xe2])
                    .count() as u64;
                let work = work
                    .checked_add(total as u64)?
                    .checked_add(markers.checked_mul(96)?)?;
                data.copy_within(read.., write);
                return Header::new(ImageFormat::Jpeg, size, total, total as u64, work);
            }
            // Skip EXIF/XMP, ICC, IPTC and comments. Preserve APP14
            // because it affects the color transform.
            0xe1 | 0xe2 | 0xed | 0xfe => {
                read = end;
                continue;
            }
            _ => {}
        }
        data.copy_within(read..end, write);
        write += end - read;
        read = end;
    }
}

// A sequential interleaved scan needs row storage. Progressive and
// split scans also retain i16 coefficients for the padded MCU grid.
fn jpeg_work(sof: &[u8], progressive: bool, scan: u8) -> Option<(Size, u64)> {
    let size = Size {
        width: u16::from_be_bytes(sof.get(3..5)?.try_into().ok()?).into(),
        height: u16::from_be_bytes(sof.get(1..3)?.try_into().ok()?).into(),
    }
    .check()?;
    let channels = *sof.get(5)?;
    if !(1..=4).contains(&channels) || sof.len() != 6 + 3 * usize::from(channels) {
        return None;
    }
    let mut samples = 0;
    let (mut h, mut v) = (1, 1);
    for channel in sof[6..].as_chunks::<3>().0 {
        let x = u64::from(channel[1] >> 4);
        let y = u64::from(channel[1] & 15);
        if !(1..=4).contains(&x) || !(1..=4).contains(&y) {
            return None;
        }
        h = h.max(x);
        v = v.max(y);
        samples += x * y;
    }
    // zune-jpeg 0.5.15: per padded column allow 848 bytes per
    // component and 18 shared bytes for row buffers (plan §4.1).
    let mut work = 1024 * u64::from(channels) * size.row()
        + if channels == 1 {
            size.pixels()
        } else {
            3 * size.pixels()
        };
    if progressive || scan != channels {
        if scan == 1 {
            h = 1;
            v = 1;
        }
        work += 128
            * samples
            * u64::from(size.width).div_ceil(8 * h)
            * u64::from(size.height).div_ceil(8 * v);
    }

    Some((size, work))
}
