use super::*;
use elidex_plugin::{BoxSizing, ColumnSpan, Float, TableLayout, WritingMode};

#[test]
fn inherited_calculation_resolves_against_each_parents_content_box() {
    let viewport = Size::new(400., 300.);
    let fonts = FontDatabase::new();
    let (mut dom, _, _, body) = build_styled_dom();
    let parent = add(&mut dom, body, "span", block());
    let child = add(&mut dom, parent, "b", block());
    let sibling = add(&mut dom, parent, "i", block());
    for (expression, outer, inner) in [
        ("calc(10% + 2px)", 22., 4.2),
        ("calc(100% - 20px)", 180., 160.),
        ("calc(100% - 100% + 1px)", 1., 1.),
    ] {
        let css = format!(
            "html,body,span,b,i{{display:block;margin:0;padding:0}}body{{width:200px}}
             span{{width:{expression}}}b{{width:inherit}}i{{width:unset}}"
        );
        let sheet = elidex_css::parse_stylesheet_with_registry(
            &css,
            elidex_css::Origin::Author,
            elidex_style::default_css_property_registry(),
        );
        elidex_style::resolve_styles(&mut dom, &[&sheet], viewport);
        let width = |e| dom.world().get::<&ComputedStyle>(e).unwrap().width.clone();
        assert_eq!(width(parent), width(child));
        assert!(width(child).depends_on_percentage());
        assert!(width(sibling).is_auto());
        layout_tree(&mut dom, viewport, &fonts);
        assert_eq!(get_layout(&dom, parent).content.size.width, outer);
        assert_eq!(get_layout(&dom, child).content.size.width, inner);
    }
}

#[test]
fn vertical_columns_share_width_reference_with_relative_insets() {
    let (mut dom, _, html, body) = build_styled_dom();
    let vertical = || ComputedStyle {
        writing_mode: WritingMode::VerticalLr,
        ..block()
    };
    for entity in [html, body] {
        dom.world_mut().insert_one(entity, vertical()).unwrap();
    }
    let columns = add(
        &mut dom,
        body,
        "div",
        ComputedStyle {
            width: Dimension::Length(200.),
            height: Dimension::Length(100.),
            column_count: Some(2),
            column_gap: elidex_plugin::Gap::Value(Dimension::ZERO),
            column_fill: elidex_plugin::ColumnFill::Auto,
            ..vertical()
        },
    );
    let item = add(
        &mut dom,
        columns,
        "div",
        ComputedStyle {
            position: Position::Relative,
            width: Dimension::Percentage(50.),
            height: Dimension::Length(10.),
            left: Dimension::Percentage(10.),
            ..block()
        },
    );
    layout_tree(&mut dom, Size::new(400., 300.), &FontDatabase::new());
    let child = get_layout(&dom, item).content;
    assert_eq!(child.size.width, 100.);
    assert_eq!(
        child.origin.x - get_layout(&dom, columns).content.origin.x,
        20.
    );
}

fn block() -> ComputedStyle {
    ComputedStyle {
        display: Display::Block,
        ..Default::default()
    }
}
fn add(dom: &mut EcsDom, parent: Entity, tag: &str, style: ComputedStyle) -> Entity {
    let e = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, e));
    dom.world_mut().insert_one(e, style).unwrap();
    e
}
fn boxes(parent: ComputedStyle, child: ComputedStyle) -> (EcsDom, Entity, Entity) {
    let (mut dom, _, html, body) = build_styled_dom();
    dom.world_mut().insert_one(html, parent).unwrap();
    dom.world_mut().insert_one(body, child).unwrap();
    (dom, html, body)
}
fn run(dom: &mut EcsDom) {
    layout_tree(dom, Size::new(400., 300.), &FontDatabase::new());
}
fn vertical() -> ComputedStyle {
    ComputedStyle {
        writing_mode: WritingMode::VerticalLr,
        width: Dimension::Length(90.),
        height: Dimension::Length(200.),
        ..block()
    }
}
#[test]
fn limited_parent_height_is_the_image_reference() {
    let (mut dom, _, body) = boxes(
        block(),
        ComputedStyle {
            height: Dimension::Length(100.),
            max_height: Dimension::Length(40.),
            ..block()
        },
    );
    let img = add(
        &mut dom,
        body,
        "img",
        ComputedStyle {
            height: Dimension::Percentage(50.),
            ..block()
        },
    );
    dom.set_image_fixture(
        img,
        Some(elidex_ecs::ImageData {
            width: 60,
            height: 30,
            pixels: vec![0; 7200].into(),
        }),
    );
    run(&mut dom);
    assert_eq!(get_layout(&dom, img).content.size, Size::new(40., 20.));
}
#[test]
fn orthogonal_margin_uses_the_owners_inline_axis() {
    let (mut dom, _, body) = boxes(
        vertical(),
        ComputedStyle {
            width: Dimension::Length(40.),
            margin_left: Dimension::Percentage(10.),
            ..block()
        },
    );
    run(&mut dom);
    assert_eq!(get_layout(&dom, body).margin.left, 20.);
}
#[test]
fn viewport_uses_the_principal_writing_mode() {
    for root in [WritingMode::VerticalLr, WritingMode::HorizontalTb] {
        let (mut dom, html, body) = boxes(
            ComputedStyle {
                writing_mode: root,
                ..block()
            },
            vertical(),
        );
        for position in [Position::Absolute, Position::Fixed] {
            for writing_mode in [WritingMode::HorizontalTb, WritingMode::VerticalLr] {
                let mut style = ComputedStyle {
                    position,
                    writing_mode,
                    margin_top: Dimension::Percentage(10.),
                    ..block()
                };
                style.padding.top = Dimension::Percentage(10.);
                let child = add(&mut dom, body, "div", style);
                run(&mut dom);
                let lb = get_layout(&dom, child);
                assert_eq!((lb.margin.top, lb.padding.top), (30., 30.));
            }
        }
        assert_eq!(
            dom.world()
                .get::<&ComputedStyle>(html)
                .unwrap()
                .writing_mode,
            root
        );
    }
}
#[test]
fn absolute_max_height_accepts_zero() {
    let (mut dom, _, body) = boxes(
        ComputedStyle {
            position: Position::Relative,
            height: Dimension::Length(0.),
            ..block()
        },
        ComputedStyle {
            position: Position::Absolute,
            height: Dimension::Length(30.),
            max_height: Dimension::Percentage(50.),
            ..block()
        },
    );
    run(&mut dom);
    assert_eq!(get_layout(&dom, body).content.size.height, 0.);
}
#[test]
fn spanner_uses_its_multicol_parent() {
    let (mut dom, _, body) = boxes(
        ComputedStyle {
            height: Dimension::Length(300.),
            ..block()
        },
        ComputedStyle {
            height: Dimension::Length(100.),
            column_count: Some(2),
            ..block()
        },
    );
    let span = add(
        &mut dom,
        body,
        "div",
        ComputedStyle {
            column_span: ColumnSpan::All,
            height: Dimension::Percentage(50.),
            ..block()
        },
    );
    run(&mut dom);
    assert_eq!(get_layout(&dom, span).content.size.height, 50.);
}
fn floating_width(table: bool) -> f32 {
    let (mut dom, _, body) = boxes(
        ComputedStyle {
            width: Dimension::Length(200.),
            ..block()
        },
        ComputedStyle {
            display: if table {
                Display::Table
            } else {
                Display::Block
            },
            table_layout: TableLayout::Fixed,
            column_count: (!table).then_some(2),
            float: Float::Left,
            width: Dimension::Percentage(50.),
            ..block()
        },
    );
    if table {
        let row = add(
            &mut dom,
            body,
            "tr",
            ComputedStyle {
                display: Display::TableRow,
                ..block()
            },
        );
        add(
            &mut dom,
            row,
            "td",
            ComputedStyle {
                display: Display::TableCell,
                ..block()
            },
        );
    }
    run(&mut dom);
    get_layout(&dom, body).content.size.width
}
#[test]
fn float_width_is_applied_once() {
    assert_eq!((floating_width(true), floating_width(false)), (100., 100.));
}
#[test]
fn orthogonal_multicol_max_width_uses_physical_width() {
    let (mut dom, _, body) = boxes(
        vertical(),
        ComputedStyle {
            column_count: Some(2),
            max_width: Dimension::Percentage(50.),
            ..block()
        },
    );
    run(&mut dom);
    assert_eq!(get_layout(&dom, body).content.size.width, 45.);
}
#[test]
fn multicol_max_height_includes_padding() {
    let mut style = ComputedStyle {
        column_count: Some(2),
        height: Dimension::Length(90.),
        max_height: Dimension::Percentage(50.),
        box_sizing: BoxSizing::BorderBox,
        ..block()
    };
    style.padding.top = Dimension::Length(10.);
    let (mut dom, _, body) = boxes(
        ComputedStyle {
            height: Dimension::Length(100.),
            ..block()
        },
        style,
    );
    run(&mut dom);
    assert_eq!(get_layout(&dom, body).border_box().size.height, 50.);
}

#[test]
fn fixed_children_share_one_principal_mode_scan() {
    let (mut dom, html, body) = boxes(block(), vertical());
    for _ in 0..32 {
        let meta = dom.create_element_ownerless_fixture("meta", Attributes::default());
        dom.insert_before(html, meta, body);
    }
    let mut fixed = Vec::new();
    for _ in 0..32 {
        let mut style = ComputedStyle {
            position: Position::Fixed,
            width: Dimension::Length(1.),
            height: Dimension::Length(1.),
            ..block()
        };
        style.padding.top = Dimension::Percentage(10.);
        fixed.push(add(&mut dom, body, "i", style));
    }
    elidex_ecs::PRINCIPAL_SCANS.set(0);
    run(&mut dom);
    assert_eq!(elidex_ecs::PRINCIPAL_SCANS.get(), 1);
    for child in fixed {
        assert_eq!(get_layout(&dom, child).padding.top, 30.);
    }
}

#[test]
fn absolute_flex_children_only_use_definite_heights() {
    use elidex_plugin::AlignItems;
    let fonts = FontDatabase::new();
    for (kind, h, bottom, expected) in [
        ("auto", Dimension::Auto, Dimension::Auto, 20.),
        ("length", Dimension::Length(100.), Dimension::Auto, 50.),
        ("stretch", Dimension::Auto, Dimension::Length(100.), 50.),
    ] {
        let (mut dom, _, _, body) = build_styled_dom();
        let parent = add(
            &mut dom,
            body,
            "div",
            ComputedStyle {
                display: Display::Block,
                position: Position::Relative,
                width: Dimension::Length(200.),
                height: Dimension::Length(200.),
                ..Default::default()
            },
        );
        let flex = add(
            &mut dom,
            parent,
            "div",
            ComputedStyle {
                display: Display::Flex,
                position: Position::Absolute,
                width: Dimension::Length(200.),
                height: h,
                top: Dimension::ZERO,
                bottom,
                align_items: AlignItems::FlexStart,
                ..Default::default()
            },
        );
        let item = |height| ComputedStyle {
            display: Display::Block,
            width: Dimension::Length(40.),
            height,
            ..Default::default()
        };
        add(&mut dom, flex, "div", item(Dimension::Length(100.)));
        let half = add(&mut dom, flex, "div", item(Dimension::Percentage(50.)));
        add(&mut dom, half, "div", item(Dimension::Length(20.)));
        layout_tree(&mut dom, Size::new(416., 416.), &fonts);
        let result = (
            get_layout(&dom, flex).content.size.height,
            get_layout(&dom, half).content.size.height,
        );
        assert_eq!(result, (100., expected), "{kind}");
    }
}

#[test]
fn positioned_grid_area_maps_tracks_before_resolving_percentages() {
    use elidex_plugin::{GridLine, GridTrackList, TrackSize};
    let track =
        |size| GridTrackList::Explicit(TrackSection::from_tracks(vec![TrackSize::Length(size)]));
    for (writing_mode, x) in [
        (WritingMode::VerticalLr, 0.),
        (WritingMode::VerticalRl, 40.),
    ] {
        let (mut dom, _, grid) = boxes(
            block(),
            ComputedStyle {
                display: Display::Grid,
                position: Position::Relative,
                writing_mode,
                width: Dimension::Length(200.),
                height: Dimension::Length(100.),
                grid_template_columns: track(80.),
                grid_template_rows: track(160.),
                ..block()
            },
        );
        let mut style = ComputedStyle {
            position: Position::Absolute,
            grid_column_start: GridLine::Line(1),
            grid_column_end: GridLine::Line(2),
            grid_row_start: GridLine::Line(1),
            grid_row_end: GridLine::Line(2),
            width: Dimension::Percentage(50.),
            height: Dimension::Length(10.),
            left: Dimension::Percentage(10.),
            top: Dimension::Percentage(10.),
            margin_top: Dimension::Percentage(10.),
            ..block()
        };
        style.padding.top = Dimension::Percentage(10.);
        let child = add(&mut dom, grid, "div", style);
        run(&mut dom);
        let origin = get_layout(&dom, grid).content.origin;
        let lb = get_layout(&dom, child);
        assert_eq!(
            (lb.margin.top, lb.padding.top, lb.content.size.width),
            (8., 8., 80.)
        );
        assert_eq!(
            lb.content.origin,
            Point::new(origin.x + x + 16., origin.y + 24.)
        );
    }
}

#[test]
fn absolute_grid_edges_use_padding_or_the_correct_side_of_the_gutter() {
    use elidex_plugin::{
        GridLine::{Auto, Line, Span},
        GridTrackList, TrackSize,
    };
    // CSS Grid 2 §§10.1, 11.1. From the left padding edge the tracks
    // occupy [20, 100] and [110, 150]. The right padding edge is 230.
    for (start, end, width, x) in [
        (Auto, Line(1), 10., 2.),
        (Auto, Line(2), 50., 10.),
        (Line(2), Auto, 60., 122.),
        (Line(2), Line(9), 60., 122.),
        (Line(2), Span(2), 60., 122.),
        (Span(2), Line(3), 65., 33.),
    ] {
        let mut style = ComputedStyle {
            display: Display::Grid,
            position: Position::Relative,
            width: Dimension::Length(200.),
            height: Dimension::Length(100.),
            grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Length(80.),
                TrackSize::Length(40.),
            ])),
            column_gap: elidex_plugin::Gap::Value(Dimension::Length(10.)),
            ..block()
        };
        style.padding.left = Dimension::Length(20.);
        style.padding.right = Dimension::Length(10.);
        let (mut dom, _, grid) = boxes(block(), style);
        let child = add(
            &mut dom,
            grid,
            "div",
            ComputedStyle {
                position: Position::Absolute,
                grid_column_start: start,
                grid_column_end: end,
                width: Dimension::Percentage(50.),
                left: Dimension::Percentage(10.),
                ..block()
            },
        );
        run(&mut dom);
        let origin = get_layout(&dom, grid).padding_box().origin.x;
        let content = get_layout(&dom, child).content;
        assert_eq!((content.size.width, content.origin.x - origin), (width, x));
    }
}
