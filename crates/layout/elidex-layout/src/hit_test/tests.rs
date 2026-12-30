use super::*;
use elidex_ecs::Attributes;
use elidex_plugin::{EdgeSizes, Position, Rect};

fn elem(dom: &mut EcsDom, tag: &str) -> Entity {
    dom.create_element_ownerless_fixture(tag, Attributes::default())
}

fn set_layout(dom: &mut EcsDom, entity: Entity, x: f32, y: f32, w: f32, h: f32) {
    let lb = LayoutBox {
        content: Rect::new(x, y, w, h),
        ..Default::default()
    };
    let _ = dom.world_mut().insert_one(entity, lb);
}

fn set_style(dom: &mut EcsDom, entity: Entity, display: Display) {
    let style = ComputedStyle {
        display,
        ..Default::default()
    };
    let _ = dom.world_mut().insert_one(entity, style);
}

/// The front-most entity at `point`, without scroll.
fn entity_at(dom: &EcsDom, point: Point) -> Option<Entity> {
    hit_test(dom, point).map(|hit| hit.target.entity())
}

#[test]
fn empty_dom_returns_none() {
    let dom = EcsDom::new();
    assert_eq!(hit_test(&dom, Point::new(100.0, 100.0)), None);
}

#[test]
fn miss_returns_none() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    set_layout(&mut dom, e, 0.0, 0.0, 100.0, 100.0);
    // Click outside the box.
    assert_eq!(hit_test(&dom, Point::new(200.0, 200.0)), None);
}

#[test]
fn single_box_hit() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    set_layout(&mut dom, e, 10.0, 10.0, 100.0, 50.0);
    let result = entity_at(&dom, Point::new(50.0, 30.0));
    assert_eq!(result, Some(e));
}

#[test]
fn nested_returns_innermost() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let outer = elem(&mut dom, "div");
    let _ = dom.append_child(doc, outer);
    let inner = elem(&mut dom, "span");
    let _ = dom.append_child(outer, inner);

    set_layout(&mut dom, outer, 0.0, 0.0, 200.0, 200.0);
    set_layout(&mut dom, inner, 50.0, 50.0, 50.0, 50.0);

    // Click inside inner.
    let result = entity_at(&dom, Point::new(60.0, 60.0));
    assert_eq!(result, Some(inner));

    // Click outside inner but inside outer.
    let result = entity_at(&dom, Point::new(10.0, 10.0));
    assert_eq!(result, Some(outer));
}

#[test]
fn siblings_later_wins() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let parent = elem(&mut dom, "div");
    let _ = dom.append_child(doc, parent);
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    let _ = dom.append_child(parent, a);
    let _ = dom.append_child(parent, b);

    // Overlapping boxes — b is later in tree order so it wins.
    set_layout(&mut dom, parent, 0.0, 0.0, 200.0, 200.0);
    set_layout(&mut dom, a, 0.0, 0.0, 100.0, 100.0);
    set_layout(&mut dom, b, 50.0, 50.0, 100.0, 100.0);

    let result = entity_at(&dom, Point::new(75.0, 75.0));
    assert_eq!(result, Some(b));
}

#[test]
fn display_none_skipped() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let parent = elem(&mut dom, "div");
    let _ = dom.append_child(doc, parent);
    let hidden = elem(&mut dom, "span");
    let _ = dom.append_child(parent, hidden);

    set_layout(&mut dom, parent, 0.0, 0.0, 200.0, 200.0);
    set_layout(&mut dom, hidden, 0.0, 0.0, 200.0, 200.0);
    set_style(&mut dom, hidden, Display::None);

    // Hidden element should be skipped — parent wins.
    let result = entity_at(&dom, Point::new(50.0, 50.0));
    assert_eq!(result, Some(parent));
}

#[test]
fn edge_exact_hit() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    set_layout(&mut dom, e, 10.0, 10.0, 100.0, 50.0);

    // Exactly at top-left corner.
    assert_eq!(entity_at(&dom, Point::new(10.0, 10.0)), Some(e));
    // Exactly at bottom-right (exclusive) — miss.
    assert_eq!(hit_test(&dom, Point::new(110.0, 60.0)), None);
    // Just inside bottom-right.
    assert_eq!(entity_at(&dom, Point::new(109.99, 59.99)), Some(e));
}

#[test]
fn zero_size_box_no_hit() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    set_layout(&mut dom, e, 50.0, 50.0, 0.0, 0.0);
    assert_eq!(hit_test(&dom, Point::new(50.0, 50.0)), None);
}

/// An element with a box and a `visibility`.
fn boxed(dom: &mut EcsDom, parent: Entity, rect: Rect, visibility: Visibility) -> Entity {
    let e = elem(dom, "div");
    let _ = dom.append_child(parent, e);
    let style = ComputedStyle {
        display: Display::Block,
        visibility,
        ..Default::default()
    };
    let _ = dom.world_mut().insert_one(e, style);
    set_layout(
        dom,
        e,
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    );
    e
}

#[test]
fn invisible_box_no_hit() {
    for visibility in [Visibility::Hidden, Visibility::Collapse] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
        let behind = boxed(&mut dom, doc, rect, Visibility::Visible);
        let _invisible = boxed(&mut dom, doc, rect, visibility);
        let hit = entity_at(&dom, Point::new(50.0, 50.0));
        assert_eq!(hit, Some(behind));
    }
}

#[test]
fn visible_child_of_invisible_box_hit() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let outer = Rect::new(0.0, 0.0, 100.0, 100.0);
    let inner = Rect::new(20.0, 20.0, 20.0, 20.0);
    let behind = boxed(&mut dom, doc, outer, Visibility::Visible);
    let hidden = boxed(&mut dom, doc, outer, Visibility::Hidden);
    let child = boxed(&mut dom, hidden, inner, Visibility::Visible);
    let hit = |x, y| entity_at(&dom, Point::new(x, y));
    assert_eq!(hit(30.0, 30.0), Some(child));
    assert_eq!(hit(60.0, 60.0), Some(behind));
}

/// Each box counts by its own value.
#[test]
fn invisible_child_of_visible_box_no_hit() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
    let parent = boxed(&mut dom, doc, rect, Visibility::Visible);
    let _child = boxed(&mut dom, parent, rect, Visibility::Hidden);
    let hit = entity_at(&dom, Point::new(50.0, 50.0));
    assert_eq!(hit, Some(parent));
}

/// An inline box with text, and a replaced box, in a line of a visible block.
#[test]
fn invisible_inline_and_replaced_box_no_hit() {
    for (tag, visibility) in [
        ("span", Visibility::Visible),
        ("span", Visibility::Hidden),
        ("iframe", Visibility::Visible),
        ("iframe", Visibility::Hidden),
    ] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let fonts = ["Arial", "Helvetica", "Liberation Sans", "DejaVu Sans"];
        let style = |display, visibility| ComputedStyle {
            display,
            visibility,
            font_family: fonts.iter().map(|&f| f.to_string()).collect(),
            ..Default::default()
        };
        let block = elem(&mut dom, "div");
        assert!(dom.append_child(doc, block));
        let _ = dom
            .world_mut()
            .insert_one(block, style(Display::Block, Visibility::Visible));
        let inline = elem(&mut dom, tag);
        assert!(dom.append_child(block, inline));
        let _ = dom
            .world_mut()
            .insert_one(inline, style(Display::Inline, visibility));
        if tag == "iframe" {
            let data = elidex_ecs::IframeData::default();
            let _ = dom.world_mut().insert_one(inline, data);
        } else {
            let text = dom.create_text_ownerless_fixture("some text");
            assert!(dom.append_child(inline, text));
        }
        let viewport = elidex_plugin::Size::new(800.0, 600.0);
        crate::layout_tree(&mut dom, viewport, &elidex_text::FontDatabase::new());

        let bb = dom.world().get::<&LayoutBox>(inline).unwrap().border_box();
        assert!(
            bb.size.width > 10.0 && bb.size.height > 5.0,
            "{tag}: {bb:?}"
        );
        let entity = if visibility == Visibility::Visible {
            inline
        } else {
            block
        };
        let hit = entity_at(&dom, bb.center());
        assert_eq!(hit, Some(entity), "{tag} {visibility:?}");
    }
}

#[test]
fn deep_nesting() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut parent = elem(&mut dom, "div");
    let _ = dom.append_child(doc, parent);
    set_layout(&mut dom, parent, 0.0, 0.0, 500.0, 500.0);
    let root = parent;

    let mut deepest = parent;
    for i in 0..10 {
        let child = elem(&mut dom, "div");
        let _ = dom.append_child(parent, child);

        #[allow(clippy::cast_precision_loss)]
        let offset = (i + 1) as f32 * 10.0;
        set_layout(
            &mut dom,
            child,
            offset,
            offset,
            500.0 - offset * 2.0,
            500.0 - offset * 2.0,
        );
        parent = child;
        deepest = child;
    }
    let _ = root;

    let result = entity_at(&dom, Point::new(250.0, 250.0));
    assert_eq!(result, Some(deepest));
}

#[test]
fn with_padding_and_border() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    let lb = LayoutBox {
        content: Rect::new(20.0, 20.0, 60.0, 60.0),
        padding: EdgeSizes::uniform(5.0),
        border: EdgeSizes::uniform(5.0),
        ..Default::default()
    };
    let _ = dom.world_mut().insert_one(e, lb);

    // Border box: x=10, y=10, w=80, h=80 → [10,90) × [10,90).
    assert_eq!(entity_at(&dom, Point::new(10.0, 10.0)), Some(e));
    assert_eq!(hit_test(&dom, Point::new(9.0, 9.0)), None);
}

#[test]
fn nan_returns_none() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    set_layout(&mut dom, e, 0.0, 0.0, 100.0, 100.0);

    assert_eq!(hit_test(&dom, Point::new(f32::NAN, 50.0)), None);
    assert_eq!(hit_test(&dom, Point::new(50.0, f32::NAN)), None);
    assert_eq!(hit_test(&dom, Point::new(f32::INFINITY, 50.0)), None);
}

#[test]
fn scroll_offset_shifts_hit() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    // Element at (100, 100, 50, 50) in layout space.
    set_layout(&mut dom, e, 100.0, 100.0, 50.0, 50.0);

    // Without scroll, clicking (110, 110) hits.
    assert!(hit_test(&dom, Point::new(110.0, 110.0)).is_some());

    // With scroll_y=80, viewport (30, 30) maps to layout (30+0, 30+80) = (30, 110).
    // That misses the element at x=100.
    assert!(hit_test_with_scroll(
        &dom,
        &HitTestQuery {
            point: Point::new(30.0, 30.0),
            scroll: Vector::new(0.0, 80.0)
        }
    )
    .is_none());

    // With scroll_y=80, viewport (110, 20) maps to layout (110, 100) → hit.
    assert_eq!(
        hit_test_with_scroll(
            &dom,
            &HitTestQuery {
                point: Point::new(110.0, 20.0),
                scroll: Vector::new(0.0, 80.0)
            }
        )
        .map(|hit| hit.target.entity()),
        Some(e)
    );
}

#[test]
fn scroll_offset_misses() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    set_layout(&mut dom, e, 0.0, 0.0, 100.0, 100.0);

    // Without scroll, (50, 50) hits.
    assert!(hit_test(&dom, Point::new(50.0, 50.0)).is_some());

    // With scroll_y=200, viewport (50, 50) maps to layout (50, 250) → miss.
    assert!(hit_test_with_scroll(
        &dom,
        &HitTestQuery {
            point: Point::new(50.0, 50.0),
            scroll: Vector::new(0.0, 200.0)
        }
    )
    .is_none());
}

#[test]
fn fixed_ignores_scroll() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let parent = elem(&mut dom, "div");
    let _ = dom.append_child(doc, parent);
    set_layout(&mut dom, parent, 0.0, 0.0, 1000.0, 2000.0);
    let _ = dom.world_mut().insert_one(
        parent,
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
    );

    let fixed = elem(&mut dom, "div");
    let _ = dom.append_child(parent, fixed);
    set_layout(&mut dom, fixed, 0.0, 0.0, 100.0, 50.0);
    let _ = dom.world_mut().insert_one(
        fixed,
        ComputedStyle {
            display: Display::Block,
            position: Position::Fixed,
            z_index: Some(0),
            ..Default::default()
        },
    );

    // Fixed element at (0,0,100,50) should be hit at viewport (50, 25)
    // regardless of scroll offset.
    assert_eq!(
        hit_test_with_scroll(
            &dom,
            &HitTestQuery {
                point: Point::new(50.0, 25.0),
                scroll: Vector::new(0.0, 500.0)
            }
        )
        .map(|hit| hit.target.entity()),
        Some(fixed)
    );
}

#[test]
fn fixed_inside_transform_scrolls() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let parent = elem(&mut dom, "div");
    let _ = dom.append_child(doc, parent);
    set_layout(&mut dom, parent, 0.0, 0.0, 1000.0, 2000.0);
    let _ = dom.world_mut().insert_one(
        parent,
        ComputedStyle {
            display: Display::Block,
            has_transform: true, // transform ancestor
            ..Default::default()
        },
    );

    let fixed = elem(&mut dom, "div");
    let _ = dom.append_child(parent, fixed);
    set_layout(&mut dom, fixed, 0.0, 0.0, 100.0, 50.0);
    let _ = dom.world_mut().insert_one(
        fixed,
        ComputedStyle {
            display: Display::Block,
            position: Position::Fixed,
            ..Default::default()
        },
    );

    // Fixed inside transform → behaves like absolute → scroll applies.
    // With scroll_y=200, viewport (50, 25) maps to layout (50, 225).
    // The fixed child at (0,0,100,50) is missed; parent (1000x2000) is hit.
    let result = hit_test_with_scroll(
        &dom,
        &HitTestQuery {
            point: Point::new(50.0, 25.0),
            scroll: Vector::new(0.0, 200.0),
        },
    );
    assert_eq!(result.map(|hit| hit.target.entity()), Some(parent));

    // Without scroll, (50, 25) hits the fixed child (front-most).
    let result = hit_test_with_scroll(
        &dom,
        &HitTestQuery {
            point: Point::new(50.0, 25.0),
            scroll: Vector::<f32>::ZERO,
        },
    );
    assert_eq!(result.map(|hit| hit.target.entity()), Some(fixed));
}

#[test]
fn backward_compat_hit_test() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    set_layout(&mut dom, e, 10.0, 10.0, 100.0, 50.0);

    // hit_test() should give same result as hit_test_with_scroll(0,0).
    let r1 = hit_test(&dom, Point::new(50.0, 30.0));
    let r2 = hit_test_with_scroll(
        &dom,
        &HitTestQuery {
            point: Point::new(50.0, 30.0),
            scroll: Vector::<f32>::ZERO,
        },
    );
    assert_eq!(r1, r2);
}

#[test]
fn negative_scroll_offset_clamps_hit() {
    // Negative scroll offsets (after clamping, should be 0) — verify hit test
    // still works correctly even if a negative value slips through.
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    set_layout(&mut dom, e, 0.0, 0.0, 100.0, 50.0);

    // With negative scroll (-10, -10), viewport (50, 25) maps to (40, 15).
    // Element at (0,0,100,50) still contains (40, 15) → hit.
    assert_eq!(
        hit_test_with_scroll(
            &dom,
            &HitTestQuery {
                point: Point::new(50.0, 25.0),
                scroll: Vector::new(-10.0, -10.0),
            }
        )
        .map(|hit| hit.target.entity()),
        Some(e)
    );
}

#[test]
fn very_large_scroll_offset_misses() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    let _ = dom.append_child(doc, e);
    set_layout(&mut dom, e, 0.0, 0.0, 100.0, 50.0);

    // Huge scroll offset pushes the test point far beyond the element.
    assert!(hit_test_with_scroll(
        &dom,
        &HitTestQuery {
            point: Point::new(50.0, 25.0),
            scroll: Vector::new(100_000.0, 100_000.0),
        }
    )
    .is_none());
}

#[test]
fn multiple_fixed_elements_z_order_with_scroll() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let parent = elem(&mut dom, "div");
    let _ = dom.append_child(doc, parent);
    set_layout(&mut dom, parent, 0.0, 0.0, 1000.0, 2000.0);
    let _ = dom.world_mut().insert_one(
        parent,
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
    );

    // Two overlapping fixed elements with different z-index.
    let low_z = elem(&mut dom, "div");
    let _ = dom.append_child(parent, low_z);
    set_layout(&mut dom, low_z, 0.0, 0.0, 100.0, 50.0);
    let _ = dom.world_mut().insert_one(
        low_z,
        ComputedStyle {
            display: Display::Block,
            position: Position::Fixed,
            z_index: Some(1),
            ..Default::default()
        },
    );

    let high_z = elem(&mut dom, "div");
    let _ = dom.append_child(parent, high_z);
    set_layout(&mut dom, high_z, 0.0, 0.0, 100.0, 50.0);
    let _ = dom.world_mut().insert_one(
        high_z,
        ComputedStyle {
            display: Display::Block,
            position: Position::Fixed,
            z_index: Some(5),
            ..Default::default()
        },
    );

    // Higher z-index fixed element wins, regardless of scroll.
    let result = hit_test_with_scroll(
        &dom,
        &HitTestQuery {
            point: Point::new(50.0, 25.0),
            scroll: Vector::new(0.0, 800.0),
        },
    );
    assert_eq!(result.map(|hit| hit.target.entity()), Some(high_z));
}

#[test]
fn z_hit_test_respects_order() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let parent = elem(&mut dom, "div");
    let _ = dom.append_child(doc, parent);
    set_layout(&mut dom, parent, 0.0, 0.0, 200.0, 200.0);
    let _ = dom.world_mut().insert_one(
        parent,
        ComputedStyle {
            display: Display::Block,
            z_index: Some(0),
            position: Position::Relative,
            ..Default::default()
        },
    );

    // low-z child (z:1) placed first in DOM
    let low = elem(&mut dom, "div");
    let _ = dom.append_child(parent, low);
    set_layout(&mut dom, low, 0.0, 0.0, 100.0, 100.0);
    let _ = dom.world_mut().insert_one(
        low,
        ComputedStyle {
            display: Display::Block,
            position: Position::Absolute,
            z_index: Some(1),
            ..Default::default()
        },
    );

    // high-z child (z:5) placed second but overlapping
    let high = elem(&mut dom, "div");
    let _ = dom.append_child(parent, high);
    set_layout(&mut dom, high, 0.0, 0.0, 100.0, 100.0);
    let _ = dom.world_mut().insert_one(
        high,
        ComputedStyle {
            display: Display::Block,
            position: Position::Absolute,
            z_index: Some(5),
            ..Default::default()
        },
    );

    // high-z should win
    let result = entity_at(&dom, Point::new(50.0, 50.0));
    assert_eq!(result, Some(high));
}

#[test]
fn generated_boxes_report_the_first_author_node_in_either_order() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let origin = elem(&mut dom, "table");
    assert!(dom.append_child(doc, origin));
    let row = elem(&mut dom, "tr");
    let pseudo = dom.create_text_ownerless_fixture("x");
    let cell = elem(&mut dom, "td");
    for node in [row, cell] {
        dom.world_mut()
            .insert_one(node, AnonymousTableMarker)
            .unwrap();
    }
    dom.mark_pseudo_element(pseudo, origin, PseudoElementMarker::After);
    assert!(dom.append_child(origin, row));
    assert!(dom.append_child(row, pseudo));
    assert!(dom.append_child(pseudo, cell));
    for node in [origin, row, pseudo, cell] {
        assert_eq!(
            PublicTarget::from_box(&dom, node).map(PublicTarget::entity),
            Some(origin)
        );
    }
}

#[test]
fn detached_pseudo_origin_does_not_fall_back_to_the_box_parent() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let table = elem(&mut dom, "table");
    let span = elem(&mut dom, "span");
    let pseudo = dom.create_text_ownerless_fixture("x");
    assert!(dom.append_child(doc, table));
    assert!(dom.append_child(table, span));
    dom.mark_pseudo_element(pseudo, span, PseudoElementMarker::Before);
    assert!(dom.append_child(table, pseudo));
    assert_eq!(
        PublicTarget::from_box(&dom, pseudo).map(PublicTarget::entity),
        Some(span)
    );
    assert!(dom.remove_child(table, span));
    assert!(PublicTarget::from_box(&dom, pseudo).is_none());
}
