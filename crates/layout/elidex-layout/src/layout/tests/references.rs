use super::*;
use elidex_plugin::{BoxSizing, ColumnSpan, Float, TableLayout, WritingMode};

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
    dom.world_mut()
        .insert_one(
            img,
            elidex_ecs::ImageData {
                width: 60,
                height: 30,
                pixels: vec![0; 7200].into(),
            },
        )
        .unwrap();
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
        let mut style = ComputedStyle {
            position: Position::Fixed,
            ..block()
        };
        style.padding.top = Dimension::Percentage(10.);
        let fixed = add(&mut dom, body, "div", style);
        run(&mut dom);
        assert_eq!(get_layout(&dom, fixed).padding.top, 30.);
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
    PRINCIPAL_SCANS.set(0);
    run(&mut dom);
    assert_eq!(PRINCIPAL_SCANS.get(), 1);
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
