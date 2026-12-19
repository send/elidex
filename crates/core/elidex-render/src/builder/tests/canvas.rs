//! CSS Backgrounds 3 §2.11. Exercise the screen layout and display list together.

use super::*;
use elidex_ecs::{BackgroundImages, Entity, ImageData};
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
fn propagated_image_positions_against_root_and_keeps_its_slot() {
    let (mut dom, root, body) = document(
        "margin:12px; width:160px; height:100px",
        "background:none, url(a.png) center / 50% 20px no-repeat red; height:30px",
    );
    let data = ImageData {
        pixels: Arc::new(vec![255; 4]),
        width: 1,
        height: 1,
    };
    dom.world_mut()
        .insert_one(
            body,
            BackgroundImages {
                layers: vec![None, Some(Arc::new(data))],
            },
        )
        .unwrap();
    let mut list = screen(&mut dom, Size::new(300., 200.), Vector::new(0., 5.));
    let area = dom.world().get::<&LayoutBox>(root).unwrap().padding_box();
    list.update_scroll_offset(Vector::new(0., 8.));
    assert!(matches!(
        list.iter().next(),
        Some(DisplayItem::SolidRect {
            color: CssColor::RED,
            ..
        })
    ));
    let images: Vec<_> = list
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Image {
                painting_area,
                position,
                size,
                ..
            } => Some((*painting_area, *position, *size)),
            _ => None,
        })
        .collect();
    assert_eq!(
        images,
        [(
            Rect::new(0., 0., 300., 200.),
            Point::new(area.origin.x + 40., area.origin.y + 40.),
            Size::new(80., 20.)
        )]
    );
}

#[test]
fn root_display_none_prevents_body_background() {
    let (mut dom, _, _) = document("display:none", "background:red");
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    assert!(fills(&list).is_empty());
}

#[test]
fn gradient_uses_root_geometry_over_scrollable_canvas() {
    let (mut dom, root, _) = document(
        "margin:10px; height:80px",
        "background:linear-gradient(red,blue); height:400px",
    );
    let list = screen(&mut dom, Size::new(300., 200.), Vector::new(0., 5.));
    let area = dom.world().get::<&LayoutBox>(root).unwrap().padding_box();
    let gradients: Vec<_> = list
        .iter()
        .filter_map(|item| match item {
            DisplayItem::LinearGradient {
                painting_area,
                positioning_area,
                ..
            } => Some((*painting_area, *positioning_area)),
            _ => None,
        })
        .collect();
    assert_eq!(gradients.len(), 1);
    assert_eq!(gradients[0].1, area);
    assert!(gradients[0].0.bottom() >= 400.);
}

#[test]
fn fixed_canvas_image_uses_viewport_outside_scroll_translation() {
    let (mut dom, _, _) = document(
        "height:70px; background:linear-gradient(red, blue) fixed",
        "height:400px",
    );
    let list = screen(&mut dom, Size::new(300., 200.), Vector::new(0., 15.));
    let mut depth = 0;
    let mut count = 0;
    for item in list.iter() {
        match item {
            DisplayItem::PushScrollOffset { .. } => depth += 1,
            DisplayItem::PopScrollOffset => depth -= 1,
            DisplayItem::LinearGradient {
                painting_area,
                positioning_area,
                ..
            } => {
                assert_eq!(depth, 0);
                assert_eq!(*painting_area, Rect::new(0., 0., 300., 200.));
                assert_eq!(painting_area, positioning_area);
                count += 1;
            }
            _ => {}
        }
    }
    assert_eq!((depth, count), (0, 1));
}
