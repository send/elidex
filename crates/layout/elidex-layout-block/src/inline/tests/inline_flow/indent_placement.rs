//! CSS Text 3 §8.1. Use computed values before CSS input is enabled.
use super::fragment::cursor_fixture;
use super::*;
use crate::block::float::{FloatContext, FloatFrame};
use elidex_ecs::InlineFlow;
use elidex_plugin::{Direction, Float, Position, TextAlign, TextIndent, WhiteSpace};
use std::cell::RefCell;

fn atom(dom: &mut EcsDom, parent: Entity, width: f64) -> Entity {
    let node = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.world_mut()
        .insert_one(
            node,
            ComputedStyle {
                display: Display::InlineBlock,
                width: Dimension::Length(width),
                height: Dimension::Length(16.),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(dom.append_child(parent, node));
    node
}

#[test]
fn indent_float_uses_parent_percentage_and_descends_with_the_first_box() {
    let db = FontDatabase::new();
    for (width, expected) in [(60., Point::new(40., 0.)), (61., Point::new(10., 20.))] {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        let mut style = ComputedStyle::default();
        style.text_indent.amount = Dimension::Percentage(10.);
        dom.world_mut().insert_one(parent, style).unwrap();
        let node = atom(&mut dom, parent, width);
        let ctx = RefCell::new(FloatContext::default());
        ctx.borrow_mut()
            .place_float(Float::Left, 30., 20., 0., [0., 100.]);
        let result = layout_with_floats(
            &mut dom,
            &[node],
            100.,
            Some(100.),
            parent,
            None,
            None,
            Point::ZERO,
            &env(&db),
            None,
            Some(FloatFrame::new(&ctx)),
        );
        assert_eq!(result.line_count, 1);
        assert_eq!(
            dom.world().get::<&LayoutBox>(node).unwrap().content.origin,
            expected
        );
    }
}

#[test]
fn indent_rtl_overflow_keeps_the_start_edge_and_zero_keeps_old_alignment() {
    let db = FontDatabase::new();
    for (amount, width, hanging, x) in [
        (110., 17., false, -27.),
        (0., 117., false, 0.),
        (12., 117., true, 0.),
        (-10., 17., false, 93.),
    ] {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        dom.world_mut()
            .insert_one(
                parent,
                ComputedStyle {
                    direction: Direction::Rtl,
                    text_indent: TextIndent {
                        amount: Dimension::Length(amount),
                        hanging,
                        each_line: false,
                    },
                    ..Default::default()
                },
            )
            .unwrap();
        let node = atom(&mut dom, parent, width);
        let result = layout_inline_context(&mut dom, &[node], 100., parent, Point::ZERO, &env(&db));
        assert_eq!(result.line_count, 1);
        assert_eq!(
            dom.world().get::<&LayoutBox>(node).unwrap().content.origin,
            Point::new(x, 0.)
        );
    }
}

#[test]
fn indent_wrap_reselects_the_amount_for_each_new_line() {
    for (each_line, hanging, expected) in [
        (false, false, [15., 0., 0.]),
        (true, false, [15., 0., 15.]),
        (false, true, [0., 15., 15.]),
        (true, true, [0., 15., 0.]),
    ] {
        let (mut dom, parent, key, mut style, db) = cursor_fixture("1 2\n3");
        style.text_indent = TextIndent {
            amount: Dimension::Length(15.),
            each_line,
            hanging,
        };
        style.white_space = WhiteSpace::PreWrap;
        dom.world_mut().insert_one(parent, style).unwrap();
        layout_inline_context(&mut dom, &[key], 1., parent, Point::ZERO, &env(&db));
        let flow = dom.world().get::<&InlineFlow>(key).unwrap();
        let starts: Vec<_> = flow.fragments[0]
            .lines
            .iter()
            .map(|line| line.runs[0].inline_start())
            .collect();
        assert_eq!(starts, expected);
    }
}

#[test]
fn indent_without_floats_moves_text_and_static_position_together() {
    for (align, delta) in [(TextAlign::Start, 20.), (TextAlign::Center, 10.)] {
        let (mut dom, parent, key, mut style, db) = cursor_fixture("1");
        let abs = dom.create_element_ownerless_fixture("b", Attributes::default());
        dom.world_mut()
            .insert_one(
                abs,
                ComputedStyle {
                    position: Position::Absolute,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(dom.append_child(parent, abs));
        let mut measure = |amount| {
            style.text_indent.amount = Dimension::Length(amount);
            style.text_align = align;
            dom.world_mut().insert_one(parent, style.clone()).unwrap();
            let result =
                layout_inline_context(&mut dom, &[key, abs], 100., parent, Point::ZERO, &env(&db));
            assert_eq!(result.static_positions[&abs].y, 0.);
            let flow = dom.world().get::<&InlineFlow>(key).unwrap();
            (
                flow.fragments[0].lines[0].runs[0].inline_start(),
                result.static_positions[&abs].x,
            )
        };
        let before = measure(0.);
        let after = measure(20.);
        assert!((after.0 - before.0 - delta).abs() < 0.01);
        assert!((after.1 - before.1 - delta).abs() < 0.01);
    }
}

#[test]
fn indent_vertical_negative_percentage_uses_the_inline_extent() {
    for mode in [WritingMode::VerticalLr, WritingMode::VerticalRl] {
        let (mut dom, parent, key, mut style, db) = cursor_fixture("1");
        style.writing_mode = mode;
        style.text_indent.amount = Dimension::Percentage(-10.);
        dom.world_mut().insert_one(parent, style).unwrap();
        for width in [100., 200.] {
            layout_inline_context(
                &mut dom,
                &[key],
                width,
                parent,
                Point::new(10., 25.),
                &env(&db),
            );
            let flow = dom.world().get::<&InlineFlow>(key).unwrap();
            let line = &flow.fragments[0].lines[0];
            assert_eq!(line.runs[0].inline_start(), 25. - width / 10.);
        }
    }
}

#[test]
fn indent_justify_distributes_only_the_remaining_space() {
    let (mut dom, parent, key, mut style, db) = cursor_fixture("1 2");
    let node = atom(&mut dom, parent, 150.);
    style.text_align = TextAlign::Justify;
    let mut measure = |amount| {
        style.text_indent.amount = Dimension::Length(amount);
        dom.world_mut().insert_one(parent, style.clone()).unwrap();
        let result =
            layout_inline_context(&mut dom, &[key, node], 100., parent, Point::ZERO, &env(&db));
        assert_eq!(result.line_count, 2);
        let flow = dom.world().get::<&InlineFlow>(key).unwrap();
        let first = &flow.fragments[0].lines[0];
        (first.runs[0].inline_start(), first.justify_word_spacing)
    };
    let before = measure(0.);
    let after = measure(20.);
    assert!(before.1 > 20.);
    assert_eq!(after.0, 20.);
    assert!((before.1 - after.1 - 20.).abs() < 0.01);
}

#[test]
fn indent_alone_can_force_the_second_atomic_to_wrap() {
    let db = FontDatabase::new();
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
    let mut style = ComputedStyle::default();
    let a = atom(&mut dom, parent, 40.);
    let b = atom(&mut dom, parent, 50.);
    for (amount, lines, expected) in [
        (0., 1, Point::new(40., 0.)),
        (15., 2, Point::new(0., 16.)),
        (-5., 1, Point::new(35., 0.)),
    ] {
        style.text_indent.amount = Dimension::Length(amount);
        dom.world_mut().insert_one(parent, style.clone()).unwrap();
        let result = layout_inline_context(&mut dom, &[a, b], 100., parent, Point::ZERO, &env(&db));
        assert_eq!(result.line_count, lines);
        assert_eq!(
            dom.world().get::<&LayoutBox>(b).unwrap().content.origin,
            expected
        );
    }
}

#[test]
fn indent_word_wrap_and_client_rects_follow_the_same_runs() {
    let (mut dom, parent, text, mut style, db) = cursor_fixture("1 2");
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(parent, span));
    assert!(dom.append_child(span, text));
    dom.world_mut()
        .insert_one(
            span,
            ComputedStyle {
                display: Display::Inline,
                ..style.clone()
            },
        )
        .unwrap();
    for (amount, count) in [(0., 1), (99., 2)] {
        style.text_indent.amount = Dimension::Length(amount);
        dom.world_mut().insert_one(parent, style.clone()).unwrap();
        let result = layout_inline_context(&mut dom, &[span], 100., parent, Point::ZERO, &env(&db));
        assert_eq!(result.line_count, count);
    }
    let flow = dom.world().get::<&InlineFlow>(span).unwrap();
    let rects = dom
        .world()
        .get::<&elidex_plugin::InlineClientRects>(span)
        .unwrap();
    assert_eq!(rects.0.len(), 2);
    for ((rect, line), expected) in rects.0.iter().zip(&flow.fragments[0].lines).zip([99., 0.]) {
        assert_eq!(rect.origin.x, expected);
        assert_eq!(line.runs[0].inline_start(), expected);
    }
}
