use std::sync::Arc;

use super::*;
use elidex_text::FontDatabase;
use vello::peniko::FontData;

#[test]
fn empty_display_list_builds_empty_scene() {
    let mut scene = Scene::new();
    let dl = DisplayList::default();
    build_scene(&mut scene, &dl);
    // Scene was constructed without panic — smoke test passes.
}

#[test]
fn solid_rect_builds_scene() {
    let mut scene = Scene::new();
    let dl = DisplayList(vec![DisplayItem::SolidRect {
        rect: Rect::new(10.0, 20.0, 100.0, 50.0),
        color: CssColor::RED,
    }]);
    build_scene(&mut scene, &dl);
    // Scene contains data (encoding is non-empty).
}

#[test]
fn image_builds_scene() {
    use elidex_plugin::background::{BgRepeat, BgRepeatAxis};
    let mut scene = Scene::new();
    let dl = DisplayList(vec![DisplayItem::Image {
        painting_area: Rect::new(10.0, 20.0, 100.0, 50.0),
        pixels: vec![255u8; 4 * 2 * 2].into(), // 2×2 white
        image_width: 2,
        image_height: 2,
        position: Point::ZERO,
        size: Size::new(100.0, 50.0),
        repeat: BgRepeat {
            x: BgRepeatAxis::NoRepeat,
            y: BgRepeatAxis::NoRepeat,
        },
        gap: Size::ZERO,
        opacity: 1.0,
    }]);
    build_scene(&mut scene, &dl);
    // Should not panic — smoke test.
}

#[test]
fn an_image_is_painted_from_the_buffer_of_its_component() {
    use elidex_ecs::{Attributes, Blob, EcsDom, ImageData};
    let bytes = Arc::new(vec![255u8; 4]);
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let img = dom.create_element_ownerless_fixture("img", Attributes::default());
    assert!(dom.append_child(root, img));
    let style = elidex_plugin::ComputedStyle {
        display: elidex_plugin::Display::Block,
        ..Default::default()
    };
    let layout = elidex_plugin::LayoutBox {
        content: Rect::new(0.0, 0.0, 10.0, 10.0),
        ..Default::default()
    };
    let image = ImageData {
        pixels: Blob::new(bytes.clone()),
        width: 1,
        height: 1,
    };
    dom.world_mut().insert(img, (style, layout, image)).unwrap();

    let fonts = elidex_text::FontDatabase::from_fixtures(&[LATIN], "");
    let mut scenes = [Scene::new(), Scene::new()];
    for scene in &mut scenes {
        build_scene(scene, &crate::build_display_list(&dom, &fonts));
    }
    // Held here, by the component and by each scene.
    assert_eq!(Arc::strong_count(&bytes), 4);
}

#[test]
fn rounded_rect_builds_scene() {
    let mut scene = Scene::new();
    let dl = DisplayList(vec![DisplayItem::RoundedRect {
        rect: Rect::new(10.0, 20.0, 100.0, 50.0),
        radii: [8.0, 8.0, 8.0, 8.0],
        color: CssColor::BLUE,
    }]);
    build_scene(&mut scene, &dl);
    // Should not panic — smoke test.
}

#[test]
fn stroked_rounded_rect_builds_scene() {
    let mut scene = Scene::new();
    let dl = DisplayList(vec![DisplayItem::StrokedRoundedRect {
        rect: Rect::new(10.0, 20.0, 8.0, 8.0),
        radii: [4.0, 4.0, 4.0, 4.0],
        stroke_width: 1.0,
        color: CssColor::BLACK,
    }]);
    build_scene(&mut scene, &dl);
    // Should not panic — smoke test for stroked rounded rect.
}

#[test]
fn rounded_border_ring_builds_scene() {
    let mut scene = Scene::new();
    let dl = DisplayList(vec![DisplayItem::RoundedBorderRing {
        outer_rect: Rect::new(0.0, 0.0, 104.0, 54.0),
        outer_radii: [10.0, 10.0, 10.0, 10.0],
        inner_rect: Rect::new(2.0, 2.0, 100.0, 50.0),
        inner_radii: [8.0, 8.0, 8.0, 8.0],
        color: CssColor::BLACK,
    }]);
    build_scene(&mut scene, &dl);
    // Should not panic — smoke test for rounded border ring.
}

#[test]
fn push_pop_clip_builds_scene() {
    let mut scene = Scene::new();
    let dl = DisplayList(vec![
        DisplayItem::PushClip {
            rect: Rect::new(0.0, 0.0, 200.0, 100.0),
            radii: [0.0; 4],
        },
        DisplayItem::SolidRect {
            rect: Rect::new(10.0, 10.0, 50.0, 50.0),
            color: CssColor::RED,
        },
        DisplayItem::PopClip,
    ]);
    build_scene(&mut scene, &dl);
    // Should not panic — smoke test for clip layer.
}

#[test]
fn image_repeat_builds_scene() {
    use elidex_plugin::background::{BgRepeat, BgRepeatAxis};
    let mut scene = Scene::new();
    let dl = DisplayList(vec![DisplayItem::Image {
        painting_area: Rect::new(0.0, 0.0, 200.0, 200.0),
        pixels: vec![255u8; 4 * 2 * 2].into(),
        image_width: 2,
        image_height: 2,
        position: Point::ZERO,
        size: Size::new(50.0, 50.0),
        repeat: BgRepeat {
            x: BgRepeatAxis::Repeat,
            y: BgRepeatAxis::Repeat,
        },
        gap: Size::ZERO,
        opacity: 1.0,
    }]);
    build_scene(&mut scene, &dl);
}

#[test]
fn tile_positions_no_repeat() {
    use elidex_plugin::background::{BgRepeat, BgRepeatAxis};
    let area = Rect::new(0.0, 0.0, 400.0, 300.0);
    let repeat = BgRepeat {
        x: BgRepeatAxis::NoRepeat,
        y: BgRepeatAxis::NoRepeat,
    };
    let positions = compute_tile_positions(
        &area,
        &Point::new(10.0, 20.0),
        &Size::new(100.0, 50.0),
        &Size::ZERO,
        &repeat,
    );
    assert_eq!(positions.len(), 1);
    assert_eq!(positions[0], Vector::new(10.0, 20.0));
}

#[test]
fn tile_positions_repeat() {
    use elidex_plugin::background::{BgRepeat, BgRepeatAxis};
    let area = Rect::new(0.0, 0.0, 200.0, 100.0);
    let repeat = BgRepeat {
        x: BgRepeatAxis::Repeat,
        y: BgRepeatAxis::Repeat,
    };
    let positions = compute_tile_positions(
        &area,
        &Point::ZERO,
        &Size::new(50.0, 50.0),
        &Size::ZERO,
        &repeat,
    );
    assert_eq!(positions.len(), 8);
    // All visible tiles must intersect the painting area
    for p in &positions {
        assert!(p.x < 200.0 && p.y < 100.0);
    }
}

/// A tile outside the area would take the place of a visible one in the limit.
#[test]
fn repeated_tiles_start_at_the_first_visible_one() {
    use elidex_plugin::background::{BgRepeat, BgRepeatAxis};
    let repeat = BgRepeat {
        x: BgRepeatAxis::Repeat,
        y: BgRepeatAxis::Repeat,
    };
    let tiles = |area: f32, at: f32, tile: f32, gap: f32| {
        compute_tile_positions(
            &Rect::new(0.0, 0.0, area, area),
            &Point::new(at, at),
            &Size::new(tile, tile),
            &Size::new(gap, gap),
            &repeat,
        )
    };
    let all = tiles(100.0, 0.0, 1.0, 0.0);
    assert_eq!(all.len(), 10_000);
    assert_eq!(all[0], Vector::new(0.0, 0.0));
    assert_eq!(all[9_999], Vector::new(99.0, 99.0));

    let row = |at: f32, gap: f32| -> Vec<f32> {
        let all = tiles(40.0, at, 10.0, gap);
        all.iter()
            .filter(|t| t.y == all[0].y)
            .map(|t| t.x)
            .collect()
    };
    assert_eq!(row(3.0, 0.0), [-7.0, 3.0, 13.0, 23.0, 33.0]);
    // At 4 the gap of 5 is before the first tile; at 8 the tile before it shows.
    assert_eq!(row(-10.0, 5.0), [5.0, 20.0, 35.0]);
    assert_eq!(row(-11.0, 5.0), [4.0, 19.0, 34.0]);
    assert_eq!(row(4.0, 5.0), [4.0, 19.0, 34.0]);
    assert_eq!(row(8.0, 5.0), [-7.0, 8.0, 23.0, 38.0]);

    // The limit holds for the product of both axes.
    assert_eq!(tiles(20_000.0, 0.0, 2.0, 0.1).len(), 10_000);
}

/// The image of an ordinary block whose first row and column are partly outside: 100
/// tiles per axis show, and all fit in the limit, the last row too.
#[test]
fn background_of_a_block_is_filled_to_its_end() {
    use elidex_ecs::{Attributes, BackgroundImages, EcsDom, ImageData};
    use elidex_plugin::background::{
        BackgroundImage, BackgroundList, BackgroundLists, BgPosition, BgPositionAxis,
    };
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let block = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(root, block));
    let style = elidex_plugin::ComputedStyle {
        display: elidex_plugin::Display::Block,
        background_lists: Some(Arc::new(BackgroundLists {
            images: BackgroundList::single(BackgroundImage::Url("tile.png".into())),
            positions: BackgroundList::single(BgPosition {
                x: BgPositionAxis::Length(-0.5),
                y: BgPositionAxis::Length(-0.5),
            }),
            ..BackgroundLists::initial().clone()
        })),
        ..Default::default()
    };
    let layout = elidex_plugin::LayoutBox {
        content: Rect::new(5.0, 5.0, 99.0, 99.0),
        ..Default::default()
    };
    let image = ImageData {
        pixels: vec![255; 4].into(),
        width: 1,
        height: 1,
    };
    let images = BackgroundImages {
        layers: vec![Some(Arc::new(image))],
    };
    dom.world_mut()
        .insert(block, (style, layout, images))
        .unwrap();

    let list = crate::build_display_list(&dom, &elidex_text::FontDatabase::new());
    let tiles: Vec<Vec<Vector>> = list
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Image {
                painting_area,
                position,
                size,
                gap,
                repeat,
                ..
            } => Some(compute_tile_positions(
                painting_area,
                position,
                size,
                gap,
                repeat,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(tiles.len(), 1);
    assert_eq!(tiles[0].len(), 10_000);
    assert_eq!(tiles[0][0], Vector::new(-0.5, -0.5));
    assert_eq!(tiles[0][9_999], Vector::new(98.5, 98.5));
}

#[test]
fn tile_positions_large_offsets_preserve_phase() {
    use elidex_plugin::background::BgRepeatAxis::{Repeat, Round};
    for mode in [Repeat, Round] {
        for origin in [33_554_432., -33_554_432.] {
            assert_eq!(axis_tile_positions(mode, origin, 1., 0., 2.), [0., 1.]);
        }
        assert_eq!(
            axis_tile_positions(mode, 33_554_432., 3., 0., 6.),
            [-1., 2., 5.]
        );
        assert_eq!(
            axis_tile_positions(mode, -33_554_432., 3., 0., 6.),
            [-2., 1., 4.]
        );
        assert_eq!(
            axis_tile_positions(mode, 0., f32::MIN_POSITIVE, 0., 1.).len(),
            MAX_TILES
        );
    }
}

#[test]
fn tile_positions_reject_invalid_geometry() {
    use elidex_plugin::background::BgRepeatAxis::Repeat;
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(axis_tile_positions(Repeat, 0., 1., invalid, 2.).is_empty());
        assert!(axis_tile_positions(Repeat, invalid, 1., 0., 2.).is_empty());
    }
    for invalid in [0., -1., f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(axis_tile_positions(Repeat, 0., invalid, 0., 2.).is_empty());
        assert!(axis_tile_positions(Repeat, 0., 1., 0., invalid).is_empty());
    }
}

#[test]
fn tile_positions_space() {
    use elidex_plugin::background::{BgRepeat, BgRepeatAxis};
    let area = Rect::new(0.0, 0.0, 250.0, 100.0);
    let repeat = BgRepeat {
        x: BgRepeatAxis::Space,
        y: BgRepeatAxis::NoRepeat,
    };
    let positions = compute_tile_positions(
        &area,
        &Point::ZERO,
        &Size::new(100.0, 50.0),
        &Size::ZERO,
        &repeat,
    );
    // floor(250/100) = 2 tiles in x, 1 in y → 2 tiles
    assert_eq!(positions.len(), 2);
    // First tile at x=0, second at x=150 (50px space between)
    assert!((positions[0].x).abs() < 0.1);
    assert!((positions[1].x - 150.0).abs() < 0.1);
}

#[test]
fn tile_positions_round() {
    use elidex_plugin::background::{BgRepeat, BgRepeatAxis};
    let area = Rect::new(0.0, 0.0, 250.0, 100.0);
    let repeat = BgRepeat {
        x: BgRepeatAxis::Round,
        y: BgRepeatAxis::NoRepeat,
    };
    // round(250/100) = 3 tiles, each 250/3 ≈ 83.3px
    let positions = compute_tile_positions(
        &area,
        &Point::ZERO,
        &Size::new(100.0, 50.0),
        &Size::ZERO,
        &repeat,
    );
    // Must have at least 3 tiles covering the 250px area with ~83px tiles
    assert!(positions.len() >= 3);
}

#[test]
fn styled_border_segment_dashed_builds_scene() {
    let mut scene = Scene::new();
    let dl = DisplayList(vec![DisplayItem::StyledBorderSegment {
        start: Point::new(0.0, 1.0),
        end: Point::new(100.0, 1.0),
        width: 2.0,
        dashes: vec![6.0, 2.0],
        round_caps: false,
        color: CssColor::RED,
    }]);
    build_scene(&mut scene, &dl);
    // Should not panic — smoke test for dashed border segment.
}

#[test]
fn styled_border_segment_dotted_builds_scene() {
    let mut scene = Scene::new();
    let dl = DisplayList(vec![DisplayItem::StyledBorderSegment {
        start: Point::new(1.5, 0.0),
        end: Point::new(1.5, 50.0),
        width: 3.0,
        dashes: vec![0.001, 6.0],
        round_caps: true,
        color: CssColor::BLUE,
    }]);
    build_scene(&mut scene, &dl);
    // Should not panic — smoke test for dotted border segment.
}

#[test]
fn scroll_offset_translates() {
    let mut scene = Scene::new();
    let dl = DisplayList(vec![
        DisplayItem::PushScrollOffset {
            scroll_offset: Vector::new(50.0, 100.0),
        },
        DisplayItem::SolidRect {
            rect: Rect::new(0.0, 0.0, 10.0, 10.0),
            color: CssColor::RED,
        },
        DisplayItem::PopScrollOffset,
    ]);
    build_scene(&mut scene, &dl);
    // Should not panic — scroll offset applied as translate(-50, -100).
}

#[test]
fn scroll_offset_zero_identity() {
    let mut scene = Scene::new();
    let dl = DisplayList(vec![
        DisplayItem::PushScrollOffset {
            scroll_offset: Vector::<f32>::ZERO,
        },
        DisplayItem::SolidRect {
            rect: Rect::new(10.0, 10.0, 50.0, 50.0),
            color: CssColor::GREEN,
        },
        DisplayItem::PopScrollOffset,
    ]);
    build_scene(&mut scene, &dl);
    // (0,0) scroll is identity — should render normally.
}

#[test]
fn nested_scroll_transform() {
    let mut scene = Scene::new();
    let dl = DisplayList(vec![
        DisplayItem::PushScrollOffset {
            scroll_offset: Vector::new(10.0, 20.0),
        },
        DisplayItem::PushTransform {
            affine: [1.0, 0.0, 0.0, 1.0, 50.0, 50.0], // translate(50, 50)
        },
        DisplayItem::SolidRect {
            rect: Rect::new(0.0, 0.0, 10.0, 10.0),
            color: CssColor::BLUE,
        },
        DisplayItem::PopTransform,
        DisplayItem::PopScrollOffset,
    ]);
    build_scene(&mut scene, &dl);
    // Nested scroll + CSS transform — should compose correctly.
}

#[test]
fn fixed_element_scroll_exclusion() {
    // Simulates the display list structure emitted by walk_child_with_fixed_check:
    // PushScrollOffset → normal content → PopScrollOffset (cancel for fixed) →
    // fixed content → PushScrollOffset (re-apply) → more content → PopScrollOffset.
    let mut scene = Scene::new();
    let dl = DisplayList(vec![
        // Root scroll
        DisplayItem::PushScrollOffset {
            scroll_offset: Vector::new(0.0, 100.0),
        },
        // Normal (scrolled) content
        DisplayItem::SolidRect {
            rect: Rect::new(0.0, 0.0, 200.0, 50.0),
            color: CssColor::RED,
        },
        // Cancel scroll for fixed element
        DisplayItem::PopScrollOffset,
        // Fixed element (not scrolled)
        DisplayItem::SolidRect {
            rect: Rect::new(0.0, 0.0, 100.0, 30.0),
            color: CssColor::BLUE,
        },
        // Re-apply scroll
        DisplayItem::PushScrollOffset {
            scroll_offset: Vector::new(0.0, 100.0),
        },
        // More normal content
        DisplayItem::SolidRect {
            rect: Rect::new(0.0, 50.0, 200.0, 50.0),
            color: CssColor::GREEN,
        },
        DisplayItem::PopScrollOffset,
    ]);
    build_scene(&mut scene, &dl);
    // Balanced Push/Pop pairs with fixed-element exclusion — should not panic.
}

#[test]
fn fixed_element_scroll_exclusion_update() {
    // Verify update_scroll_offset patches all PushScrollOffset items uniformly,
    // including the re-push after a fixed element.
    let mut dl = DisplayList(vec![
        DisplayItem::PushScrollOffset {
            scroll_offset: Vector::<f32>::ZERO,
        },
        DisplayItem::SolidRect {
            rect: Rect::new(0.0, 0.0, 10.0, 10.0),
            color: CssColor::RED,
        },
        DisplayItem::PopScrollOffset,
        // Fixed element re-push
        DisplayItem::PushScrollOffset {
            scroll_offset: Vector::<f32>::ZERO,
        },
        DisplayItem::PopScrollOffset,
    ]);

    dl.update_scroll_offset(Vector::new(30.0, 80.0));

    let offsets: Vec<_> = dl
        .iter()
        .filter_map(|item| match item {
            DisplayItem::PushScrollOffset { scroll_offset } => Some(*scroll_offset),
            _ => None,
        })
        .collect();
    assert_eq!(offsets.len(), 2);
    for p in offsets {
        assert!((p.x - 30.0).abs() < f32::EPSILON);
        assert!((p.y - 80.0).abs() < f32::EPSILON);
    }
}

#[test]
fn content_placement_base_transform_scale1() {
    // Top chrome at scale 1: content-area origin (0, 64), size 1024×704 px.
    let cp = ContentPlacement {
        offset: Point::new(0.0, 64.0),
        size: Size::new(1024.0, 704.0),
        scale: 1.0,
    };
    // [a, b, c, d, e, f] = [scale, 0, 0, scale, offset.x, offset.y].
    assert_eq!(
        cp.base_transform().as_coeffs(),
        [1.0, 0.0, 0.0, 1.0, 0.0, 64.0]
    );
    // A content CSS point (10, 10) lands at physical (10, 74) = p × scale + offset.
    let p = cp.base_transform() * vello::kurbo::Point::new(10.0, 10.0);
    assert!((p.x - 10.0).abs() < 1e-9);
    assert!((p.y - 74.0).abs() < 1e-9);
}

#[test]
fn content_placement_base_transform_scale2() {
    // Top chrome at scale 2 (HiDPI): origin_phys (0, 128), size_phys 2048×1408.
    let cp = ContentPlacement {
        offset: Point::new(0.0, 128.0),
        size: Size::new(2048.0, 1408.0),
        scale: 2.0,
    };
    assert_eq!(
        cp.base_transform().as_coeffs(),
        [2.0, 0.0, 0.0, 2.0, 0.0, 128.0]
    );
    // A content CSS point (10, 10) lands at physical (20, 148) = 10 × 2 + offset.
    let p = cp.base_transform() * vello::kurbo::Point::new(10.0, 10.0);
    assert!((p.x - 20.0).abs() < 1e-9);
    assert!((p.y - 148.0).abs() < 1e-9);
}

#[test]
fn content_placement_clip_rect_matches_content_area() {
    // Left chrome at scale 2: origin_phys (400, 72), size_phys 1248×1392.
    let cp = ContentPlacement {
        offset: Point::new(400.0, 72.0),
        size: Size::new(1248.0, 1392.0),
        scale: 2.0,
    };
    let r = cp.clip_rect();
    assert!((r.x0 - 400.0).abs() < 1e-9);
    assert!((r.y0 - 72.0).abs() < 1e-9);
    assert!((r.x1 - 1648.0).abs() < 1e-9);
    assert!((r.y1 - 1464.0).abs() < 1e-9);
}

#[test]
fn iframe_sub_transform_scales_offset_under_content_root() {
    // A scale-2 content root: an iframe at CSS (100, 50) must render its local
    // origin at physical (offset × scale) = (200, 100), and local (10, 10) at
    // ((offset + local) × scale) = (220, 120) — the offset inherits the root
    // scale (the #B fix: `pre_translate`, not `then_translate`).
    let root = ContentPlacement {
        offset: Point::new(0.0, 0.0),
        size: Size::new(800.0, 600.0),
        scale: 2.0,
    }
    .base_transform();
    let sub = super::iframe_sub_transform(root, Point::new(100.0, 50.0));
    let origin = sub * vello::kurbo::Point::new(0.0, 0.0);
    assert!(
        (origin.x - 200.0).abs() < 1e-9 && (origin.y - 100.0).abs() < 1e-9,
        "{origin:?}"
    );
    let local = sub * vello::kurbo::Point::new(10.0, 10.0);
    assert!(
        (local.x - 220.0).abs() < 1e-9 && (local.y - 120.0).abs() < 1e-9,
        "{local:?}"
    );

    // The previous `then_translate` left the offset unscaled (the bug): the iframe
    // origin would have landed at the raw CSS offset (100, 50).
    let buggy = root.then_translate(vello::kurbo::Vec2::new(100.0, 50.0));
    let buggy_origin = buggy * vello::kurbo::Point::new(0.0, 0.0);
    assert!(
        (buggy_origin.x - 100.0).abs() < 1e-9,
        "then_translate unscaled: {buggy_origin:?}"
    );
}

#[test]
fn infinite_calc_offsets_produce_bounded_tiles() {
    use elidex_plugin::background::{BgPositionAxis, BgRepeat};
    use elidex_plugin::ComputedStyle;
    for expected in [f32::MAX, f32::MIN] {
        let mut dom = elidex_ecs::EcsDom::new();
        let doc = dom.create_document_root();
        let node = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
        assert!(dom.append_child(doc, node));
        dom.set_attribute(
            node,
            "style",
            format!("background-position:calc({}px / 0) 0", expected.signum()),
        );
        elidex_style::resolve_styles(&mut dom, &[], Size::new(800., 600.));
        let style = dom.world().get::<&ComputedStyle>(node).unwrap();
        let BgPositionAxis::Length(origin) = style.backgrounds().positions.values()[0].x else {
            panic!()
        };
        assert_eq!(origin, expected);
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let tiles = compute_tile_positions(
                &Rect::new(0., 0., 100., 100.),
                &Point::new(origin, 0.),
                &Size::new(16., 16.),
                &Size::ZERO,
                &BgRepeat::default(),
            );
            tx.send(tiles.len()).unwrap();
        });
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(2)), Ok(49));
        worker.join().unwrap();
    }
}

const LATIN: &[u8] = include_bytes!("../../../text/elidex-shaping/tests/fixtures/latin.ttf");
const KANA: &[u8] = include_bytes!("../../../text/elidex-shaping/tests/fixtures/kana.ttf");

/// Both fixtures, padded to one length so that a freed copy of one fits the other.
fn same_length_fonts() -> [Vec<u8>; 2] {
    let len = LATIN.len().max(KANA.len());
    [LATIN, KANA].map(|font| {
        let mut font = font.to_vec();
        font.resize(len, 0);
        font
    })
}

/// Paint one glyph of `font` from a list that is dropped on return.
fn painted_font(scene: &mut Scene, font: FontData) -> FontData {
    let dl = DisplayList(vec![DisplayItem::Text {
        glyphs: vec![crate::GlyphEntry {
            glyph_id: 1,
            position: Point::ZERO,
        }],
        font,
        font_size: 16.0,
        color: CssColor::RED,
    }]);
    scene.reset();
    build_scene(scene, &dl);
    scene.encoding().resources.glyph_runs[0].font.clone()
}

fn font_named(db: &FontDatabase, family: &str) -> FontData {
    let id = db
        .query(&[family], 400, elidex_text::FontStyle::Normal)
        .unwrap();
    db.font_data(id).unwrap()
}

#[test]
fn every_repaint_uses_the_font_of_its_list() {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "");
    let fonts = [
        (font_named(&db, "Straße Å"), LATIN),
        (font_named(&db, "Kana"), KANA),
    ];
    let mut scene = Scene::new();
    for (font, bytes) in fonts.iter().cycle().take(100) {
        let painted = painted_font(&mut scene, font.clone());
        assert_eq!(painted, *font);
        assert_eq!(painted.data.data(), *bytes);
    }
}

#[test]
fn a_font_loaded_after_another_was_dropped_is_not_mistaken_for_it() {
    let fonts = same_length_fonts();
    let mut scene = Scene::new();
    for bytes in fonts.iter().cycle().take(100) {
        let db = FontDatabase::from_fixture(bytes);
        let family = if bytes.starts_with(LATIN) {
            "Straße Å"
        } else {
            "Kana"
        };
        let painted = painted_font(&mut scene, font_named(&db, family));
        assert_eq!(painted.data.data(), bytes.as_slice());
    }
}
