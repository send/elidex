//! CSS Backgrounds 3 §§2.4, 2.6–2.9. Resolve each layer before clipping.
use super::{
    clip_box, resolve_bg_position, resolve_bg_size, BackgroundLayer, BgSize, BoxArea, BoxModel,
    Rect, Size, Vector,
};
use crate::TilePattern;
use elidex_plugin::background::BgRepeatAxis;

pub(super) fn resolve(
    lb: &dyn BoxModel,
    radii: [f32; 4],
    part: Option<super::LayerPart>,
    layer: &BackgroundLayer<'_>,
    intrinsic: Option<(u32, u32)>,
    offset: Vector,
) -> Option<(Rect, TilePattern)> {
    let origin = match layer.origin {
        BoxArea::BorderBox => lb.border_box(),
        BoxArea::PaddingBox => lb.padding_box(),
        BoxArea::ContentBox => lb.content(),
    };
    let (origin, sizing, (clip, radii)) = match part {
        Some(super::LayerPart::Destination(rect)) => (origin, origin, (rect, [0.; 4])),
        Some(super::LayerPart::Inline { position, size }) => (
            position,
            Rect::from_origin_size(position.origin, size),
            clip_box(lb, layer.clip, radii),
        ),
        None => (origin, origin, clip_box(lb, layer.clip, radii)),
    };
    if !valid(clip.size) {
        return None;
    }
    let (iw, ih) = intrinsic.unwrap_or_default();
    let base = resolve_bg_size(layer.size, &sizing, iw, ih);
    if !valid(base) {
        return None;
    }
    let repeat = layer.repeat;
    let mut size = Size::new(
        rounded(repeat.x, base.width, sizing.size.width),
        rounded(repeat.y, base.height, sizing.size.height),
    );
    // §2.9 step 3 restores the natural ratio for exactly one rounded axis.
    if let (Some(_), BgSize::Explicit(w, h)) = (intrinsic, layer.size) {
        match (
            repeat.x == BgRepeatAxis::Round,
            repeat.y == BgRepeatAxis::Round,
        ) {
            (true, false) if h.is_none() => size.height = base.height * (size.width / base.width),
            (false, true) if w.is_none() => size.width = base.width * (size.height / base.height),
            _ => {}
        }
    }
    if !valid(size) {
        return None;
    }
    let pos = resolve_bg_position(layer.position, &origin, size);
    let (x, sx) = axis(repeat.x, pos.x, size.width, origin.size.width);
    let (y, sy) = axis(repeat.y, pos.y, size.height, origin.size.height);
    let tile = Rect::from_origin_size(origin.origin + Vector::new(x, y) + offset, size);
    if !tile.origin.x.is_finite() || !tile.origin.y.is_finite() {
        return None;
    }
    // After the slice offset, only a neighbour that can enter the clip
    // needs a repeating brush. A single covering tile needs no raster cache.
    let mut step = Size::new(sx, sy);
    if step != Size::ZERO {
        let (x0, y0, x1, y1) = tile.to_f64_bounds();
        let (left, top, right, bottom) = clip.to_f64_bounds();
        if x0 <= left && x1 >= right {
            step.width = 0.;
        }
        if y0 <= top && y1 >= bottom {
            step.height = 0.;
        }
    }
    Some((clip, TilePattern::new(tile, step, radii)))
}

fn valid(size: Size) -> bool {
    size.width.is_finite() && size.height.is_finite() && size.width > 0. && size.height > 0.
}

fn rounded(mode: BgRepeatAxis, tile: f32, length: f32) -> f32 {
    if mode == BgRepeatAxis::Round {
        length / (length / tile).round().max(1.)
    } else {
        tile
    }
}

/// The phase relative to the positioning box and the full period, including gaps.
fn axis(mode: BgRepeatAxis, pos: f32, tile: f32, length: f32) -> (f32, f32) {
    match mode {
        BgRepeatAxis::NoRepeat => (pos, 0.),
        BgRepeatAxis::Repeat | BgRepeatAxis::Round => (pos % tile, tile),
        BgRepeatAxis::Space => {
            let count = (length / tile).floor();
            if count >= 2. {
                (0., (length - tile) / (count - 1.))
            } else {
                (pos, 0.)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_plugin::background::{
        BackgroundList, BackgroundLists, BgRepeat,
        BgRepeatAxis::{NoRepeat, Repeat, Round, Space},
    };
    use elidex_plugin::{
        background::{BgPosition, BgPositionAxis},
        LayoutBox,
    };

    #[test]
    fn space_and_round_use_the_positioning_area() {
        assert_eq!(axis(Space, 7., 30., 100.), (0., 35.));
        assert_eq!(axis(Space, 7., 60., 100.), (7., 0.));
        assert_eq!(axis(Space, -7., 110., 100.), (-7., 0.));
        assert_eq!(axis(Repeat, -33_554_432., 3., 6.), (-2., 3.));
        assert_eq!(axis(Round, 33_554_432., 3., 6.), (2., 3.));
        assert_eq!(axis(Repeat, f32::MAX, 16., 100.), (0., 16.));
        assert_eq!(axis(Repeat, f32::MIN, 16., 100.), (-0., 16.));
    }

    fn default_pattern(offset: Vector) -> TilePattern {
        let lb = LayoutBox {
            content: Rect::new(10., 20., 100., 70.),
            ..LayoutBox::default()
        };
        let layer = BackgroundLists::initial().layers().next().unwrap();
        resolve(&lb, [0.; 4], None, &layer, None, offset).unwrap().1
    }

    #[test]
    fn one_covering_tile_needs_no_cache() {
        let pattern = default_pattern(Vector::<f32>::ZERO);
        assert_eq!(pattern.step, Size::ZERO);
        assert!(pattern.raster.is_none());
    }

    #[test]
    fn one_pixel_short_after_offset_keeps_the_repeat() {
        for dx in [-1., 1.] {
            let pattern = default_pattern(Vector::new(dx, 0.));
            assert_eq!(pattern.step, Size::new(100., 0.));
            assert!(pattern.raster.is_some());
        }
    }

    #[test]
    fn round_restores_only_a_natural_aspect_ratio() {
        let lb = LayoutBox {
            content: Rect::new(10., 20., 100., 70.),
            ..LayoutBox::default()
        };
        let lists = BackgroundLists {
            sizes: BackgroundList::single(BgSize::Explicit(
                Some(BgPositionAxis::Length(30.)),
                None,
            )),
            positions: BackgroundList::single(BgPosition {
                x: BgPositionAxis::Percentage(50.),
                y: BgPositionAxis::Percentage(100.),
            }),
            repeats: BackgroundList::single(BgRepeat {
                x: Round,
                y: NoRepeat,
            }),
            ..BackgroundLists::initial().clone()
        };
        let layer = lists.layers().next().unwrap();
        for (intrinsic, height) in [(Some((20, 10)), 50. / 3.), (None, 70.)] {
            let (_, pattern) =
                resolve(&lb, [0.; 4], None, &layer, intrinsic, Vector::<f32>::ZERO).unwrap();
            assert!((pattern.step.width - 100. / 3.).abs() < 0.001);
            assert!((pattern.tile.size.height - height).abs() < 0.001);
            assert!((pattern.tile.origin.y - (90. - height)).abs() < 0.001);
        }
    }

    #[test]
    fn clip_and_phase_are_independent() {
        let lb = LayoutBox {
            content: Rect::new(10., 20., 100., 70.),
            padding: elidex_plugin::EdgeSizes::uniform(2.),
            border: elidex_plugin::EdgeSizes::uniform(3.),
            ..LayoutBox::default()
        };
        let mut lists = BackgroundLists {
            origins: BackgroundList::single(BoxArea::BorderBox),
            clips: BackgroundList::single(BoxArea::ContentBox),
            sizes: BackgroundList::single(BgSize::Explicit(
                Some(BgPositionAxis::Percentage(50.)),
                None,
            )),
            ..BackgroundLists::initial().clone()
        };
        let (clip, pattern) = resolve(
            &lb,
            [8.; 4],
            None,
            &lists.layers().next().unwrap(),
            None,
            Vector::new(0., -20.),
        )
        .unwrap();
        assert_eq!(clip, lb.content);
        assert_eq!(pattern.radii, [3.; 4]);
        assert_eq!(pattern.tile, Rect::new(5., -5., 55., 80.));
        lists.sizes =
            BackgroundList::single(BgSize::Explicit(Some(BgPositionAxis::Length(0.)), None));
        assert!(resolve(
            &lb,
            [0.; 4],
            None,
            &lists.layers().next().unwrap(),
            None,
            Vector::<f32>::ZERO
        )
        .is_none());
    }
}
