use super::*;

#[test]
fn vertical_stacking_two_divs() {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child1 = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child2 = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(parent, child1);
    dom.append_child(parent, child2);

    let child_style = ComputedStyle {
        display: Display::Block,
        height: Dimension::Length(50.0),
        ..Default::default()
    };

    dom.world_mut().insert_one(parent, block_style());
    dom.world_mut().insert_one(child1, child_style.clone());
    dom.world_mut().insert_one(child2, child_style);

    let font_db = FontDatabase::new();
    let lb = layout_block(&mut dom, parent, 800.0, Point::ZERO, &font_db);
    assert!((lb.content.size.height - 100.0).abs() < f32::EPSILON);
}

#[test]
fn display_none_excluded() {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let visible = dom.create_element_ownerless_fixture("div", Attributes::default());
    let hidden = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(parent, visible);
    dom.append_child(parent, hidden);

    dom.world_mut().insert_one(parent, block_style());
    dom.world_mut().insert_one(
        visible,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(50.0),
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        hidden,
        ComputedStyle {
            display: Display::None,
            height: Dimension::Length(100.0),
            ..Default::default()
        },
    );

    let font_db = FontDatabase::new();
    let lb = layout_block(&mut dom, parent, 800.0, Point::ZERO, &font_db);
    assert!((lb.content.size.height - 50.0).abs() < f32::EPSILON);
}

#[test]
fn box_sizing_border_box_height() {
    let style = ComputedStyle {
        display: Display::Block,
        height: Dimension::Length(100.0),
        padding: EdgeSizes {
            top: Dimension::Length(10.0),
            right: Dimension::ZERO,
            bottom: Dimension::Length(10.0),
            left: Dimension::ZERO,
        },
        border_top: BorderSide {
            width: 2.0,
            ..BorderSide::NONE
        },
        border_bottom: BorderSide {
            width: 2.0,
            ..BorderSide::NONE
        },
        box_sizing: BoxSizing::BorderBox,
        ..Default::default()
    };
    let (mut dom, div) = make_dom_with_block_div(style);
    let font_db = FontDatabase::new();

    let lb = layout_block(&mut dom, div, 800.0, Point::ZERO, &font_db);
    // content height = 100 - 10 - 10 - 2 - 2 = 76
    assert!((lb.content.size.height - 76.0).abs() < f32::EPSILON);
}

// --- M3-4: replaced element (image) layout ---

#[test]
fn replaced_element_intrinsic_size() {
    // width:auto, height:auto -> use intrinsic dimensions.
    let style = ComputedStyle {
        display: Display::Block,
        ..Default::default()
    };
    let (mut dom, img) = make_dom_with_image(style, 200, 100);
    let font_db = FontDatabase::new();

    let lb = layout_block(&mut dom, img, 800.0, Point::ZERO, &font_db);
    assert!((lb.content.size.width - 200.0).abs() < f32::EPSILON);
    assert!((lb.content.size.height - 100.0).abs() < f32::EPSILON);
}

#[test]
fn replaced_element_css_width_aspect_ratio() {
    // width:300px, height:auto -> height computed from aspect ratio.
    let style = ComputedStyle {
        display: Display::Block,
        width: Dimension::Length(300.0),
        ..Default::default()
    };
    let (mut dom, img) = make_dom_with_image(style, 200, 100);
    let font_db = FontDatabase::new();

    let lb = layout_block(&mut dom, img, 800.0, Point::ZERO, &font_db);
    assert!((lb.content.size.width - 300.0).abs() < f32::EPSILON);
    // height = 300 * 100/200 = 150
    assert!((lb.content.size.height - 150.0).abs() < f32::EPSILON);
}

#[test]
fn replaced_element_css_height_aspect_ratio() {
    // width:auto, height:200px -> width computed from aspect ratio.
    let style = ComputedStyle {
        display: Display::Block,
        height: Dimension::Length(200.0),
        ..Default::default()
    };
    let (mut dom, img) = make_dom_with_image(style, 300, 100);
    let font_db = FontDatabase::new();

    let lb = layout_block(&mut dom, img, 800.0, Point::ZERO, &font_db);
    // width = 200 * 300/100 = 600
    assert!((lb.content.size.width - 600.0).abs() < f32::EPSILON);
    assert!((lb.content.size.height - 200.0).abs() < f32::EPSILON);
}

#[test]
fn replaced_element_both_dimensions_specified() {
    // width:400px, height:300px -> both used as-is.
    let style = ComputedStyle {
        display: Display::Block,
        width: Dimension::Length(400.0),
        height: Dimension::Length(300.0),
        ..Default::default()
    };
    let (mut dom, img) = make_dom_with_image(style, 200, 100);
    let font_db = FontDatabase::new();

    let lb = layout_block(&mut dom, img, 800.0, Point::ZERO, &font_db);
    assert!((lb.content.size.width - 400.0).abs() < f32::EPSILON);
    assert!((lb.content.size.height - 300.0).abs() < f32::EPSILON);
}

#[test]
fn replaced_element_border_box() {
    // box-sizing: border-box with padding.
    let style = ComputedStyle {
        display: Display::Block,
        width: Dimension::Length(220.0),
        height: Dimension::Length(120.0),
        padding: EdgeSizes {
            top: Dimension::Length(10.0),
            right: Dimension::Length(10.0),
            bottom: Dimension::Length(10.0),
            left: Dimension::Length(10.0),
        },
        box_sizing: BoxSizing::BorderBox,
        ..Default::default()
    };
    let (mut dom, img) = make_dom_with_image(style, 200, 100);
    let font_db = FontDatabase::new();

    let lb = layout_block(&mut dom, img, 800.0, Point::ZERO, &font_db);
    // content = 220 - 10 - 10 = 200
    assert!((lb.content.size.width - 200.0).abs() < f32::EPSILON);
    // content height = 120 - 10 - 10 = 100
    assert!((lb.content.size.height - 100.0).abs() < f32::EPSILON);
}

#[test]
fn no_image_data_normal_layout() {
    // Element without ImageData -> normal block layout.
    let style = ComputedStyle {
        display: Display::Block,
        width: Dimension::Length(400.0),
        height: Dimension::Length(200.0),
        ..Default::default()
    };
    let (mut dom, div) = make_dom_with_block_div(style);
    let font_db = FontDatabase::new();

    let lb = layout_block(&mut dom, div, 800.0, Point::ZERO, &font_db);
    assert!((lb.content.size.width - 400.0).abs() < f32::EPSILON);
    assert!((lb.content.size.height - 200.0).abs() < f32::EPSILON);
}

// --- M3-5: Percentage heights ---

#[test]
fn percentage_height_with_definite_parent() {
    // Parent height=200, child height=50% -> 100.
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(parent, child);
    dom.world_mut().insert_one(
        parent,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(200.0),
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        child,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Percentage(50.0),
            ..Default::default()
        },
    );
    let font_db = FontDatabase::new();
    layout_block(&mut dom, parent, 800.0, Point::ZERO, &font_db);

    let child_lb = dom
        .world()
        .get::<&LayoutBox>(child)
        .map(|lb| (*lb).clone())
        .expect("child LayoutBox");
    assert!(
        (child_lb.content.size.height - 100.0).abs() < f32::EPSILON,
        "expected height=100 (50% of 200), got {}",
        child_lb.content.size.height
    );
}

#[test]
fn percentage_height_without_definite_parent() {
    // Parent height=auto, child height=50% -> falls back to auto (content height).
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(parent, child);
    dom.world_mut().insert_one(
        parent,
        ComputedStyle {
            display: Display::Block,
            // height: Auto (default)
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        child,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Percentage(50.0),
            // No content -> height = 0.
            ..Default::default()
        },
    );
    let font_db = FontDatabase::new();
    layout_block(&mut dom, parent, 800.0, Point::ZERO, &font_db);

    let child_lb = dom
        .world()
        .get::<&LayoutBox>(child)
        .map(|lb| (*lb).clone())
        .expect("child LayoutBox");
    // Auto parent -> percentage height unresolvable -> auto -> content height (0).
    assert!(
        child_lb.content.size.height.abs() < f32::EPSILON,
        "expected height=0 (auto fallback), got {}",
        child_lb.content.size.height
    );
}

#[test]
fn percentage_height_nested_blocks() {
    // Grandparent height=400, parent height=50% (=200), child height=50% (=100).
    let mut dom = EcsDom::new();
    let gp = dom.create_element_ownerless_fixture("div", Attributes::default());
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(gp, parent);
    dom.append_child(parent, child);
    dom.world_mut().insert_one(
        gp,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(400.0),
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        parent,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Percentage(50.0),
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        child,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Percentage(50.0),
            ..Default::default()
        },
    );
    let font_db = FontDatabase::new();
    layout_block(&mut dom, gp, 800.0, Point::ZERO, &font_db);

    let parent_lb = dom
        .world()
        .get::<&LayoutBox>(parent)
        .map(|lb| (*lb).clone())
        .expect("parent LayoutBox");
    let child_lb = dom
        .world()
        .get::<&LayoutBox>(child)
        .map(|lb| (*lb).clone())
        .expect("child LayoutBox");
    assert!(
        (parent_lb.content.size.height - 200.0).abs() < f32::EPSILON,
        "parent height = 50% of 400 = 200, got {}",
        parent_lb.content.size.height
    );
    assert!(
        (child_lb.content.size.height - 100.0).abs() < f32::EPSILON,
        "child height = 50% of 200 = 100, got {}",
        child_lb.content.size.height
    );
}

// --- M3-6: min-height / max-height ---

#[test]
fn min_height_constrains_auto() {
    // Block with no children -> auto height = 0, min-height: 200px -> height = 200.
    let style = ComputedStyle {
        display: Display::Block,
        min_height: Dimension::Length(200.0),
        ..Default::default()
    };
    let (mut dom, div) = make_dom_with_block_div(style);
    let font_db = FontDatabase::new();
    let lb = layout_block(&mut dom, div, 800.0, Point::ZERO, &font_db);
    assert!(
        (lb.content.size.height - 200.0).abs() < 1.0,
        "min-height should force height to 200, got {}",
        lb.content.size.height
    );
}

#[test]
fn max_height_constrains_explicit() {
    // height: 400px, max-height: 300px -> height = 300.
    let style = ComputedStyle {
        display: Display::Block,
        height: Dimension::Length(400.0),
        max_height: Dimension::Length(300.0),
        ..Default::default()
    };
    let (mut dom, div) = make_dom_with_block_div(style);
    let font_db = FontDatabase::new();
    let lb = layout_block(&mut dom, div, 800.0, Point::ZERO, &font_db);
    assert!(
        (lb.content.size.height - 300.0).abs() < 1.0,
        "max-height should limit height to 300, got {}",
        lb.content.size.height
    );
}

// --- M3-6: Display::ListItem is block-level ---

#[test]
fn list_item_is_block_level() {
    assert!(is_block_level(Display::ListItem));
}

// --- M3.5-4: RTL direction margin auto centering ---

#[test]
fn rtl_margin_auto_centering_centers() {
    // Both margins auto in RTL should center the element (same as LTR).
    let style = ComputedStyle {
        display: Display::Block,
        width: Dimension::Length(400.0),
        margin_left: Dimension::Auto,
        margin_right: Dimension::Auto,
        direction: Direction::Rtl,
        ..Default::default()
    };
    let (mut dom, div) = make_dom_with_block_div(style);
    let font_db = FontDatabase::new();
    let lb = layout_block(&mut dom, div, 800.0, Point::ZERO, &font_db);
    assert!((lb.content.size.width - 400.0).abs() < f32::EPSILON);
    assert!((lb.margin.left - 200.0).abs() < f32::EPSILON);
    assert!((lb.margin.right - 200.0).abs() < f32::EPSILON);
}

#[test]
fn rtl_overconstrained_both_auto_negative() {
    // Both margins auto, overconstrained (box wider than container).
    // Containing block RTL: margin-right = 0, margin-left absorbs negative overflow.
    let style = ComputedStyle {
        display: Display::Block,
        width: Dimension::Length(900.0),
        margin_left: Dimension::Auto,
        margin_right: Dimension::Auto,
        ..Default::default()
    };
    let (mut dom, div) = make_dom_with_block_div(style);
    let lb = layout_in_rtl_block(&mut dom, div);
    assert!((lb.margin.right - 0.0).abs() < f32::EPSILON);
    assert!((lb.margin.left - (-100.0)).abs() < f32::EPSILON);
}

#[test]
fn rtl_overconstrained_no_auto() {
    // No auto margins, overconstrained. Containing block RTL: margin-left is recalculated.
    let style = ComputedStyle {
        display: Display::Block,
        width: Dimension::Length(600.0),
        margin_left: Dimension::Length(50.0),
        margin_right: Dimension::Length(50.0),
        ..Default::default()
    };
    let (mut dom, div) = make_dom_with_block_div(style);
    let lb = layout_in_rtl_block(&mut dom, div);
    // RTL: margin-right is preserved (50), margin-left is recalculated.
    // margin-left = 800 - 600 - 50 = 150.
    assert!((lb.margin.right - 50.0).abs() < f32::EPSILON);
    assert!((lb.margin.left - 150.0).abs() < f32::EPSILON);
}

#[test]
fn ltr_overconstrained_no_auto() {
    // Verify LTR behavior: margin-right is recalculated when overconstrained.
    let style = ComputedStyle {
        display: Display::Block,
        width: Dimension::Length(600.0),
        margin_left: Dimension::Length(50.0),
        margin_right: Dimension::Length(50.0),
        direction: Direction::Ltr,
        ..Default::default()
    };
    let (mut dom, div) = make_dom_with_block_div(style);
    let font_db = FontDatabase::new();
    let lb = layout_block(&mut dom, div, 800.0, Point::ZERO, &font_db);
    // LTR: margin-left is preserved (50), margin-right is recalculated.
    // margin-right = 800 - 600 - 50 = 150.
    assert!((lb.margin.left - 50.0).abs() < f32::EPSILON);
    assert!((lb.margin.right - 150.0).abs() < f32::EPSILON);
}

#[test]
fn replaced_assignment_resolves_only_unestablished_axes() {
    let (mut dom, image) = make_dom_with_image(block_style(), 60, 30);
    let fonts = FontDatabase::new();
    for (width, height, expected, solves) in [
        (None, None, (60.0, 30.0), 1),
        (Some(100.0), None, (100.0, 50.0), 1),
        (None, Some(70.0), (140.0, 70.0), 1),
        (Some(100.0), Some(70.0), (100.0, 70.0), 0),
    ] {
        let mut input = base_input(&fonts);
        input.assigned.content = elidex_plugin::Size { width, height };
        replaced::SOLVE_COUNT.set(0);
        let lb = crate::layout_block_only(&mut dom, image, &input).layout_box;
        assert_eq!((lb.content.size.width, lb.content.size.height), expected);
        assert_eq!(replaced::SOLVE_COUNT.get(), solves);
    }
}

/// Content-box size of a 60x30 image.
fn image_size(set: impl FnOnce(&mut ComputedStyle)) -> (f32, f32) {
    let mut style = block_style();
    set(&mut style);
    let (mut dom, image) = make_dom_with_image(style, 60, 30);
    let fonts = FontDatabase::new();
    let size = layout_block(&mut dom, image, 800.0, Point::ZERO, &fonts)
        .content
        .size;
    (size.width, size.height)
}

#[test]
fn a_limited_image_keeps_its_ratio() {
    // min-width, max-width, min-height, max-height; every row of the table in CSS 2 §10.4.
    for (limits, expected) in [
        ([None, None, None, None], (60.0, 30.0)),
        ([None, Some(30.0), None, None], (30.0, 15.0)),
        ([Some(90.0), None, None, None], (90.0, 45.0)),
        ([None, None, None, Some(15.0)], (30.0, 15.0)),
        ([None, None, Some(50.0), None], (100.0, 50.0)),
        ([None, Some(30.0), None, Some(20.0)], (30.0, 15.0)),
        ([None, Some(50.0), None, Some(15.0)], (30.0, 15.0)),
        ([Some(90.0), None, Some(60.0), None], (120.0, 60.0)),
        ([Some(90.0), None, Some(40.0), None], (90.0, 45.0)),
        ([Some(90.0), None, None, Some(20.0)], (90.0, 20.0)),
        ([None, Some(30.0), Some(40.0), None], (30.0, 40.0)),
        // The other axis follows only as far as its own limits let it.
        ([None, Some(30.0), Some(20.0), None], (30.0, 20.0)),
        ([Some(90.0), None, None, Some(40.0)], (90.0, 40.0)),
        // A minimum wins over a maximum.
        ([Some(90.0), Some(30.0), None, None], (90.0, 45.0)),
    ] {
        let size = image_size(|style| {
            for (property, limit) in [
                &mut style.min_width,
                &mut style.max_width,
                &mut style.min_height,
                &mut style.max_height,
            ]
            .into_iter()
            .zip(limits)
            {
                if let Some(limit) = limit {
                    *property = Dimension::Length(limit);
                }
            }
        });
        assert_eq!(size, expected, "{limits:?}");
    }
}

#[test]
fn a_limit_on_the_set_axis_changes_the_other_axis() {
    let size = image_size(|style| {
        style.height = Dimension::Length(60.0);
        style.max_height = Dimension::Length(20.0);
    });
    assert_eq!(size, (40.0, 20.0));
    let size = image_size(|style| {
        style.width = Dimension::Length(120.0);
        style.max_width = Dimension::Percentage(10.0);
    });
    assert_eq!(size, (80.0, 40.0));
    // The limit on the axis that follows does not change the one that is set.
    let size = image_size(|style| {
        style.width = Dimension::Length(120.0);
        style.max_height = Dimension::Length(20.0);
    });
    assert_eq!(size, (120.0, 20.0));
}

#[test]
fn border_box_limits_of_an_image_include_its_edges() {
    let edges = |horizontal, vertical| EdgeSizes {
        top: Dimension::Length(vertical),
        right: Dimension::Length(horizontal),
        bottom: Dimension::Length(vertical),
        left: Dimension::Length(horizontal),
    };
    for (min, max, expected) in [
        (None, Some(30.0), (20.0, 10.0)),
        (Some(90.0), None, (80.0, 40.0)),
        (Some(90.0), Some(30.0), (80.0, 40.0)),
        (None, Some(6.0), (0.0, 0.0)),
    ] {
        let size = image_size(|style| {
            style.box_sizing = BoxSizing::BorderBox;
            style.padding = edges(5.0, 0.0);
            if let Some(min) = min {
                style.min_width = Dimension::Length(min);
            }
            if let Some(max) = max {
                style.max_width = Dimension::Length(max);
            }
        });
        assert_eq!(size, expected, "{min:?} {max:?}");
    }
    let size = image_size(|style| {
        style.box_sizing = BoxSizing::BorderBox;
        style.padding = edges(0.0, 5.0);
        style.height = Dimension::Length(40.0);
        style.max_height = Dimension::Length(30.0);
    });
    assert_eq!(size, (40.0, 20.0));
}

#[test]
fn a_default_size_is_not_a_ratio() {
    let mut style = block_style();
    style.width = Dimension::Length(600.0);
    let (mut dom, entity) = make_dom_with_image(style, 60, 30);
    dom.world_mut()
        .remove_one::<ImageData>(entity)
        .expect("an image");
    // 300x150 by default.
    let frame = elidex_ecs::IframeData::default();
    dom.world_mut().insert_one(entity, frame).expect("a frame");
    let fonts = FontDatabase::new();
    let size = layout_block(&mut dom, entity, 800.0, Point::ZERO, &fonts)
        .content
        .size;
    assert_eq!((size.width, size.height), (600.0, 150.0));
}

#[test]
fn a_percentage_limit_of_a_definite_zero_is_zero() {
    for (width, height) in [(Some(0.0), None), (None, Some(0.0))] {
        let mut style = block_style();
        style.max_width = Dimension::Percentage(100.0);
        style.max_height = Dimension::Percentage(100.0);
        let (mut dom, image) = make_dom_with_image(style, 60, 30);
        let fonts = FontDatabase::new();
        let mut input = base_input(&fonts);
        input.containing = elidex_plugin::CssSize {
            width: width.unwrap_or(800.0),
            height,
        };
        input.basis = crate::PercentageBasis::horizontal(input.containing);
        let size = crate::layout_block_only(&mut dom, image, &input)
            .layout_box
            .content
            .size;
        assert_eq!(
            (size.width, size.height),
            (0.0, 0.0),
            "{width:?} {height:?}"
        );
    }
    // An indefinite height is no limit.
    let size = image_size(|style| style.max_height = Dimension::Percentage(10.0));
    assert_eq!(size, (60.0, 30.0));
}

#[test]
fn huge_sizes_of_an_image_stay_finite() {
    let (width, height) = image_size(|style| style.min_width = Dimension::Length(1e38));
    assert!((width / 1e38 - 1.0).abs() < 1e-5 && (height / 5e37 - 1.0).abs() < 1e-5);
    let sets: [fn(&mut ComputedStyle); 3] = [
        |style| style.min_height = Dimension::Length(3e38),
        |style| style.width = Dimension::Percentage(1e36),
        |style| {
            style.box_sizing = BoxSizing::BorderBox;
            style.width = Dimension::Percentage(1e36);
        },
    ];
    for set in sets {
        let (width, height) = image_size(set);
        assert!(width.is_finite() && height.is_finite(), "{width} {height}");
    }
}

#[test]
fn percentage_limits_of_an_inline_image_use_the_container() {
    // The container is 300x100, its own containing block 800 wide. With a block beside it,
    // the image is in an anonymous block.
    for (mode, sibling) in [
        (elidex_plugin::WritingMode::VerticalRl, false),
        (elidex_plugin::WritingMode::VerticalRl, true),
        (elidex_plugin::WritingMode::HorizontalTb, false),
        (elidex_plugin::WritingMode::HorizontalTb, true),
    ] {
        let image_style = ComputedStyle {
            display: Display::InlineBlock,
            writing_mode: mode,
            width: Dimension::Length(60.0),
            max_height: Dimension::Percentage(10.0),
            max_width: Dimension::Percentage(10.0),
            ..Default::default()
        };
        let (mut dom, image) = make_dom_with_image(image_style, 60, 30);
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut style = block_style();
        style.writing_mode = mode;
        style.width = Dimension::Length(300.0);
        style.height = Dimension::Length(100.0);
        dom.world_mut().insert_one(parent, style).expect("a parent");
        dom.append_child(parent, image);
        if sibling {
            let block = dom.create_element_ownerless_fixture("div", Attributes::default());
            let mut style = block_style();
            style.writing_mode = mode;
            dom.world_mut().insert_one(block, style).expect("a block");
            dom.append_child(parent, block);
        }
        let fonts = FontDatabase::new();
        layout_block(&mut dom, parent, 800.0, Point::ZERO, &fonts);
        let size = dom
            .world()
            .get::<&LayoutBox>(image)
            .expect("a box")
            .content
            .size;
        assert_eq!(
            (size.width, size.height),
            (30.0, 10.0),
            "{mode:?} {sibling}"
        );
    }
}

fn mixed_length(percent: f32, px: f32) -> Dimension {
    use elidex_plugin::{
        css_resolve::resolve_non_negative_dimension, CalcExpr, CssValue, LengthUnit,
    };
    resolve_non_negative_dimension(
        &CssValue::Calc(Box::new(CalcExpr::Add(
            Box::new(CalcExpr::Percentage(percent)),
            Box::new(CalcExpr::Length(px, LengthUnit::Px)),
        ))),
        &elidex_plugin::ResolveContext::default(),
    )
}

#[test]
fn mixed_max_height_needs_a_basis_even_when_the_pixel_term_is_known() {
    let fonts = FontDatabase::new();
    for (height, expected) in [(None, 30.), (Some(0.), 2.), (Some(100.), 12.)] {
        let (mut dom, parent) = make_dom_with_block_div(ComputedStyle {
            max_height: mixed_length(10., 2.),
            ..block_style()
        });
        make_block_child(&mut dom, parent, 30.);
        let mut input = base_input(&fonts);
        input.basis.size.height = height;
        let lb = crate::layout_block_only(&mut dom, parent, &input).layout_box;
        assert_eq!(lb.content.size.height, expected, "{height:?}");
    }
}

#[test]
fn mixed_image_height_transfers_through_the_natural_ratio() {
    use elidex_plugin::Position;
    let fonts = FontDatabase::new();
    for position in [Position::Static, Position::Absolute] {
        let (mut dom, img) = make_dom_with_image(
            ComputedStyle {
                position,
                height: mixed_length(40., 10.),
                ..block_style()
            },
            60,
            30,
        );
        let root = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(root, img));
        dom.world_mut()
            .insert_one(
                root,
                ComputedStyle {
                    position: Position::Relative,
                    height: Dimension::Length(100.),
                    ..block_style()
                },
            )
            .unwrap();
        layout_block_inner(&mut dom, root, &base_input(&fonts), crate::BLOCK_ONLY);
        let lb = dom.world().get::<&LayoutBox>(img).unwrap();
        assert_eq!(lb.content.size, elidex_plugin::Size::new(100., 50.));
    }
}

#[test]
fn percentage_max_height_of_auto_content_requires_a_definite_basis() {
    let fonts = FontDatabase::new();
    for (height, expected) in [(None, 30.), (Some(0.), 0.), (Some(40.), 20.)] {
        let (mut dom, parent) = make_dom_with_block_div(ComputedStyle {
            max_height: Dimension::Percentage(50.),
            ..block_style()
        });
        make_block_child(&mut dom, parent, 30.);
        let mut input = base_input(&fonts);
        input.basis.size.height = height;
        let lb = crate::layout_block_only(&mut dom, parent, &input).layout_box;
        assert_eq!(lb.content.size.height, expected, "{height:?}");
    }
}

#[test]
fn image_is_solved_once_before_dispatch_on_both_paths() {
    use elidex_plugin::Position;
    let fonts = FontDatabase::new();
    thread_local! {static EXPECTED:std::cell::Cell<f32>=const{std::cell::Cell::new(0.)};}
    for (position, padding) in [
        (Position::Static, 0.),
        (Position::Absolute, 0.),
        (Position::Static, 10.),
        (Position::Absolute, 10.),
    ] {
        let (mut dom, img) = make_dom_with_image(
            ComputedStyle {
                position,
                height: Dimension::Percentage(50.),
                left: Dimension::Length(0.),
                top: Dimension::Length(0.),
                ..block_style()
            },
            60,
            30,
        );
        let root = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.append_child(root, img);
        dom.world_mut().insert_one(
            root,
            ComputedStyle {
                height: Dimension::Length(100.),
                position: Position::Relative,
                padding: elidex_plugin::EdgeSizes {
                    top: Dimension::Length(f64::from(padding)),
                    bottom: Dimension::Length(f64::from(padding)),
                    ..Default::default()
                },
                ..block_style()
            },
        );
        EXPECTED.set(if position == Position::Absolute {
            100. + 2. * padding
        } else {
            100.
        });
        replaced::SOLVE_COUNT.set(0);
        layout_block_inner(
            &mut dom,
            root,
            &base_input(&fonts),
            crate::FormattingDispatch::new(
                |dom, child, input| {
                    let basis = EXPECTED.get();
                    assert_eq!(input.basis.size.height, Some(basis));
                    assert_eq!(
                        (input.assigned.content.width, input.assigned.content.height),
                        (Some(basis), Some(basis / 2.))
                    );
                    let outcome = crate::layout_block_only(dom, child, input);
                    assert_eq!(
                        outcome.layout_box.content.size,
                        elidex_plugin::Size::new(basis, basis / 2.)
                    );
                    outcome
                },
                crate::intrinsic::compute_block_intrinsic,
            ),
        );
        assert_eq!(replaced::SOLVE_COUNT.get(), 1, "{position:?}");
    }
}

#[test]
fn vertical_owner_preserves_missing_and_zero_height_for_flex_and_columns() {
    thread_local! {static SEEN: std::cell::Cell<(bool, Option<f32>)> = const { std::cell::Cell::new((false, None)) };}
    let fonts = FontDatabase::new();
    for display in [Display::Flex, Display::Block] {
        for height in [None, Some(0.)] {
            let (mut dom, parent) = make_dom_with_block_div(ComputedStyle {
                writing_mode: elidex_plugin::WritingMode::VerticalLr,
                width: Dimension::Length(90.),
                height: height.map_or(Dimension::Auto, |v| Dimension::Length(f64::from(v))),
                ..block_style()
            });
            let child = make_block_child(&mut dom, parent, 30.);
            dom.world_mut()
                .insert_one(
                    child,
                    ComputedStyle {
                        display,
                        column_count: (display == Display::Block).then_some(2),
                        ..block_style()
                    },
                )
                .unwrap();
            let mut input = base_input(&fonts);
            input.basis.size.height = None;
            SEEN.set((false, None));
            layout_block_inner(
                &mut dom,
                parent,
                &input,
                crate::FormattingDispatch::new(
                    |dom, child, input| {
                        assert_eq!(input.basis.size.width, Some(90.));
                        SEEN.set((true, input.basis.size.height));
                        crate::layout_block_only(dom, child, input)
                    },
                    crate::intrinsic::compute_block_intrinsic,
                ),
            );
            assert_eq!(SEEN.get(), (true, height), "{display:?}");
        }
    }
}

#[test]
fn a_text_input_reports_its_natural_height_beside_its_stated_height() {
    let mut dom = EcsDom::new();
    let attrs = Attributes::default();
    let state = elidex_form::FormControlState::from_element("input", &attrs).unwrap();
    let node = dom.create_element_ownerless_fixture("input", attrs);
    let style = ComputedStyle {
        display: Display::Block,
        height: Dimension::Length(100.),
        ..Default::default()
    };
    dom.world_mut().insert(node, (style, state)).unwrap();
    let fonts = FontDatabase::new();
    let mut input = base_input(&fonts);
    input.is_probe = true;
    let result = crate::layout_block_only(&mut dom, node, &input);
    assert_eq!(result.layout_box.content.size.height, 100.);
    assert_eq!(result.natural_block_size, Some(21.));
}
