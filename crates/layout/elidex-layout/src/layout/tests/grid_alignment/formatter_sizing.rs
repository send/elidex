//! The formatter reconciles the proposed content size before Grid aligns its box.
use super::*;
use boundaries::layout_authored;
use elidex_plugin::{ColumnSpan, FlexWrap, GridTrackList, TrackSize};
use Dimension::Length;

fn layout(dom: &mut EcsDom, root: Entity, paged: bool) {
    layout_authored(dom, root, Size::new(500., 500.), paged);
}

fn container(dom: &mut EcsDom, doc: Entity, height: f32) -> Entity {
    let track =
        |size| GridTrackList::Explicit(TrackSection::from_tracks(vec![TrackSize::Length(size)]));
    add(
        dom,
        Some(doc),
        ComputedStyle {
            display: Display::Grid,
            grid_template_columns: track(100.),
            grid_template_rows: track(height),
            ..Default::default()
        },
    )
}

#[test]
fn mixed_width_and_padding_follow_the_area_in_screen_and_paged_layout() {
    use elidex_plugin::{
        css_resolve::resolve_non_negative_dimension, CalcExpr, CssValue, LengthUnit,
    };
    let mixed = resolve_non_negative_dimension(
        &CssValue::Calc(Box::new(CalcExpr::Add(
            Box::new(CalcExpr::Percentage(10.)),
            Box::new(CalcExpr::Length(2., LengthUnit::Px)),
        ))),
        &elidex_plugin::ResolveContext::default(),
    );
    for paged in [false, true] {
        for (span, expected) in [(100., 12.), (200., 22.)] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let grid = container(&mut dom, doc, 60.);
            dom.world_mut()
                .get::<&mut ComputedStyle>(grid)
                .unwrap()
                .grid_template_columns =
                GridTrackList::Explicit(TrackSection::from_tracks(vec![TrackSize::Length(span)]));
            let mut style = ComputedStyle {
                display: Display::Block,
                width: mixed.clone(),
                height: Length(40.),
                box_sizing: elidex_plugin::BoxSizing::BorderBox,
                ..Default::default()
            };
            style.padding.top = mixed.clone();
            let child = add(&mut dom, Some(grid), style);
            layout(&mut dom, grid, paged);
            let lb = get_layout(&dom, child);
            assert_eq!(lb.content.size, Size::new(expected, 40. - expected));
            assert_eq!(lb.padding.top, expected);
            assert_eq!(
                dom.world().get::<&ComputedStyle>(child).unwrap().width,
                mixed
            );
        }
    }
}

#[test]
fn inline_image_reconciles_its_auto_axis_with_the_authored_opposite_axis() {
    for paged in [false, true] {
        for (mode, width, height) in [
            (WritingMode::HorizontalTb, Dimension::Auto, Length(60.)),
            (WritingMode::VerticalRl, Length(120.), Dimension::Auto),
        ] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let image = dom.create_element_ownerless_fixture("img", Attributes::default());
            assert!(dom.append_child(doc, image));
            dom.world_mut()
                .insert(
                    image,
                    (
                        ComputedStyle {
                            display: Display::InlineBlock,
                            writing_mode: mode,
                            width,
                            height,
                            ..Default::default()
                        },
                        elidex_ecs::ImageData {
                            width: 60,
                            height: 30,
                            pixels: std::sync::Arc::new(vec![0; 60 * 30 * 4]),
                        },
                    ),
                )
                .unwrap();
            layout(&mut dom, image, paged);
            assert_eq!(get_layout(&dom, image).content.size, Size::new(120., 60.));
        }
    }
}

#[test]
fn table_rows_determine_used_height_before_grid_distributes_auto_margins() {
    for paged in [false, true] {
        for (area, margin, inset) in [(100., Length(0.), 0.), (160., Dimension::Auto, 30.)] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let grid = container(&mut dom, doc, area);
            let table = add(
                &mut dom,
                Some(grid),
                ComputedStyle {
                    display: Display::Table,
                    height: Length(40.),
                    margin_top: margin.clone(),
                    margin_bottom: margin,
                    ..Default::default()
                },
            );
            let row = add(
                &mut dom,
                Some(table),
                ComputedStyle {
                    display: Display::TableRow,
                    ..Default::default()
                },
            );
            let cell = add(
                &mut dom,
                Some(row),
                ComputedStyle {
                    display: Display::TableCell,
                    height: Length(100.),
                    ..Default::default()
                },
            );
            layout(&mut dom, grid, paged);
            let lb = get_layout(&dom, table);
            assert_eq!(lb.content.size.height, 100.);
            assert_eq!(get_layout(&dom, cell).content.size.height, 100.);
            assert_eq!(
                (lb.content.origin.y, lb.margin.top, lb.margin.bottom),
                (inset, inset, inset)
            );
        }
    }
}

#[test]
fn flex_lines_multicol_spanners_and_grid_rows_supply_their_own_auto_height() {
    for paged in [false, true] {
        for display in [Display::Flex, Display::Block, Display::Grid] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let grid = container(&mut dom, doc, 100.);
            let item = add(
                &mut dom,
                Some(grid),
                ComputedStyle {
                    display,
                    align_self: AlignSelf::End,
                    flex_wrap: FlexWrap::Wrap,
                    column_count: (display == Display::Block).then_some(2),
                    ..Default::default()
                },
            );
            for height in [20., 35.] {
                add(
                    &mut dom,
                    Some(item),
                    ComputedStyle {
                        display: Display::Block,
                        width: Length(80.),
                        height: Length(height),
                        column_span: ColumnSpan::All,
                        ..Default::default()
                    },
                );
            }
            layout(&mut dom, grid, paged);
            let lb = get_layout(&dom, item);
            assert_eq!(
                (lb.content.origin.y, lb.content.size.height),
                (45., 55.),
                "{display:?}, paged={paged}"
            );
        }
    }
}

#[test]
fn fitted_table_includes_both_outer_spacing_edges() {
    for paged in [false, true] {
        for spacing in [0., 10.] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let grid = container(&mut dom, doc, 100.);
            let t = add(
                &mut dom,
                Some(grid),
                ComputedStyle {
                    display: Display::Table,
                    justify_self: JustifySelf::Start,
                    border_spacing_h: spacing,
                    ..Default::default()
                },
            );
            let row = add(
                &mut dom,
                Some(t),
                ComputedStyle {
                    display: Display::TableRow,
                    ..Default::default()
                },
            );
            let cell = add(
                &mut dom,
                Some(row),
                ComputedStyle {
                    display: Display::TableCell,
                    width: Length(60.),
                    ..Default::default()
                },
            );
            layout(&mut dom, grid, paged);
            let table = get_layout(&dom, t).content;
            let cell = get_layout(&dom, cell).content;
            assert_eq!(cell.origin.x - table.origin.x, spacing);
            assert_eq!(table.size.width, 60. + 2. * spacing);
            assert_eq!(cell.size.width, 60.);
        }
    }
}

#[test]
fn fixed_grid_uses_the_scroll_limits_of_its_containing_block() {
    use elidex_plugin::Overflow;
    for (transformed, overflow, expected) in [
        (false, Overflow::Visible, 20.),
        (false, Overflow::Hidden, 20.),
        (true, Overflow::Hidden, 100.),
    ] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let root = add(
            &mut dom,
            Some(doc),
            ComputedStyle {
                display: Display::Block,
                ..Default::default()
            },
        );
        let parent = add(
            &mut dom,
            Some(root),
            ComputedStyle {
                display: Display::Block,
                position: Position::Relative,
                has_transform: transformed,
                margin_left: Length(100.),
                width: Length(100.),
                height: Length(100.),
                overflow_x: overflow,
                overflow_y: overflow,
                ..Default::default()
            },
        );
        let left = if transformed { 0. } else { 40. };
        let grid = add(
            &mut dom,
            Some(parent),
            ComputedStyle {
                display: Display::Grid,
                position: Position::Fixed,
                left: Length(left),
                top: Length(0.),
                width: Length(100.),
                grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                    TrackSize::Length(100.),
                ])),
                ..Default::default()
            },
        );
        let item = add(
            &mut dom,
            Some(grid),
            ComputedStyle {
                display: Display::Block,
                width: Length(120.),
                justify_self: JustifySelf::End,
                ..Default::default()
            },
        );
        layout(&mut dom, root, false);
        assert_eq!(
            get_layout(&dom, grid).content.origin.x,
            if transformed { 100. } else { 40. }
        );
        assert_eq!(get_layout(&dom, item).content.origin.x, expected);
    }
}

#[test]
fn auto_block_margins_exclude_the_item_from_the_shared_row_baseline() {
    use elidex_plugin::AlignItems;
    for paged in [false, true] {
        for margin in [Length(0.), Dimension::Auto] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let grid = container(&mut dom, doc, 100.);
            {
                let mut style = dom.world_mut().get::<&mut ComputedStyle>(grid).unwrap();
                style.align_items = AlignItems::Baseline;
                style.grid_template_columns =
                    GridTrackList::Explicit(TrackSection::from_tracks(vec![
                        TrackSize::Length(100.);
                        2
                    ]));
            }
            let small = add(
                &mut dom,
                Some(grid),
                ComputedStyle {
                    display: Display::Block,
                    height: Length(20.),
                    margin_top: margin.clone(),
                    margin_bottom: margin.clone(),
                    ..Default::default()
                },
            );
            let large = add(
                &mut dom,
                Some(grid),
                ComputedStyle {
                    display: Display::Block,
                    height: Length(40.),
                    ..Default::default()
                },
            );
            layout(&mut dom, grid, paged);
            let small = get_layout(&dom, small);
            assert_eq!(
                small.content.origin.y,
                if margin == Dimension::Auto { 40. } else { 20. }
            );
            assert_eq!(get_layout(&dom, large).content.origin.y, 0.);
            assert_eq!(get_layout(&dom, grid).first_baseline, Some(40.));
        }
    }
}

#[test]
fn orthogonal_row_probe_uses_intrinsic_inline_space_without_a_percentage_basis() {
    for mode in [WritingMode::VerticalLr, WritingMode::VerticalRl] {
        for width in [Dimension::Auto, Dimension::Percentage(50.)] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let grid = add(
                &mut dom,
                Some(doc),
                ComputedStyle {
                    display: Display::Grid,
                    writing_mode: mode,
                    height: Length(100.),
                    align_items: elidex_plugin::AlignItems::Start,
                    ..Default::default()
                },
            );
            let item = add(
                &mut dom,
                Some(grid),
                ComputedStyle {
                    display: Display::Block,
                    width: width.clone(),
                    ..Default::default()
                },
            );
            add(
                &mut dom,
                Some(item),
                ComputedStyle {
                    display: Display::Block,
                    width: Length(80.),
                    height: Length(20.),
                    ..Default::default()
                },
            );
            layout(&mut dom, grid, false);
            assert_eq!(get_layout(&dom, grid).content.size.width, 80.);
            let expected = if width == Dimension::Auto { 80. } else { 40. };
            assert_eq!(get_layout(&dom, item).content.size.width, expected);
        }
    }
}

#[test]
fn mixed_row_baselines_are_relative_to_the_grid_after_measurement() {
    use elidex_plugin::AlignItems;
    let grid = |n| ComputedStyle {
        display: Display::Grid,
        align_items: AlignItems::Baseline,
        grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(
            vec![TrackSize::Length(100.); n],
        )),
        ..Default::default()
    };
    let block = || ComputedStyle {
        display: Display::Block,
        ..Default::default()
    };
    let mut reference = None;
    for offset in [0., 37., 83.] {
        let (mut dom, _, _, body) = build_styled_dom();
        let root = add(
            &mut dom,
            Some(body),
            ComputedStyle {
                margin_top: Length(offset),
                margin_left: Length(offset),
                ..grid(3)
            },
        );
        let text = add(&mut dom, Some(root), block());
        let padded = |mut style: ComputedStyle, px| {
            style.padding.top = Length(px);
            style
        };
        let image = add(&mut dom, Some(root), padded(block(), 3.));
        dom.world_mut()
            .insert_one(
                image,
                elidex_ecs::ImageData {
                    width: 40,
                    height: 20,
                    pixels: vec![0; 3200].into(),
                },
            )
            .unwrap();
        let nested = add(&mut dom, Some(root), padded(grid(1), 6.));
        let inner = add(&mut dom, Some(nested), block());
        for parent in [text, inner] {
            let node = dom.create_text_ownerless_fixture("Grid");
            assert!(dom.append_child(parent, node));
        }
        layout_tree(&mut dom, Size::new(600., 500.), &FONTS);
        let row = get_layout(&dom, root);
        let shared = row.first_baseline.unwrap();
        let items = [text, image, nested].map(|id| get_layout(&dom, id));
        let readings = (shared, items.each_ref().map(|item| item.first_baseline));
        assert_eq!(readings, *reference.get_or_insert(readings));
        for item in items {
            let baseline = item.first_baseline.unwrap_or(item.content.size.height);
            let relative = item.content.origin.y - row.content.origin.y + baseline;
            assert!((relative - shared).abs() < 0.001);
        }
    }
}
