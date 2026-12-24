use super::*;
use elidex_plugin::Rect;
use vello::peniko::{Color, Gradient};

#[test]
fn only_intersecting_tiles_include_the_gap_and_phase() {
    let row = |at, gap| {
        Axis::visible(at, 10., 10. + gap, 0., 40.)
            .unwrap()
            .positions()
            .collect::<Vec<_>>()
    };
    assert_eq!(row(3., 0.), [-7., 3., 13., 23., 33.]);
    assert_eq!(row(-10., 5.), [5., 20., 35.]);
    assert_eq!(row(-11., 5.), [4., 19., 34.]);
    assert_eq!(row(4., 5.), [4., 19., 34.]);
    assert_eq!(row(8., 5.), [-7., 8., 23., 38.]);
    assert!(Axis::visible(0., 10., 0., 10., 20.).is_none());
    assert!(Axis::visible(0., 10., 15., 10., 15.).is_none());
    let thin = Axis::visible(0., 1e-20, 1e-20, 0., 1000.)
        .unwrap()
        .device_samples(0.5);
    assert_eq!(thin.positions().last(), Some(999.5));
    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(Axis::visible(invalid, 1., 1., 0., 2.).is_none());
        assert!(Axis::visible(0., invalid, 1., 0., 2.).is_none());
        assert!(Axis::visible(0., 1., invalid, 0., 2.).is_none());
        assert!(Axis::visible(0., 1., 1., 0., invalid).is_none());
    }
    let distant = |at| {
        Axis::visible(at, 3., 3., 0., 6.)
            .unwrap()
            .positions()
            .collect::<Vec<_>>()
    };
    assert_eq!(distant(33_554_432.), [-1., 2., 5.]);
    assert_eq!(distant(-33_554_432.), [-2., 1., 4.]);
}

fn bands(gradient: Gradient) -> Brush {
    let red = Color::from_rgba8(255, 0, 0, 128);
    let blue = Color::from_rgba8(0, 0, 255, 128);
    Brush::Gradient(
        gradient.with_stops([(0., red), (0.5, red), (0.5, blue), (1., blue)].as_slice()),
    )
}

#[test]
fn scroll_reuses_a_period_and_zoom_changes_resolution_without_phase_drift() {
    let tile = Rect::new(0., 0., 3.3, 4.);
    let pattern = TilePattern::new(tile, tile.size, [0.; 4]);
    let period = f64::from(tile.size.width);
    let x = Axis::visible(0., period, period, 0., 1000.).unwrap();
    let y = Axis::visible(0., 4., 4., 0., 5000.).unwrap();
    let paint = bands(Gradient::new_linear((0., 0.), (period, 0.)));
    let get = |t| texture(&pattern, t, &paint, Affine::IDENTITY, x, y).unwrap();
    let image = get(Affine::IDENTITY);
    assert_eq!((image.width, image.height), (4, 4));
    assert_eq!(
        image.data.id(),
        get(Affine::translate((0., -4000.))).data.id()
    );
    let zoomed = get(Affine::scale(2.) * Affine::scale_non_uniform(1.5, 2.));
    assert_eq!((zoomed.width, zoomed.height), (10, 16));
    let far = placement(x, y, &zoomed) * vello::kurbo::Point::new(100_000., 16. * 1249.);
    assert!((far.x - 10_000. * period).abs() < 1e-8);
    assert!((far.y - 4996.).abs() < 1e-8);
}

#[test]
fn cached_and_direct_gradient_pixels_agree_at_the_cutover() {
    let tile = Rect::new(0., 0., 512., 16.);
    let pattern = TilePattern::new(tile, tile.size, [0.; 4]);
    let x = Axis::visible(0., 512., 512., 0., 1024.).unwrap();
    let y = Axis::visible(0., 16., 16., 0., 16.).unwrap();
    for grad in [
        Gradient::new_linear((0., 0.), (512., 0.)),
        Gradient::new_radial((256., 8.), 220.),
        Gradient::new_sweep((256., 8.), 0., std::f32::consts::TAU),
    ] {
        let paint = bands(grad);
        let layer = TilePattern::new(tile, pattern.step, [0.; 4]);
        let cached = texture(&layer, Affine::IDENTITY, &paint, Affine::IDENTITY, x, y).unwrap();
        assert!(texture(
            &layer,
            Affine::scale(513. / 512.),
            &paint,
            Affine::IDENTITY,
            x,
            y
        )
        .is_none());
        // Compare the repeated image against two vector fills using the same pixel grid.
        let mut bitmap = RenderContext::new(1024, 16);
        bitmap.set_paint(
            vello_cpu::Image {
                image: vello_cpu::ImageSource::from_peniko_image_data(&cached),
                sampler: vello::peniko::ImageSampler::default(),
            }
            .with_x_extend(Extend::Repeat),
        );
        bitmap.fill_rect(&VelloRect::new(0., 0., 1024., 16.));
        let mut vector = RenderContext::new(1024, 16);
        let Brush::Gradient(gradient) = paint else {
            unreachable!()
        };
        vector.set_paint(gradient);
        for left in [0., 512.] {
            vector.set_transform(Affine::translate((left, 0.)));
            vector.fill_rect(&to_vello_rect(&tile));
        }
        let render = |mut ctx: RenderContext| {
            let mut pixels = Pixmap::new(1024, 16);
            ctx.flush();
            ctx.render_to_pixmap(&mut pixels);
            pixels
        };
        let a = render(bitmap);
        let b = render(vector);
        assert!(a.data().iter().any(|p| p.r > 120 && p.a.abs_diff(128) <= 1));
        assert!(a.data().iter().any(|p| p.b > 120 && p.a.abs_diff(128) <= 1));
        for (i, (a, b)) in a
            .data_as_u8_slice()
            .iter()
            .zip(b.data_as_u8_slice())
            .enumerate()
        {
            assert!(a.abs_diff(*b) <= 1, "channel {i}: {a} vs {b}");
        }
    }
}
