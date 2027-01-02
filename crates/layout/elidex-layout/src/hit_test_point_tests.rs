//! The point of a [`HitTestResult`] is in the coordinates of the `LayoutBox` that is hit.

use super::*;
use elidex_ecs::Attributes;
use elidex_plugin::{Position, Rect, TransformFunction};

/// A box at (100, 50), 80 wide and 20 high, in a parent at the origin.
fn hit(parent: ComputedStyle, child: ComputedStyle, point: Point, scroll: Vector) -> Option<Point> {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let mut around = root;
    let mut last = root;
    for (style, content) in [
        (parent, Rect::new(0., 0., 400., 300.)),
        (child, Rect::new(100., 50., 80., 20.)),
    ] {
        last = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(around, last));
        let layout = LayoutBox {
            content,
            ..Default::default()
        };
        dom.world_mut().insert(last, (style, layout)).unwrap();
        around = last;
    }
    let query = HitTestQuery { point, scroll };
    let result = hit_test_with_scroll(&dom, &query)?;
    (result.box_entity == last).then_some(result.point)
}

fn block() -> ComputedStyle {
    ComputedStyle {
        display: Display::Block,
        ..Default::default()
    }
}

/// About the top left corner of the border box.
fn transformed(functions: Vec<TransformFunction>) -> ComputedStyle {
    let zero = elidex_plugin::Dimension::Length(0.);
    ComputedStyle {
        has_transform: true,
        transform: functions,
        transform_origin: (zero.clone(), zero, 0.),
        ..block()
    }
}

#[test]
fn the_point_has_no_scroll() {
    let point = Point::new(110., 15.);
    let scroll = Vector::new(0., 40.);
    assert_eq!(
        hit(block(), block(), point, scroll),
        Some(Point::new(110., 55.))
    );
    let fixed = ComputedStyle {
        position: Position::Fixed,
        ..block()
    };
    let point = Point::new(110., 55.);
    assert_eq!(hit(block(), fixed, point, scroll), Some(point));
}

#[test]
fn the_point_has_no_transform() {
    let scale = || transformed(vec![TransformFunction::Scale(2., 2.)]);
    // The box is drawn from (200, 100) by its parent, and from (100, 50) by itself.
    for (parent, child, point) in [
        (scale(), block(), Point::new(220., 110.)),
        (block(), scale(), Point::new(120., 60.)),
    ] {
        assert_eq!(
            hit(parent, child, point, Vector::<f32>::ZERO),
            Some(Point::new(110., 55.))
        );
    }
}
