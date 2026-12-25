//! Layout and the hit test start from the Document root and from nothing else.

use super::*;
use elidex_plugin::{Point, Rect, Vector};

fn block(height: f32) -> ComputedStyle {
    ComputedStyle {
        display: Display::Block,
        height: Dimension::Length(height.into()),
        ..Default::default()
    }
}

/// A World with styled trees that are not rendered, and with a rendered Document or without.
fn world(rendered: bool) -> (EcsDom, [Entity; 4]) {
    let mut dom = EcsDom::new();
    let unrendered = dom.create_unrendered_trees_fixture();
    for e in unrendered {
        dom.world_mut().insert_one(e, block(20.0)).unwrap();
    }
    if rendered {
        let document = dom.create_document_root();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(document, div));
        dom.world_mut().insert_one(div, block(20.0)).unwrap();
    }
    (dom, unrendered)
}

#[test]
fn only_the_document_root_is_laid_out() {
    for rendered in [true, false] {
        let (mut dom, unrendered) = world(rendered);
        layout_tree(&mut dom, Size::new(800.0, 600.0), &FontDatabase::new());
        let boxes = dom.world().query::<&LayoutBox>().iter().count();
        assert_eq!(boxes, usize::from(rendered));
        for e in unrendered {
            assert!(dom.world().get::<&LayoutBox>(e).is_err(), "{rendered}");
        }
    }
}

#[test]
fn only_the_document_root_is_hit() {
    for rendered in [true, false] {
        let (mut dom, unrendered) = world(rendered);
        layout_tree(&mut dom, Size::new(800.0, 600.0), &FontDatabase::new());
        let hit = |dom: &EcsDom, y| {
            let query = crate::HitTestQuery {
                point: Point::new(210.0, y),
                scroll: Vector::<f32>::ZERO,
            };
            crate::hit_test_with_scroll(dom, &query)
        };
        for e in unrendered {
            let layout_box = LayoutBox {
                content: Rect::new(200.0, 200.0, 50.0, 50.0),
                ..Default::default()
            };
            assert!(dom.put_output(e, layout_box, elidex_ecs::Placement::Definitive));
        }
        assert_eq!(hit(&dom, 10.0).is_some(), rendered, "control");
        assert!(hit(&dom, 210.0).is_none(), "{rendered}");
    }
}

#[test]
fn a_second_document_root_takes_over_layout() {
    let (mut dom, _) = world(true);
    let second = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(second, div));
    dom.world_mut().insert_one(div, block(20.0)).unwrap();
    layout_tree(&mut dom, Size::new(800.0, 600.0), &FontDatabase::new());
    let mut query = dom.world().query::<(Entity, &LayoutBox)>();
    let boxed: Vec<_> = query.iter().map(|(e, _)| e).collect();
    assert_eq!(boxed, [div]);
}
