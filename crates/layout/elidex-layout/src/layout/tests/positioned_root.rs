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
