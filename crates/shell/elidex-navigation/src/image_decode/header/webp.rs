//! RIFF headers only. VP8L entropy tables remain outside this estimate
//! (#11-webp-lossless-tables-not-bounded).
use super::{le16, take, Header, Size};
use image::ImageFormat;

fn dimensions(bytes: &[u8]) -> Option<Size> {
    let [w0, w1, w2, h0, h1, h2] = *bytes else {
        return None;
    };
    Size {
        width: 1 + u32::from_le_bytes([w0, w1, w2, 0]),
        height: 1 + u32::from_le_bytes([h0, h1, h2, 0]),
    }
    .check()
}

fn chunk<'a>(rest: &mut &'a [u8]) -> Option<(&'a [u8], &'a [u8])> {
    let tag = take(rest, 4)?;
    let n = usize::try_from(u32::from_le_bytes(take(rest, 4)?.try_into().ok()?)).ok()?;
    // The final payload can be decodable without its RIFF pad byte.
    let payload = take(rest, n.min(rest.len()))?;
    if n % 2 != 0 && !rest.is_empty() {
        take(rest, 1)?;
    }
    Some((tag, payload))
}

fn frame(data: &[u8], lossless: bool) -> Option<(Size, bool)> {
    if lossless {
        if *data.first()? != 0x2f {
            return None;
        }
        let bits = u32::from_le_bytes(data.get(1..5)?.try_into().ok()?);
        Some((
            Size {
                width: (bits & 0x3fff) + 1,
                height: ((bits >> 14) & 0x3fff) + 1,
            }
            .check()?,
            bits & (1 << 28) != 0,
        ))
    } else {
        if data.get(3..6)? != [0x9d, 1, 0x2a] {
            return None;
        }
        Some((
            Size {
                width: le16(data.get(6..8)?)? & 0x3fff,
                height: le16(data.get(8..10)?)? & 0x3fff,
            }
            .check()?,
            false,
        ))
    }
}

pub(super) fn inspect(data: &[u8]) -> Option<Header> {
    let mut rest = data.get(12..)?;
    let mut canvas = None;
    let mut bounds = None;
    let mut alpha = None;
    let mut opaque = true;
    let mut animation = false;
    loop {
        let (tag, payload) = chunk(&mut rest)?;
        match tag {
            b"VP8X" if canvas.is_none() && bounds.is_none() => {
                canvas = Some(dimensions(payload.get(4..10)?)?);
                opaque = payload[0] & 16 == 0;
                animation = payload[0] & 2 != 0;
            }
            b"ANMF" if animation && bounds.is_none() => {
                let size = dimensions(payload.get(6..12)?)?;
                let screen: Size = canvas?;
                if size.width > screen.width || size.height > screen.height {
                    return None;
                }
                bounds = Some(size);
                rest = payload.get(16..)?;
            }
            b"ALPH" if alpha.is_none() => alpha = Some(*payload.first()? & 3),
            b"VP8 " | b"VP8L" => {
                if animation && bounds.is_none() {
                    continue;
                }
                let lossless = tag == b"VP8L";
                let (size, has_alpha) = frame(payload, lossless)?;
                let screen = canvas.unwrap_or(size);
                let expected = bounds.unwrap_or(screen);
                if (size.width, size.height) != (expected.width, expected.height) {
                    return None;
                }
                if canvas.is_none() {
                    opaque = !has_alpha;
                }
                // The extended still decoder indexes ALPH even after VP8.
                if canvas.is_some() && !animation && !lossless && !opaque && alpha.is_none() {
                    while let Some((kind, bytes)) = chunk(&mut rest) {
                        if kind == b"ALPH" {
                            alpha = Some(*bytes.first()? & 3);
                            break;
                        }
                    }
                }
                let row = screen.row();
                let w = u64::from(size.width);
                let h = u64::from(size.height);
                let area = size.pixels();
                let maps = 16 * w.div_ceil(4) * h.div_ceil(4) + 4 * row;
                let mut work = 0;
                if opaque {
                    work += 3 * screen.pixels();
                }
                if lossless {
                    work += maps;
                    if opaque {
                        work += 4 * area;
                    }
                } else {
                    work += 2 * w.next_multiple_of(16) * h.next_multiple_of(16) + 256 * row;
                    work += match alpha.filter(|_| !opaque || animation) {
                        None => 0,
                        Some(0) => area,
                        Some(1) => 5 * area + maps,
                        _ => return None,
                    };
                }
                if bounds.is_some() {
                    work += 4 * screen.pixels() + 4 * area;
                    if !lossless {
                        work += 3 * area;
                    }
                }
                return Header::new(ImageFormat::WebP, screen, data.len(), 0, work);
            }
            // The decoder indexes the first matching chunk.
            _ => {}
        }
    }
}
