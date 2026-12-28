//! CSS 2 §17.6.1.1. Only the cell has a red background.
use super::{build_display_list, setup_block_element, Attributes, Rect};
use crate::display_list::DisplayItem;
use elidex_ecs::{EcsDom, Entity, PseudoElementMarker, ShadowRootMode};
use elidex_plugin::{
    BorderCollapse, ComputedStyle, CssColor, Display, EmptyCells, Float, LayoutBox, Position,
    WhiteSpace,
};

fn cell(white_space: WhiteSpace) -> (EcsDom, Entity) {
    setup_block_element(
        ComputedStyle {
            display: Display::TableCell,
            border_collapse: BorderCollapse::Separate,
            empty_cells: EmptyCells::Hide,
            background_color: CssColor::RED,
            white_space,
            ..Default::default()
        },
        LayoutBox {
            content: Rect::new(0., 0., 40., 30.),
            ..Default::default()
        },
    )
}

fn painted(dom: &mut EcsDom) -> bool {
    dom.prepare_slot_projections();
    let list = build_display_list(dom, &elidex_text::FontDatabase::new());
    list.0
        .iter()
        .any(|item| matches!(item, DisplayItem::SolidRect {color, ..} if *color == CssColor::RED))
}

fn child(dom: &mut EcsDom, parent: Entity, tag: &str, style: ComputedStyle) -> Entity {
    let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, node));
    dom.world_mut().insert_one(node, style).unwrap();
    node
}

fn text(dom: &mut EcsDom, parent: Entity, value: &str) {
    let node = dom.create_text_ownerless_fixture(value);
    assert!(dom.append_child(parent, node));
}

#[test]
fn element_boxes() {
    let mut failures = Vec::new();
    for (display, position, float, expected) in [
        (Display::Inline, Position::Static, Float::None, true),
        (Display::Block, Position::Static, Float::Left, true),
        (Display::None, Position::Static, Float::None, false),
        (Display::Block, Position::Absolute, Float::None, false),
        (Display::Block, Position::Fixed, Float::None, false),
    ] {
        let (mut dom, owner) = cell(WhiteSpace::Normal);
        child(
            &mut dom,
            owner,
            "span",
            ComputedStyle {
                display,
                position,
                float,
                ..Default::default()
            },
        );
        if painted(&mut dom) != expected {
            failures.push(format!("{display:?} {position:?} {float:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn comment_is_not_content() {
    let (mut dom, owner) = cell(WhiteSpace::Normal);
    let comment = dom.create_comment_ownerless_fixture("x");
    assert!(dom.append_child(owner, comment));
    assert!(!painted(&mut dom));
}

#[test]
fn preserved_text() {
    let mut failures = Vec::new();
    for (white_space, value, expected) in [
        (WhiteSpace::Normal, " \t\n", false),
        (WhiteSpace::Normal, "\u{a0}", true),
        (WhiteSpace::Pre, " ", true),
        (WhiteSpace::PreLine, "\n", true),
        (WhiteSpace::PreLine, " ", false),
    ] {
        let (mut dom, owner) = cell(white_space);
        text(&mut dom, owner, value);
        if painted(&mut dom) != expected {
            failures.push(format!("{white_space:?} {value:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn space_in_an_inline_box_or_its_contents() {
    let mut failures = Vec::new();
    for (display, white_space, expected) in [
        (Display::Inline, WhiteSpace::Normal, true),
        (Display::Contents, WhiteSpace::Pre, true),
        (Display::Contents, WhiteSpace::Normal, false),
    ] {
        let (mut dom, owner) = cell(WhiteSpace::Normal);
        let span = child(
            &mut dom,
            owner,
            "span",
            ComputedStyle {
                display,
                white_space,
                ..Default::default()
            },
        );
        text(&mut dom, span, " ");
        if painted(&mut dom) != expected {
            failures.push(format!("{display:?} {white_space:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn generated_empty_string_has_an_inline_box() {
    let (mut dom, owner) = cell(WhiteSpace::Normal);
    let before = dom.create_text_ownerless_fixture("");
    assert!(dom.append_child(owner, before));
    dom.world_mut()
        .insert(
            before,
            (
                PseudoElementMarker::Before,
                ComputedStyle {
                    display: Display::Inline,
                    ..Default::default()
                },
            ),
        )
        .unwrap();
    assert!(painted(&mut dom));
}

#[test]
fn unassigned_light_content_is_absent() {
    let (mut dom, owner) = cell(WhiteSpace::Normal);
    text(&mut dom, owner, "x");
    dom.attach_shadow(owner, ShadowRootMode::Open).unwrap();
    assert!(!painted(&mut dom));
}

#[test]
fn shadow_content_counts() {
    let (mut dom, owner) = cell(WhiteSpace::Normal);
    let root = dom.attach_shadow(owner, ShadowRootMode::Open).unwrap();
    text(&mut dom, root, "x");
    assert!(painted(&mut dom));
}

#[test]
fn assigned_text_uses_the_slots_white_space() {
    let (mut dom, owner) = cell(WhiteSpace::Normal);
    text(&mut dom, owner, " ");
    let root = dom.attach_shadow(owner, ShadowRootMode::Open).unwrap();
    child(
        &mut dom,
        root,
        "slot",
        ComputedStyle {
            display: Display::Contents,
            white_space: WhiteSpace::Pre,
            ..Default::default()
        },
    );
    assert!(painted(&mut dom));
}
