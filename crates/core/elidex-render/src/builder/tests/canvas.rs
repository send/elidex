//! CSS Backgrounds 3 §2.11. Exercise the screen layout and display list together.

use super::*;
use elidex_ecs::Entity;
use elidex_plugin::{ComputedStyle, CssColor, Display, LayoutBox, Point, Size};

fn child(dom: &mut EcsDom, parent: Entity, tag: &str, style: &str) -> Entity {
    let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, node));
    dom.set_attribute(node, "style", style);
    node
}
fn document(root_style: &str, body_style: &str) -> (EcsDom, Entity, Entity) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let root = child(&mut dom, doc, "html", root_style);
    let body = child(&mut dom, root, "body", body_style);
    (dom, root, body)
}

fn screen(dom: &mut EcsDom, viewport: Size, offset: Vector) -> DisplayList {
    let fonts = FontDatabase::new();
    elidex_style::resolve_styles(dom, &[], viewport);
    elidex_layout::layout_tree(dom, viewport, &fonts);
    build_display_list_with_scroll(dom, &fonts, true, offset)
}

fn fills(dl: &DisplayList) -> Vec<(Rect, CssColor)> {
    dl.iter()
        .filter_map(|item| match item {
            DisplayItem::SolidRect { rect, color }
            | DisplayItem::RoundedRect { rect, color, .. } => Some((*rect, *color)),
            _ => None,
        })
        .collect()
}

#[test]
fn short_body_paints_once_across_viewport_and_resize() {
    let (mut dom, _, body) = document(
        "",
        "background:red content-box; height:20px; margin:14px; border-radius:6px",
    );
    for viewport in [Size::new(320., 240.), Size::new(480., 300.)] {
        let list = screen(&mut dom, viewport, Vector::<f32>::ZERO);
        assert_eq!(
            fills(&list),
            [(Rect::from_origin_size(Point::ZERO, viewport), CssColor::RED)]
        );
        assert_eq!(
            dom.world()
                .get::<&ComputedStyle>(body)
                .unwrap()
                .background_color,
            CssColor::RED
        );
    }
}

#[test]
fn root_wins_and_body_still_paints_its_box() {
    let (mut dom, _, body) = document("background:blue; margin:10px", "background:red;height:10px");
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    let bb = dom.world().get::<&LayoutBox>(body).unwrap().border_box();
    assert_eq!(
        fills(&list),
        [
            (Rect::new(0., 0., 300., 200.), CssColor::BLUE),
            (bb, CssColor::RED)
        ]
    );
}

#[test]
fn first_body_only_and_no_fallback_for_display_none() {
    let (mut dom, root, first) = document("", "display:none; background:red");
    let second = child(&mut dom, root, "body", "background:blue;height:20px");
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    assert_eq!(
        dom.world().get::<&ComputedStyle>(first).unwrap().display,
        Display::None
    );
    let bb = dom.world().get::<&LayoutBox>(second).unwrap().border_box();
    assert_eq!(fills(&list), [(bb, CssColor::BLUE)]);
}

#[test]
fn root_image_even_if_not_loaded_prevents_body_propagation() {
    let (mut dom, _, body) = document(
        "background-image:url(missing.png)",
        "background:red; height:20px",
    );
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    let bb = dom.world().get::<&LayoutBox>(body).unwrap().border_box();
    assert_eq!(fills(&list), [(bb, CssColor::RED)]);
}

#[test]
fn first_body_propagates_second_body_keeps_its_color() {
    let (mut dom, root, _) = document("", "background:red;height:10px");
    let second = child(&mut dom, root, "body", "background:blue;height:20px");
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    let bb = dom.world().get::<&LayoutBox>(second).unwrap().border_box();
    assert_eq!(
        fills(&list),
        [
            (Rect::new(0., 0., 300., 200.), CssColor::RED),
            (bb, CssColor::BLUE)
        ]
    );
}

#[test]
fn body_image_stays_on_box_when_color_propagates() {
    let (mut dom, _, body) = document(
        "",
        "background-color:red;background-image:linear-gradient(blue,red);height:20px;margin:10px",
    );
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    let bb = dom.world().get::<&LayoutBox>(body).unwrap().border_box();
    assert_eq!(
        fills(&list),
        [(Rect::new(0., 0., 300., 200.), CssColor::RED)]
    );
    let areas: Vec<_> = list
        .iter()
        .filter_map(|item| match item {
            DisplayItem::LinearGradient { painting_area, .. } => Some(*painting_area),
            _ => None,
        })
        .collect();
    assert_eq!(areas, [bb]);
}

#[test]
fn root_display_none_prevents_body_background() {
    let (mut dom, _, _) = document("display:none", "background:red");
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    assert!(fills(&list).is_empty());
}
