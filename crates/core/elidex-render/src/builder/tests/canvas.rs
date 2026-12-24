//! CSS Backgrounds 3 §2.11. Exercise the screen layout and display list together.

use super::*;
use elidex_ecs::Entity;
use elidex_plugin::{BoxModel, ComputedStyle, CssColor, Display, LayoutBox, Point, Size};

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
fn root_opacity_applies_once_to_either_canvas_source() {
    let viewport = Size::new(300., 200.);
    for (opacity, alpha) in [(0., 0), (0.5, 128), (1., 255)] {
        for (root, body) in [
            ("background:red", ""),
            ("", "background:red;opacity:0.25;height:20px"),
        ] {
            let (mut dom, _, _) = document(&format!("opacity:{opacity};{root}"), body);
            let list = screen(&mut dom, viewport, Vector::<f32>::ZERO);
            let expected = (alpha != 0).then(|| {
                (
                    Rect::from_origin_size(Point::ZERO, viewport),
                    CssColor::new(255, 0, 0, alpha),
                )
            });
            assert_eq!(
                fills(&list),
                expected.as_slice(),
                "root {root}, opacity {opacity}"
            );
        }
    }
}

#[test]
fn body_row_only_paints_its_color_when_the_root_supplies_the_canvas() {
    let red = CssColor::new(255, 0, 0, 128);
    let canvas = Rect::new(0., 0., 300., 200.);
    for root in ["", "background:blue"] {
        let (mut dom, _, body) = document(
            &format!("display:table;width:100px;{root}"),
            "display:table-row;background-color:rgba(255,0,0,0.5);background-image:linear-gradient(blue,red)",
        );
        let cell = child(&mut dom, body, "div", "display:table-cell;height:20px");
        let list = screen(&mut dom, canvas.size, Vector::<f32>::ZERO);
        let part = dom
            .screen_geometry()
            .unwrap()
            .principal_fragment(cell)
            .unwrap()
            .border_box();
        assert!(part.size.width > 0. && part.size.height > 0.);
        let areas: Vec<_> = list
            .iter()
            .filter_map(|item| match item {
                DisplayItem::LinearGradient { painting_area, .. } => Some(*painting_area),
                _ => None,
            })
            .collect();
        assert_eq!(areas, [if root.is_empty() { canvas } else { part }]);
        if root.is_empty() {
            assert_eq!(fills(&list), [(canvas, red)]);
        } else {
            assert_eq!(fills(&list), [(canvas, CssColor::BLUE), (part, red)]);
        }
    }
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
    let (mut dom, root, first) = document(
        "",
        "display:none; background:red; background-image:linear-gradient(red,blue)",
    );
    let second = child(&mut dom, root, "body", "background:blue;height:20px");
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    assert_eq!(
        dom.world().get::<&ComputedStyle>(first).unwrap().display,
        Display::None
    );
    let bb = dom.world().get::<&LayoutBox>(second).unwrap().border_box();
    assert_eq!(fills(&list), [(bb, CssColor::BLUE)]);
    assert!(!list
        .iter()
        .any(|item| matches!(item, DisplayItem::LinearGradient { .. })));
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
fn canvas_image_and_color_propagate_together() {
    let (mut dom, _, _) = document(
        "",
        "background-color:red;background-image:linear-gradient(blue,red);height:20px;margin:10px",
    );
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    let canvas = Rect::new(0., 0., 300., 200.);
    assert_eq!(fills(&list), [(canvas, CssColor::RED)]);
    assert!(
        matches!(list.0.as_slice(), [DisplayItem::SolidRect { .. }, DisplayItem::LinearGradient { painting_area, .. }] if *painting_area == canvas)
    );
}

#[test]
fn canvas_image_repeats_from_the_root_box_through_the_margin_after_scroll() {
    let (mut dom, root, _) = document(
        "margin:13px; height:1400px; background-image:linear-gradient(red, blue); background-size:20px 30px; border-radius:9px",
        "",
    );
    let viewport = Size::new(300., 200.);
    let scroll = Vector::new(0., 901.);
    let list = screen(&mut dom, viewport, scroll);
    let origin = dom
        .screen_geometry()
        .unwrap()
        .principal_fragment(root)
        .unwrap()
        .padding_box()
        .origin;
    assert!(origin.x > 0.);
    let [DisplayItem::PushScrollOffset { scroll_offset }, DisplayItem::LinearGradient {
        painting_area,
        pattern,
        ..
    }, DisplayItem::PopScrollOffset, DisplayItem::PushScrollOffset { .. }, DisplayItem::PopScrollOffset] =
        list.0.as_slice()
    else {
        panic!("{list:?}")
    };
    assert_eq!(*scroll_offset, scroll);
    assert_eq!(*painting_area, Rect::new(0., 0., 300., origin.y + 1400.));
    assert_eq!(pattern.tile.origin, origin);
    assert_eq!(pattern.step, Size::new(20., 30.));
    assert_eq!(pattern.radii, [0.; 4]);
}

#[test]
fn canvas_image_uses_body_resources_and_root_geometry_in_layer_order() {
    use elidex_ecs::{BackgroundImages, ImageData};
    let (mut dom, root, body) = document(
        "margin:10px; padding:12px; height:1000px; color:red",
        "height:20px; margin:4px; color:blue; background-image:linear-gradient(currentcolor,blue),url(tile.png); background-origin:content-box; background-size:10px 20px; background-position:right bottom; background-repeat:no-repeat; background-attachment:fixed,scroll",
    );
    let image = std::sync::Arc::new(ImageData {
        pixels: vec![255u8; 4].into(),
        width: 1,
        height: 1,
    });
    dom.world_mut()
        .insert_one(
            body,
            BackgroundImages {
                layers: vec![None, Some(image)],
            },
        )
        .unwrap();
    let viewport = Size::new(300., 200.);
    let scroll = Vector::new(0., 850.);
    let list = screen(&mut dom, viewport, scroll);
    let origin = dom
        .screen_geometry()
        .unwrap()
        .principal_fragment(root)
        .unwrap()
        .content;
    let [DisplayItem::PushScrollOffset { scroll_offset }, DisplayItem::Image {
        painting_area,
        pattern: url,
        ..
    }, DisplayItem::PopScrollOffset, DisplayItem::LinearGradient {
        pattern: fixed,
        stops,
        ..
    }, DisplayItem::PushScrollOffset { .. }, DisplayItem::PopScrollOffset] = list.0.as_slice()
    else {
        panic!("{list:?}")
    };
    assert_eq!(*scroll_offset, scroll);
    assert_eq!(
        *painting_area,
        Rect::new(0., 0., 300., origin.bottom() + 12.)
    );
    assert_eq!(
        url.tile,
        Rect::new(origin.right() - 10., origin.bottom() - 20., 10., 20.)
    );
    assert_eq!(fixed.tile, Rect::new(290., 180., 10., 20.));
    assert_eq!(stops[0].1, CssColor::RED);
}

#[test]
fn canvas_image_is_confined_to_its_frame() {
    let (mut sub, _, _) = document(
        "",
        "height:10px;background-image:linear-gradient(red,blue);background-size:4px 4px",
    );
    let size = Size::new(80., 50.);
    let inner = screen(&mut sub, size, Vector::<f32>::ZERO);
    let (mut dom, _, body) = document("", "");
    let frame = child(
        &mut dom,
        body,
        "iframe",
        "display:block;width:80px;height:50px;margin:15px",
    );
    dom.world_mut()
        .insert_one(frame, crate::IframeDisplayList(std::sync::Arc::new(inner)))
        .unwrap();
    let outer = screen(&mut dom, Size::new(320., 240.), Vector::<f32>::ZERO);
    assert!(!outer
        .iter()
        .any(|i| matches!(i, DisplayItem::LinearGradient { .. })));
    let (offset, clip, list) = outer
        .iter()
        .find_map(|i| match i {
            DisplayItem::SubDisplayList { offset, clip, list } => Some((*offset, *clip, list)),
            _ => None,
        })
        .unwrap();
    assert_eq!(clip, Rect::from_origin_size(offset, size));
    assert!(
        matches!(list.0.as_slice(), [DisplayItem::LinearGradient{painting_area,..}] if *painting_area == Rect::from_origin_size(Point::ZERO,size))
    );
}

#[test]
fn root_display_none_prevents_body_background() {
    let (mut dom, _, _) = document("display:none", "background:red");
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    assert!(fills(&list).is_empty());
}
