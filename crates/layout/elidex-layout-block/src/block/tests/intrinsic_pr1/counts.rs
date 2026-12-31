//! §7.7 cases 17, 24 and 31(a): deep chains, the value of one measure, and what a measure
//! may run (§7.2: the measure enters a probe exactly where main's does). The counts of measure
//! calls read the measure's `#[cfg(test)]` counters: calls of the inline measure
//! (`MEASURE_CALLS`) and calls of a measure entry for one box (`MEASURES`). The block walk's
//! checks for a direct atomic (`DIRECT_ATOMIC_CHECKS`) and the pieces of text the inline measure
//! measures for min-content (`WORD_MEASURES`) are counted the same way.

use super::*;
use crate::inline::measure::{MEASURE_CALLS, WORD_MEASURES};
use crate::intrinsic::{DIRECT_ATOMIC_CHECKS, MEASURES};
use elidex_ecs::InlineFlow;
use elidex_plugin::Float;

/// Counts the calls of a measure entry for `tracked` while `run` runs.
fn measures_of<T>(tracked: Entity, run: impl FnOnce() -> T) -> (T, usize) {
    MEASURES.set((Some(tracked), 0));
    let out = run();
    let (_, count) = MEASURES.replace((None, 0));
    (out, count)
}

/// Case 17: 12 auto-width `inline-block`s nested, the innermost holding `ib(10)`. One measure
/// of level k gives 10 / 10.
#[test]
fn case17_nested_inline_blocks_value() {
    let mut case = Case::new("case 17");
    for k in [1usize, 6] {
        let mut fx = Fx::new();
        let d = fx.d();
        let mut levels = Vec::new();
        let mut parent = d;
        for _ in 0..12 {
            parent = fx.auto_ib(parent, |_| {});
            levels.push(parent);
        }
        fx.ib(parent, 10.0);
        case.eq(
            &format!("measure of level {k}"),
            fx.measure(levels[k - 1]),
            (10.0, 10.0),
        );
    }
    case.done();
}

/// Case 17: calls of the inline measure during one measure of level k: one per level from k
/// down to the innermost, 13 − k.
#[test]
fn case17_calls_of_the_inline_measure() {
    let mut case = Case::new("case 17 count");
    for k in [1usize, 6] {
        let mut fx = Fx::new();
        let d = fx.d();
        let mut levels = Vec::new();
        let mut parent = d;
        for _ in 0..12 {
            parent = fx.auto_ib(parent, |_| {});
            levels.push(parent);
        }
        fx.ib(parent, 10.0);
        MEASURE_CALLS.set(0);
        fx.measure(levels[k - 1]);
        case.count(
            &format!("calls of the inline measure, level {k}"),
            MEASURE_CALLS.get(),
            13 - k,
        );
    }
    case.done();
}

/// Case 24: a mixed chain 12 deep, each level an empty block beside an auto-width
/// `inline-block` that holds the next level; the innermost level is an empty block beside
/// `ib(10)`. One measure of the outermost gives 10 / 10 and measures `ib(10)` once (a walk
/// that measured each `inline-block` in the child loop and again as an atomic gives 2048).
#[test]
fn case24_mixed_chain_value() {
    let mut fx = Fx::new();
    let d = fx.d();
    let mut parent = d;
    for _ in 0..12 {
        fx.block(parent, |_| {});
        parent = fx.auto_ib(parent, |_| {});
    }
    fx.block(parent, |_| {});
    let inner = fx.ib(parent, 10.0);
    let mut case = Case::new("case 24");
    let (m, measures) = measures_of(inner, || fx.measure(d));
    case.eq("measure of the outermost", m, (10.0, 10.0));
    case.count("measures of the innermost box", measures, 1);
    case.done();
}

/// The alternating chain of §7.2: an auto-width `inline-block` A₁ in D whose only child is a
/// block B₁ in the orthogonal writing mode, whose only content is an `inline-block` A₂ in B₁'s
/// mode, and so on for `n` levels, with a 10×10 box inside Bₙ. Returns (A, B, innermost).
fn alternating_chain(fx: &mut Fx, d: Entity, n: usize) -> (Vec<Entity>, Vec<Entity>, Entity) {
    let (mut a_list, mut b_list) = (Vec::new(), Vec::new());
    let mut parent = d;
    let mut mode = WritingMode::HorizontalTb;
    for _ in 0..n {
        let a = fx.auto_ib(parent, |s| s.writing_mode = mode);
        mode = if mode == WritingMode::HorizontalTb {
            WritingMode::VerticalRl
        } else {
            WritingMode::HorizontalTb
        };
        let b = fx.block(a, |s| s.writing_mode = mode);
        a_list.push(a);
        b_list.push(b);
        parent = b;
    }
    let inner = fx.block(parent, |s| {
        s.writing_mode = mode;
        s.width = px(10.0);
        s.height = px(10.0);
    });
    (a_list, b_list, inner)
}

/// What one entity holds after a pass: its children, `ComputedStyle`, `LayoutBox` and
/// `InlineFlow`.
#[derive(Debug, PartialEq)]
struct Held {
    entity: Entity,
    children: Vec<Entity>,
    style: Option<ComputedStyle>,
    layout: Option<LayoutBox>,
    flow: Option<InlineFlow>,
}

/// Every entity under `root` (inclusive): its children, `ComputedStyle`, `LayoutBox` and
/// `InlineFlow`.
fn snapshot(dom: &EcsDom, root: Entity) -> Vec<Held> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(e) = stack.pop() {
        let children = dom.composed_children(e);
        let world = dom.world();
        out.push(Held {
            entity: e,
            children: children.clone(),
            style: world.get::<&ComputedStyle>(e).ok().map(|s| (*s).clone()),
            layout: world.get::<&LayoutBox>(e).ok().map(|b| (*b).clone()),
            flow: world.get::<&InlineFlow>(e).ok().map(|f| (*f).clone()),
        });
        stack.extend(children);
    }
    out
}

/// Case 31(a): one measure of D holding the alternating chain (n = 12) runs no layout,
/// measures nothing below the first orthogonal block, writes nothing, and gives 0 / 0 (an orthogonal box inside an atomic counts zero until PR 4, §7.2).
#[test]
fn case31a_measure_of_the_alternating_chain() {
    let mut fx = Fx::new();
    let d = fx.d();
    let (_, b_list, inner) = alternating_chain(&mut fx, d, 12);
    let before = snapshot(&fx.dom, d);
    reset_counts(&b_list);
    let (m, measures) = measures_of(inner, || fx.measure(d));
    let (dispatches, probes) = (DISPATCHES.get(), TRACKED_PROBES.get());
    let after = snapshot(&fx.dom, d);
    let mut case = Case::new("case 31(a)");
    case.eq("value", m, (0.0, 0.0));
    case.count("probes of a B", probes, 0);
    case.count("measures of the innermost box", measures, 0);
    case.count("layout dispatches", dispatches, 0);
    case.holds(
        "tree and components equal before and after",
        (),
        before == after,
    );
    case.done();
}

/// A float whose only child is a block in the other writing mode, which holds such a float, and
/// so on for 12 levels. Each float asks for its content sizes, which lay the block out. If the
/// layouts inside that one did so too, there would be 2¹² of the innermost box. They ask, but
/// lay nothing out for it, so the layouts grow as the cube of the levels.
#[test]
fn floats_in_alternating_writing_modes_do_not_double_the_layouts() {
    const N: usize = 12;
    let mut fx = Fx::new();
    let d = fx.d();
    let mut parent = d;
    let mut mode = WritingMode::HorizontalTb;
    for _ in 0..N {
        let float = fx.block(parent, |s| {
            s.writing_mode = mode;
            s.float = Float::Left;
        });
        mode = if mode == WritingMode::HorizontalTb {
            WritingMode::VerticalRl
        } else {
            WritingMode::HorizontalTb
        };
        parent = fx.block(float, |s| s.writing_mode = mode);
    }
    fx.block(parent, |s| {
        s.writing_mode = mode;
        s.width = px(10.0);
        s.height = px(10.0);
    });
    reset_counts(&[]);
    fx.layout(d, 400.0);
    let layouts = DISPATCHES.get();
    let mut case = Case::new("alternating floats");
    case.holds(
        &format!("layouts at {N} levels"),
        layouts,
        layouts <= N * N * N,
    );
    case.done();
}

/// The block walk tells a direct atomic from a nested one with a bounded number of checks per
/// atomic: an empty block followed by N `inline-block`s with no white space between them
/// (a box with a block-level child, so every atomic is a direct one) takes at most 2·N
/// checks. A search of the direct atomics from the start for each atomic takes N(N+1)/2.
#[test]
fn block_walk_checks_each_direct_atomic_a_bounded_number_of_times() {
    const N: usize = 1000;
    let mut fx = Fx::new();
    let d = fx.d();
    fx.block(d, |_| {});
    for _ in 0..N {
        fx.ib(d, 1.0);
    }
    DIRECT_ATOMIC_CHECKS.set(0);
    let m = fx.measure(d);
    let checks = DIRECT_ATOMIC_CHECKS.replace(0);
    let mut case = Case::new("block walk, direct atomics");
    case.eq("value", m, (1.0, 1000.0));
    case.holds(
        &format!("checks at N = {N} (≤ 2·N)"),
        checks,
        checks <= 2 * N,
    );
    case.done();
}

/// A caller that reads only max-content measures no word for min-content: the max-content of
/// `a b c` for an absolutely positioned box (`max_content_width`) or a float measures 0 words,
/// where the block measure, which reads both sizes, measures the 3. The max-content is the same.
#[test]
fn max_content_only_measures_no_word_for_min_content() {
    let mut fx = Fx::new();
    fx.font();
    let d = fx.d();
    fx.text(d, "a b c");
    let mut case = Case::new("max-content only");
    WORD_MEASURES.set(0);
    let max = crate::block::children::max_content_width(&fx.dom, d, &fx.fonts, 0);
    case.count("words measured, max only", WORD_MEASURES.replace(0), 0);
    let (_, both_max) = fx.measure(d);
    case.count("words measured, both", WORD_MEASURES.replace(0), 3);
    case.eq1("max-content, max only ≡ both", max, both_max);
    let container = fx.d();
    let float = fx.block(container, |s| s.float = Float::Left);
    fx.text(float, "a b c");
    WORD_MEASURES.set(0);
    fx.layout(container, 1000.0);
    case.count("words measured, float", WORD_MEASURES.replace(0), 0);
    case.eq1("width of the float", fx.width_of(float), both_max);
    case.done();
}

/// A box four blocks deep is measured once by a measure of the outermost, and the boxes that
/// share the floats around them are measured once each.
#[test]
fn a_measure_asks_each_wrapper_once() {
    let mut fx = Fx::new();
    let d = fx.d();
    fx.block(d, |s| s.float = Float::Left);
    let mut chain = Vec::new();
    let mut parent = d;
    for _ in 0..4 {
        parent = fx.block(parent, |s| s.padding.left = px(5.0));
        chain.push(parent);
    }
    chain.push(fx.ib(parent, 10.0));
    let mut case = Case::new("wrappers");
    for (level, &entity) in chain.iter().enumerate() {
        let (m, measures) = measures_of(entity, || fx.measure(d));
        case.eq("value", m, (30.0, 30.0));
        case.count(&format!("measures of level {level}"), measures, 1);
    }
    case.done();
}

/// Blocks and floats nested by turns, `depth` of each, in an auto-width `inline-block`: a
/// measure asks the innermost box once. A layout measures the `inline-block` and then each
/// float for its own width.
#[test]
fn nested_wrappers_and_floats_are_asked_once() {
    let mut case = Case::new("wrappers and floats");
    for depth in 1..=4 {
        let mut fx = Fx::new();
        let d = fx.d();
        let mut parent = fx.auto_ib(d, |_| {});
        for _ in 0..depth {
            let wrapper = fx.block(parent, |_| {});
            parent = fx.block(wrapper, |s| s.float = Float::Left);
        }
        let inner = fx.ib(parent, 10.0);
        let (_, measures) = measures_of(inner, || fx.measure(d));
        case.count(&format!("measure, depth {depth}"), measures, 1);
        let (_, measures) = measures_of(inner, || fx.layout(d, 500.0));
        case.count(&format!("layout, depth {depth}"), measures, 1 + depth);
    }
    case.done();
}

/// Only the floats of a definite-width block that count outside it are asked: not its other
/// contents, which do not set its size.
#[test]
fn a_definite_block_is_asked_for_its_start_floats_only() {
    let mut fx = Fx::new();
    let d = fx.d();
    let definite = fx.block(d, |s| s.width = px(50.0));
    let inline = fx.ib(definite, 10.0);
    let context = fx.block(definite, |s| s.display = Display::FlowRoot);
    let start = fx.block(definite, |s| s.float = Float::Left);
    let end = fx.block(definite, |s| s.float = Float::Right);
    let mut case = Case::new("definite block");
    for (what, entity, want) in [
        ("inline", inline, 0),
        ("context", context, 0),
        ("start float", start, 1),
        ("end float", end, 0),
    ] {
        let (m, measures) = measures_of(entity, || fx.measure(d));
        case.eq("value", m, (50.0, 50.0));
        case.count(what, measures, want);
    }
    case.done();
}

/// CSS Tables 3 §2.1. An image with table display is still replaced.
/// Its definite width answers the horizontal parent's question directly.
#[test]
fn orthogonal_image_with_table_display_uses_its_width_without_a_probe() {
    let mut fx = Fx::new();
    let parent = fx.d();
    let image = fx.img(parent, |style| {
        style.display = Display::Table;
        style.writing_mode = WritingMode::VerticalRl;
        style.width = px(37.);
    });
    reset_counts(&[image]);
    let (sizes, measures) = measures_of(image, || {
        crate::intrinsic::intrinsic_contribution(
            &mut fx.dom,
            image,
            elidex_plugin::WritingModeContext::default(),
            Size {
                width: None,
                height: None,
            },
            &env(&fx.fonts),
        )
    });
    assert_eq!((sizes.min_content, sizes.max_content), (37., 37.));
    assert_eq!(measures, 1);
    assert_eq!(TRACKED_PROBES.get(), 0);
    assert_eq!(DISPATCHES.get(), 0);
}
