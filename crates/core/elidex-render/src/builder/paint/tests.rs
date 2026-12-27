use super::*;
use elidex_plugin::background::{BackgroundList, BackgroundLists, BgSizeDimension};
use std::sync::Arc;

fn area(w: f32, h: f32) -> Rect {
    Rect::new(0.0, 0.0, w, h)
}

// --- resolve_bg_size ---

#[test]
fn bg_size_auto_auto_uses_intrinsic() {
    let size = resolve_bg_size(&BgSize::default(), &area(400.0, 300.0), 100, 50);
    assert_eq!(size, Size::new(100.0, 50.0));
}

#[test]
fn bg_size_cover() {
    // 100x50 image in 400x300 area → scale by max(4.0, 6.0) = 6.0
    let size = resolve_bg_size(&BgSize::Cover, &area(400.0, 300.0), 100, 50);
    assert!((size.width - 600.0).abs() < 0.1);
    assert!((size.height - 300.0).abs() < 0.1);
}

#[test]
fn bg_size_contain() {
    // 100x50 image in 400x300 area → scale by min(4.0, 6.0) = 4.0
    let size = resolve_bg_size(&BgSize::Contain, &area(400.0, 300.0), 100, 50);
    assert!((size.width - 400.0).abs() < 0.1);
    assert!((size.height - 200.0).abs() < 0.1);
}

#[test]
fn bg_size_explicit_both() {
    let size = resolve_bg_size(
        &BgSize::Explicit(
            Some(BgSizeDimension::Length(200.0)),
            Some(BgSizeDimension::Length(100.0)),
        ),
        &area(400.0, 300.0),
        100,
        50,
    );
    assert_eq!(size, Size::new(200.0, 100.0));
}

#[test]
fn bg_size_explicit_width_auto_height() {
    // width=200px, height=auto → height = 200 * 50 / 100 = 100
    let size = resolve_bg_size(
        &BgSize::Explicit(Some(BgSizeDimension::Length(200.0)), None),
        &area(400.0, 300.0),
        100,
        50,
    );
    assert_eq!(size, Size::new(200.0, 100.0));
}

#[test]
fn bg_size_percentage() {
    let size = resolve_bg_size(
        &BgSize::Explicit(
            Some(BgSizeDimension::Percentage(50.0)),
            Some(BgSizeDimension::Percentage(50.0)),
        ),
        &area(400.0, 300.0),
        100,
        50,
    );
    assert_eq!(size, Size::new(200.0, 150.0));
}

// --- resolve_bg_position ---

#[test]
fn bg_position_default_zero() {
    let pos = resolve_bg_position(
        &BgPosition::default(),
        &area(400.0, 300.0),
        Size::new(100.0, 50.0),
    );
    // 0% of (400-100) = 0.0, 0% of (300-50) = 0.0
    assert_eq!(pos, Point::ZERO);
}

#[test]
fn bg_position_center() {
    let pos = resolve_bg_position(
        &BgPosition {
            x: BgPositionAxis::Percentage(50.0),
            y: BgPositionAxis::Percentage(50.0),
        },
        &area(400.0, 300.0),
        Size::new(100.0, 50.0),
    );
    // 50% of (400-100) = 150.0, 50% of (300-50) = 125.0
    assert!((pos.x - 150.0).abs() < 0.1);
    assert!((pos.y - 125.0).abs() < 0.1);
}

#[test]
fn bg_position_length() {
    let pos = resolve_bg_position(
        &BgPosition {
            x: BgPositionAxis::Length(10.0),
            y: BgPositionAxis::Length(20.0),
        },
        &area(400.0, 300.0),
        Size::new(100.0, 50.0),
    );
    assert_eq!(pos, Point::new(10.0, 20.0));
}

#[test]
fn bg_position_right_bottom_edge() {
    let pos = resolve_bg_position(
        &BgPosition {
            x: BgPositionAxis::Mixed {
                percent: 100.,
                px: -10.,
            },
            y: BgPositionAxis::Mixed {
                percent: 100.,
                px: -20.,
            },
        },
        &area(400.0, 300.0),
        Size::new(100.0, 50.0),
    );
    // right 10px → 400 - 100 - 10 = 290
    // bottom 20px → 300 - 50 - 20 = 230
    assert!((pos.x - 290.0).abs() < 0.1);
    assert!((pos.y - 230.0).abs() < 0.1);
}

#[test]
fn background_color_cycles_short_clip_list_over_none_slots() {
    let (mut lb, mut style) = make_bordered_box(4., BorderStyle::Solid, CssColor::RED);
    lb.padding = elidex_plugin::EdgeSizes::uniform(3.);
    style.background_lists = Some(Arc::new(BackgroundLists {
        images: BackgroundList::from_values(vec![BackgroundImage::None; 4].into_iter()).unwrap(),
        clips: BackgroundList::from_values([BoxArea::BorderBox, BoxArea::ContentBox].into_iter())
            .unwrap(),
        ..BackgroundLists::initial().clone()
    }));
    let mut dl = DisplayList::default();
    emit_background(
        &lb,
        CssColor::RED,
        [10.; 4],
        None,
        &style,
        Vector::<f32>::ZERO,
        &mut dl,
        super::super::backgrounds::Layers::default(),
    );
    assert_eq!(dl.len(), 1);
    let DisplayItem::RoundedRect { rect, radii, .. } = dl.iter().next().unwrap() else {
        panic!("missing rounded color fill")
    };
    assert_eq!(*rect, lb.content);
    assert!(radii.iter().all(|v| (*v - 3.).abs() < f32::EPSILON));
}

#[test]
fn background_size_clamps_mixed_lengths_after_substitution() {
    let dimension = BgSizeDimension::Mixed {
        percent: 50.,
        px: -60.,
    };
    let size = resolve_bg_size(
        &BgSize::Explicit(Some(dimension.clone()), Some(dimension)),
        &area(200., 100.),
        100,
        100,
    );
    assert_eq!(size, Size::new(40., 0.));
}

// --- compute_inner_radii ---

#[test]
fn inner_radii_uniform_border() {
    use elidex_plugin::EdgeSizes;
    let border = EdgeSizes {
        top: 3.0,
        right: 3.0,
        bottom: 3.0,
        left: 3.0,
    };
    let inner = compute_inner_radii([10.0; 4], &border);
    // Per-axis: (10-3, 10-3) = (7, 7) → min = 7
    assert_eq!(inner, [7.0, 7.0, 7.0, 7.0]);
}

#[test]
fn inner_radii_asymmetric_border() {
    use elidex_plugin::EdgeSizes;
    let border = EdgeSizes {
        top: 5.0,
        right: 2.0,
        bottom: 3.0,
        left: 8.0,
    };
    let inner = compute_inner_radii([10.0, 10.0, 10.0, 10.0], &border);
    // top-left: h=10-8=2, v=10-5=5 → min=2
    // top-right: h=10-2=8, v=10-5=5 → min=5
    // bottom-right: h=10-2=8, v=10-3=7 → min=7
    // bottom-left: h=10-8=2, v=10-3=7 → min=2
    assert_eq!(inner, [2.0, 5.0, 7.0, 2.0]);
}

#[test]
fn inner_radii_per_axis_asymmetric() {
    use elidex_plugin::EdgeSizes;
    let border = EdgeSizes {
        top: 2.0,
        right: 2.0,
        bottom: 2.0,
        left: 10.0,
    };
    let per_axis = compute_inner_radii_per_axis([10.0; 4], &border);
    // top-left: h=10-10=0, v=10-2=8
    assert_eq!(per_axis[0], (0.0, 8.0));
    // top-right: h=10-2=8, v=10-2=8
    assert_eq!(per_axis[1], (8.0, 8.0));
    // bottom-right: h=10-2=8, v=10-2=8
    assert_eq!(per_axis[2], (8.0, 8.0));
    // bottom-left: h=10-10=0, v=10-2=8
    assert_eq!(per_axis[3], (0.0, 8.0));
    // min(h,v) used for RoundedRect
    let inner = compute_inner_radii([10.0; 4], &border);
    assert_eq!(inner, [0.0, 8.0, 8.0, 0.0]);
}

#[test]
fn inner_radii_clamped_to_zero() {
    use elidex_plugin::EdgeSizes;
    let border = EdgeSizes {
        top: 15.0,
        right: 15.0,
        bottom: 15.0,
        left: 15.0,
    };
    let inner = compute_inner_radii([10.0; 4], &border);
    // 10 - 15 = -5, clamped to 0
    assert_eq!(inner, [0.0, 0.0, 0.0, 0.0]);
}

// --- emit_borders: dashed/dotted ---

/// Helper to build a `LayoutBox` + `ComputedStyle` with uniform border for testing.
fn make_bordered_box(
    border_width: f32,
    border_style: BorderStyle,
    border_color: CssColor,
) -> (LayoutBox, ComputedStyle) {
    use elidex_plugin::{BorderSide, EdgeSizes};
    let lb = LayoutBox {
        content: Rect::new(10.0, 10.0, 100.0, 50.0),
        padding: EdgeSizes::default(),
        border: EdgeSizes {
            top: border_width,
            right: border_width,
            bottom: border_width,
            left: border_width,
        },
        margin: EdgeSizes::default(),
        first_baseline: None,
        layout_generation: 0,
    };
    let side = BorderSide {
        width: border_width,
        style: border_style,
        color: border_color,
    };
    let style = ComputedStyle {
        border_top: side,
        border_right: side,
        border_bottom: side,
        border_left: side,
        ..ComputedStyle::default()
    };
    (lb, style)
}

#[test]
fn emit_borders_dashed_produces_styled_segments() {
    let (lb, style) = make_bordered_box(2.0, BorderStyle::Dashed, CssColor::RED);
    let mut dl = DisplayList::default();
    emit_borders(&lb, &style, [false; 4], style.border_radii, &mut dl);
    // 4 sides → 4 StyledBorderSegment items
    assert_eq!(dl.len(), 4);
    for item in dl.iter() {
        match item {
            DisplayItem::StyledBorderSegment {
                width,
                dashes,
                round_caps,
                ..
            } => {
                assert!((width - 2.0).abs() < f32::EPSILON);
                assert_eq!(dashes.len(), 2);
                // Dash pattern: [3*width, width] = [6.0, 2.0]
                assert!((dashes[0] - 6.0).abs() < f32::EPSILON);
                assert!((dashes[1] - 2.0).abs() < f32::EPSILON);
                assert!(!round_caps);
            }
            other => panic!("Expected StyledBorderSegment, got {other:?}"),
        }
    }
}

#[test]
fn emit_borders_dotted_produces_round_cap_segments() {
    let (lb, style) = make_bordered_box(3.0, BorderStyle::Dotted, CssColor::BLUE);
    let mut dl = DisplayList::default();
    emit_borders(&lb, &style, [false; 4], style.border_radii, &mut dl);
    assert_eq!(dl.len(), 4);
    for item in dl.iter() {
        match item {
            DisplayItem::StyledBorderSegment {
                width,
                dashes,
                round_caps,
                ..
            } => {
                assert!((width - 3.0).abs() < f32::EPSILON);
                assert_eq!(dashes.len(), 2);
                assert!(dashes[0] < 0.01); // near-zero dash
                assert!((dashes[1] - 6.0).abs() < f32::EPSILON); // 2*width gap
                assert!(round_caps);
            }
            other => panic!("Expected StyledBorderSegment, got {other:?}"),
        }
    }
}

#[test]
fn emit_borders_solid_still_produces_solid_rect() {
    let (lb, style) = make_bordered_box(2.0, BorderStyle::Solid, CssColor::BLACK);
    let mut dl = DisplayList::default();
    emit_borders(&lb, &style, [false; 4], style.border_radii, &mut dl);
    // All 4 sides should be SolidRect
    assert_eq!(dl.len(), 4);
    for item in dl.iter() {
        assert!(
            matches!(item, DisplayItem::SolidRect { .. }),
            "Expected SolidRect, got {item:?}"
        );
    }
}

#[test]
fn emit_borders_none_produces_nothing() {
    let (lb, style) = make_bordered_box(2.0, BorderStyle::None, CssColor::BLACK);
    let mut dl = DisplayList::default();
    emit_borders(&lb, &style, [false; 4], style.border_radii, &mut dl);
    assert!(dl.is_empty());
}

#[test]
fn emit_borders_omit_edges_suppresses_those_sides() {
    // css-break-3 §5.4 box-decoration-break: slice — the block-axis edge AT a
    // fragmentation break is omitted, the rest paint. Omitting top+bottom (a
    // horizontal-tb middle fragment) leaves only the two inline (left/right) sides.
    let (lb, style) = make_bordered_box(2.0, BorderStyle::Solid, CssColor::BLACK);
    let bb = lb.border_box();
    let mut dl = DisplayList::default();
    // No border-radius (radii all zero) ⇒ per-side path; top+bottom omitted ⇒ 2 sides.
    emit_borders(&lb, &style, [true, false, true, false], [0.0; 4], &mut dl);
    assert_eq!(
        dl.len(),
        2,
        "top+bottom omitted ⇒ only left+right border rects remain, got {:?}",
        dl.iter().collect::<Vec<_>>()
    );
    // At a break the inline (left/right) borders run FLUSH to the cut — they are NOT
    // inset by the omitted top/bottom border widths (else a gap opens at the edge).
    // Each remaining SolidRect must span the full border-box height.
    for item in dl.iter() {
        if let DisplayItem::SolidRect { rect, .. } = item {
            assert_eq!(
                (rect.origin.y, rect.size.height),
                (bb.origin.y, bb.size.height),
                "an inline border at a break runs flush to the cut (full height), got {rect:?}"
            );
        }
    }

    // A rounded SLICED border (R2-F4): the broken edge's border is zeroed in the box
    // (a first fragment with its block-end broken ⇒ bottom border 0) and the broken
    // corners are squared in the radii. The ring IS used: it is zero-width on the
    // broken edge (no break border) and keeps the unbroken (top) corners rounded.
    let side = elidex_plugin::BorderSide {
        width: 2.0,
        style: BorderStyle::Solid,
        color: CssColor::BLACK,
    };
    let sliced_lb = LayoutBox {
        content: Rect::new(10.0, 10.0, 100.0, 50.0),
        // block-end (bottom) border zeroed = the sliced break edge.
        border: elidex_plugin::EdgeSizes::new(2.0, 2.0, 0.0, 2.0),
        ..LayoutBox::default()
    };
    let rstyle = ComputedStyle {
        border_top: side,
        border_right: side,
        border_left: side,
        border_radii: [5.0; 4],
        ..ComputedStyle::default()
    };
    let mut dl = DisplayList::default();
    // Squared radii for a bottom break: top corners rounded, bottom corners square.
    emit_borders(
        &sliced_lb,
        &rstyle,
        [false, false, true, false],
        [5.0, 5.0, 0.0, 0.0],
        &mut dl,
    );
    let ring = dl
        .iter()
        .find_map(|i| match i {
            DisplayItem::RoundedBorderRing { outer_radii, .. } => Some(*outer_radii),
            _ => None,
        })
        .expect("a rounded sliced border uses the ring (unbroken corners stay rounded)");
    assert_eq!(
        ring,
        [5.0, 5.0, 0.0, 0.0],
        "the unbroken (top) corners keep their radius; the broken (bottom) corners are square"
    );
}

// --- emit_column_rules ---

fn make_column_rule_fixtures(
    rule_style: BorderStyle,
    rule_width: f32,
    rule_color: CssColor,
    segments: Vec<(u32, f32, f32)>,
) -> (LayoutBox, ComputedStyle, elidex_plugin::MulticolInfo) {
    use elidex_plugin::EdgeSizes;
    let lb = LayoutBox {
        content: Rect::new(10.0, 10.0, 600.0, 200.0),
        padding: EdgeSizes::default(),
        border: EdgeSizes::default(),
        margin: EdgeSizes::default(),
        first_baseline: None,
        layout_generation: 0,
    };
    let style = ComputedStyle {
        column_rule_style: rule_style,
        column_rule_width: rule_width,
        column_rule_color: rule_color,
        ..ComputedStyle::default()
    };
    let info = elidex_plugin::MulticolInfo {
        column_width: 290.0,
        column_gap: 20.0,
        writing_mode: elidex_plugin::WritingMode::HorizontalTb,
        segments,
    };
    (lb, style, info)
}

#[test]
fn column_rule_solid_two_columns() {
    let (lb, style, info) = make_column_rule_fixtures(
        BorderStyle::Solid,
        2.0,
        CssColor::BLACK,
        vec![(2, 0.0, 200.0)],
    );
    let mut dl = DisplayList::default();
    emit_column_rules(&lb, &style, &info, &mut dl);
    // 2 columns → 1 rule
    assert_eq!(dl.len(), 1);
}

#[test]
fn column_rule_none_style_no_output() {
    let (lb, style, info) = make_column_rule_fixtures(
        BorderStyle::None,
        2.0,
        CssColor::BLACK,
        vec![(2, 0.0, 200.0)],
    );
    let mut dl = DisplayList::default();
    emit_column_rules(&lb, &style, &info, &mut dl);
    assert!(dl.is_empty());
}

#[test]
fn column_rule_zero_width_no_output() {
    let (lb, style, info) = make_column_rule_fixtures(
        BorderStyle::Solid,
        0.0,
        CssColor::BLACK,
        vec![(2, 0.0, 200.0)],
    );
    let mut dl = DisplayList::default();
    emit_column_rules(&lb, &style, &info, &mut dl);
    assert!(dl.is_empty());
}

#[test]
fn column_rule_three_columns_two_rules() {
    let (lb, style, info) = make_column_rule_fixtures(
        BorderStyle::Solid,
        1.0,
        CssColor::BLACK,
        vec![(3, 0.0, 200.0)],
    );
    let mut dl = DisplayList::default();
    emit_column_rules(&lb, &style, &info, &mut dl);
    // 3 columns → 2 rules
    assert_eq!(dl.len(), 2);
}

#[test]
fn column_rule_dashed() {
    let (lb, style, info) = make_column_rule_fixtures(
        BorderStyle::Dashed,
        2.0,
        CssColor::BLACK,
        vec![(2, 0.0, 200.0)],
    );
    let mut dl = DisplayList::default();
    emit_column_rules(&lb, &style, &info, &mut dl);
    // Dashed renders as multiple segments
    assert!(!dl.is_empty());
}

#[test]
fn column_rule_single_column_no_rule() {
    let (lb, style, info) = make_column_rule_fixtures(
        BorderStyle::Solid,
        2.0,
        CssColor::BLACK,
        vec![(1, 0.0, 200.0)],
    );
    let mut dl = DisplayList::default();
    emit_column_rules(&lb, &style, &info, &mut dl);
    assert!(dl.is_empty());
}

#[test]
fn column_rule_of_zero_length_no_output() {
    for (rule_style, writing_mode) in [
        (BorderStyle::Solid, elidex_plugin::WritingMode::HorizontalTb),
        (
            BorderStyle::Dotted,
            elidex_plugin::WritingMode::HorizontalTb,
        ),
        (BorderStyle::Dotted, elidex_plugin::WritingMode::VerticalRl),
    ] {
        let segments = vec![(3, 0.0, 0.0), (2, 0.0, 50.0)];
        let (lb, style, mut info) =
            make_column_rule_fixtures(rule_style, 4.0, CssColor::BLACK, segments);
        info.writing_mode = writing_mode;
        let mut dl = DisplayList::default();
        emit_column_rules(&lb, &style, &info, &mut dl);
        assert_eq!(dl.len(), 1, "only the segment with a length has its rule");
    }
}

fn background_layer_case(image: BackgroundImage) -> DisplayList {
    use elidex_plugin::background::{BgRepeat, BgRepeatAxis::NoRepeat};
    let (mut lb, mut style) = make_bordered_box(4., BorderStyle::Solid, CssColor::RED);
    lb.padding = elidex_plugin::EdgeSizes::uniform(3.);
    style.background_lists = Some(Arc::new(BackgroundLists {
        images: BackgroundList::single(image),
        origins: BackgroundList::single(BoxArea::ContentBox),
        clips: BackgroundList::single(BoxArea::BorderBox),
        positions: BackgroundList::single(BgPosition {
            x: BgPositionAxis::Percentage(100.),
            y: BgPositionAxis::Percentage(100.),
        }),
        sizes: BackgroundList::single(BgSize::Explicit(
            Some(BgSizeDimension::Length(20.)),
            Some(BgSizeDimension::Length(10.)),
        )),
        repeats: BackgroundList::single(BgRepeat {
            x: NoRepeat,
            y: NoRepeat,
        }),
        ..BackgroundLists::initial().clone()
    }));
    let mut dom = EcsDom::new();
    let source = dom.create_element_ownerless_fixture("div", elidex_ecs::Attributes::default());
    dom.set_background_images_fixture(
        source,
        vec![Some(elidex_ecs::ImageData {
            pixels: vec![255; 4].into(),
            width: 1,
            height: 1,
        })],
    );
    let mut dl = DisplayList::default();
    emit_background(
        &lb,
        CssColor::TRANSPARENT,
        [0.; 4],
        Some(dom.background_source(source)),
        &style,
        Vector::<f32>::ZERO,
        &mut dl,
        super::super::backgrounds::Layers::default(),
    );
    dl
}

#[test]
fn layer_geometry_url_offsets_from_clip_to_origin() {
    let dl = background_layer_case(BackgroundImage::Url("tile".into()));
    let (clip, position) = dl
        .iter()
        .find_map(|item| match item {
            DisplayItem::Image {
                painting_area,
                pattern,
                ..
            } => Some((*painting_area, pattern.tile.origin - painting_area.origin)),
            _ => None,
        })
        .unwrap();
    assert_eq!(clip, Rect::new(3., 3., 114., 64.));
    assert_eq!(position, Vector::new(87., 47.));
}

#[test]
fn layer_geometry_gradients_size_and_position_one_tile() {
    use elidex_plugin::background::{ColorStop, ConicGradient, LinearGradient, RadialGradient};
    let stops = vec![
        ColorStop {
            color: Some(CssColor::RED),
            position: 0.,
        },
        ColorStop {
            color: Some(CssColor::BLUE),
            position: 1.,
        },
    ];
    let center = BgPosition {
        x: BgPositionAxis::Mixed {
            percent: 100.,
            px: -3.,
        },
        y: BgPositionAxis::Length(2.),
    };
    for image in [
        BackgroundImage::LinearGradient(LinearGradient {
            angle: 90.,
            stops: stops.clone(),
            repeating: false,
        }),
        BackgroundImage::RadialGradient(RadialGradient {
            center: center.clone(),
            radii: Size::ZERO,
            stops: stops.clone(),
            repeating: false,
        }),
        BackgroundImage::ConicGradient(ConicGradient {
            center,
            start_angle: 0.,
            end_angle: 360.,
            stops,
            repeating: false,
        }),
    ] {
        let dl = background_layer_case(image);
        let tiles: Vec<_> = dl
            .iter()
            .filter_map(|item| match item {
                DisplayItem::LinearGradient { pattern, .. } => Some(pattern.tile),
                DisplayItem::RadialGradient {
                    pattern, center, ..
                }
                | DisplayItem::ConicGradient {
                    pattern, center, ..
                } => {
                    assert_eq!(*center, Point::new(107., 52.));
                    Some(pattern.tile)
                }
                _ => None,
            })
            .collect();
        assert_eq!(tiles, [Rect::new(90., 50., 20., 10.)]);
    }
}

#[test]
fn layer_geometry_full_page_pattern_is_one_command() {
    use elidex_plugin::background::{ColorStop, LinearGradient};
    let (mut lb, mut style) = make_bordered_box(0., BorderStyle::None, CssColor::RED);
    lb.content = area(1000., 5000.);
    style.background_lists = Some(Arc::new(BackgroundLists {
        images: BackgroundList::single(BackgroundImage::LinearGradient(LinearGradient {
            angle: 90.,
            stops: vec![
                ColorStop {
                    color: Some(CssColor::RED),
                    position: 0.,
                },
                ColorStop {
                    color: Some(CssColor::BLUE),
                    position: 1.,
                },
            ],
            repeating: false,
        })),
        sizes: BackgroundList::single(BgSize::Explicit(
            Some(BgSizeDimension::Length(4.)),
            Some(BgSizeDimension::Length(4.)),
        )),
        ..BackgroundLists::initial().clone()
    }));
    let mut dl = DisplayList::default();
    emit_background(
        &lb,
        CssColor::TRANSPARENT,
        [0.; 4],
        None,
        &style,
        Vector::<f32>::ZERO,
        &mut dl,
        super::super::backgrounds::Layers::default(),
    );
    let [DisplayItem::LinearGradient {
        painting_area,
        pattern,
        ..
    }] = dl.0.as_slice()
    else {
        panic!()
    };
    assert_eq!(*painting_area, lb.content);
    assert_eq!(pattern.tile, area(4., 4.));
    assert_eq!(pattern.step, Size::new(4., 4.));
}

#[test]
fn column_rule_width_paints_computed_pixels_once() {
    for width in [0.5, 1., 4. / 1.5, 5. / 1.5] {
        for kind in [BorderStyle::Solid, BorderStyle::None, BorderStyle::Hidden] {
            let (lb, style, mut info) =
                make_column_rule_fixtures(kind, width, CssColor::BLACK, vec![(2, 0., 200.)]);
            info.column_gap = 8.;
            info.column_width = 296.;
            let mut dl = DisplayList::default();
            emit_column_rules(&lb, &style, &info, &mut dl);
            if kind == BorderStyle::Solid {
                let DisplayItem::SolidRect { rect, .. } = dl.iter().next().unwrap() else {
                    panic!("missing solid rule")
                };
                assert_eq!(rect.size.width, width);
                assert_eq!(rect.origin.x, 310. - width / 2.);
            } else {
                assert!(dl.is_empty());
            }
        }
    }
}

#[test]
fn sampled_background_geometry_uses_the_painted_image_size() {
    use elidex_plugin::{
        background::geometry, css_resolve::LengthRange, CssValue, Dimension, ResolveContext,
    };
    let ctx = ResolveContext::default();
    let midpoint = |px| {
        Dimension::Length(px)
            .interpolate_with_comparisons(&Dimension::Percentage(100.), 0.5, LengthRange::All)
            .unwrap()
            .to_css_value()
    };
    let size = geometry::resolve_bg_size(
        &CssValue::SpaceList(vec![midpoint(40.), CssValue::Auto]),
        &ctx,
    );
    let position = geometry::resolve_bg_position(
        &CssValue::SpaceList(vec![midpoint(-10.), midpoint(-4.)]),
        &ctx,
    );
    let rect = area(200., 100.);
    let image = resolve_bg_size(&size, &rect, 100, 100);
    assert_eq!(image, Size::new(120., 120.));
    // The vertical positioning basis is negative when the image is taller.
    assert_eq!(
        resolve_bg_position(&position, &rect, image),
        Point::new(35., -12.)
    );
}
