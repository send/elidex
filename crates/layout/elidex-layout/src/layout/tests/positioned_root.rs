use super::*;
use elidex_plugin::{Position, Rect};

fn document_case(
    tag: &str,
    position: Position,
    text: bool,
    inline: bool,
    auto: bool,
) -> (EcsDom, Entity) {
    let (mut dom, _, _, body) = build_styled_dom();
    let parent = dom.create_element_ownerless_fixture(
        if inline { "span" } else { "form" },
        Attributes::default(),
    );
    dom.append_child(body, parent);
    dom.world_mut()
        .insert_one(
            parent,
            ComputedStyle {
                display: if inline {
                    Display::Inline
                } else {
                    Display::Block
                },
                ..Default::default()
            },
        )
        .unwrap();
    if auto {
        let spacer = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.append_child(parent, spacer);
        dom.world_mut()
            .insert_one(
                spacer,
                ComputedStyle {
                    display: Display::Block,
                    height: Dimension::Length(30.0),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    let child = dom.create_element_ownerless_fixture(tag, Attributes::default());
    dom.append_child(parent, child);
    if text {
        let label = dom.create_text_ownerless_fixture("go");
        dom.append_child(child, label);
    }
    let inset = if auto {
        Dimension::Auto
    } else {
        Dimension::Length(0.)
    };
    dom.world_mut()
        .insert_one(
            child,
            ComputedStyle {
                display: Display::Block,
                position,
                left: inset,
                top: inset,
                width: Dimension::Length(160.),
                height: Dimension::Length(80.),
                ..Default::default()
            },
        )
        .unwrap();
    (dom, child)
}

fn screen(tag: &str, position: Position, text: bool, inline: bool, auto: bool) {
    let (mut dom, child) = document_case(tag, position, text, inline, auto);
    let fonts = FontDatabase::new();
    layout_tree(&mut dom, Size::new(800., 600.), &fonts);
    let expected = if auto {
        Rect::new(8., 38., 160., 80.)
    } else {
        Rect::new(0., 0., 160., 80.)
    };
    assert_eq!(get_layout(&dom, child).content, expected);
    assert_eq!(
        dom.screen_geometry().unwrap().union_border_boxes(child),
        Some(expected)
    );
}

#[test]
fn fixed_div() {
    screen("div", Position::Fixed, false, false, false);
}
#[test]
fn absolute_div() {
    screen("div", Position::Absolute, false, false, false);
}
#[test]
fn absolute_auto_insets_keep_static_position() {
    screen("div", Position::Absolute, false, false, true);
}
#[test]
fn fixed_button_empty() {
    screen("button", Position::Fixed, false, false, false);
}
#[test]
fn fixed_button_with_text() {
    screen("button", Position::Fixed, true, false, false);
}
#[test]
fn absolute_inside_inline() {
    screen("div", Position::Absolute, false, true, false);
}

#[test]
fn html_dispatches_positioned_descendant_once() {
    let fonts = FontDatabase::new();
    for (display, position, transform) in [
        (Display::Flex, Position::Static, false),
        (Display::Grid, Position::Static, false),
        (Display::Table, Position::Static, false),
        (Display::Block, Position::Relative, false),
        (Display::Block, Position::Static, true),
    ] {
        for mode in [Position::Absolute, Position::Fixed] {
            let (mut dom, child) = document_case("div", mode, false, false, false);
            let html = dom
                .children_iter(dom.document_root().unwrap())
                .next()
                .unwrap();
            dom.world_mut()
                .insert_one(
                    html,
                    ComputedStyle {
                        display,
                        position,
                        has_transform: transform,
                        ..Default::default()
                    },
                )
                .unwrap();
            TRACK_DISPATCHES.set(0);
            TRACK_CHILD.set(Some(child));
            layout_tree(&mut dom, Size::new(800., 600.), &fonts);
            TRACK_CHILD.set(None);
            assert_eq!(
                TRACK_DISPATCHES.get(),
                1,
                "{display:?} {position:?} transform={transform} {mode:?}"
            );
        }
    }
}

#[test]
fn paged_fixed() {
    paged_initial_containing_block(Position::Fixed);
}

#[test]
fn paged_absolute() {
    paged_initial_containing_block(Position::Absolute);
}

fn paged_initial_containing_block(position: Position) {
    let (mut dom, child) = document_case("div", position, false, false, false);
    let pages = elidex_style::page::fixture(800., 600., 50., "");
    let area = pages.select(1, false).geometry.area();
    assert!(!layout_paged(&mut dom, &pages, &FontDatabase::new()).is_empty());
    assert_eq!(
        get_layout(&dom, child).content.origin,
        area.origin,
        "{position:?}"
    );
}

fn append(dom: &mut EcsDom, parent: Entity, tag: &str, style: ComputedStyle) -> Entity {
    let child = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, child));
    dom.world_mut().insert_one(child, style).unwrap();
    child
}

fn absolute() -> ComputedStyle {
    ComputedStyle {
        display: Display::Block,
        position: Position::Absolute,
        width: Dimension::Length(100.),
        height: Dimension::Length(10.),
        top: Dimension::Length(3.),
        left: Dimension::Length(5.),
        ..Default::default()
    }
}

fn tracked_layout(dom: &mut EcsDom, child: Entity) -> usize {
    TRACK_CHILD.set(Some(child));
    TRACK_TOTAL.set(0);
    TRACK_DISPATCHES.set(0);
    layout_tree(dom, Size::new(800., 600.), &FontDatabase::new());
    TRACK_CHILD.set(None);
    assert_eq!(TRACK_DISPATCHES.get(), 1);
    TRACK_TOTAL.get()
}

#[test]
fn non_replaced_inline_transform_keeps_outer_owner() {
    let (mut dom, _, _, body) = build_styled_dom();
    let outer = append(
        &mut dom,
        body,
        "div",
        ComputedStyle {
            display: Display::Block,
            position: Position::Relative,
            ..Default::default()
        },
    );
    let span = append(
        &mut dom,
        outer,
        "span",
        ComputedStyle {
            display: Display::Inline,
            has_transform: true,
            ..Default::default()
        },
    );
    let child = append(&mut dom, span, "div", absolute());
    tracked_layout(&mut dom, child);
    assert_eq!(get_layout(&dom, child).content.origin, Point::new(13., 11.));
}

#[test]
fn transformed_row_owns_absolute_once() {
    let (mut dom, _, _, body) = build_styled_dom();
    let table = append(
        &mut dom,
        body,
        "table",
        ComputedStyle {
            display: Display::Table,
            width: Dimension::Length(300.),
            ..Default::default()
        },
    );
    let mut cells = Vec::new();
    for transformed in [false, true] {
        let row = append(
            &mut dom,
            table,
            "tr",
            ComputedStyle {
                display: Display::TableRow,
                has_transform: transformed,
                ..Default::default()
            },
        );
        cells.push(append(
            &mut dom,
            row,
            "td",
            ComputedStyle {
                display: Display::TableCell,
                height: Dimension::Length(40.),
                ..Default::default()
            },
        ));
    }
    let child = append(&mut dom, cells[1], "div", absolute());
    tracked_layout(&mut dom, child);
    let origin = get_layout(&dom, cells[1]).border_box().origin;
    assert!(origin.y >= 48.);
    assert_eq!(
        get_layout(&dom, child).content.origin,
        Point::new(origin.x + 5., origin.y + 3.)
    );
}

#[test]
fn nested_auto_height_measures_only_in_flow_children() {
    let (mut dom, _, _, mut parent) = build_styled_dom();
    for _ in 0..12 {
        parent = append(
            &mut dom,
            parent,
            "div",
            ComputedStyle {
                height: Dimension::Auto,
                ..absolute()
            },
        );
    }
    assert_eq!(tracked_layout(&mut dom, parent), 2);
}

#[test]
fn document_without_viewport_uses_entry_area() {
    for direct in [false, true] {
        let (mut dom, doc, _, body) = build_styled_dom();
        let child = append(&mut dom, body, "div", absolute());
        let fonts = FontDatabase::new();
        let offset = Point::new(20., 40.);
        if direct {
            elidex_layout_block::block::layout_block(&mut dom, doc, 300., offset, &fonts);
        } else {
            let input = LayoutInput {
                available_height_if_indefinite: None,
                basis: elidex_layout_block::PercentageBasis::horizontal(CssSize::definite(
                    300., 200.,
                )),
                containing_width_definite: true,
                item_context: elidex_layout_block::ItemContext::NormalFlow,
                assigned: elidex_layout_block::UsedAssignment::default(),
                containing: CssSize::definite(300., 200.),
                containing_inline_size: 300.,
                offset,
                font_db: &fonts,
                depth: 0,
                float_ctx: None,
                scroll_limits: elidex_layout_block::ScrollLimits::default(),
                viewport: None,
                fragmentainer: None,
                break_token: None,
                subgrid: None,
                layout_generation: 0,
                is_probe: false,
            };
            dispatch_layout_child(&mut dom, doc, &input);
        }
        assert_eq!(get_layout(&dom, child).content.origin, Point::new(25., 43.));
    }
}

#[test]
fn transformed_caption_only_table_owns_absolute_once() {
    let (mut dom, _, _, body) = build_styled_dom();
    let outer = append(
        &mut dom,
        body,
        "div",
        ComputedStyle {
            display: Display::Block,
            position: Position::Relative,
            ..Default::default()
        },
    );
    let table = append(
        &mut dom,
        outer,
        "table",
        ComputedStyle {
            display: Display::Table,
            has_transform: true,
            width: Dimension::Length(200.),
            margin_left: Dimension::Length(30.),
            ..Default::default()
        },
    );
    let caption = append(
        &mut dom,
        table,
        "caption",
        ComputedStyle {
            display: Display::TableCaption,
            caption_side: elidex_plugin::CaptionSide::Top,
            height: Dimension::Length(40.),
            ..Default::default()
        },
    );
    let child = append(
        &mut dom,
        caption,
        "div",
        ComputedStyle {
            width: Dimension::Length(20.),
            background_color: elidex_plugin::CssColor::RED,
            ..absolute()
        },
    );
    tracked_layout(&mut dom, child);
    let origin = get_layout(&dom, table).padding_box().origin;
    assert_ne!(origin, get_layout(&dom, outer).padding_box().origin);
    assert_eq!(
        get_layout(&dom, child).content,
        Rect::new(origin.x + 5., origin.y + 3., 20., 10.)
    );
}
