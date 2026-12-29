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
    let cancelled = Dimension::Length(-20.)
        .interpolate(
            &Dimension::Percentage(20.),
            0.5,
            elidex_plugin::css_resolve::LengthRange::All,
        )
        .unwrap();
    for (amount, width, hanging, x) in [
        (cancelled, 117., false, 0.),
        (Dimension::Length(110.), 17., false, -27.),
        (Dimension::ZERO, 117., false, 0.),
        (Dimension::Length(12.), 117., true, 0.),
        (Dimension::Length(-10.), 17., false, 93.),
    ] {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        dom.world_mut()
            .insert_one(
                parent,
                ComputedStyle {
                    direction: Direction::Rtl,
                    text_indent: TextIndent {
                        amount,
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
fn indent_overflow_uses_start_in_both_directions() {
    let db = FontDatabase::new();
    for (direction, expected) in [(Direction::Ltr, 20.), (Direction::Rtl, -10.)] {
        for text_align in [TextAlign::Center, TextAlign::End] {
            let mut dom = EcsDom::new();
            let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
            let mut style = ComputedStyle {
                direction,
                text_align,
                ..Default::default()
            };
            style.text_indent.amount = Dimension::Length(20.);
            dom.world_mut().insert_one(parent, style).unwrap();
            let node = atom(&mut dom, parent, 90.);
            layout_inline_context(&mut dom, &[node], 100., parent, Point::ZERO, &env(&db));
            assert_eq!(
                dom.world()
                    .get::<&LayoutBox>(node)
                    .unwrap()
                    .content
                    .origin
                    .x,
                expected
            );
        }
    }
}

fn absolute(dom: &mut EcsDom) -> Entity {
    let abs = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.world_mut()
        .insert_one(
            abs,
            ComputedStyle {
                display: Display::Block,
                position: Position::Absolute,
                width: Dimension::ZERO,
                ..Default::default()
            },
        )
        .unwrap();
    abs
}

#[test]
fn indent_blockified_direct_child_current_limitation() {
    // #11-positioned-static-position-propagation: the block stack still skips
    // this placeholder. Change the child's expected x to 20 when it joins the line.
    let (mut dom, parent, key, mut style, db) = cursor_fixture("1");
    style.position = Position::Relative;
    style.display = Display::Block;
    style.text_indent.amount = Dimension::Length(20.);
    dom.world_mut().insert_one(parent, style).unwrap();
    let abs = absolute(&mut dom);
    assert!(dom.insert_before(parent, abs, key));
    crate::block::layout_block(&mut dom, parent, 100., Point::ZERO, &db);
    assert_eq!(
        dom.output::<InlineFlow>(key).unwrap().fragments[0].lines[0].runs[0].inline_start(),
        20.
    );
    assert_eq!(
        dom.world().get::<&LayoutBox>(abs).unwrap().content.origin.x,
        0.
    );
}

#[test]
fn indent_nested_static_position_follows_aligned_atomic() {
    let db = FontDatabase::new();
    for (text_align, expected) in [(TextAlign::Start, 40.), (TextAlign::Center, 70.)] {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        let mut style = ComputedStyle {
            text_align,
            ..Default::default()
        };
        style.text_indent.amount = Dimension::Length(20.);
        dom.world_mut().insert_one(parent, style).unwrap();
        let span = dom.create_element_ownerless_fixture("span", Attributes::default());
        dom.world_mut()
            .insert_one(
                span,
                ComputedStyle {
                    display: Display::Inline,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(dom.append_child(parent, span));
        let node = atom(&mut dom, span, 20.);
        let abs = absolute(&mut dom);
        assert!(dom.append_child(span, abs));
        let result = layout_inline_context(&mut dom, &[span], 100., parent, Point::ZERO, &env(&db));
        assert_eq!(
            dom.world().get::<&LayoutBox>(node).unwrap().content.right(),
            expected
        );
        assert_eq!(result.static_positions[&abs], Point::new(expected, 0.));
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
    let abs = absolute(&mut dom);
    assert!(dom.append_child(parent, abs));
    let node = atom(&mut dom, parent, 150.);
    style.text_align = TextAlign::Justify;
    let mut measure = |amount| {
        style.text_indent.amount = Dimension::Length(amount);
        dom.world_mut().insert_one(parent, style.clone()).unwrap();
        let result = layout_inline_context(
            &mut dom,
            &[key, abs, node],
            100.,
            parent,
            Point::ZERO,
            &env(&db),
        );
        assert_eq!(result.line_count, 2);
        if amount != 0. {
            assert!((result.static_positions[&abs].x - 100.).abs() < 0.01);
        }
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
