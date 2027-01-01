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
    let mut scene = Scene::new();
    let dl = DisplayList(vec![DisplayItem::Image {
        painting_area: Rect::new(10.0, 20.0, 100.0, 50.0),
        pixels: vec![255u8; 4 * 2 * 2].into(), // 2×2 white
        image_width: 2,
        image_height: 2,
        pattern: crate::TilePattern::new(Rect::new(10., 20., 100., 50.), Size::ZERO, [0.; 4]),
    }]);
    build_scene(&mut scene, &dl);
    // Should not panic — smoke test.
}

#[test]
fn old_lists_and_scenes_retain_their_pixels_across_replacement() {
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
    dom.world_mut().insert(img, (style, layout)).unwrap();
    dom.set_image_fixture(img, Some(image));

    let fonts = elidex_text::FontDatabase::from_fixtures(&[LATIN], "");
    let list = crate::build_display_list(&dom, &fonts);
    let mut scene = Scene::new();
    build_scene(&mut scene, &list);
    let old = dom.image_for_paint(img).unwrap().pixels.id();
    dom.set_image_fixture(
        img,
        Some(ImageData {
            pixels: vec![0; 4].into(),
            width: 1,
            height: 1,
        }),
    );
    assert_ne!(dom.image_for_paint(img).unwrap().pixels.id(), old);
    assert!(dom.despawn_subtree(img));
    assert_eq!(Arc::strong_count(&bytes), 3);
    drop(list);
    assert_eq!(Arc::strong_count(&bytes), 2);
    drop(scene);
    assert_eq!(Arc::strong_count(&bytes), 1);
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
    let mut scene = Scene::new();
    let dl = DisplayList(vec![DisplayItem::Image {
        painting_area: Rect::new(0.0, 0.0, 200.0, 200.0),
        pixels: vec![255u8; 4 * 2 * 2].into(),
        image_width: 2,
        image_height: 2,
        pattern: crate::TilePattern::new(Rect::new(0., 0., 50., 50.), Size::new(50., 50.), [0.; 4]),
    }]);
    build_scene(&mut scene, &dl);
}

/// The first row and column are partially outside the painting area.
#[test]
fn background_of_a_block_is_filled_to_its_end() {
    use elidex_ecs::{Attributes, EcsDom, ImageData};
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
    dom.set_background_images_fixture(block, vec![Some(image)]);
    dom.world_mut().insert(block, (style, layout)).unwrap();
    let list = crate::build_display_list(&dom, &elidex_text::FontDatabase::new());
    let [DisplayItem::Image {
        painting_area,
        pattern,
        ..
    }] = crate::display_list::viewport_items(&list)
    else {
        panic!()
    };
    assert_eq!(*painting_area, Rect::new(5., 5., 99., 99.));
    assert_eq!(pattern.tile, Rect::new(4.5, 4.5, 1., 1.));
    assert_eq!(pattern.step, Size::new(1., 1.));
    build_scene(&mut Scene::new(), &list);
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
            owner: None,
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
            owner: None,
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
            owner: None,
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
            owner: None,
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
            owner: None,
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
            owner: None,
            scroll_offset: Vector::<f32>::ZERO,
        },
        DisplayItem::SolidRect {
            rect: Rect::new(0.0, 0.0, 10.0, 10.0),
            color: CssColor::RED,
        },
        DisplayItem::PopScrollOffset,
        // Fixed element re-push
        DisplayItem::PushScrollOffset {
            owner: None,
            scroll_offset: Vector::<f32>::ZERO,
        },
        DisplayItem::PopScrollOffset,
    ]);

    dl.update_scroll_offset(None, Vector::new(30.0, 80.0));

    let offsets: Vec<_> = dl
        .iter()
        .filter_map(|item| match item {
            DisplayItem::PushScrollOffset { scroll_offset, .. } => Some(*scroll_offset),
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
    use elidex_ecs::{Attributes, EcsDom};
    for sign in ["", "-"] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let node = dom.create_element_ownerless_fixture("html", Attributes::default());
        assert!(dom.append_child(doc, node));
        dom.set_attribute(node,"style",format!("display:block;background-image:linear-gradient(red,blue);background-size:16px 16px;background-position:calc({sign}1px / 0) 0"));
        elidex_style::resolve_styles(&mut dom, &[], Size::new(100., 100.));
        dom.world_mut()
            .insert_one(
                node,
                elidex_plugin::LayoutBox {
                    content: Rect::new(0., 0., 100., 100.),
                    ..Default::default()
                },
            )
            .unwrap();
        let list = crate::build_display_list(&dom, &FontDatabase::new());
        let [DisplayItem::LinearGradient { pattern, .. }] =
            crate::display_list::viewport_items(&list)
        else {
            panic!()
        };
        assert_eq!(pattern.tile.origin.x.abs(), 0.);
        build_scene(&mut Scene::new(), &list);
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

#[test]
fn review_1316_one_pixel_image_survives_a_distant_scroll_origin() {
    let y = 16_777_216.;
    let dl = DisplayList(vec![DisplayItem::Image {
        painting_area: Rect::new(0., y, 100., 100.),
        pixels: vec![255u8; 4].into(),
        image_width: 1,
        image_height: 1,
        pattern: crate::TilePattern::new(Rect::new(0., y, 1., 1.), Size::ZERO, [0.; 4]),
    }]);
    let mut scene = Scene::new();
    build_scene_with_transform(
        &mut scene,
        &dl,
        &Picture::default(),
        Affine::translate((0., -f64::from(y))),
        VelloRect::new(0., 0., 100., 100.),
        0,
    );
    assert_eq!(scene.encoding().draw_tags.len(), 1);
    for t in &scene.encoding().transforms {
        assert_eq!(t.matrix, [1., 0., 0., 1.]);
    }
}

/// CSS Color 4 §3.3. In the overlap the opaque blue entirely occludes
/// red before the half-opacity group is composited onto white.
#[test]
fn opacity_composites_overlap_once() {
    let fill = |x, color| DisplayItem::SolidRect {
        rect: Rect::new(x, 0., 32., 16.),
        color,
    };
    let list = DisplayList(vec![
        DisplayItem::PushOpacity { alpha: 0.5 },
        fill(0., CssColor::RED),
        fill(16., CssColor::BLUE),
        DisplayItem::PopOpacity,
        // A single fill with intrinsic alpha in two nested groups.
        DisplayItem::PushOpacity { alpha: 0.5 },
        DisplayItem::PushOpacity { alpha: 0.5 },
        DisplayItem::SolidRect {
            rect: Rect::new(48., 0., 8., 16.),
            color: CssColor::new(0, 0, 0, 128),
        },
        DisplayItem::PopOpacity,
        DisplayItem::PopOpacity,
    ]);
    let Some(pixels) = readback(&list) else {
        return;
    };
    let pixel = |x: usize| {
        let start = 8 * 256 + 4 * x;
        &pixels[start..start + 4]
    };
    assert_eq!(pixel(56), [255; 4]);
    assert!((222..=224).contains(&pixel(52)[0]));
    assert_eq!(pixel(8)[0], 255);
    assert!((127..=128).contains(&pixel(8)[2]));
    assert_eq!(pixel(24), pixel(40));
    assert_eq!(pixel(24)[2], 255);
    assert!((127..=128).contains(&pixel(24)[0]));
    assert_eq!(pixel(24)[0], pixel(24)[1]);
}

pub(crate) fn readback(list: &DisplayList) -> Option<Vec<u8>> {
    let instance = wgpu::Instance::default();
    let Ok(adapter) =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
    else {
        // Headless CI may not provide an adapter.
        eprintln!("no adapter for the opacity readback");
        return None;
    };
    let info = adapter.get_info();
    eprintln!(
        "opacity readback adapter: name={:?} backend={:?} device_type={:?} driver={:?}",
        info.name, info.backend, info.device_type, info.driver
    );
    // #11-vello-readback-crashes-on-windows-software-adapter
    if cfg!(windows) && info.device_type == wgpu::DeviceType::Cpu {
        eprintln!("skipping Windows CPU readback after access violation in CI run 51799778396");
        return None;
    }
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let mut renderer = VelloRenderer::new(&device).unwrap();
    let texture = renderer
        .render(
            &device,
            &queue,
            &Picture::new(Arc::new(list.clone())),
            64,
            16,
            None,
        )
        .unwrap();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * 16,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let pixels = slice.get_mapped_range();
    Some(pixels.to_vec())
}

#[test]
fn opacity_bounds_include_overflow_and_whole_device_pixels() {
    let fill = |x| DisplayItem::SolidRect {
        rect: Rect::new(x, 0.25, 4., 2.),
        color: CssColor::BLACK,
    };
    let clip = VelloRect::new(0., 0., 60., 40.);
    let scale = Affine::scale(2.);
    let group = [fill(0.25), fill(25.25), DisplayItem::PopOpacity, fill(29.)];
    assert_eq!(
        opacity_bounds(&group, scale, clip),
        VelloRect::new(0., 0., 59., 5.)
    );
    let nested = [
        fill(0.),
        DisplayItem::PushOpacity { alpha: 0.25 },
        fill(100.),
        DisplayItem::PopOpacity,
        DisplayItem::PopOpacity,
    ];
    assert_eq!(opacity_bounds(&nested, scale, clip), clip);
}
