//! Pixel lifetime and capacity, independent of the request driver.
use super::*;

#[test]
fn each_format_obeys_exact_limits_and_releases_on_last_blob() {
    for format in [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::Gif,
        ImageFormat::WebP,
    ] {
        let data = fixture(format);
        let info = header::inspect(&mut data.clone()).unwrap();
        assert_eq!(info.output, 17 * 19 * 4);
        let exact = || Limits {
            image: info.output,
            process: info.output,
            header: info.preparation,
            scratch: info.scratch
                + if format == ImageFormat::Png {
                    17 * 19 * 3
                } else {
                    0
                },
        };
        for limits in [
            Limits {
                image: info.output - 1,
                ..exact()
            },
            Limits {
                process: info.output - 1,
                ..exact()
            },
            Limits {
                header: info.preparation - 1,
                ..exact()
            },
            Limits {
                scratch: exact().scratch - 1,
                ..exact()
            },
        ] {
            let budget = account(limits);
            assert!(matches!(
                decode(&mut data.clone(), &budget),
                Err(ImageError::Limits(_))
            ));
            assert_eq!(budget.bytes.load(Ordering::Relaxed), 0);
        }
        let budget = account(exact());
        let image = decode(&mut data.clone(), &budget).unwrap();
        let held = image.pixels.clone();
        drop(image);
        assert_eq!(budget.bytes.load(Ordering::Relaxed), info.output);
        assert!(decode(&mut data.clone(), &budget).is_err());
        drop(held);
        assert_eq!(budget.bytes.load(Ordering::Relaxed), 0);
        assert_eq!(
            decode(&mut data.clone(), &budget).unwrap().pixels.len(),
            17 * 19 * 4
        );
    }
}

#[test]
fn failed_decode_and_abandoned_reservation_refund_once() {
    let budget = Arc::new(Budget::default());
    let mut bytes = fixture(ImageFormat::Png);
    let idat = bytes.windows(4).position(|tag| tag == b"IDAT").unwrap();
    bytes[idat + 4] ^= 0xff;
    assert!(header::inspect(&mut bytes).is_some());
    assert!(decode(&mut bytes, &budget).is_err());
    assert_eq!(budget.bytes.load(Ordering::Relaxed), 0);
    let _ = std::panic::catch_unwind(|| {
        let _reservation = budget.reserve(16).unwrap();
        panic!("worker unwind");
    });
    assert_eq!(budget.bytes.load(Ordering::Relaxed), 0);
}

#[test]
fn concurrent_reservations_never_overcommit() {
    let budget = account(Limits {
        process: 12,
        ..Limits::default()
    });
    let barrier = std::sync::Barrier::new(4);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let held = budget.reserve(6);
                barrier.wait();
                assert_eq!(budget.bytes.load(Ordering::Relaxed), 12);
                barrier.wait();
                drop(held);
            });
        }
    });
    assert_eq!(budget.bytes.load(Ordering::Relaxed), 0);
    let small = budget.reserve(1).unwrap();
    assert!(budget.reserve(u64::MAX).is_err());
    drop(small);
}

#[test]
fn refusal_leaves_room_for_a_smaller_image_and_shared_pixels_count_once() {
    let full = 17 * 19 * 4;
    let budget = account(Limits {
        process: full + 4,
        ..Limits::default()
    });
    let large = decode(&mut fixture(ImageFormat::Png), &budget).unwrap();
    let retained = large.pixels.clone();
    assert!(matches!(
        decode(&mut fixture(ImageFormat::Png), &budget),
        Err(ImageError::Limits(_))
    ));
    let mut small = Cursor::new(Vec::new());
    image::RgbaImage::new(1, 1)
        .write_to(&mut small, ImageFormat::Png)
        .unwrap();
    let last = decode(small.get_mut(), &budget).unwrap();
    drop(large);
    assert_eq!(budget.bytes.load(Ordering::Relaxed), full + 4);
    drop(retained);
    assert_eq!(budget.bytes.load(Ordering::Relaxed), 4);
    drop(last);
    assert_eq!(budget.bytes.load(Ordering::Relaxed), 0);
}

#[test]
fn undelivered_pixels_are_refunded_on_discard() {
    let budget = Arc::new(Budget::default());
    let (tx, rx) = std::sync::mpsc::channel();
    let image = decode(&mut fixture(ImageFormat::Png), &budget).unwrap();
    let size = image.pixels.len() as u64;
    drop(rx);
    let undelivered = tx.send(image).unwrap_err();
    assert_eq!(budget.bytes.load(Ordering::Relaxed), size);
    drop(undelivered);
    assert_eq!(budget.bytes.load(Ordering::Relaxed), 0);
}

#[test]
fn ignored_transparency_still_charges_the_rgb_plane() {
    let mut bytes = fixture(ImageFormat::Png);
    bytes.splice(33..33, *b"\0\0\0\x06tRNS\0\0\0\0\0\0\0\0\0\0");
    let info = header::inspect(&mut bytes).unwrap();
    for missing in [0, 1] {
        let budget = account(Limits {
            scratch: info.scratch + 3 * 17 * 19 - missing,
            ..Limits::default()
        });
        assert_eq!(decode(&mut bytes.clone(), &budget).is_ok(), missing == 0);
    }
}

#[test]
fn webp_accounts_for_simple_alpha_and_late_compressed_alpha() {
    let mut payload = vec![0x2f];
    payload.extend_from_slice(&(10999_u32 + (9999 << 14) + (1 << 28)).to_le_bytes());
    let mut data = b"WEBP".to_vec();
    data.extend(chunk(b"VP8L", &payload));
    let info = header::inspect(&mut chunk(b"RIFF", &data)).unwrap();
    assert_eq!(info.output, 440_000_000);
    assert!(info.fits(&Limits::default()));

    let mut data = b"WEBP".to_vec();
    data.extend(chunk(b"VP8X", &[16, 0, 0, 0, 0xf7, 0x2a, 0, 0x0f, 0x27, 0]));
    data.extend(chunk(
        b"VP8 ",
        &[0, 0, 0, 0x9d, 1, 0x2a, 0xf8, 0x2a, 0x10, 0x27],
    ));
    data.extend(chunk(b"ALPH", &[1]));
    let info = header::inspect(&mut chunk(b"RIFF", &data)).unwrap();
    assert!(info.scratch >= 550_000_000);
    assert!(!info.fits(&Limits::default()));
}
