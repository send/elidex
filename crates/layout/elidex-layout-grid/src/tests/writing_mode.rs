//! Writing-mode-aware grid layout tests.

use elidex_ecs::Attributes;
use elidex_layout_block::LayoutInput;
use elidex_plugin::{
    Dimension, Display, EdgeSizes, GridTrackList, Point, TrackSection, TrackSize, WritingMode,
};

use super::*;

#[test]
fn horizontal_tb_regression() {
    let mut dom = elidex_ecs::EcsDom::new();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.world_mut().insert_one(
        grid,
        ComputedStyle {
            display: Display::Grid,
            writing_mode: WritingMode::HorizontalTb,
            grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Length(200.0),
            ])),
            ..Default::default()
        },
    );
    let child = make_grid_child(&mut dom, grid, 30.0);

    let font_db = elidex_text::FontDatabase::new();
    let _lb = do_layout_grid(
        &mut dom,
        grid,
        600.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );

    let child_lb = get_layout(&dom, child);
    assert!(
        child_lb.content.size.width <= 200.0 + 0.5,
        "child width {} should be <= 200",
        child_lb.content.size.width,
    );
}

#[test]
fn vertical_rl_grid_child_layout() {
    let mut dom = elidex_ecs::EcsDom::new();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.world_mut().insert_one(
        grid,
        ComputedStyle {
            display: Display::Grid,
            writing_mode: WritingMode::VerticalRl,
            grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Length(200.0),
            ])),
            ..Default::default()
        },
    );
    let child = make_grid_child(&mut dom, grid, 30.0);

    let font_db = elidex_text::FontDatabase::new();
    let _lb = do_layout_grid(
        &mut dom,
        grid,
        600.0,
        Some(400.0),
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );

    let child_lb = get_layout(&dom, child);
    assert!(
        child_lb.content.size.width > 0.0 || child_lb.content.size.height > 0.0,
        "child should have non-zero size",
    );
}

/// In vertical-rl writing mode, percentage padding/margin should resolve
/// against the containing block's inline size (physical height), not width.
#[test]
fn vertical_rl_padding_percent_resolves_against_inline_size() {
    let mut dom = elidex_ecs::EcsDom::new();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.world_mut().insert_one(
        grid,
        ComputedStyle {
            display: Display::Grid,
            writing_mode: WritingMode::VerticalRl,
            // 10% padding on all sides
            padding: EdgeSizes {
                top: Dimension::Percentage(10.0),
                right: Dimension::Percentage(10.0),
                bottom: Dimension::Percentage(10.0),
                left: Dimension::Percentage(10.0),
            },
            grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Length(100.0),
            ])),
            ..Default::default()
        },
    );
    let _child = make_grid_child(&mut dom, grid, 30.0);

    let font_db = elidex_text::FontDatabase::new();
    // containing_width = 800, containing_height = 400
    // For vertical-rl, containing_inline_size = 400 (the physical height).
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::from_size(
            CssSize::definite(800.0, 400.0),
            elidex_plugin::WritingModeContext::new(
                elidex_plugin::WritingMode::VerticalRl,
                elidex_plugin::Direction::Ltr,
            ),
        ),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing: CssSize::definite(800.0, 400.0),
        offset: Point::ZERO,
        font_db: &font_db,
        depth: 0,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
    };
    let outcome = crate::layout_grid(&mut dom, grid, &input, BLOCK_ONLY);

    // 10% of 400 = 40 per side.
    // If the bug existed (resolving against containing_width=800), padding would be 80.
    assert!(
        approx_eq(outcome.layout_box.padding.top, 40.0),
        "padding-top should be 40 (10% of inline size 400), got {}",
        outcome.layout_box.padding.top,
    );
    assert!(
        approx_eq(outcome.layout_box.padding.left, 40.0),
        "padding-left should be 40 (10% of inline size 400), got {}",
        outcome.layout_box.padding.left,
    );
}

#[test]
fn vertical_lr_grid_child_layout() {
    // vertical-lr: same as vertical-rl but block direction is left-to-right.
    let mut dom = elidex_ecs::EcsDom::new();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.world_mut().insert_one(
        grid,
        ComputedStyle {
            display: Display::Grid,
            writing_mode: WritingMode::VerticalLr,
            grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Length(150.0),
            ])),
            ..Default::default()
        },
    );
    let child = make_grid_child(&mut dom, grid, 40.0);

    let font_db = elidex_text::FontDatabase::new();
    let _lb = do_layout_grid(
        &mut dom,
        grid,
        600.0,
        Some(400.0),
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );

    let child_lb = get_layout(&dom, child);
    assert!(
        child_lb.content.size.width > 0.0 || child_lb.content.size.height > 0.0,
        "vertical-lr grid child should have non-zero size",
    );
}

#[test]
fn vertical_rl_two_column_tracks() {
    // Two column tracks in vertical-rl: columns = inline axis = physical Y.
    // Children should be placed in separate column tracks (non-overlapping on Y axis).
    let mut dom = elidex_ecs::EcsDom::new();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.world_mut().insert_one(
        grid,
        ComputedStyle {
            display: Display::Grid,
            writing_mode: WritingMode::VerticalRl,
            grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Length(100.0),
                TrackSize::Length(150.0),
            ])),
            ..Default::default()
        },
    );
    let child1 = make_grid_child(&mut dom, grid, 20.0);
    let child2 = make_grid_child(&mut dom, grid, 30.0);

    let font_db = elidex_text::FontDatabase::new();
    let _lb = do_layout_grid(
        &mut dom,
        grid,
        800.0,
        Some(500.0),
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );

    let c1 = get_layout(&dom, child1);
    let c2 = get_layout(&dom, child2);
    // Both children should be placed and sized.
    assert!(
        c1.content.size.width > 0.0 || c1.content.size.height > 0.0,
        "child1 non-zero"
    );
    assert!(
        c2.content.size.width > 0.0 || c2.content.size.height > 0.0,
        "child2 non-zero"
    );
    // Column tracks map to physical Y in vertical-rl.
    // Children should not overlap on the Y axis.
    let c1_end_y = c1.content.bottom();
    assert!(
        c2.content.origin.y >= c1_end_y - 0.5 || c1.content.origin.y >= c2.content.bottom() - 0.5,
        "children should not overlap on Y: c1 y={} h={}, c2 y={} h={}",
        c1.content.origin.y,
        c1.content.size.height,
        c2.content.origin.y,
        c2.content.size.height,
    );
}

#[test]
fn vertical_rl_margin_pct_resolves_against_inline_size() {
    // Grid child's margin % should resolve against the grid area's inline size.
    // In vertical-rl, inline axis = physical Y.
    // CSS Grid §7.1: column tracks = inline axis, so the area's inline size = column track.
    // Use explicit column track of 500px so the area inline dimension is deterministic.
    let mut dom = elidex_ecs::EcsDom::new();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.world_mut().insert_one(
        grid,
        ComputedStyle {
            display: Display::Grid,
            writing_mode: WritingMode::VerticalRl,
            grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Length(500.0),
            ])),
            grid_template_rows: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Length(200.0),
            ])),
            ..Default::default()
        },
    );
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(grid, child);
    dom.world_mut()
        .insert_one(
            child,
            ComputedStyle {
                display: Display::Block,
                height: Dimension::Length(30.0),
                margin_top: Dimension::Percentage(10.0), // inline-start margin in VRL
                ..Default::default()
            },
        )
        .unwrap();

    let font_db = elidex_text::FontDatabase::new();
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::from_size(
            CssSize::definite(800.0, 600.0),
            elidex_plugin::WritingModeContext::new(
                elidex_plugin::WritingMode::VerticalRl,
                elidex_plugin::Direction::Ltr,
            ),
        ),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing: CssSize::definite(800.0, 600.0),
        offset: Point::ZERO,
        font_db: &font_db,
        depth: 0,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
    };
    let _outcome = crate::layout_grid(&mut dom, grid, &input, BLOCK_ONLY);

    let child_lb = get_layout(&dom, child);
    // margin-top in vertical-rl is inline-start margin.
    // Grid area inline size = column track = 500px (columns = inline axis in §7.1).
    // In vertical mode, column offsets map to physical Y, so area height = column track.
    // 10% of 500 = 50.
    assert!(
        approx_eq(child_lb.margin.top, 50.0),
        "margin-top should be 50 (10% of 500), got {}",
        child_lb.margin.top,
    );
}

#[test]
fn vertical_lr_padding_percent_resolves_against_inline_size() {
    // Same as vertical-rl padding test but for vertical-lr.
    let mut dom = elidex_ecs::EcsDom::new();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.world_mut().insert_one(
        grid,
        ComputedStyle {
            display: Display::Grid,
            writing_mode: WritingMode::VerticalLr,
            padding: EdgeSizes {
                top: Dimension::Percentage(5.0),
                right: Dimension::ZERO,
                bottom: Dimension::ZERO,
                left: Dimension::ZERO,
            },
            grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Length(100.0),
            ])),
            ..Default::default()
        },
    );
    let _child = make_grid_child(&mut dom, grid, 30.0);

    let font_db = elidex_text::FontDatabase::new();
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::from_size(
            CssSize::definite(800.0, 600.0),
            elidex_plugin::WritingModeContext::new(
                elidex_plugin::WritingMode::VerticalRl,
                elidex_plugin::Direction::Ltr,
            ),
        ),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing: CssSize::definite(800.0, 600.0),
        offset: Point::ZERO,
        font_db: &font_db,
        depth: 0,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
    };
    let outcome = crate::layout_grid(&mut dom, grid, &input, BLOCK_ONLY);

    // 5% of 600 = 30.
    assert!(
        approx_eq(outcome.layout_box.padding.top, 30.0),
        "padding-top should be 30 (5% of inline size 600), got {}",
        outcome.layout_box.padding.top,
    );
}

#[test]
fn vertical_grid_distinguishes_area_from_used_height_on_both_passes() {
    thread_local! {
        static SEEN: std::cell::Cell<(bool,bool)> = const {std::cell::Cell::new((false,false))};
    }
    let mut dom = EcsDom::new();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut()
        .insert_one(
            grid,
            ComputedStyle {
                display: Display::Grid,
                writing_mode: WritingMode::VerticalRl,
                grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                    TrackSize::Length(200.),
                ])),
                ..Default::default()
            },
        )
        .unwrap();
    let child = make_grid_child(&mut dom, grid, 80.);
    dom.world()
        .get::<&mut ComputedStyle>(child)
        .unwrap()
        .padding
        .top = Dimension::Percentage(10.);
    SEEN.set((false, false));
    do_layout_grid(
        &mut dom,
        grid,
        600.,
        Some(400.),
        Point::ZERO,
        &FontDatabase::new(),
        0,
        FormattingDispatch::new(
            |dom, entity, input| {
                let outcome = layout_block_only(dom, entity, input);
                if matches!(
                    input.item_context,
                    elidex_layout_block::ItemContext::GridArea(_)
                ) || !input.probe.is_probe()
                {
                    assert_eq!(input.basis.inline(), Some(200.));
                    assert_eq!(input.basis.flow.writing_mode, WritingMode::VerticalRl);
                    assert_eq!(outcome.layout_box.padding.top, 20.);
                    assert_eq!(outcome.layout_box.content.size.height, 80.);
                    let (probe, final_pass) = SEEN.get();
                    SEEN.set((
                        probe || input.probe.is_probe(),
                        final_pass || !input.probe.is_probe(),
                    ));
                }
                outcome
            },
            elidex_layout_block::intrinsic::compute_block_intrinsic,
        ),
    );
    assert_eq!(SEEN.get(), (true, true));
}

/// A grid at the depth limit has no tracks; its block size obeys its limits.
#[test]
fn limits_apply_at_the_depth_limit() {
    use Dimension::{Auto, Length};
    use WritingMode::{HorizontalTb, VerticalRl};
    for (writing_mode, preferred, min, max, want) in [
        (HorizontalTb, Auto, Length(80.0), Auto, 80.0),
        (HorizontalTb, Length(90.0), Auto, Length(50.0), 50.0),
        (VerticalRl, Auto, Length(80.0), Auto, 80.0),
        (VerticalRl, Length(90.0), Auto, Length(50.0), 50.0),
    ] {
        let mut dom = elidex_ecs::EcsDom::new();
        let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut style = ComputedStyle {
            display: Display::Grid,
            writing_mode,
            ..Default::default()
        };
        let horizontal = writing_mode == HorizontalTb;
        if horizontal {
            (style.height, style.min_height, style.max_height) = (preferred, min, max);
        } else {
            (style.width, style.min_width, style.max_width) = (preferred, min, max);
        }
        let _ = dom.world_mut().insert_one(grid, style);
        make_grid_child(&mut dom, grid, 30.0);
        let size = do_layout_grid(
            &mut dom,
            grid,
            600.0,
            None,
            Point::ZERO,
            &elidex_text::FontDatabase::new(),
            elidex_layout_block::MAX_LAYOUT_DEPTH,
            BLOCK_ONLY,
        )
        .content
        .size;
        let block_size = if horizontal { size.height } else { size.width };
        assert_eq!(block_size, want, "{writing_mode:?}");
    }
}

fn aligned_origin(
    mode: WritingMode,
    direction: elidex_plugin::Direction,
    child: ComputedStyle,
    force: bool,
) -> Point {
    use crate::position::FORCE_MEASURE;
    let mut dom = EcsDom::new();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    let track = GridTrackList::Explicit(TrackSection::from_tracks(vec![TrackSize::Length(100.)]));
    dom.world_mut()
        .insert_one(
            grid,
            ComputedStyle {
                display: Display::Grid,
                writing_mode: mode,
                direction,
                grid_template_columns: track.clone(),
                grid_template_rows: track,
                width: Dimension::Length(100.),
                height: Dimension::Length(100.),
                ..Default::default()
            },
        )
        .unwrap();
    let item = make_grid_child(&mut dom, grid, 40.);
    dom.world_mut().insert_one(item, child).unwrap();
    FORCE_MEASURE.set(force);
    do_layout_grid(
        &mut dom,
        grid,
        100.,
        Some(100.),
        Point::ZERO,
        &FontDatabase::new(),
        0,
        BLOCK_ONLY,
    );
    FORCE_MEASURE.set(false);
    get_layout(&dom, item).content.origin
}

#[test]
fn item_alignment_orthogonal_self_edges_and_baseline_fallback() {
    use elidex_plugin::{
        AlignSelf,
        Direction::{Ltr, Rtl},
        JustifySelf,
    };
    use WritingMode::{HorizontalTb, VerticalRl};
    for (parent, child, direction, x, y) in [
        (HorizontalTb, VerticalRl, Ltr, 60., 0.),
        (HorizontalTb, VerticalRl, Rtl, 60., 60.),
        (VerticalRl, HorizontalTb, Ltr, 0., 0.),
        (VerticalRl, HorizontalTb, Rtl, 60., 0.),
    ] {
        for (align_self, justify_self, expected) in [
            (
                AlignSelf::SelfStart,
                JustifySelf::SelfStart,
                Point::new(x, y),
            ),
            (AlignSelf::Baseline, JustifySelf::Baseline, Point::new(x, y)),
            (
                AlignSelf::SelfEnd,
                JustifySelf::SelfEnd,
                Point::new(60. - x, 60. - y),
            ),
            (
                AlignSelf::LastBaseline,
                JustifySelf::LastBaseline,
                Point::new(60. - x, 60. - y),
            ),
        ] {
            let style = ComputedStyle {
                display: Display::Block,
                writing_mode: child,
                direction,
                width: Dimension::Length(40.),
                height: Dimension::Length(40.),
                align_self,
                justify_self,
                ..Default::default()
            };
            assert_eq!(
                aligned_origin(parent, Ltr, style, false),
                expected,
                "{parent:?} {direction:?} {align_self:?}"
            );
        }
    }
}

#[test]
fn item_alignment_fast_and_measured_paths_agree() {
    use elidex_plugin::{AlignSelf, AlignmentSafety, JustifySelf};
    for keyword in [
        "auto",
        "normal",
        "stretch",
        "start",
        "end",
        "flow-start",
        "flow-end",
        "flex-start",
        "flex-end",
        "center",
        "self-start",
        "self-end",
        "baseline",
        "last baseline",
    ] {
        for size in [40., 100., 120.] {
            let style = ComputedStyle {
                display: Display::Block,
                width: Dimension::Length(size),
                height: Dimension::Length(size),
                align_self: AlignSelf::from_keyword(keyword).unwrap(),
                justify_self: JustifySelf::from_keyword(keyword).unwrap(),
                ..Default::default()
            };
            let origin = |s, force| {
                aligned_origin(
                    WritingMode::HorizontalTb,
                    elidex_plugin::Direction::Ltr,
                    s,
                    force,
                )
            };
            for (mode, direction) in [
                (WritingMode::VerticalRl, elidex_plugin::Direction::Ltr),
                (WritingMode::HorizontalTb, elidex_plugin::Direction::Rtl),
            ] {
                assert_eq!(
                    aligned_origin(mode, direction, style.clone(), false),
                    aligned_origin(mode, direction, style.clone(), true),
                    "{keyword} {size} {mode:?} {direction:?}"
                );
            }
            let actual = origin(style.clone(), false);
            assert_eq!(actual, origin(style.clone(), true), "{keyword} {size}");
            if size == 100. {
                continue;
            }
            if matches!(
                keyword,
                "flow-end" | "flex-end" | "self-end" | "last baseline"
            ) {
                let delta = if size == 40. {
                    60.
                } else if keyword == "last baseline" {
                    0.
                } else {
                    -20.
                };
                assert_eq!(actual, Point::new(delta, delta));
            }
            if keyword == "flow-end" {
                for safety in [AlignmentSafety::Safe, AlignmentSafety::Unsafe] {
                    let mut s = style.clone();
                    s.margin_top = Dimension::Auto;
                    s.margin_left = Dimension::Auto;
                    s.align_self_safety = Some(safety);
                    s.justify_self_safety = Some(safety);
                    let delta = if size == 40. {
                        60.
                    } else if safety == AlignmentSafety::Safe {
                        0.
                    } else {
                        -20.
                    };
                    assert_eq!(origin(s, false), Point::new(delta, delta));
                }
            }
        }
    }
}

#[test]
fn item_alignment_subgrid_axes_ignore_last_baseline_and_auto_margins_take_space_first() {
    use elidex_plugin::{AlignSelf, JustifySelf};
    let origin = |style| {
        aligned_origin(
            WritingMode::HorizontalTb,
            elidex_plugin::Direction::Ltr,
            style,
            false,
        )
    };
    let child = ComputedStyle {
        display: Display::Grid,
        width: Dimension::Length(40.),
        height: Dimension::Length(40.),
        align_self: AlignSelf::LastBaseline,
        justify_self: JustifySelf::LastBaseline,
        ..Default::default()
    };
    let subgrid = GridTrackList::Subgrid { line_names: vec![] };
    assert_eq!(
        origin(ComputedStyle {
            grid_template_columns: subgrid.clone(),
            ..child.clone()
        }),
        Point::new(0., 60.)
    );
    assert_eq!(
        origin(ComputedStyle {
            grid_template_rows: subgrid,
            ..child.clone()
        }),
        Point::new(60., 0.)
    );
    assert_eq!(
        origin(ComputedStyle {
            margin_right: Dimension::Auto,
            margin_bottom: Dimension::Auto,
            ..child
        }),
        Point::ZERO
    );
}
