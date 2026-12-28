use super::*;
use elidex_layout_block::paint_order::collect_sc_participants;

#[test]
fn y1_y2_y3_flow_position_and_paint_order() {
    let (mut dom, _, _, body) = build_styled_dom();
    let mut nodes = Vec::new();
    for index in 0..10_003 {
        let child = dom.create_element_ownerless_fixture("div", Attributes::default());
        let position = match index {
            10_001 => Position::Relative,
            10_002 => Position::Absolute,
            _ => Position::Static,
        };
        dom.world_mut()
            .insert_one(
                child,
                ComputedStyle {
                    display: Display::Block,
                    height: Dimension::Length(1.0),
                    position,
                    ..Default::default()
                },
            )
            .unwrap();
        nodes.push(child);
    }
    assert!(dom.insert_children_before(body, &nodes, None));
    layout_tree(&mut dom, Size::new(800.0, 600.0), &FontDatabase::new());
    let layers = collect_sc_participants(&dom, &[body], None);
    let parent = get_layout(&dom, body).content;
    let last = dom
        .world()
        .get::<&LayoutBox>(nodes[10_001])
        .ok()
        .map(|b| b.content.origin.y - parent.origin.y);
    assert_eq!(
        (
            last,
            parent.size.height >= 10_002.0,
            dom.world().get::<&LayoutBox>(nodes[10_002]).is_ok(),
            layers.positioned_auto.contains(&nodes[10_001])
        ),
        (Some(10_001.0), true, true, true)
    );
}
