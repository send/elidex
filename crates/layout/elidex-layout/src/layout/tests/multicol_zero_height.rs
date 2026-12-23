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
