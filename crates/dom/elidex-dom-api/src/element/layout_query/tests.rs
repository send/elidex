use super::*;
use elidex_ecs::Attributes;
use elidex_plugin::Display;

#[test]
fn inline_client_metrics_are_zero() {
    let mut dom = EcsDom::new();
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.screen_layout_pass(|d| {
        assert!(d.put_output(
            span,
            elidex_ecs::NonAtomicInlineBox,
            elidex_ecs::Placement::Definitive
        ));
        let lb = LayoutBox {
            content: elidex_plugin::Rect::new(0., 0., 21., 12.),
            border: elidex_plugin::EdgeSizes::new(1., 2., 3., 4.),
            ..Default::default()
        };
        assert!(d.put_output(span, lb, elidex_ecs::Placement::Definitive));
    });
    assert!(client_box(&dom, span).is_none());
}

#[test]
fn border_box_from_layout_box() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(root, div);

    let lb = LayoutBox {
        content: elidex_plugin::Rect::new(10.0, 20.0, 100.0, 50.0),
        padding: elidex_plugin::EdgeSizes::new(5.0, 5.0, 5.0, 5.0),
        border: elidex_plugin::EdgeSizes::new(2.0, 2.0, 2.0, 2.0),
        ..Default::default()
    };
    dom.screen_layout_pass(|d| assert!(d.put_output(div, lb, elidex_ecs::Placement::Definitive)));
    let bb = first_border_box(&dom, div).unwrap();
    let (x, y, w, h) = (bb.origin.x, bb.origin.y, bb.size.width, bb.size.height);
    // border_box = content expanded by padding, then by border
    // content: (10, 20, 100, 50)
    // padding_box: (5, 15, 110, 60)
    // border_box: (3, 13, 114, 64)
    assert!((x - 3.0).abs() < f32::EPSILON);
    assert!((y - 13.0).abs() < f32::EPSILON);
    assert!((w - 114.0).abs() < f32::EPSILON);
    assert!((h - 64.0).abs() < f32::EPSILON);
}

/// CSSOM View §6: the rectangle is relative to the viewport. A box moves with the scroll
/// offsets of what contains it.
#[test]
fn only_containing_boxes_scroll_a_box() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let mut add_as = |display, parent, position, has_transform| {
        let node = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(parent, node));
        let style = ComputedStyle {
            display,
            position,
            has_transform,
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(node, style);
        node
    };
    let boxless = add_as(Display::Contents, root, Position::Fixed, false);
    let mut add = |parent, position, turned| add_as(Display::Block, parent, position, turned);
    let in_boxless = add(boxless, Position::Static, false);
    let fixed = add(root, Position::Fixed, false);
    let in_fixed = add(fixed, Position::Static, false);
    let turned = add(root, Position::Static, true);
    let fixed_in_turned = add(turned, Position::Fixed, false);
    let owner = add(root, Position::Relative, false);
    let scroller = add(owner, Position::Static, false);
    let absolute = add(scroller, Position::Absolute, false);
    let in_absolute = add(absolute, Position::Static, false);
    let normal = add(scroller, Position::Relative, false);
    let in_page = add(root, Position::Absolute, false);
    for (node, y) in [(root, 50.0), (scroller, 7.0)] {
        let state = elidex_ecs::ScrollState {
            scroll_offset: elidex_plugin::Vector::new(0.0, y),
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(node, state);
    }
    let lb = LayoutBox {
        content: elidex_plugin::Rect::new(0.0, 60.0, 10.0, 10.0),
        ..Default::default()
    };
    for (what, node, top) in [
        ("fixed", fixed, 60),
        ("in a fixed box", in_fixed, 60),
        ("in a fixed node without a box", in_boxless, 10),
        ("fixed in a transformed box", fixed_in_turned, 10),
        ("absolute in a box further out", absolute, 10),
        ("in that absolute box", in_absolute, 10),
        ("in the scroller", normal, 3),
        ("absolute in the page", in_page, 10),
    ] {
        dom.screen_layout_pass(|d| {
            assert!(d.put_output(node, lb.clone(), elidex_ecs::Placement::Definitive));
        });
        let rect = GetBoundingClientRect.invoke(node, &[], &mut SessionCore::new(), &mut dom);
        let want = JsValue::String(format!("0,{top},10,10").into());
        assert_eq!(rect.unwrap(), want, "{what}");
    }
}

/// No box, no scroll: the rectangle is zero and the list is empty.
#[test]
fn a_node_without_a_box_has_no_rectangle_when_the_page_is_scrolled() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let state = elidex_ecs::ScrollState {
        scroll_offset: elidex_plugin::Vector::new(0.0, 50.0),
        ..Default::default()
    };
    let _ = dom.world_mut().insert_one(root, state);
    let new = |dom: &mut EcsDom| dom.create_element_ownerless_fixture("div", Attributes::default());
    let [in_page, detached, absolute] = [(); 3].map(|()| new(&mut dom));
    assert!(dom.append_child(root, in_page));
    let style = ComputedStyle {
        position: Position::Absolute,
        ..Default::default()
    };
    let _ = dom.world_mut().insert_one(absolute, style);
    for node in [in_page, detached, absolute] {
        let session = &mut SessionCore::new();
        let rect = GetBoundingClientRect.invoke(node, &[], session, &mut dom);
        assert_eq!(rect.unwrap(), JsValue::String("0,0,0,0".into()));
        let rects = GetClientRects.invoke(node, &[], session, &mut dom);
        assert_eq!(rects.unwrap(), JsValue::String("".into()));
    }
    place_boxes(&mut dom, &[in_page, detached, absolute]);
    let tops = [in_page, detached, absolute]
        .map(|n| bounding_client_rect(&mut SessionCore::new(), &mut dom, n).unwrap()[1]);
    assert_eq!(tops, [-50., 0., 0.]);
}

/// A slotted box is in the box around its slot (CSS Shadow 1 §4.1).
#[test]
fn a_scroller_around_a_slot_scrolls_the_slotted_box() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let new =
        |dom: &mut EcsDom, tag| dom.create_element_ownerless_fixture(tag, Attributes::default());
    let [host, scroller, child] = ["div"; 3].map(|tag| new(&mut dom, tag));
    let slot = new(&mut dom, "slot");
    assert!(dom.append_child(root, host));
    let shadow = dom.attach_shadow(host, elidex_ecs::ShadowRootMode::Open);
    assert!(dom.append_child(shadow.unwrap(), scroller));
    assert!(dom.append_child(scroller, slot));
    assert!(dom.append_child(host, child));
    let state = elidex_ecs::ScrollState {
        scroll_offset: elidex_plugin::Vector::new(2.0, 7.0),
        ..Default::default()
    };
    let _ = dom.world_mut().insert_one(scroller, state);
    place_boxes(&mut dom, &[child]);
    assert_eq!(
        bounding_client_rect(&mut SessionCore::new(), &mut dom, child).unwrap(),
        [-2., -7., 0., 0.]
    );
}

fn place_boxes(dom: &mut EcsDom, entities: &[Entity]) {
    dom.screen_layout_pass(|d| {
        for &node in entities {
            let lb = LayoutBox {
                ..Default::default()
            };
            assert!(d.put_output(node, lb, elidex_ecs::Placement::Definitive));
        }
    });
}

#[test]
fn offset_parent_finds_positioned_ancestor() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    let _ = dom.append_child(root, body);
    let positioned = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(body, positioned);
    let child = dom.create_element_ownerless_fixture("span", Attributes::default());
    let _ = dom.append_child(positioned, child);

    // Make positioned div have position: relative.
    let _ = dom.world_mut().insert_one(
        positioned,
        ComputedStyle {
            position: Position::Relative,
            ..Default::default()
        },
    );

    place_boxes(&mut dom, &[positioned, child]);
    let op = find_offset_parent(&mut dom, child);
    assert_eq!(op, Some(positioned));
}

#[test]
fn offset_parent_falls_back_to_body() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    assert!(dom.append_child(root, html));
    assert!(dom.append_child(html, body));
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(body, child);

    // A display:contents body has no box but still qualifies.
    place_boxes(&mut dom, &[child]);
    let op = find_offset_parent(&mut dom, child);
    assert_eq!(op, Some(body));
}

#[test]
fn offset_parent_table_fixed_and_transformed_cases() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut parent = doc;
    let [html, body, table, child] = ["html", "body", "table", "div"].map(|tag| {
        let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(parent, node));

        parent = node;
        node
    });
    place_boxes(&mut dom, &[html, body, child]);
    assert_eq!(find_offset_parent(&mut dom, child), Some(table));
    place_boxes(&mut dom, &[html, body, table, child]);
    assert_eq!(find_offset_parent(&mut dom, html), None);
    assert_eq!(find_offset_parent(&mut dom, body), None);
    assert_eq!(find_offset_parent(&mut dom, child), Some(table));
    dom.world_mut()
        .insert_one(
            child,
            ComputedStyle {
                position: Position::Absolute,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(find_offset_parent(&mut dom, child), Some(body));
    dom.world_mut()
        .insert_one(
            child,
            ComputedStyle {
                position: Position::Fixed,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(find_offset_parent(&mut dom, child), None);
    dom.world_mut()
        .insert_one(
            table,
            ComputedStyle {
                has_transform: true,
                display: Display::Table,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(find_offset_parent(&mut dom, child), Some(table));
}

#[test]
fn offset_parent_never_exposes_a_closed_slot_ancestor() {
    use elidex_ecs::ShadowRootMode;
    for mode in [ShadowRootMode::Open, ShadowRootMode::Closed] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let host = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(doc, host));
        let shadow = dom.attach_shadow(host, mode).unwrap();
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
        let child = dom.create_element_ownerless_fixture("span", Attributes::default());
        assert!(dom.append_child(shadow, parent));
        assert!(dom.append_child(parent, slot));
        assert!(dom.append_child(host, child));
        place_boxes(&mut dom, &[parent, child]);
        dom.world_mut()
            .insert_one(
                parent,
                ComputedStyle {
                    position: Position::Relative,
                    display: Display::Block,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            find_offset_parent(&mut dom, child),
            (mode == ShadowRootMode::Open).then_some(parent)
        );
    }
}

#[test]
fn client_edges_use_computed_widths_even_when_the_row_box_omits_borders() {
    let mut dom = EcsDom::new();
    let row = dom.create_element_ownerless_fixture("tr", Attributes::default());
    let mut style = ComputedStyle {
        display: Display::TableRow,
        ..Default::default()
    };
    style.border_top.width = 3.;
    style.border_left.width = 4.;
    dom.world_mut().insert_one(row, style).unwrap();
    place_boxes(&mut dom, &[row]);
    let mut session = SessionCore::new();
    assert_eq!(
        GetClientTop
            .invoke(row, &[], &mut session, &mut dom)
            .unwrap(),
        JsValue::Number(3.)
    );
    assert_eq!(
        GetClientLeft
            .invoke(row, &[], &mut session, &mut dom)
            .unwrap(),
        JsValue::Number(4.)
    );
}

#[test]
fn client_top_returns_border_width() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(root, div);

    let lb = LayoutBox {
        border: elidex_plugin::EdgeSizes::new(3.0, 2.0, 1.0, 4.0),
        ..Default::default()
    };
    dom.screen_layout_pass(|d| {
        assert!(d.put_output(div, lb, elidex_ecs::Placement::Definitive));
    });

    let mut session = SessionCore::new();
    let result = GetClientTop
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::Number(3.0));
}

#[test]
fn dom_rect_value_format() {
    let rect = JsValue::String(rects::encode([10.0, 20.0, 100.0, 50.0]).into());
    if let JsValue::String(s) = rect {
        // Comma-separated format: "x,y,width,height"
        let s = s.to_scalar();
        let parts: Vec<&str> = s.split(',').collect();
        assert_eq!(parts.len(), 4);
        assert!((parts[0].parse::<f32>().unwrap() - 10.0).abs() < f32::EPSILON);
        assert!((parts[1].parse::<f32>().unwrap() - 20.0).abs() < f32::EPSILON);
        assert!((parts[2].parse::<f32>().unwrap() - 100.0).abs() < f32::EPSILON);
        assert!((parts[3].parse::<f32>().unwrap() - 50.0).abs() < f32::EPSILON);
    } else {
        panic!("Expected string");
    }
}

#[test]
fn get_bounding_client_rect_subtracts_scroll() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(root, parent);
    let child = dom.create_element_ownerless_fixture("span", Attributes::default());
    let _ = dom.append_child(parent, child);

    // Give child a layout box at document position (100, 200).
    let lb = LayoutBox {
        content: elidex_plugin::Rect::new(100.0, 200.0, 50.0, 30.0),
        ..Default::default()
    };
    dom.screen_layout_pass(|d| assert!(d.put_output(child, lb, elidex_ecs::Placement::Definitive)));

    // Add a ScrollState to the parent with offset (10, 20).
    let scroll = elidex_ecs::ScrollState {
        scroll_offset: elidex_plugin::Vector::new(10.0, 20.0),
        ..Default::default()
    };
    let _ = dom.world_mut().insert_one(parent, scroll);

    let mut session = SessionCore::new();
    let result = GetBoundingClientRect
        .invoke(child, &[], &mut session, &mut dom)
        .unwrap();
    if let JsValue::String(s) = result {
        let s = s.to_scalar();
        let parts: Vec<f32> = s.split(',').map(|p| p.parse().unwrap()).collect();
        // x = 100 - 10 = 90, y = 200 - 20 = 180
        assert!((parts[0] - 90.0).abs() < f32::EPSILON);
        assert!((parts[1] - 180.0).abs() < f32::EPSILON);
    } else {
        panic!("Expected string");
    }
}

#[test]
fn get_client_rects_returns_single_rect() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(root, div);

    let lb = LayoutBox {
        content: elidex_plugin::Rect::new(10.0, 20.0, 100.0, 50.0),
        ..Default::default()
    };
    dom.screen_layout_pass(|d| assert!(d.put_output(div, lb, elidex_ecs::Placement::Definitive)));

    let mut session = SessionCore::new();
    let result = GetClientRects
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    // Should return same format as getBoundingClientRect.
    if let JsValue::String(s) = result {
        let s = s.to_scalar();
        let parts: Vec<f32> = s.split(',').map(|p| p.parse().unwrap()).collect();
        assert_eq!(parts.len(), 4);
    } else {
        panic!("Expected string");
    }
}

fn place_scroll_boxes(dom: &mut EcsDom, port: Entity, child: Entity, viewport: Rect, target: Rect) {
    dom.screen_layout_pass(|d| {
        for (node, content) in [(port, viewport), (child, target)] {
            let lb = LayoutBox {
                content,
                ..Default::default()
            };
            assert!(d.put_output(node, lb, elidex_ecs::Placement::Definitive));
        }
    });
}

#[test]
fn scroll_into_view_adjusts_scroll_state() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let scroller = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(root, scroller);
    let child = dom.create_element_ownerless_fixture("span", Attributes::default());
    let _ = dom.append_child(scroller, child);

    // Scroller at (0, 0) with 400x300 border box, child at (50, 200).
    place_scroll_boxes(
        &mut dom,
        scroller,
        child,
        elidex_plugin::Rect::new(0.0, 0.0, 400.0, 300.0),
        elidex_plugin::Rect::new(50.0, 200.0, 80.0, 20.0),
    );
    // scroll_size > client_size so max_scroll allows the target offsets.
    let _ = dom.world_mut().insert_one(
        scroller,
        elidex_ecs::ScrollState::new(800.0, 600.0, 400.0, 300.0),
    );

    let mut session = SessionCore::new();
    ScrollIntoView
        .invoke(child, &[], &mut session, &mut dom)
        .unwrap();

    let scroll = dom
        .world()
        .get::<&elidex_ecs::ScrollState>(scroller)
        .unwrap();
    // Inline nearest leaves the already visible child in place.
    assert_eq!(scroll.scroll_offset.x, 0.0);
    assert!((scroll.scroll_offset.y - 200.0).abs() < f32::EPSILON);
}

#[test]
fn scroll_into_view_block_end() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let scroller = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(root, scroller);
    let child = dom.create_element_ownerless_fixture("span", Attributes::default());
    let _ = dom.append_child(scroller, child);

    place_scroll_boxes(
        &mut dom,
        scroller,
        child,
        elidex_plugin::Rect::new(0.0, 0.0, 400.0, 300.0),
        elidex_plugin::Rect::new(0.0, 500.0, 80.0, 40.0),
    );
    let _ = dom.world_mut().insert_one(
        scroller,
        elidex_ecs::ScrollState::new(400.0, 800.0, 400.0, 300.0),
    );

    let mut session = SessionCore::new();
    // block: "end" → element bottom aligns with container bottom.
    ScrollIntoView
        .invoke(
            child,
            &[JsValue::String("end".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let scroll = dom
        .world()
        .get::<&elidex_ecs::ScrollState>(scroller)
        .unwrap();
    // target_y = (500 + 40) - 0 - 300 = 240
    assert!((scroll.scroll_offset.y - 240.0).abs() < f32::EPSILON);
}

#[test]
fn scroll_into_view_clamped_to_max() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let scroller = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(root, scroller);
    let child = dom.create_element_ownerless_fixture("span", Attributes::default());
    let _ = dom.append_child(scroller, child);

    place_scroll_boxes(
        &mut dom,
        scroller,
        child,
        elidex_plugin::Rect::new(0.0, 0.0, 400.0, 300.0),
        elidex_plugin::Rect::new(0.0, 900.0, 80.0, 20.0),
    );
    // max_scroll_y = 700 - 300 = 400
    let _ = dom.world_mut().insert_one(
        scroller,
        elidex_ecs::ScrollState::new(400.0, 700.0, 400.0, 300.0),
    );

    let mut session = SessionCore::new();
    ScrollIntoView
        .invoke(child, &[], &mut session, &mut dom)
        .unwrap();

    let scroll = dom
        .world()
        .get::<&elidex_ecs::ScrollState>(scroller)
        .unwrap();
    // Target would be 900, but clamped to max_scroll_y = 400.
    assert!((scroll.scroll_offset.y - 400.0).abs() < f32::EPSILON);
}

#[test]
fn lines_are_included_only_when_there_is_a_non_degenerate_rect() {
    let mut dom = EcsDom::new();
    let node = dom.create_element_ownerless_fixture("span", Attributes::default());
    let mut read = |lines| {
        dom.screen_layout_pass(|d| {
            assert!(d.put_output(
                node,
                InlineClientRects(lines),
                elidex_ecs::Placement::Definitive
            ));
        });
        bounding_client_rect(&mut SessionCore::new(), &mut dom, node).unwrap()
    };
    let point = Rect::new(-90., -90., 0., 0.);
    let line = Rect::new(-4., 0., 0., 3.);
    let flat = Rect::new(2., -1., 8., 0.);
    assert_eq!(read(vec![line, point, flat]), [-4., 0., 0., 3.]);
    assert_eq!(
        read(vec![point, line, flat, Rect::new(1., 1., 4., 4.)]),
        [-4., -1., 14., 6.]
    );
}

#[test]
fn each_fragment_is_transformed_before_the_union() {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(parent, child));
    let style = ComputedStyle {
        display: Display::Block,
        has_transform: true,
        transform: vec![elidex_plugin::TransformFunction::Matrix([
            1., 0., -1., 1., 0., 0.,
        ])],
        ..Default::default()
    };
    dom.world_mut().insert_one(parent, style).unwrap();
    dom.screen_layout_pass(|d| {
        assert!(d.put_output(
            parent,
            LayoutBox::default(),
            elidex_ecs::Placement::Definitive
        ));
        for (column, pos) in [(0, 0.), (1, 10.)] {
            let lb = LayoutBox {
                content: Rect::new(pos, pos, 3., 2.),
                ..Default::default()
            };
            d.fragment_tree_mut()
                .push_box(child, parent, column, (&lb).into(), true);
        }
    });
    let session = &mut SessionCore::new();
    assert_eq!(
        GetClientRects
            .invoke(child, &[], session, &mut dom)
            .unwrap(),
        JsValue::String("-2,0,5,2\n-2,10,5,2".into())
    );
    assert_eq!(
        GetBoundingClientRect
            .invoke(child, &[], session, &mut dom)
            .unwrap(),
        JsValue::String("-2,0,5,12".into())
    );
}

fn translated_lines(tx: f64, ty: f64) -> (EcsDom, Entity, Entity) {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(parent, child));
    let style = ComputedStyle {
        display: Display::Block,
        has_transform: true,
        transform: vec![elidex_plugin::TransformFunction::Matrix([
            1., 0., 0., 1., tx, ty,
        ])],
        ..Default::default()
    };
    dom.world_mut().insert_one(parent, style).unwrap();
    dom.screen_layout_pass(|d| {
        let lb = LayoutBox {
            content: Rect::new(0., 0., 10., 12.),
            ..Default::default()
        };
        assert!(d.put_output(parent, lb, elidex_ecs::Placement::Definitive));
        let lines = InlineClientRects(vec![Rect::new(0., 0., 4., 5.), Rect::new(0., 7., 8., 5.)]);
        assert!(d.put_output(child, lines, elidex_ecs::Placement::Definitive));
    });
    (dom, parent, child)
}

#[test]
fn large_translation_preserves_single_and_multiline_widths() {
    let (mut dom, parent, child) = translated_lines(1e20, 0.);
    let session = &mut SessionCore::new();
    let x = "100000000000000000000";
    for (node, fragments, width) in [
        (parent, format!("{x},0,10,12"), 10),
        (child, format!("{x},0,4,5\n{x},7,8,5"), 8),
    ] {
        assert_eq!(
            GetClientRects.invoke(node, &[], session, &mut dom).unwrap(),
            JsValue::String(fragments.into())
        );
        assert_eq!(
            GetBoundingClientRect
                .invoke(node, &[], session, &mut dom)
                .unwrap(),
            JsValue::String(format!("{x},0,{width},12").into())
        );
    }
}

#[test]
fn large_vertical_translation_preserves_line_separation() {
    let (mut dom, _, child) = translated_lines(0., 1e20);
    assert_eq!(
        bounding_client_rect(&mut SessionCore::new(), &mut dom, child).unwrap(),
        [0., 1e20, 8., 12.]
    );
}

#[test]
fn infinite_origin_does_not_erase_finite_spans() {
    let rect = [f64::INFINITY, f64::NEG_INFINITY, 1e304, 1.];
    assert_eq!(rects::union(&[(rect, [0., 0.])]), rect);
}

#[test]
fn scroll_into_view_nearest_keeps_the_current_offset_when_straddling() {
    use elidex_plugin::{Size, Vector, WritingMode};
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let port = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(root, port));
    assert!(dom.append_child(port, child));
    let range = elidex_ecs::ScrollRange::new(Vector::new(-100., -100.), Vector::new(100., 100.));
    let mut session = SessionCore::new();
    for (mode, target, offset, args, expected) in [
        (
            WritingMode::HorizontalTb,
            Rect::new(40., 60., 20., 20.),
            0.,
            vec![JsValue::String("nearest".into())],
            Vector::new(0., 0.),
        ),
        (
            WritingMode::HorizontalTb,
            Rect::new(-70., 40., 300., 20.),
            0.,
            vec![],
            Vector::new(0., 0.),
        ),
        (
            WritingMode::HorizontalTb,
            Rect::new(-70., 40., 300., 20.),
            -40.,
            vec![],
            Vector::new(-40., 0.),
        ),
        (
            WritingMode::VerticalRl,
            Rect::new(100., -60., 20., 300.),
            -40.,
            vec![],
            Vector::new(-10., -40.),
        ),
    ] {
        dom.world_mut()
            .insert_one(
                port,
                ComputedStyle {
                    writing_mode: mode,
                    ..Default::default()
                },
            )
            .unwrap();
        dom.screen_layout_pass(|d| {
            let lb = LayoutBox {
                content: Rect::new(30., 40., 100., 100.),
                border: elidex_plugin::EdgeSizes::new(2., 2., 2., 2.),
                ..Default::default()
            };
            assert!(d.put_output(port, lb, elidex_ecs::Placement::Definitive));
            assert!(d.put_output(
                child,
                LayoutBox {
                    content: target,
                    ..Default::default()
                },
                elidex_ecs::Placement::Definitive
            ));
        });
        elidex_ecs::commit_scroll(
            &mut dom,
            port,
            range,
            Size::new(100., 100.),
            Some(Vector::new(offset, offset)),
        );
        ScrollIntoView
            .invoke(child, &args, &mut session, &mut dom)
            .unwrap();
        assert_eq!(elidex_ecs::scroll_offset(&dom, port), expected);
    }
}

#[test]
fn nearest_chooses_the_edge_by_target_size() {
    for (low, size, expected) in [
        (-60., 40., -60.),
        (50., 40., -10.),
        (-80., 120., -60.),
        (-20., 120., -20.),
        (-40., 100., -40.),
        (-10., 20., -40.),
    ] {
        assert_eq!(ScrollIntoView::nearest(low, size, 100., -40.), expected);
    }
}

#[test]
fn scroll_into_view_translated_target_in_scrolled_ancestors() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let port = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, port));
    assert!(dom.append_child(port, child));
    let style = ComputedStyle {
        display: Display::Block,
        has_transform: true,
        transform: vec![elidex_plugin::TransformFunction::Matrix([
            1., 0., 0., 1., 80., 0.,
        ])],
        ..Default::default()
    };
    dom.world_mut().insert_one(child, style).unwrap();
    dom.world_mut()
        .insert_one(
            port,
            ComputedStyle {
                display: Display::Block,
                has_transform: true,
                transform: vec![elidex_plugin::TransformFunction::Matrix([
                    2., 0., 0., 2., 60., 0.,
                ])],
                ..Default::default()
            },
        )
        .unwrap();
    place_scroll_boxes(
        &mut dom,
        port,
        child,
        Rect::new(0., 0., 100., 100.),
        Rect::new(120., 0., 20., 20.),
    );
    for (node, x) in [(doc, 35.), (port, 15.)] {
        let mut state = elidex_ecs::ScrollState::new(300., 100., 100., 100.);
        state.scroll_offset.x = x;
        dom.world_mut().insert_one(node, state).unwrap();
    }
    ScrollIntoView
        .invoke(child, &[], &mut SessionCore::new(), &mut dom)
        .unwrap();
    assert_eq!(elidex_ecs::scroll_offset(&dom, port).x, 120.);
    assert_eq!(elidex_ecs::scroll_offset(&dom, doc).x, 35.);
}

#[test]
fn scroll_into_view_uses_the_boxless_documents_client_size() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, child));
    dom.screen_layout_pass(|d| {
        let lb = LayoutBox {
            content: Rect::new(50., 200., 80., 20.),
            ..Default::default()
        };
        assert!(d.put_output(child, lb, elidex_ecs::Placement::Definitive));
    });
    dom.world_mut()
        .insert_one(doc, elidex_ecs::ScrollState::new(800., 600., 400., 300.))
        .unwrap();
    let mut session = SessionCore::new();
    ScrollIntoView
        .invoke(child, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(
        elidex_ecs::scroll_offset(&dom, doc),
        elidex_plugin::Vector::new(0., 200.)
    );
    ScrollIntoView
        .invoke(
            child,
            &[JsValue::String("end".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(
        elidex_ecs::scroll_offset(&dom, doc),
        elidex_plugin::Vector::<f32>::ZERO
    );
}

#[test]
fn positioned_target_skipping_the_port_keeps_border_alignment() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let port = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, port));
    assert!(dom.append_child(port, child));
    dom.world_mut()
        .insert_one(
            child,
            ComputedStyle {
                display: Display::Block,
                position: Position::Absolute,
                ..Default::default()
            },
        )
        .unwrap();
    place_scroll_boxes(
        &mut dom,
        port,
        child,
        Rect::new(10., 0., 100., 100.),
        Rect::new(50., 0., 20., 20.),
    );
    dom.world_mut()
        .insert_one(port, elidex_ecs::ScrollState::new(300., 100., 100., 100.))
        .unwrap();
    ScrollIntoView
        .invoke(child, &[], &mut SessionCore::new(), &mut dom)
        .unwrap();
    assert_eq!(elidex_ecs::scroll_offset(&dom, port).x, 40.);
}

#[test]
fn skipped_port_keeps_the_last_column_of_a_static_descendant() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let [port, positioned, columns, target] =
        [(); 4].map(|()| dom.create_element_ownerless_fixture("div", Attributes::default()));
    for (parent, child) in [
        (doc, port),
        (port, positioned),
        (positioned, columns),
        (columns, target),
    ] {
        assert!(dom.append_child(parent, child));
    }
    dom.world_mut()
        .insert_one(
            positioned,
            ComputedStyle {
                display: Display::Block,
                position: Position::Absolute,
                ..Default::default()
            },
        )
        .unwrap();
    dom.screen_layout_pass(|d| {
        for (node, width) in [(port, 100.), (positioned, 200.), (columns, 200.)] {
            let lb = LayoutBox {
                content: Rect::new(0., 0., width, 50.),
                ..Default::default()
            };
            assert!(d.put_output(node, lb, elidex_ecs::Placement::Definitive));
        }
        for (column, x) in [(0, 0.), (1, 100.)] {
            let lb = LayoutBox {
                content: Rect::new(x, 0., 100., 50.),
                ..Default::default()
            };
            d.fragment_tree_mut()
                .push_box(target, columns, column, (&lb).into(), true);
        }
    });
    dom.world_mut()
        .insert_one(port, elidex_ecs::ScrollState::new(300., 50., 100., 50.))
        .unwrap();
    assert!(elidex_ecs::scroll_to(
        &mut dom,
        port,
        elidex_plugin::Vector::new(100., 0.)
    ));
    ScrollIntoView
        .invoke(target, &[], &mut SessionCore::new(), &mut dom)
        .unwrap();
    assert_eq!(elidex_ecs::scroll_offset(&dom, port).x, 100.);
}

#[test]
fn document_uses_root_flow_and_does_not_scroll_to_a_missing_box() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, root));
    dom.world_mut()
        .insert_one(
            root,
            ComputedStyle {
                writing_mode: elidex_plugin::WritingMode::VerticalLr,
                ..Default::default()
            },
        )
        .unwrap();
    dom.screen_layout_pass(|d| {
        let lb = LayoutBox {
            content: Rect::new(50., 20., 10., 10.),
            ..Default::default()
        };
        assert!(d.put_output(root, lb, elidex_ecs::Placement::Definitive));
    });
    dom.world_mut()
        .insert_one(doc, elidex_ecs::ScrollState::new(800., 600., 400., 300.))
        .unwrap();
    let mut session = SessionCore::new();
    for _ in 0..2 {
        ScrollIntoView
            .invoke(root, &[], &mut session, &mut dom)
            .unwrap();
        assert_eq!(
            elidex_ecs::scroll_offset(&dom, doc),
            elidex_plugin::Vector::new(50., 0.)
        );
        dom.screen_layout_pass(|_| {});
    }
}
