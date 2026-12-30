use super::*;
use elidex_ecs::{InlineFlow, PseudoElementMarker, TextContent};

#[test]
fn persists_single_line_flow() {
    let Some((mut dom, parent, _style, font_db)) = setup_inline_test("Hello") else {
        return;
    };
    let children = dom.composed_children(parent);
    let key = run_start(&dom, parent);
    layout_inline_context(
        &mut dom,
        &children,
        800.0,
        parent,
        Point::ZERO,
        &env(&font_db),
    );

    let flow = dom
        .world()
        .get::<&InlineFlow>(key)
        .expect("simple horizontal text run should persist an InlineFlow");
    assert_eq!(
        flow.fragments[0].lines.len(),
        1,
        "single short word → one line"
    );
    let line = &flow.fragments[0].lines[0];
    assert_eq!(line.block_start, 0.0, "content origin is ZERO");
    assert_eq!(line.runs.len(), 1);
    assert_eq!(line.runs[0].text(), Some("Hello"));
    assert_eq!(line.runs[0].inline_start(), 0.0, "left-aligned start");
    // The run's entity is the style source (the <p>), not the text-node key.
    assert_eq!(line.runs[0].entity(), parent);
}

#[test]
fn coalesces_break_pieces_on_one_line() {
    let Some((mut dom, parent, _style, font_db)) = setup_inline_test("hello world") else {
        return;
    };
    let children = dom.composed_children(parent);
    let key = run_start(&dom, parent);
    // Wide container: both words fit on one line.
    layout_inline_context(
        &mut dom,
        &children,
        800.0,
        parent,
        Point::ZERO,
        &env(&font_db),
    );

    let flow = dom.world().get::<&InlineFlow>(key).expect("should persist");
    assert_eq!(flow.fragments[0].lines.len(), 1);
    assert_eq!(
        flow.fragments[0].lines[0].runs.len(),
        1,
        "contiguous same-entity break pieces coalesce into one run"
    );
    assert_eq!(
        flow.fragments[0].lines[0].runs[0].text(),
        Some("hello world")
    );
}

#[test]
fn multi_line_wrap_has_increasing_block_start() {
    let Some((mut dom, parent, _style, font_db)) = setup_inline_test("hello world") else {
        return;
    };
    let children = dom.composed_children(parent);
    let key = run_start(&dom, parent);
    // Tiny container forces a wrap at the space.
    layout_inline_context(
        &mut dom,
        &children,
        1.0,
        parent,
        Point::ZERO,
        &env(&font_db),
    );

    let flow = dom.world().get::<&InlineFlow>(key).expect("should persist");
    assert_eq!(flow.fragments[0].lines.len(), 2, "wraps into two lines");
    assert_eq!(flow.fragments[0].lines[0].block_start, 0.0);
    assert!(
        flow.fragments[0].lines[1].block_start > flow.fragments[0].lines[0].block_start,
        "second line below the first (block_start {} > {})",
        flow.fragments[0].lines[1].block_start,
        flow.fragments[0].lines[0].block_start
    );
    assert!(flow.fragments[0].lines[0].runs[0]
        .text()
        .is_some_and(|t| t.starts_with("hello")));
    assert_eq!(flow.fragments[0].lines[1].runs[0].text(), Some("world"));
}

#[test]
fn absolute_coordinates_offset_by_content_origin() {
    let Some((mut dom, parent, _style, font_db)) = setup_inline_test("Hi") else {
        return;
    };
    let children = dom.composed_children(parent);
    let key = run_start(&dom, parent);
    let origin = Point::new(10.0, 20.0);
    layout_inline_context(&mut dom, &children, 800.0, parent, origin, &env(&font_db));

    let flow = dom.world().get::<&InlineFlow>(key).expect("should persist");
    assert_eq!(
        flow.fragments[0].lines[0].block_start, 20.0,
        "block_start = origin.y"
    );
    assert_eq!(
        flow.fragments[0].lines[0].runs[0].inline_start(),
        10.0,
        "inline_start = origin.x (left-aligned)"
    );
}

#[test]
fn persists_pseudo_element_flow() {
    // Slice 3: pseudo `content` (incl. counter()) is resolved into the pseudo's
    // `TextContent` by the pre-layout generated-content pass, so layout measures
    // the real text and a plain-LTR, non-transformed pseudo run now persists like
    // any text run (the slice-1 `has_pseudo` gate is gone). Render consumes it.
    let Some((mut dom, parent, style, font_db)) = setup_inline_test("") else {
        return;
    };
    for &c in &dom.composed_children(parent) {
        dom.remove_child(parent, c);
    }
    let pseudo = dom.create_element_ownerless_fixture("span", Attributes::default());
    let pseudo_style = ComputedStyle {
        font_family: style.font_family.clone(),
        ..Default::default()
    };
    let _ = dom.world_mut().insert_one(pseudo, pseudo_style);
    let _ = dom
        .world_mut()
        .insert_one(pseudo, PseudoElementMarker::Before);
    let _ = dom.world_mut().insert_one(pseudo, TextContent("AB".into()));
    dom.append_child(parent, pseudo);

    let children = dom.composed_children(parent);
    let key = run_start(&dom, parent);
    layout_inline_context(
        &mut dom,
        &children,
        800.0,
        parent,
        Point::ZERO,
        &env(&font_db),
    );

    let flow = dom
        .world()
        .get::<&InlineFlow>(key)
        .expect("plain-LTR pseudo run with resolved text must persist (slice 3)");
    assert!(
        flow.fragments[0]
            .lines
            .iter()
            .flat_map(|l| &l.runs)
            .any(|r| r.text().is_some_and(|t| t.contains("AB"))),
        "persisted flow should carry the pseudo's resolved generated text"
    );
}

// (Vertical writing modes now persist — slice 2. See `persists_vertical_rl_flow`,
// `persists_vertical_lr_flow`, and `vertical_absolute_coordinates_swap_axes` below;
// the slice-1 `gate_excludes_vertical_writing_mode` was removed when the gate
// dropped.)

/// F9: off the paged path `layout_generation` is constant 0, so a run that
/// becomes non-persistable must be cleared by an explicit remove — not by
/// generation comparison. Persist, then re-layout gated-out, and assert removed.
#[test]
fn stale_flow_cleared_when_run_becomes_gated_out() {
    let Some((mut dom, parent, _style, font_db)) = setup_inline_test("Hello") else {
        return;
    };
    let children = dom.composed_children(parent);
    let key = run_start(&dom, parent);

    // Pass 1: simple run persists.
    layout_inline_context(
        &mut dom,
        &children,
        800.0,
        parent,
        Point::ZERO,
        &env(&font_db),
    );
    assert!(
        dom.world().get::<&InlineFlow>(key).is_ok(),
        "pass 1 persists"
    );

    // Make the run non-persistable: empty its text so the IFC produces no items
    // (justify no longer gates — it converged in slice 4 — so emptying the content is
    // the simplest "becomes non-persistable" flip; same generation = 0).
    let _ = dom
        .world_mut()
        .insert_one(key, TextContent(elidex_plugin::DomString::default()));

    // Pass 2: now non-persistable → the stale flow must be removed (not consumable).
    let children = dom.composed_children(parent);
    layout_inline_context(
        &mut dom,
        &children,
        800.0,
        parent,
        Point::ZERO,
        &env(&font_db),
    );
    assert!(
        dom.world().get::<&InlineFlow>(key).is_err(),
        "stale InlineFlow must be explicitly cleared when the run becomes gated out \
         (generation is constant 0 off the paged path, so it can't signal staleness)"
    );
}

#[test]
fn rtl_text_persists_logical_order() {
    // Slice 4 / bidi inverts the old `gate_excludes_rtl_text`: an RTL run now
    // persists an `InlineFlow` in **logical** order — layout stays logical, render
    // owns the UAX #9 L2 visual reorder at paint (master §4.2). So the persisted run
    // carries the logical (source-order) text, NOT a pre-reordered string.
    let Some((mut dom, parent, _style, font_db)) = setup_inline_test("שלום עולם") else {
        return;
    };
    let children = dom.composed_children(parent);
    let key = run_start(&dom, parent);
    layout_inline_context(
        &mut dom,
        &children,
        800.0,
        parent,
        Point::ZERO,
        &env(&font_db),
    );

    let flow = dom
        .world()
        .get::<&InlineFlow>(key)
        .expect("RTL run must now persist (render reorders visually, layout positions logically)");
    assert_eq!(
        flow.fragments[0].lines[0].runs[0].text(),
        Some("שלום עולם"),
        "persisted run carries the logical source-order text; visual reorder is render's job"
    );
}

#[test]
fn isolated_text_unit_projects_only_for_inline_layout() {
    let Some((mut dom, parent, _, font_db)) = setup_inline_test("initial") else {
        return;
    };
    let children = dom.composed_children(parent);
    let node = run_start(&dom, parent);
    let original = elidex_plugin::DomString::from_units(vec![0xd800, 65]);
    dom.set_text_data(node, original.clone()).unwrap();
    layout_inline_context(
        &mut dom,
        &children,
        800.0,
        parent,
        Point::ZERO,
        &env(&font_db),
    );
    let flow = dom.world().get::<&InlineFlow>(node).unwrap();
    let projected: String = flow.fragments[0]
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .filter_map(|run| run.text())
        .collect();
    assert_eq!(projected, "�A");
    assert_eq!(dom.world().get::<&TextContent>(node).unwrap().0, original);
}

#[test]
fn long_line_shapes_linear_bytes() {
    use crate::inline::measure::PACK_BYTES;
    use elidex_plugin::WhiteSpace;
    let db = FontDatabase::from_fixture(include_bytes!(
        "../../../../../../text/elidex-shaping/tests/fixtures/kana.ttf"
    ));
    let text = "あ".repeat(1000);
    for (white_space, width) in [
        (WhiteSpace::Normal, 100_000.),
        (WhiteSpace::Pre, 10.),
        (WhiteSpace::NoWrap, 10.),
    ] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        let key = dom.create_text_ownerless_fixture(&text);
        assert!(dom.append_child(doc, parent));
        assert!(dom.append_child(parent, key));
        dom.world_mut()
            .insert_one(
                parent,
                ComputedStyle {
                    white_space,
                    font_family: vec!["Kana".into()],
                    ..Default::default()
                },
            )
            .unwrap();
        let children = dom.composed_children(parent);
        PACK_BYTES.with(|n| n.set(0));
        layout_inline_context(&mut dom, &children, width, parent, Point::ZERO, &env(&db));
        let flow = dom.world().get::<&InlineFlow>(key).unwrap();
        assert_eq!(flow.fragments[0].lines.len(), 1);
        assert_eq!(
            flow.fragments[0].lines[0].runs[0].text(),
            Some(text.as_str())
        );
        let bytes = PACK_BYTES.with(std::cell::Cell::get);
        if white_space == WhiteSpace::Normal {
            assert!((text.len()..=5 * text.len()).contains(&bytes), "{bytes}");
        } else {
            assert_eq!(bytes, text.len());
        }
    }
}

#[test]
fn line_band_descent_never_repeats_a_step_or_measurement() {
    use crate::block::float::{FloatContext, FloatFrame};
    use crate::inline::{atomic::ATOMIC_LAYOUTS, measure::PACK_BYTES, pack::beside::TOTALS};
    use std::cell::{Cell, RefCell};
    const STEPS: usize = 8;
    let db = FontDatabase::from_fixture(include_bytes!(
        "../../../../../../text/elidex-shaping/tests/fixtures/kana.ttf"
    ));
    let text = "あ".repeat(1000);
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
    let atom = dom.create_element_ownerless_fixture("span", Attributes::default());
    let key = dom.create_text_ownerless_fixture(&text);
    dom.world_mut()
        .insert_one(
            parent,
            ComputedStyle {
                font_family: vec!["Kana".into()],
                ..Default::default()
            },
        )
        .unwrap();
    dom.world_mut()
        .insert_one(
            atom,
            ComputedStyle {
                display: Display::InlineBlock,
                width: Dimension::Length(90.),
                height: Dimension::Length(16.),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(dom.append_child(parent, atom));
    assert!(dom.append_child(parent, key));
    let ctx = RefCell::new(FloatContext::default());
    let frame = FloatFrame::new(&ctx);
    let mut ordinary = None;
    for stair in [false, true] {
        if stair {
            for y in 0..STEPS {
                ctx.borrow_mut().place_float(
                    elidex_plugin::Float::Left,
                    70.,
                    16.,
                    f32::from(u16::try_from(y).unwrap()) * 16.,
                    [0., 100.],
                );
            }
        }
        TOTALS.with(|n| n.set((0, 0, 0)));
        PACK_BYTES.with(|n| n.set(0));
        ATOMIC_LAYOUTS.with(|n| n.set(0));
        let result = crate::inline::layout_with_floats(
            &mut dom,
            &[atom, key],
            100.,
            Some(100.),
            parent,
            None,
            None,
            Point::ZERO,
            &env(&db),
            None,
            Some(frame),
        );
        let (lines, steps, drops) = TOTALS.with(Cell::get);
        assert_eq!(ATOMIC_LAYOUTS.with(Cell::get), 1);
        assert_eq!(lines, result.line_count);
        assert_eq!(drops, if stair { STEPS } else { 0 });
        let observed = (lines, steps, PACK_BYTES.with(Cell::get));
        assert_eq!(observed, *ordinary.get_or_insert(observed));
    }
}

#[test]
fn line_band_staircase_takes_at_most_two_steps_per_box() {
    use crate::block::float::{FloatContext, FloatFrame};
    use crate::inline::pack::beside::TOTALS;
    use std::cell::RefCell;
    const W: u16 = 64;
    let width = f32::from(W);
    let db = FontDatabase::from_fixtures(&[], "");
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
    dom.world_mut()
        .insert_one(parent, ComputedStyle::default())
        .unwrap();
    let mut children = Vec::new();
    for i in 0..W {
        let atom = dom.create_element_ownerless_fixture("span", Attributes::default());
        dom.world_mut()
            .insert_one(
                atom,
                ComputedStyle {
                    display: Display::InlineBlock,
                    width: Dimension::Length(1.),
                    height: Dimension::Length(if i == 0 { 16. } else { 20. + f64::from(i) }),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(dom.append_child(parent, atom));
        children.push(atom);
    }
    let ctx = RefCell::new(FloatContext::default());
    ctx.borrow_mut().place_float(
        elidex_plugin::Float::Left,
        width - 1.,
        10000.,
        20.,
        [0., width],
    );
    TOTALS.set((0, 0, 0));
    let result = crate::inline::layout_with_floats(
        &mut dom,
        &children,
        width,
        Some(width),
        parent,
        None,
        None,
        Point::ZERO,
        &env(&db),
        None,
        Some(FloatFrame::new(&ctx)),
    );
    assert_eq!(result.line_count, usize::from(W));
    let (lines, steps, drops) = TOTALS.get();
    assert_eq!((lines, drops), (usize::from(W), 0));
    assert!(steps <= 2 * usize::from(W));
}

#[test]
fn float_band_regression_counts_both_accepted_heights_before_wrap() {
    use crate::block::float::{FloatContext, FloatFrame};
    use elidex_plugin::{LineHeight, WhiteSpace};
    let db = FontDatabase::from_fixture(include_bytes!(
        "../../../../../../text/elidex-shaping/tests/fixtures/kana.ttf"
    ));
    let mut dom = EcsDom::new();
    let mut make = |style: ComputedStyle| {
        let node = dom.create_element_ownerless_fixture("span", Attributes::default());
        dom.world_mut().insert_one(node, style).unwrap();
        node
    };
    let parent = make(ComputedStyle::default());
    let group = make(ComputedStyle {
        white_space: WhiteSpace::NoWrap,
        ..Default::default()
    });
    let normal = make(ComputedStyle {
        font_family: vec!["Kana".into()],
        line_height: LineHeight::Px(16.),
        ..Default::default()
    });
    let atomic = |w, h| ComputedStyle {
        display: Display::InlineBlock,
        width: Dimension::Length(w),
        height: Dimension::Length(h),
        ..Default::default()
    };
    let short = make(atomic(10., 32.));
    let tall = make(atomic(200., 48.));
    let text = dom.create_text_ownerless_fixture("あ あ");
    for (p, c) in [
        (parent, group),
        (group, normal),
        (normal, text),
        (group, short),
        (parent, tall),
    ] {
        assert!(dom.append_child(p, c));
    }
    let ctx = std::cell::RefCell::new(FloatContext::default());
    ctx.borrow_mut()
        .place_float(elidex_plugin::Float::Left, 20., 100., 0., [0., 200.]);
    let result = crate::inline::layout_with_floats(
        &mut dom,
        &[group, tall],
        200.,
        Some(200.),
        parent,
        None,
        None,
        Point::ZERO,
        &env(&db),
        None,
        Some(FloatFrame::new(&ctx)),
    );
    assert_eq!(result.line_count, 2);
}
