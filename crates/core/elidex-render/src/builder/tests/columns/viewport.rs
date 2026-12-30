//! Document coordinates to viewport coordinates after real screen layout.

use super::*;
use elidex_form::BoxTree;
use elidex_plugin::{BoxModel, Vector};

impl Page {
    pub(super) fn matrices(&self, name: &str) -> Vec<[f64; 6]> {
        let screen = self.dom.screen_geometry().unwrap();
        let node = self.named(name);
        screen
            .box_fragments(node)
            .map(|f| {
                BoxTree::viewport_transform(
                    &screen,
                    node,
                    f.box_model.border_box(),
                    f.fragmentainer,
                )
            })
            .collect()
    }

    fn scroll(&mut self, node: Entity, x: f32, y: f32) {
        let scroll = elidex_ecs::ScrollState {
            scroll_offset: Vector::new(x, y),
            ..Default::default()
        };
        self.dom.world_mut().insert_one(node, scroll).unwrap();
    }
}

#[test]
fn scroll_applies_inside_its_own_transform() {
    let x = div("X", "width:20px;height:20px", Tree::new());
    let inner = div("P", "transform:scale(2);transform-origin:0 0", x);
    let mut page = Page::laid_out("", inner);
    page.scroll(page.named("X"), 31., 32.);
    page.scroll(page.named("P"), 10., 10.);
    assert_eq!(page.matrices("X"), [[2., 0., 0., 2., -20., -20.]]);
    page.scroll(page.named("M"), 10., 0.);
    assert_eq!(page.matrices("X"), [[2., 0., 0., 2., -30., -20.]]);
    assert_eq!(page.matrices("P"), [[2., 0., 0., 2., -10., 0.]]);
}

#[test]
fn fixed_to_viewport_skips_document_scroll() {
    let mut page = Page::laid_out(
        "",
        [
            div("X", "", Tree::new()),
            div("F", "position:fixed", Tree::new()),
        ]
        .concat(),
    );
    let body = page.dom.get_parent(page.named("M")).unwrap();
    let document = page.dom.get_parent(body).unwrap();
    page.scroll(document, 7., 0.);
    assert_eq!(page.matrices("X"), [[1., 0., 0., 1., -7., 0.]]);
    assert_eq!(page.matrices("F"), [IDENTITY]);
}

#[test]
fn compose_rotations_before_measuring_bounds() {
    let x = div(
        "X",
        "transform:rotate(-45deg);transform-origin:0 0;width:20px;height:10px",
        Tree::new(),
    );
    let page = Page::laid_out("transform:rotate(45deg);transform-origin:0 0", x);
    let matrices = page.matrices("X");
    assert_eq!(matrices.len(), 1);
    assert!(elidex_plugin::transform_math::is_affine_identity(
        &matrices[0]
    ));
}

#[test]
fn back_face_has_geometry_even_when_not_painted() {
    let x = div(
        "X",
        "transform:scaleX(-1);backface-visibility:hidden;width:20px;height:10px",
        Tree::new(),
    );
    let page = Page::laid_out("", x);
    assert!(page.paint().iter().all(|item| item.what != "X"));
    assert_eq!(page.matrices("X"), [[-1., 0., 0., 1., 20., 0.]]);
}

#[test]
fn column_origins_for_broken_and_unbroken_boxes() {
    let x = div("X", "height:20px", Tree::new());
    let y = div("Y", "height:20px", Tree::new());
    let inner = div(
        "P",
        "transform:scale(2);transform-origin:0 0",
        [x, blocks(4), y, blocks(4)].concat(),
    );
    let page = Page::laid_out(&filled(2), inner);
    let first = [2., 0., 0., 2., 0., 0.];
    let second = [2., 0., 0., 2., -200., 0.];
    assert_eq!(page.matrices("P"), [first, second]);
    assert_eq!(page.matrices("X"), [first]);
    assert_eq!(page.matrices("Y"), [second]);
}

#[test]
fn negative_w_keeps_width_when_paint_culls_the_box() {
    let x = div("X", "width:20px;height:20px;transform:perspective(100px) translateZ(200px);backface-visibility:hidden", Tree::new());
    let page = Page::laid_out("", x);
    assert!(page.paint().iter().all(|item| item.what != "X"));
    let matrices = page.matrices("X");
    assert_eq!(matrices.len(), 1);
    assert!((matrices[0][0] * 20. + 20.).abs() < 1e-6);
}

#[test]
fn second_column_rotates_about_its_own_center() {
    let y = div("Y", "height:20px", Tree::new());
    let page = Page::laid_out(&filled(2), div("P", TURNED, [blocks(5), y].concat()));
    let m = page.matrices("Y");
    assert_eq!(m.len(), 1);
    let left = elidex_plugin::transform_math::apply_affine(&m[0], Point::new(400., 0.)).x;
    assert!((left - 200.).abs() < 1e-6, "{left}");
}

#[test]
fn ordinary_inline_uses_only_the_ancestor_transform() {
    let x = span("X", "transform:scale(3)", text("11"));
    let page = Page::laid_out("transform:scale(2);transform-origin:0 0", x);
    assert_eq!(page.matrices("X"), [[2., 0., 0., 2., 0., 0.]]);
}

#[test]
fn cancelling_ancestor_translations_preserve_a_pixel_in_all_three_walks() {
    let x = div(
        "X",
        "width:10px;height:10px;transform:translateX(1px);transform-origin:0 0",
        Tree::new(),
    );
    let p = div(
        "P",
        "transform:matrix(1,0,0,1,-1e20,0);transform-origin:0 0",
        x,
    );
    let page = Page::laid_out("transform:matrix(1,0,0,1,1e20,0);transform-origin:0 0", p);
    let painted = page.paint();
    let x = painted.iter().find(|item| item.what == "X").unwrap();
    assert_eq!(rect(x.rect), "1,0 10x10");
    assert_eq!(page.hit(10.5, 5.), "X");
    assert_ne!(page.hit(0.5, 5.), "X");
    assert_eq!(page.matrices("X"), [[1., 0., 0., 1., 1., 0.]]);
}
