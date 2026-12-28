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
fn nested_grids_do_not_add_a_fifth_layout_per_level() {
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
                is_probe: false,
                no_probe: elidex_layout_block::NoProbe::Off,
                in_cell_question: false,
                measures_cell: false,
            };
            let basis = elidex_layout_block::PercentageBasis::horizontal(CssSize::width_only(300.));
            let input = LayoutInput {
                depth: 0,
                is_probe: false,
                ..LayoutInput::probe(&env, basis, 300.)
            };
            let lb = layout_grid(
                &mut dom,
                root,
                &input,
                FormattingDispatch::new(visit, compute_block_intrinsic),
            )
            .layout_box;
            assert_eq!(LEAVES.get(), 4usize.pow(depth), "{case} depth {depth}");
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
