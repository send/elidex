//! A balanced multicol container whose content is 0 high, through the document entry.

use super::*;
use elidex_ecs::InlineFlow;

const FONTS: &[&str] = &[
    "Arial",
    "Helvetica",
    "Liberation Sans",
    "DejaVu Sans",
    "Noto Sans",
    "Hiragino Sans",
];

fn add(dom: &mut EcsDom, parent: Entity, display: Display, height: Option<f64>) -> Entity {
    let entity = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(parent, entity);
    let style = ComputedStyle {
        display,
        height: height.map_or(Dimension::Auto, Dimension::Length),
        font_family: FONTS.iter().map(|&name| name.to_string()).collect(),
        ..Default::default()
    };
    dom.world_mut().insert_one(entity, style).unwrap();
    entity
}

/// Origin of a 50px flex item in a flex container `height` high, and the lines of its text.
fn flex_item(
    display_item_height: f64,
    height: f64,
    sibling: bool,
) -> (Point, usize, Vec<(u32, f32, f32)>) {
    let (mut dom, _root, _html, body) = build_styled_dom();
    let multicol = add(&mut dom, body, Display::Block, None);
    dom.world()
        .get::<&mut ComputedStyle>(multicol)
        .unwrap()
        .column_count = Some(2);
    let flex = add(&mut dom, multicol, Display::Flex, Some(height));
    let item = add(&mut dom, flex, Display::Block, Some(display_item_height));
    let text = dom.create_text_ownerless_fixture("word");
    dom.append_child(item, text);
    if sibling {
        add(&mut dom, multicol, Display::Block, Some(10.0));
    }
    layout_tree(&mut dom, Size::new(800.0, 600.0), &FontDatabase::new());
    let count = dom
        .world()
        .get::<&InlineFlow>(text)
        .map_or(0, |flow| flow.fragments.iter().map(|f| f.lines.len()).sum());
    let segments = dom
        .world()
        .get::<&elidex_plugin::MulticolInfo>(multicol)
        .unwrap()
        .segments
        .clone();
    (get_layout(&dom, item).content.origin, count, segments)
}

#[test]
fn item_of_a_zero_height_flex_container_is_laid_out_like_beside_a_sibling() {
    let (expected_origin, expected_lines, _) = flex_item(50.0, 0.0, true);
    let (origin, lines, _) = flex_item(50.0, 0.0, false);
    assert_eq!(expected_origin, Point::new(8.0, 8.0));
    assert_eq!((origin, lines), (expected_origin, expected_lines));
}

/// A cell with 0-high content, itself a multicol container or around one. Origins of the
/// positioned child of the container and of the one in its 0-high block, and the lines of
/// the text in that block.
fn cell_content(cell_is_container: bool, sibling: bool) -> (Point, Point, usize) {
    let (mut dom, _root, _html, body) = build_styled_dom();
    let table = add(&mut dom, body, Display::Table, None);
    let row = add(&mut dom, table, Display::TableRow, None);
    let cell = add(&mut dom, row, Display::TableCell, None);
    dom.world().get::<&mut ComputedStyle>(cell).unwrap().width = Dimension::Length(200.0);
    let container = if cell_is_container {
        cell
    } else {
        add(&mut dom, cell, Display::Block, None)
    };
    {
        let mut style = dom
            .world_mut()
            .get::<&mut ComputedStyle>(container)
            .unwrap();
        style.column_count = Some(2);
        style.position = elidex_plugin::Position::Relative;
    }
    let empty = add(&mut dom, container, Display::Block, Some(0.0));
    let text = dom.create_text_ownerless_fixture("word");
    dom.append_child(empty, text);
    let [inner, outer] = [empty, container].map(|parent| {
        let entity = add(&mut dom, parent, Display::Block, Some(5.0));
        let mut style = dom.world_mut().get::<&mut ComputedStyle>(entity).unwrap();
        style.position = elidex_plugin::Position::Absolute;
        style.top = Dimension::Length(3.0);
        drop(style);
        entity
    });
    if sibling {
        add(&mut dom, container, Display::Block, Some(10.0));
    }
    layout_tree(&mut dom, Size::new(800.0, 600.0), &FontDatabase::new());
    let lines = dom
        .world()
        .get::<&InlineFlow>(text)
        .map_or(0, |flow| flow.fragments.iter().map(|f| f.lines.len()).sum());
    let origin = |entity| get_layout(&dom, entity).content.origin;
    let start = origin(container);
    let from_start = |entity| {
        let at = origin(entity);
        Point::new(at.x - start.x, at.y - start.y)
    };
    (from_start(outer), from_start(inner), lines)
}

#[test]
fn zero_height_content_in_a_cell_is_laid_out_like_beside_a_sibling() {
    for cell_is_container in [true, false] {
        let expected = cell_content(cell_is_container, true);
        assert_eq!(expected.0, Point::new(0.0, 3.0), "{cell_is_container}");
        let alone = cell_content(cell_is_container, false);
        assert_eq!(alone, expected, "{cell_is_container}");
    }
}
