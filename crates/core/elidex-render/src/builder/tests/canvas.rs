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
    dl.grouped_items()
        .filter_map(|(item, _)| match item {
            DisplayItem::SolidRect { rect, color }
            | DisplayItem::RoundedRect { rect, color, .. } => Some((*rect, *color)),
            _ => None,
        })
        .collect()
}

#[test]
fn zero_opacity_groups_descendant_text() {
    check_paragraph_group("0");
}

#[test]
fn half_opacity_groups_descendant_text() {
    check_paragraph_group("0.5");
}

fn check_paragraph_group(opacity: &str) {
    let paragraph = |alpha: &str| {
        let (mut dom, _, body) = document("", "");
        let div = child(
            &mut dom,
            body,
            "div",
            &format!("display:block;opacity:{alpha}"),
        );
        let families = TEST_FONT_FAMILIES.join(", ");
        let p = child(
            &mut dom,
            div,
            "p",
            &format!("display:block;color:red;font-family:{families}"),
        );
        let text = dom.create_text_ownerless_fixture("text");
        assert!(dom.append_child(p, text));
        let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
        let rect = dom.world().get::<&LayoutBox>(p).unwrap().content;
        assert_eq!(
            elidex_layout::hit_test(&dom, rect.center())
                .unwrap()
                .target
                .entity(),
            p
        );
        list
    };
    let control = paragraph("1");
    let [DisplayItem::Text { color, glyphs, .. }] = super::viewport_items(&control) else {
        panic!("expected only paragraph text in the opaque control");
    };
    assert_eq!(*color, CssColor::RED);
    assert!(!glyphs.is_empty());

    // CSS Color 4 §3.3: the div contributes a group around the paragraph.
    // The text retains its own color even when the group is transparent.
    let list = paragraph(opacity);
    let [DisplayItem::PushOpacity { alpha }, DisplayItem::Text {
        color,
        glyphs: grouped,
        ..
    }, DisplayItem::PopOpacity] = super::viewport_items(&list)
    else {
        panic!(
            "opacity {opacity}: expected a group around the text, got {} items",
            list.len()
        );
    };
    assert_eq!(*color, CssColor::RED);
    assert_eq!(grouped, glyphs);
    assert_eq!(*alpha, opacity.parse::<f32>().unwrap());
}

#[test]
fn root_opacity_applies_once_to_either_canvas_source() {
    let viewport = Size::new(300., 200.);
    for opacity in [0., 0.5, 1.] {
        for (root, body) in [
            ("background:red", ""),
            ("", "background:red;opacity:0.25;height:20px"),
        ] {
            let (mut dom, _, _) = document(&format!("opacity:{opacity};{root}"), body);
            let list = screen(&mut dom, viewport, Vector::<f32>::ZERO);
            assert_eq!(
                fills(&list),
                [(Rect::from_origin_size(Point::ZERO, viewport), CssColor::RED)]
            );
            if opacity < 1.0 {
                assert!(
                    matches!(list.0.as_slice(), [DisplayItem::PushOpacity { alpha }, DisplayItem::SolidRect { .. }, .., DisplayItem::PopOpacity] if *alpha == opacity)
                );
            } else {
                assert!(matches!(
                    list.0.first(),
                    Some(DisplayItem::SolidRect { .. })
                ));
            }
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
        matches!(list.0.as_slice(), [DisplayItem::SolidRect { .. }, DisplayItem::PushScrollOffset {owner:None,..}, DisplayItem::LinearGradient { painting_area, .. }, DisplayItem::PopScrollOffset, DisplayItem::PushScrollOffset {owner:None,..}, DisplayItem::PopScrollOffset] if *painting_area == canvas)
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
    let [DisplayItem::PushScrollOffset { scroll_offset, .. }, DisplayItem::LinearGradient {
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
    use elidex_ecs::ImageData;
    let (mut dom, root, body) = document(
        "margin:10px; padding:12px; height:1000px; color:red",
        "height:20px; margin:4px; color:blue; background-image:linear-gradient(currentcolor,blue),url(tile.png); background-origin:content-box; background-size:10px 20px; background-position:right bottom; background-repeat:no-repeat; background-attachment:fixed,scroll",
    );
    let image = ImageData {
        pixels: vec![255u8; 4].into(),
        width: 1,
        height: 1,
    };
    dom.set_background_images_fixture(body, vec![None, Some(image)]);
    let viewport = Size::new(300., 200.);
    let scroll = Vector::new(0., 850.);
    let list = screen(&mut dom, viewport, scroll);
    let origin = dom
        .screen_geometry()
        .unwrap()
        .principal_fragment(root)
        .unwrap()
        .content;
    let [DisplayItem::PushScrollOffset { scroll_offset, .. }, DisplayItem::Image {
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
        "opacity:.5",
        "height:10px;background-image:linear-gradient(red,blue);background-size:4px 4px",
    );
    let size = Size::new(80., 50.);
    let inner = screen(&mut sub, size, Vector::<f32>::ZERO);
    let (mut dom, _, body) = document("", "");
    let frame = child(
        &mut dom,
        body,
        "iframe",
        "display:block;width:80px;height:50px;margin:15px;opacity:.25",
    );
    let data = elidex_ecs::IframeData::default();
    dom.world_mut().insert_one(frame, data).unwrap();
    let doc = dom.get_parent(dom.get_parent(body).unwrap()).unwrap();
    dom.activate_iframe_containers(doc);
    let outer = screen(&mut dom, Size::new(320., 240.), Vector::<f32>::ZERO);
    assert!(!outer
        .iter()
        .any(|i| matches!(i, DisplayItem::LinearGradient { .. })));
    let (navigable, offset, clip) = outer
        .grouped_items()
        .find_map(|(i, groups)| match i {
            DisplayItem::Frame {
                navigable,
                offset,
                clip,
            } => {
                assert_eq!(groups, [0.25]);
                Some((navigable, *offset, *clip))
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(Some(navigable), dom.iframe_navigable(frame).as_ref());
    assert_eq!(clip, Rect::from_origin_size(offset, size));
    assert!(
        matches!(inner.0.as_slice(), [DisplayItem::PushOpacity{alpha:0.5},DisplayItem::PushScrollOffset{owner:None,..},DisplayItem::LinearGradient{painting_area,..},DisplayItem::PopScrollOffset,DisplayItem::PushScrollOffset{owner:None,..},DisplayItem::PopScrollOffset,DisplayItem::PopOpacity] if *painting_area == Rect::from_origin_size(Point::ZERO,size))
    );
}

#[test]
fn root_display_none_prevents_body_background() {
    let (mut dom, _, _) = document("display:none", "background:red");
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    assert!(fills(&list).is_empty());
}

#[test]
fn inline_opacity_spans_sibling_runs_and_their_decorations() {
    let (mut dom, _, body) = document("", "");
    let families = TEST_FONT_FAMILIES.join(", ");
    let block = child(
        &mut dom,
        body,
        "div",
        &format!("font-family:{families};display:block;opacity:.75"),
    );
    let span = child(&mut dom, block, "span", "opacity:.5");
    for color in ["red", "blue"] {
        let inner = child(
            &mut dom,
            span,
            "span",
            &format!("color:{color};text-decoration:underline"),
        );
        let text = dom.create_text_ownerless_fixture("text");
        assert!(dom.append_child(inner, text));
    }
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    let [DisplayItem::PushOpacity { alpha: 0.75 }, DisplayItem::PushOpacity { alpha: 0.5 }, content @ .., DisplayItem::PopOpacity, DisplayItem::PopOpacity] =
        super::viewport_items(&list)
    else {
        panic!("{list:?}")
    };
    assert_eq!(
        content
            .iter()
            .filter(|i| matches!(i, DisplayItem::Text { .. }))
            .count(),
        2
    );
    assert_eq!(
        content
            .iter()
            .filter(|i| matches!(i, DisplayItem::SolidRect { .. }))
            .count(),
        2
    );
    assert_eq!(content.len(), 4);
}

#[test]
fn scroll_patch_keeps_root_and_fixed_descendant_in_one_group() {
    let (mut dom, _, body) = document("opacity:.5;background:red", "");
    let container = child(
        &mut dom,
        body,
        "div",
        "display:block;opacity:.25;overflow:hidden;height:20px;background:rgba(0,0,255,.5)",
    );
    child(
        &mut dom,
        container,
        "div",
        "position:fixed;display:block;top:100px;width:20px;height:20px;background:red",
    );
    let mut list = screen(&mut dom, Size::new(300., 200.), Vector::new(0., 20.));
    let offset = Vector::new(0., 30.);
    list.update_scroll_offset(None, offset);
    let mut stack = Vec::new();
    let mut count = 0;
    let mut scrolling = Vec::new();
    for item in &list.0 {
        match item {
            DisplayItem::PushOpacity { alpha } => stack.push(*alpha),
            DisplayItem::PopOpacity => {
                stack.pop().unwrap();
            }
            DisplayItem::PushClip { .. } => stack.push(-1.),
            DisplayItem::PopClip => assert_eq!(stack.pop(), Some(-1.)),
            DisplayItem::PushScrollOffset {
                owner,
                scroll_offset,
            } => {
                let expected = if owner.is_some() {
                    assert_eq!(*owner, Some(container));
                    Vector::<f32>::ZERO
                } else {
                    offset
                };
                assert_eq!(*scroll_offset, expected);
                scrolling.push(*owner);
            }
            DisplayItem::PopScrollOffset => {
                scrolling.pop().unwrap();
            }
            DisplayItem::SolidRect { color, .. } => {
                match count {
                    0 => assert_eq!(stack, [0.5]),
                    1 => {
                        assert_eq!(scrolling, [None]);
                        assert_eq!(stack, [0.5, 0.25]);
                        assert_eq!(*color, CssColor::new(0, 0, 255, 128));
                    }
                    2 => {
                        assert!(scrolling.is_empty());
                        assert_eq!(stack, [0.5, 0.25]);
                        assert_eq!(*color, CssColor::RED);
                    }
                    _ => panic!("unexpected paint"),
                }
                count += 1;
            }
            _ => panic!("{item:?}"),
        }
    }
    assert_eq!(count, 3);
    assert!(scrolling.is_empty());
    assert!(stack.is_empty());
}

#[test]
fn list_marker_and_background_are_in_the_same_group() {
    let (mut dom, _, body) = document("", "");
    child(
        &mut dom,
        body,
        "li",
        "display:list-item;list-style-type:disc;background:red;opacity:.5;height:20px",
    );
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    assert!(
        matches!(
            super::viewport_items(&list),
            [
                DisplayItem::PushOpacity { alpha: 0.5 },
                DisplayItem::RoundedRect { .. },
                DisplayItem::SolidRect { .. },
                DisplayItem::PopOpacity
            ]
        ),
        "{list:?}"
    );
}

#[test]
fn opacity_cell_leaves_track_backgrounds_in_their_ancestor_groups() {
    for alpha in [0., 0.5] {
        let (mut dom, _, body) = document("", "");
        let table = child(&mut dom, body, "div", "display:table;width:100px");
        let group = child(
            &mut dom,
            table,
            "div",
            "display:table-row-group;background:white;opacity:.25",
        );
        let row = child(
            &mut dom,
            group,
            "div",
            "display:table-row;background:red;opacity:.75",
        );
        child(
            &mut dom,
            row,
            "div",
            &format!("display:table-cell;height:20px;background:blue;opacity:{alpha}"),
        );
        let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
        let layers: Vec<_> = list
            .grouped_items()
            .filter_map(|(item, groups)| match item {
                DisplayItem::SolidRect { color, .. } => Some((*color, groups)),
                _ => None,
            })
            .collect();
        assert_eq!(
            layers,
            [
                (CssColor::WHITE, vec![0.25]),
                (CssColor::RED, vec![0.25, 0.75]),
                (CssColor::BLUE, vec![0.25, 0.75, alpha]),
            ]
        );
    }
}

#[test]
fn opacity_siblings_share_one_fractional_overflow_clip() {
    let (mut dom, _, body) = document("", "");
    let outer = child(
        &mut dom,
        body,
        "div",
        "display:block;width:20.5px;height:20px;overflow:hidden",
    );
    for extra in ["opacity:.5", "margin-top:-20px;position:relative"] {
        child(
            &mut dom,
            outer,
            "div",
            &format!("display:block;width:30px;height:20px;background:red;{extra}"),
        );
    }
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    assert_eq!(fills(&list).len(), 2);
    assert_eq!(
        list.0
            .iter()
            .filter(|item| matches!(item, DisplayItem::PushClip { .. }))
            .count(),
        1,
        "{list:?}"
    );
}

#[test]
fn opacity_row_keeps_the_group_background_below_all_cells() {
    for alpha in [0., 0.5] {
        for collapse in ["collapse", "separate"] {
            let (mut dom, _, body) = document("", "");
            let table = child(
                &mut dom,
                body,
                "div",
                &format!("display:table;width:120px;border-collapse:{collapse}"),
            );
            let group = child(
                &mut dom,
                table,
                "div",
                "display:table-row-group;background:red",
            );
            let row = child(
                &mut dom,
                group,
                "div",
                &format!("display:table-row;opacity:{alpha};background:blue"),
            );
            for extra in [
                "",
                "position:relative;transform:translateX(2px);opacity:0",
                "empty-cells:hide",
            ] {
                child(
                    &mut dom,
                    row,
                    "div",
                    &format!("display:table-cell;height:20px;width:30px;{extra}"),
                );
            }
            let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
            let count = if collapse == "collapse" { 3 } else { 2 };
            let mut expected = vec![(CssColor::RED, vec![]); count];
            expected.extend(vec![(CssColor::BLUE, vec![alpha]); count]);
            let fills: Vec<_> = list
                .grouped_items()
                .filter_map(|(item, groups)| match item {
                    DisplayItem::SolidRect { color, .. } => Some((*color, groups)),
                    _ => None,
                })
                .collect();
            assert_eq!(fills, expected, "{collapse}, {alpha}");
        }
    }
}

#[test]
fn row_group_fill_keeps_cell_transform_and_clip_when_absolute_content_escapes() {
    let (mut dom, _, body) = document("", "");
    let clip = child(
        &mut dom,
        body,
        "div",
        "display:block;overflow:hidden;width:100px;height:30px",
    );
    let table = child(&mut dom, clip, "div", "display:table;width:100px");
    let group = child(
        &mut dom,
        table,
        "div",
        "display:table-row-group;background:red",
    );
    let row = child(&mut dom, group, "div", "display:table-row;opacity:0");
    child(
        &mut dom,
        row,
        "div",
        "display:table-cell;height:20px;transform:translateX(2px)",
    );
    let cell = child(&mut dom, row, "div", "display:table-cell;height:20px");
    child(
        &mut dom,
        cell,
        "div",
        "position:absolute;left:200px;top:0;width:10px;height:10px;background:blue",
    );
    let list = screen(&mut dom, Size::new(300., 200.), Vector::<f32>::ZERO);
    let mut stack = Vec::new();
    let mut fills = Vec::new();
    for item in list.iter() {
        match item {
            DisplayItem::PushClip { .. } => stack.push("clip"),
            DisplayItem::PushTransform { .. } => stack.push("transform"),
            DisplayItem::PushOpacity { alpha } => {
                assert_eq!(*alpha, 0.);
                stack.push("row");
            }
            DisplayItem::PopClip => assert_eq!(stack.pop(), Some("clip")),
            DisplayItem::PopTransform => assert_eq!(stack.pop(), Some("transform")),
            DisplayItem::PopOpacity => assert_eq!(stack.pop(), Some("row")),
            DisplayItem::SolidRect { color, .. } => fills.push((*color, stack.clone())),
            _ => {}
        }
    }
    assert!(stack.is_empty());
    assert_eq!(
        fills,
        [
            (CssColor::RED, vec!["clip", "transform"]),
            (CssColor::RED, vec!["clip"]),
            (CssColor::BLUE, vec!["row"]),
        ]
    );
}

mod selection;
