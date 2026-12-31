mod accounting;

use super::*;

#[test]
fn decode_minimal_png() {
    // Valid 1×1 white RGB PNG (69 bytes, generated with correct CRCs).
    let mut png_bytes = [
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, // PNG signature
        0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, // IHDR chunk
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, // 1×1
        0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xDE, // 8-bit RGB + CRC
        0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, // IDAT chunk (12 bytes)
        0x78, 0x9C, 0x63, 0xF8, 0xFF, 0xFF, 0x3F, 0x00, // zlib compressed
        0x05, 0xFE, 0x02, 0xFE, 0x0D, 0xEF, 0x46, 0xB8, // + CRC
        0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, // IEND chunk
        0xAE, 0x42, 0x60, 0x82,
    ];
    let result = decode_image(&mut png_bytes);
    assert!(result.is_ok(), "decode failed: {:?}", result.err());
    let img = result.unwrap();
    assert_eq!(img.width, 1);
    assert_eq!(img.height, 1);
    assert_eq!(img.pixels.len(), 4); // 1×1×4 (RGBA8)
}

#[test]
fn decode_minimal_jpeg() {
    // Create a valid 1×1 JPEG using the image crate's encoder.
    let pixel = image::RgbImage::from_pixel(1, 1, image::Rgb([255, 255, 255]));
    let mut buf = std::io::Cursor::new(Vec::new());
    pixel.write_to(&mut buf, image::ImageFormat::Jpeg).unwrap();

    let result = decode_image(buf.get_mut());
    assert!(result.is_ok(), "decode failed: {:?}", result.err());
    let img = result.unwrap();
    assert_eq!(img.width, 1);
    assert_eq!(img.height, 1);
    assert_eq!(img.pixels.len(), 4); // 1×1×4 (RGBA8)
}

#[test]
fn decode_invalid_bytes_fails() {
    let mut bytes = *b"not an image";
    let result = decode_image(&mut bytes);
    assert!(result.is_err());
}

#[test]
fn decode_empty_bytes_fails() {
    let result = decode_image(&mut []);
    assert!(result.is_err());
}

fn fixture(format: ImageFormat) -> Vec<u8> {
    let image = image::RgbImage::from_pixel(17, 19, image::Rgb([24, 55, 107]));
    let mut cursor = Cursor::new(Vec::new());
    image.write_to(&mut cursor, format).unwrap();
    cursor.into_inner()
}

fn account(limits: Limits) -> Arc<Budget> {
    Arc::new(Budget {
        limits,
        ..Budget::default()
    })
}

#[test]
fn every_prefix_that_the_codec_decodes_keeps_its_pixels() {
    for format in [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::Gif,
        ImageFormat::WebP,
    ] {
        let bytes = fixture(format);
        for end in 0..=bytes.len() {
            let mut prefix = bytes[..end].to_vec();
            let old = image::load_from_memory(&prefix);
            let new = decode_image(&mut prefix);
            if let Ok(image) = old {
                let decoded = new.unwrap_or_else(|error| panic!("{format:?} at {end}: {error}"));
                assert_eq!(
                    (decoded.width, decoded.height),
                    (image.width(), image.height())
                );
                assert_eq!(
                    decoded.pixels.as_ref(),
                    image.into_rgba8().as_raw(),
                    "{format:?} at {end}"
                );
            }
        }
    }
}

fn chunk(tag: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut bytes = tag.to_vec();
    bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    bytes.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        bytes.push(0);
    }
    bytes
}

#[test]
fn animated_webp_charges_both_frame_and_canvas_before_decode() {
    let mut screen = vec![0x12, 0, 0, 0];
    screen.extend_from_slice(&8999_u32.to_le_bytes()[..3]);
    screen.extend_from_slice(&7999_u32.to_le_bytes()[..3]);
    let mut frame = vec![0; 6];
    frame.extend_from_slice(&screen[4..]);
    frame.extend_from_slice(&[0; 4]);
    let mut payload = vec![0x2f];
    payload.extend_from_slice(&(8999_u32 + (7999 << 14) + (1 << 28)).to_le_bytes());
    frame.extend(chunk(b"VP8L", &payload));
    let mut data = b"WEBP".to_vec();
    data.extend(chunk(b"VP8X", &screen));
    data.extend(chunk(b"ANIM", &[0; 6]));
    data.extend(chunk(b"ANMF", &frame));
    let mut input = chunk(b"RIFF", &data);
    let info = header::inspect(&mut input).unwrap();
    assert_eq!(info.output, 288_000_000);
    assert!(info.scratch >= 576_000_000);
    assert!(!info.fits(&Limits::default()));
    assert!(matches!(
        decode_image(&mut input),
        Err(ImageError::Limits(_))
    ));
}

#[test]
fn gif_direct_output_is_not_a_second_scratch_plane() {
    let mut bytes = Vec::new();
    image::codecs::gif::GifEncoder::new(&mut bytes)
        .encode(
            &vec![100; 640 * 480 * 3],
            640,
            480,
            image::ExtendedColorType::Rgb8,
        )
        .unwrap();
    let info = header::inspect(&mut bytes).unwrap();
    assert!(info.scratch < info.output);
    let budget = account(Limits {
        scratch: info.scratch,
        ..Limits::default()
    });
    assert_eq!(
        decode(&mut bytes, &budget).unwrap().pixels.len(),
        640 * 480 * 4
    );
}

#[test]
fn ignored_metadata_is_removed_before_the_codec_sees_it() {
    for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Gif] {
        let mut original = fixture(format);
        let mut with_metadata = original.clone();
        let (offset, extra) = match format {
            ImageFormat::Png => (33, &b"\0\0\0\x03iCCPxyz\0\0\0\0"[..]),
            ImageFormat::Jpeg => (2, &b"\xff\xe1\0\x05xyz"[..]),
            ImageFormat::Gif => (
                13 + if original[10] & 128 == 0 {
                    0
                } else {
                    6 << (original[10] & 7)
                },
                &b"!\xfe\x03xyz\0"[..],
            ),
            _ => unreachable!(),
        };
        with_metadata.splice(offset..offset, extra.iter().copied());
        let before = header::inspect(&mut original).unwrap();
        let after = header::inspect(&mut with_metadata).unwrap();
        assert_eq!(&original[..before.len], &with_metadata[..after.len]);
        assert_eq!(before.scratch, after.scratch);
    }
}

#[test]
fn progressive_and_split_jpeg_scans_charge_coefficients() {
    let mut data = fixture(ImageFormat::Jpeg);
    let normal = header::inspect(&mut data.clone()).unwrap();
    let sof = data.windows(2).position(|tag| tag == [0xff, 0xc0]).unwrap();
    let sos = data.windows(2).position(|tag| tag == [0xff, 0xda]).unwrap();
    data[sof + 1] = 0xc2;
    let progressive = header::inspect(&mut data.clone()).unwrap();
    assert!(progressive.scratch > normal.scratch);
    data[sof + 1] = 0xc0;
    data[sos + 4] = 1;
    assert!(header::inspect(&mut data).unwrap().scratch >= progressive.scratch);
}

#[test]
fn extreme_dimensions_do_not_wrap() {
    let mut data = fixture(ImageFormat::Png);
    data[16..24].fill(0xff);
    assert!(header::inspect(&mut data).is_none());
}

#[test]
fn stale_delivery_and_document_retirement_refund_only_unheld_pixels() {
    use elidex_ecs::{Attributes, EcsDom, ParsedImageBatch};
    let full = 17 * 19 * 4;
    let budget = account(Limits {
        process: full,
        ..Limits::default()
    });
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let node = dom.create_element_ownerless_fixture("img", Attributes::default());
    assert!(dom.append_child(doc, node));
    let batch = ParsedImageBatch::new(doc);
    let base = std::sync::Arc::new(url::Url::parse("https://example.test/").unwrap());
    let encoding = elidex_ecs::DocumentEncoding::default();
    let environment = std::sync::Arc::new(elidex_ecs::UrlEnvironment::new(base, encoding));
    let (old, _) = dom
        .bind_parsed_image(&batch, node, &environment, "old")
        .unwrap()
        .unwrap();
    let (current, _) = dom
        .bind_parsed_image(&batch, node, &environment, "next")
        .unwrap()
        .unwrap();
    let read = || decode(&mut fixture(ImageFormat::Png), &budget).unwrap();
    dom.complete_image(&old, Some(read()));
    assert_eq!(budget.bytes.load(Ordering::Relaxed), 0);
    dom.complete_image(&current, Some(read()));
    let held = dom.image_for_paint(node).unwrap().pixels;
    assert!(dom.remove_child(doc, node));
    assert!(dom.destroy_entity(doc));
    assert!(dom.image_dimensions(node).is_none());
    assert!(dom.image_for_paint(node).is_none());
    assert_eq!(budget.bytes.load(Ordering::Relaxed), full);
    drop(held);
    assert_eq!(budget.bytes.load(Ordering::Relaxed), 0);
}
