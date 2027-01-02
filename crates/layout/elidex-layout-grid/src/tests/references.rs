//! Percentage references across intrinsic sizing, row measurement and placement.
use super::*;
use elidex_ecs::Entity;
use elidex_layout_block::{
    get_style, intrinsic::compute_block_intrinsic, LayoutEnv, LayoutOutcome,
};

fn dispatch(dom: &mut EcsDom, item: Entity, input: &LayoutInput<'_>) -> LayoutOutcome {
    let before = get_style(dom, item);
    let out = layout_block_only(dom, item, input);
    assert_eq!(get_style(dom, item), before);
    out
}

fn grid(cols: Vec<TrackSize>) -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut()
        .insert_one(
            root,
            ComputedStyle {
                display: Display::Grid,
                width: Dimension::Length(200.),
                justify_content: elidex_plugin::JustifyContent::FlexStart,
                align_content: elidex_plugin::AlignContent::FlexStart,
                grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(cols)),
                ..Default::default()
            },
        )
        .unwrap();
    (dom, root)
}

fn run(dom: &mut EcsDom, root: Entity) -> LayoutBox {
    do_layout_grid(
        dom,
        root,
        300.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        FormattingDispatch::new(dispatch, compute_block_intrinsic),
    )
}

fn edit(dom: &mut EcsDom, item: Entity, update: impl FnOnce(&mut ComputedStyle)) {
    update(&mut dom.world().get::<&mut ComputedStyle>(item).unwrap());
}

#[test]
fn row_uses_the_resolved_column_span_including_its_gap() {
    let (mut dom, root) = grid(vec![TrackSize::Length(40.), TrackSize::Length(50.)]);
    edit(&mut dom, root, |style| {
        style.column_gap = elidex_plugin::Gap::Value(Dimension::Length(10.));
    });
    let item = make_grid_child(&mut dom, root, 20.);
    edit(&mut dom, item, |style| {
        style.grid_column_start = GridLine::Line(1);
        style.grid_column_end = GridLine::Line(3);
        style.padding.top = Dimension::Percentage(10.);
    });
    assert_eq!(run(&mut dom, root).content.size.height, 30.);
    let lb = get_layout(&dom, item);
    assert_eq!((lb.content.size.width, lb.padding.top), (100., 10.));
}

#[test]
fn vertical_grid_fits_mixed_height_to_its_column_before_subtracting_edges() {
    use elidex_plugin::{
        css_resolve::resolve_non_negative_dimension, CalcExpr, CssValue, LengthUnit, WritingMode,
    };
    let (mut dom, root) = grid(vec![TrackSize::Length(200.)]);
    edit(&mut dom, root, |s| {
        s.writing_mode = WritingMode::VerticalLr;
        s.height = Dimension::Length(200.);
    });
    let item = make_grid_child(&mut dom, root, 10.);
    edit(&mut dom, item, |s| {
        s.height = resolve_non_negative_dimension(
            &CssValue::Calc(Box::new(CalcExpr::Add(
                Box::new(CalcExpr::Percentage(10.)),
                Box::new(CalcExpr::Length(2., LengthUnit::Px)),
            ))),
            &elidex_plugin::ResolveContext::default(),
        );
        s.padding.top = Dimension::Length(4.);
        s.box_sizing = elidex_plugin::BoxSizing::BorderBox;
    });
    run(&mut dom, root);
    assert_eq!(get_layout(&dom, item).content.size.height, 18.);
}

#[test]
fn cyclic_row_gap_is_zero_for_sizing_and_resolved_at_placement() {
    let (mut dom, root) = grid(vec![TrackSize::Length(100.)]);
    edit(&mut dom, root, |style| {
        style.grid_template_rows =
            GridTrackList::Explicit(TrackSection::from_tracks(vec![TrackSize::Length(50.); 2]));
        style.row_gap = elidex_plugin::Gap::Value(Dimension::Percentage(10.));
    });
    make_grid_child(&mut dom, root, 50.);
    let item = make_grid_child(&mut dom, root, 50.);
    let height = run(&mut dom, root).content.size.height;
    let second_y = get_layout(&dom, item).content.origin.y;
    assert_eq!((height, second_y, second_y + 50.), (100., 60., 110.));
}

#[test]
fn row_contribution_preserves_border_box_height() {
    let (mut dom, root) = grid(vec![TrackSize::Length(200.)]);
    let child = make_grid_child(&mut dom, root, 40.);
    edit(&mut dom, child, |style| {
        style.padding.top = Dimension::Percentage(10.);
        style.box_sizing = elidex_plugin::BoxSizing::BorderBox;
    });
    let height = run(&mut dom, root).content.size.height;
    let item = get_layout(&dom, child);
    assert_eq!(
        (
            height,
            item.border_box().size.height,
            item.padding.top,
            item.content.size.height
        ),
        (40., 40., 20., 20.)
    );
}

#[test]
fn nested_grids_only_lay_out_for_rows_and_final_placement() {
    thread_local! {static LEAVES: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};}
    fn visit(dom: &mut EcsDom, item: Entity, input: &LayoutInput<'_>) -> LayoutOutcome {
        if get_style(dom, item).display == Display::Grid {
            layout_grid(
                dom,
                item,
                input,
                FormattingDispatch::new(visit, compute_block_intrinsic),
            )
        } else {
            LEAVES.set(LEAVES.get() + 1);
            layout_block_only(dom, item, input)
        }
    }
    let fonts = FontDatabase::new();
    for case in [
        "normal",
        "center",
        "baseline",
        "vertical",
        "vertical-normal",
        "auto-margin",
        "rtl",
    ] {
        for depth in 1..=6 {
            let vertical = case.starts_with("vertical");
            let (mut dom, root) = grid(vec![TrackSize::Length(100.)]);
            let mut parent = root;
            for _ in 0..depth {
                edit(&mut dom, parent, |s| {
                    s.display = Display::Grid;
                    s.height = Dimension::Auto;
                    s.align_items = match case {
                        "baseline" => AlignItems::Baseline,
                        "normal" | "auto-margin" | "vertical-normal" => AlignItems::Normal,
                        _ => AlignItems::Center,
                    };
                    if vertical {
                        s.writing_mode = elidex_plugin::WritingMode::VerticalRl;
                        s.width = Dimension::Auto;
                        s.height = Dimension::Length(100.);
                    }
                    if case == "rtl" {
                        s.direction = elidex_plugin::Direction::Rtl;
                    }
                });
                parent = make_grid_child(&mut dom, parent, 20.);
                edit(&mut dom, parent, |s| {
                    if case == "auto-margin" {
                        s.margin_top = Dimension::Auto;
                    }
                    if vertical {
                        s.writing_mode = elidex_plugin::WritingMode::VerticalRl;
                        s.width = Dimension::Length(20.);
                        s.height = Dimension::Auto;
                    }
                });
            }
            LEAVES.set(0);
            let style = get_style(&dom, root);
            let env = LayoutEnv {
                font_db: &fonts,
                dispatch: FormattingDispatch::new(visit, compute_block_intrinsic),
                depth: 0,
                viewport: None,
                scroll_limits: elidex_layout_block::ScrollLimits::root(
                    elidex_plugin::WritingModeContext::new(style.writing_mode, style.direction),
                    &style,
                    elidex_plugin::Rect::new(0., 0., 300., 200.),
                ),
                layout_generation: 0,
                probe: elidex_layout_block::Probe::No,
                no_probe: elidex_layout_block::NoProbe::Off,
                in_cell_question: false,
                measures_cell: false,
            };
            let basis = elidex_layout_block::PercentageBasis::horizontal(CssSize::width_only(300.));
            let input = LayoutInput {
                depth: 0,
                probe: elidex_layout_block::Probe::No,
                ..LayoutInput::probe(&env, basis, 300.)
            };
            let lb = layout_grid(&mut dom, root, &input, env.dispatch).layout_box;
            assert_eq!(LEAVES.get(), 2usize.pow(depth), "{case} depth {depth}");
            assert_eq!(
                if vertical {
                    lb.content.size.width
                } else {
                    lb.content.size.height
                },
                20.,
                "{case} depth {depth}"
            );
        }
    }
}

#[test]
fn centered_image_uses_the_same_fit_width_in_row_sizing_and_placement() {
    for fixed in [false, true] {
        let (mut dom, root) = grid(vec![TrackSize::Length(100.)]);
        if fixed {
            edit(&mut dom, root, |s| {
                s.grid_template_rows =
                    GridTrackList::Explicit(TrackSection::from_tracks(vec![TrackSize::Length(
                        50.,
                    )]));
            });
        }
        let item = make_grid_child(&mut dom, root, 20.);
        edit(&mut dom, item, |s| {
            s.height = Dimension::Auto;
            s.align_self = elidex_plugin::AlignSelf::Center;
            s.justify_self = elidex_plugin::JustifySelf::Center;
        });
        let img = make_grid_child(&mut dom, item, 20.);
        edit(&mut dom, img, |s| {
            s.height = Dimension::Auto;
            s.width = Dimension::Percentage(100.);
        });
        dom.set_image_fixture(
            img,
            Some(elidex_ecs::ImageData {
                width: 40,
                height: 20,
                pixels: vec![0; 3200].into(),
            }),
        );
        let lb = run(&mut dom, root);
        assert_eq!(lb.content.size.height, if fixed { 50. } else { 20. });
        let image = get_layout(&dom, img).content;
        assert_eq!(image.origin, Point::new(30., if fixed { 15. } else { 0. }));
        assert_eq!(image.size, elidex_plugin::Size::new(40., 20.));
    }
}

#[test]
fn sizing_passes_are_counted_at_their_call_sites() {
    // Count item visits during layout in isolation. The recursive content
    // dispatch is exercised by parallel_subgrid_asks_once_unless_the_columns_are_known.
    fn visit(dom: &mut EcsDom, item: Entity, input: &LayoutInput<'_>) -> LayoutOutcome {
        assert_ne!(input.probe, elidex_layout_block::Probe::ForMeasure);
        if get_style(dom, item).display == Display::Grid {
            layout_grid(
                dom,
                item,
                input,
                FormattingDispatch::new(visit, compute_block_intrinsic),
            )
        } else {
            layout_block_only(dom, item, input)
        }
    }
    for (kind, fanout) in [("plain", 2usize), ("center", 3), ("subgrid", 4)] {
        for depth in 1..=6 {
            let (mut dom, root) = grid(vec![TrackSize::Auto]);
            let mut node = root;
            for _ in 1..depth {
                node = make_grid_child(&mut dom, node, 20.);
                edit(&mut dom, node, |s| {
                    s.display = Display::Grid;
                    s.height = Dimension::Auto;
                    if kind == "subgrid" {
                        s.grid_template_columns = GridTrackList::Subgrid { line_names: vec![] };
                    } else if kind == "center" {
                        s.align_self = elidex_plugin::AlignSelf::Center;
                        s.height = Dimension::Percentage(50.);
                    }
                });
            }
            let leaf = make_grid_child(&mut dom, node, 20.);
            edit(&mut dom, leaf, |s| {
                s.width = Dimension::Length(30.);
                if kind == "center" {
                    s.align_self = elidex_plugin::AlignSelf::Center;
                    s.height = Dimension::Percentage(50.);
                }
            });
            CALLS.set([0; 5]);
            do_layout_grid(
                &mut dom,
                root,
                100.,
                None,
                Point::ZERO,
                &FontDatabase::new(),
                0,
                FormattingDispatch::new(visit, compute_block_intrinsic),
            );
            let grids = (fanout.pow(depth) - 1) / (fanout - 1);
            let parents = (grids - 1) / fanout;
            // In row measurement only, the parent may have no inherited sizes
            // yet. Each such grid passes this on to two row measurements.
            let expected = match kind {
                "center" => [grids, grids, grids, grids, 0],
                "subgrid" => [
                    3 * 2usize.pow(depth - 1) - 2,
                    grids + parents,
                    parents,
                    grids,
                    0,
                ],
                _ => [grids, grids, 0, grids, 0],
            };
            assert_eq!(CALLS.get(), expected, "{kind} {depth}");
        }
    }
}

#[test]
fn orthogonal_item_gets_the_row_estimate_only_when_definite() {
    use elidex_layout_block::Probe;
    type Observation = (Option<f32>, Option<f32>, u32);
    thread_local! {
        static OBSERVED: std::cell::Cell<Option<Observation>> = const {std::cell::Cell::new(None)};
    }
    fn visit(dom: &mut EcsDom, item: Entity, input: &LayoutInput<'_>) -> LayoutOutcome {
        if input.probe == Probe::ForMeasure {
            assert_eq!(input.basis.size.width, None);
            OBSERVED.set(Some((
                input.basis.size.height,
                input.containing.height,
                input.depth,
            )));
        }
        layout_block_only(dom, item, input)
    }
    for definite in [true, false] {
        let (mut dom, root) = grid(vec![TrackSize::Auto]);
        edit(&mut dom, root, |s| {
            s.align_content = elidex_plugin::AlignContent::SpaceBetween;
            if definite {
                s.height = Dimension::Length(100.);
            }
            s.grid_template_rows = GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Length(20.),
                if definite {
                    TrackSize::Length(40.)
                } else {
                    TrackSize::Percentage(50.)
                },
            ]));
        });
        let item = make_grid_child(&mut dom, root, 20.);
        edit(&mut dom, item, |s| {
            s.writing_mode = elidex_plugin::WritingMode::VerticalRl;
            s.height = Dimension::Percentage(50.);
            s.grid_row_start = GridLine::Line(1);
            s.grid_row_end = GridLine::Line(3);
        });
        OBSERVED.set(None);
        do_layout_grid(
            &mut dom,
            root,
            300.,
            Some(120.),
            Point::ZERO,
            &FontDatabase::new(),
            0,
            FormattingDispatch::new(visit, compute_block_intrinsic),
        );
        assert_eq!(
            OBSERVED.get(),
            Some((
                definite.then_some(100.),
                Some(if definite { 100. } else { 120. }),
                1
            ))
        );
    }
}

#[test]
fn orthogonal_subgrid_inherits_just_the_named_row_span() {
    fn visit(dom: &mut EcsDom, item: Entity, input: &LayoutInput<'_>) -> LayoutOutcome {
        if get_style(dom, item).display != Display::Grid {
            return layout_block_only(dom, item, input);
        }
        if input.probe == elidex_layout_block::Probe::ForMeasure {
            let inherited = input.subgrid.unwrap();
            assert_eq!(inherited.col_sizes.as_deref(), Some([40., 80.].as_slice()));
            assert_eq!(inherited.col_gap, Some(7.));
            assert_eq!(inherited.col_line_names[1], ["inside"]);
            assert_eq!(input.basis.size.height, Some(127.));
            assert!(input.assigned.subgridded.height);
        }
        layout_grid(
            dom,
            item,
            input,
            FormattingDispatch::new(visit, compute_block_intrinsic),
        )
    }
    let (mut dom, root) = grid(vec![TrackSize::Auto]);
    edit(&mut dom, root, |s| {
        let mut rows = TrackSection::from_tracks(vec![
            TrackSize::Length(20.),
            TrackSize::Length(40.),
            TrackSize::Length(80.),
        ]);
        rows.line_names = vec![vec![], vec![], vec!["inside".into()], vec![]];
        s.grid_template_rows = GridTrackList::Explicit(rows);
        s.row_gap = elidex_plugin::Gap::Value(Dimension::Length(7.));
    });
    let item = make_grid_child(&mut dom, root, 20.);
    edit(&mut dom, item, |s| {
        s.display = Display::Grid;
        s.writing_mode = elidex_plugin::WritingMode::VerticalLr;
        s.grid_template_columns = GridTrackList::Subgrid { line_names: vec![] };
        s.grid_row_start = GridLine::Line(2);
        s.grid_row_end = GridLine::Line(4);
        s.height = Dimension::Auto;
    });
    let grandchild = make_grid_child(&mut dom, item, 20.);
    edit(&mut dom, grandchild, |s| {
        s.writing_mode = elidex_plugin::WritingMode::VerticalLr;
        s.grid_column_start = GridLine::Named("inside".into());
        s.height = Dimension::Auto;
    });
    do_layout_grid(
        &mut dom,
        root,
        300.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        FormattingDispatch::new(visit, compute_block_intrinsic),
    );
    let rect = get_layout(&dom, grandchild).content;
    assert_eq!((rect.origin.y, rect.size.height), (74., 80.));
}

#[test]
fn orthogonal_wrapping_room_is_not_a_percentage_basis() {
    use elidex_layout_block::{
        intrinsic::{grid_contribution, SizingInput},
        Probe, SizeOrigin, MAX_LAYOUT_DEPTH,
    };
    use elidex_plugin::{Size, WritingModeContext};
    thread_local! {
        static ROOM: std::cell::Cell<Option<f32>> = const {std::cell::Cell::new(None)};
    }
    fn visit(dom: &mut EcsDom, item: Entity, input: &LayoutInput<'_>) -> LayoutOutcome {
        assert_eq!(input.probe, Probe::ForMeasure);
        assert_eq!(input.depth, 1);
        assert_eq!(input.basis.size.height, None);
        ROOM.set(input.available_height());
        layout_block_only(dom, item, input)
    }
    let (mut dom, root) = grid(vec![TrackSize::Auto]);
    let item = make_grid_child(&mut dom, root, 20.);
    edit(&mut dom, item, |s| {
        s.writing_mode = elidex_plugin::WritingMode::VerticalRl;
        s.height = Dimension::Percentage(50.);
    });
    let mut env = LayoutEnv {
        font_db: &FontDatabase::new(),
        dispatch: FormattingDispatch::new(visit, compute_block_intrinsic),
        depth: 0,
        viewport: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        layout_generation: 0,
        probe: Probe::No,
        no_probe: elidex_layout_block::NoProbe::Off,
        in_cell_question: false,
        measures_cell: false,
    };
    let style = get_style(&dom, item);
    for (depth, available, expected) in [
        (0, Some(120.), Some(120.)),
        (0, None, Some(80.)),
        (MAX_LAYOUT_DEPTH - 1, None, None),
    ] {
        env.depth = depth;
        ROOM.set(None);
        let mut input = SizingInput::new(Size {
            width: None,
            height: None,
        });
        input.available_block = available;
        input.available_height_if_indefinite = Some((80., SizeOrigin::Set));
        grid_contribution(
            &mut dom,
            item,
            &style,
            WritingModeContext::default(),
            input,
            &env,
        );
        assert_eq!(ROOM.get(), expected);
    }
}

fn contribution(
    dom: &mut EcsDom,
    root: Entity,
    item: Entity,
    def: TrackSize,
) -> crate::track::TrackContribution {
    let env = LayoutEnv {
        font_db: &FontDatabase::new(),
        dispatch: BLOCK_ONLY,
        depth: 0,
        viewport: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
        no_probe: elidex_layout_block::NoProbe::Off,
        in_cell_question: false,
        measures_cell: false,
    };
    let style = get_style(dom, root);
    let items = crate::helpers::collect_grid_items(dom, root, &[item], &style, &env);
    let columns = crate::columns::Columns {
        definitions: &[def],
        collapsed: &[false],
        collapsed_rows: &[false],
        gap: 0.,
        inline: Some(50.),
        rows: &[TrackSize::Auto],
        row_gap: 0.,
        block: None,
        parent: None,
        style: &style,
        flow: elidex_plugin::WritingModeContext::default(),
        col_names: &[],
        row_names: &[],
        available: None,
        set: None,
    };
    columns.contributions(dom, &items, &env).pop().unwrap()
}

#[test]
fn minimum_and_intrinsic_widths_diverge_only_for_a_shrinkable_item() {
    let (mut dom, root) = grid(vec![TrackSize::Auto]);
    let item = make_grid_child(&mut dom, root, 20.);
    let child = make_grid_child(&mut dom, item, 20.);
    edit(&mut dom, child, |s| s.width = Dimension::Length(100.));
    edit(&mut dom, root, |s| s.width = Dimension::Length(50.));
    for (zero, scroll, minimum) in [(false, false, 100.), (true, false, 0.), (false, true, 0.)] {
        edit(&mut dom, item, |s| {
            s.min_width = if zero {
                Dimension::Length(0.)
            } else {
                Dimension::Auto
            };
            if scroll {
                s.overflow_x = elidex_plugin::Overflow::Scroll;
            }
        });
        let c = contribution(&mut dom, root, item, TrackSize::Auto);
        assert_eq!(
            (c.minimum, c.min_content, c.max_content),
            (Some(minimum), 100., 100.)
        );
        run(&mut dom, root);
        assert_eq!(get_layout(&dom, item).content.size.width, minimum.max(50.));
    }
}

#[test]
fn fixed_border_box_and_negative_margins_are_counted_once() {
    let (mut dom, root) = grid(vec![TrackSize::Auto]);
    let item = make_grid_child(&mut dom, root, 20.);
    edit(&mut dom, item, |s| {
        s.box_sizing = elidex_plugin::BoxSizing::BorderBox;
        s.width = Dimension::Length(80.);
        s.padding.left = Dimension::Length(10.);
        s.margin_left = Dimension::Length(-12.);
    });
    let c = contribution(&mut dom, root, item, TrackSize::Auto);
    assert_eq!(
        (c.minimum, c.min_content, c.max_content),
        (Some(68.), 68., 68.)
    );
}

#[test]
fn transferred_minimum_uses_opposite_limits_before_converting() {
    use elidex_plugin::{
        css_resolve::resolve_non_negative_dimension, CalcExpr, CssValue, LengthUnit,
    };
    let (mut dom, root) = grid(vec![TrackSize::Auto]);
    let item = make_grid_child(&mut dom, root, 50.);
    dom.set_image_fixture(
        item,
        Some(elidex_ecs::ImageData {
            width: 40,
            height: 20,
            pixels: vec![0; 3200].into(),
        }),
    );
    let def = TrackSize::MinMax(
        Box::new(TrackBreadth::Auto),
        Box::new(TrackBreadth::Length(60.)),
    );
    for (min, max, expected) in [(0., 100., 100.), (0., 20., 40.), (70., 100., 140.)] {
        edit(&mut dom, item, |s| {
            s.min_height = Dimension::Length(min);
            s.max_height = Dimension::Length(max);
        });
        assert_eq!(
            contribution(&mut dom, root, item, def.clone()).minimum,
            Some(expected)
        );
    }
    edit(&mut dom, item, |s| {
        s.min_height = Dimension::Auto;
        s.width = resolve_non_negative_dimension(
            &CssValue::Calc(Box::new(CalcExpr::Add(
                Box::new(CalcExpr::Percentage(50.)),
                Box::new(CalcExpr::Length(20., LengthUnit::Px)),
            ))),
            &elidex_plugin::ResolveContext::default(),
        );
    });
    assert_eq!(contribution(&mut dom, root, item, def).minimum, Some(20.));
}

/// CSS Grid 2 §9, §12.1: count actual questions, including the nested
/// grid's question for its child, independently of the item walk.
#[test]
fn parallel_subgrid_asks_once_unless_the_columns_are_known() {
    use elidex_layout_block::{
        intrinsic::{grid_contribution, ContentQuestion, ContentSizes, SizingInput},
        SubgridContext,
    };
    use elidex_plugin::{Size, WritingModeContext};
    thread_local! {static QUESTIONS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};}
    fn ask(dom: &mut EcsDom, q: &ContentQuestion<'_>, env: &LayoutEnv<'_>) -> ContentSizes {
        if q.style().display == Display::Grid {
            if q.style().grid_template_rows.is_subgrid() {
                let rows = q.subgrid().unwrap();
                assert_eq!(rows.row_sizes.as_deref(), Some([40., 80.].as_slice()));
                assert_eq!(rows.row_line_names[1], ["inside"]);
                assert_eq!(rows.row_gap, Some(7.));
            }
            crate::compute_grid_intrinsic(dom, q, env).into()
        } else {
            QUESTIONS.set(QUESTIONS.get() + 1);
            compute_block_intrinsic(dom, q, env)
        }
    }
    let (mut dom, root) = grid(vec![TrackSize::Auto]);
    edit(&mut dom, root, |s| {
        s.width = Dimension::Auto;
        let mut rows = TrackSection::from_tracks(vec![
            TrackSize::Length(20.),
            TrackSize::Length(40.),
            TrackSize::Length(80.),
        ]);
        rows.line_names = vec![vec![], vec![], vec!["inside".into()], vec![]];
        s.grid_template_rows = GridTrackList::Explicit(rows);
        s.row_gap = elidex_plugin::Gap::Value(Dimension::Length(7.));
    });
    let child = make_grid_child(&mut dom, root, 20.);
    edit(&mut dom, child, |s| {
        s.display = Display::Grid;
        s.grid_template_rows = GridTrackList::Subgrid { line_names: vec![] };
        s.grid_row_start = GridLine::Line(2);
        s.grid_row_end = GridLine::Line(4);
    });
    let leaf = make_grid_child(&mut dom, child, 20.);
    edit(&mut dom, leaf, |s| {
        s.grid_row_start = GridLine::Named("inside".into());
    });
    let env = LayoutEnv {
        font_db: &FontDatabase::new(),
        dispatch: FormattingDispatch::new(dispatch, ask),
        depth: 0,
        viewport: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
        no_probe: elidex_layout_block::NoProbe::Off,
        in_cell_question: false,
        measures_cell: false,
    };
    let parent = SubgridContext {
        col_sizes: Some(vec![70.]),
        row_sizes: None,
        col_line_names: vec![vec![], vec![]],
        row_line_names: vec![],
        col_gap: None,
        row_gap: None,
    };
    for known in [false, true] {
        if known {
            edit(&mut dom, root, |s| {
                s.grid_template_columns = GridTrackList::Subgrid { line_names: vec![] };
            });
        }
        let mut input = SizingInput::new(Size {
            width: None,
            height: None,
        });
        input.subgrid = known.then_some(&parent);
        input.subgridded.width = known;
        QUESTIONS.set(0);
        let style = get_style(&dom, root);
        let (sizes, _, _) = grid_contribution(
            &mut dom,
            root,
            &style,
            WritingModeContext::default(),
            input,
            &env,
        );
        assert_eq!(QUESTIONS.get(), usize::from(!known));
        if known {
            assert_eq!((sizes.min_content, sizes.max_content), (70., 70.));
        }
    }
}
