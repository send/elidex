//! CSS 2 Appendix E and CSS Display 3 §3. Co-locate the boxes so a hit
//! at their common centre must pick the last painted participant.
use super::{build_display_list, Attributes, Rect};
use crate::display_list::DisplayItem;
use elidex_ecs::{EcsDom, Entity, ShadowRootMode};
use elidex_plugin::{ComputedStyle, CssColor, Display, LayoutBox, Point, Position};

fn add(dom: &mut EcsDom, parent: Entity, tag: &str, display: Display, order: i32) -> Entity {
    let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, node));
    let style = ComputedStyle {
        display,
        order,
        ..Default::default()
    };
    dom.world_mut().insert_one(node, style).unwrap();
    if display != Display::Contents {
        dom.world_mut()
            .insert_one(
                node,
                LayoutBox {
                    content: Rect::new(0., 0., 40., 40.),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    node
}

fn context(display: Display) -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let root = add(&mut dom, doc, "div", display, 0);
    {
        let mut style = dom.world().get::<&mut ComputedStyle>(root).unwrap();
        style.position = Position::Relative;
        style.z_index = Some(0);
    }
    (dom, root)
}

fn item(dom: &mut EcsDom, parent: Entity, order: i32, z: Option<i32>, color: CssColor) -> Entity {
    let node = add(dom, parent, "div", Display::Block, order);
    let mut style = dom.world().get::<&mut ComputedStyle>(node).unwrap();
    style.position = Position::Relative;
    style.z_index = z;
    style.background_color = color;
    node
}

fn check(mut dom: EcsDom, order: &[Entity]) {
    dom.prepare_slot_projections();
    let list = build_display_list(&dom, &elidex_text::FontDatabase::new());
    let actual: Vec<_> = list
        .iter()
        .filter_map(|item| match item {
            DisplayItem::SolidRect { color, .. } => Some(*color),
            _ => None,
        })
        .collect();
    let expected: Vec<_> = order
        .iter()
        .map(|&n| {
            dom.world()
                .get::<&ComputedStyle>(n)
                .unwrap()
                .background_color
        })
        .collect();
    let hit = elidex_layout::hit_test(&dom, Point::new(20., 20.)).map(|r| r.entity);
    assert_eq!((actual, hit), (expected, order.last().copied()));
}

#[test]
fn positioned_items_follow_order() {
    for display in [Display::Flex, Display::Grid] {
        for (first, second) in [
            (None, None),
            (Some(0), None),
            (Some(-1), Some(-1)),
            (Some(1), Some(1)),
        ] {
            let (mut dom, root) = context(display);
            let red = item(&mut dom, root, 1, first, CssColor::RED);
            let blue = item(&mut dom, root, -1, second, CssColor::BLUE);
            check(dom, &[blue, red]);
        }
    }
}

#[test]
fn absolute_between_items_has_zero_order() {
    for order in [-8, 8] {
        let (mut dom, root) = context(Display::Flex);
        let a = item(&mut dom, root, 1, None, CssColor::RED);
        let b = item(&mut dom, root, order, None, CssColor::GREEN);
        dom.world().get::<&mut ComputedStyle>(b).unwrap().position = Position::Absolute;
        let c = item(&mut dom, root, -1, None, CssColor::BLUE);
        check(dom, &[c, b, a]);
    }
}

#[test]
fn static_item_owns_the_order_of_its_positioned_child() {
    let (mut dom, root) = context(Display::Grid);
    let outer = add(&mut dom, root, "div", Display::Block, 1);
    let a = item(&mut dom, outer, -10, None, CssColor::RED);
    let b = item(&mut dom, root, 0, Some(0), CssColor::BLUE);
    check(dom, &[b, a]);
}

#[test]
fn nested_flex_orders_its_own_items_through_contents() {
    let (mut dom, root) = context(Display::Flex);
    let outer = add(&mut dom, root, "div", Display::Flex, 2);
    let contents = add(&mut dom, outer, "div", Display::Contents, -10);
    let a = item(&mut dom, contents, 1, None, CssColor::RED);
    let b = item(&mut dom, outer, -1, None, CssColor::BLUE);
    let c = item(&mut dom, root, 0, None, CssColor::GREEN);
    check(dom, &[c, b, a]);
}

#[test]
fn projected_items_follow_slot_order_and_ignore_unassigned_light_boxes() {
    let (mut dom, root) = context(Display::Block);
    let host = add(&mut dom, root, "div", Display::Flex, 0);
    let a = item(&mut dom, host, 0, None, CssColor::RED);
    let b = item(&mut dom, host, 0, Some(0), CssColor::BLUE);
    item(&mut dom, host, 0, None, CssColor::GREEN);
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    for (child, name) in [(b, "second"), (a, "first")] {
        dom.set_attribute(child, "slot", name);
        let slot = add(&mut dom, shadow, "slot", Display::Contents, 0);
        dom.set_attribute(slot, "name", name);
    }
    check(dom, &[b, a]);
}

#[test]
fn absolute_host_before_stays_before_shadow_content() {
    let (mut dom, root) = context(Display::Block);
    let host = add(&mut dom, root, "div", Display::Block, 0);
    let before = item(&mut dom, host, 0, None, CssColor::RED);
    dom.world_mut()
        .insert_one(before, elidex_ecs::PseudoElementMarker::Before)
        .unwrap();
    dom.world()
        .get::<&mut ComputedStyle>(before)
        .unwrap()
        .position = Position::Absolute;
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let child = item(&mut dom, shadow, 0, None, CssColor::BLUE);
    check(dom, &[before, child]);
}
