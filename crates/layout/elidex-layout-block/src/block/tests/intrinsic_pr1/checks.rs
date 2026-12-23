//! §7.8 of the plan: facts about main that PR 1 is written on, checked before its code. Each
//! test states one fact; a red one is a difference to bring to the PM, not to work round.

use super::*;
use crate::inline::{collect_inline_items, InlineItem};

fn items(fx: &Fx, d: Entity) -> Vec<InlineItem> {
    let style = crate::get_style(&fx.dom, d);
    let children = fx.dom.composed_children(d);
    collect_inline_items(&fx.dom, &children, &style, d, None, false).0
}

/// §7.8 row 1: the inline measure and inline layout take text widths from the same measured
/// runs, so a run of text measures as wide as its widest laid-out line, at a zero and at a very
/// large width.
#[test]
fn check_text_measure_matches_text_layout() {
    let mut fx = Fx::new();
    fx.font();
    let d = fx.d();
    fx.text(d, "ab cdef ghi");
    let measured = fx.measure(d);
    let mut case = Case::new("§7.8 row 1");
    case.lines_match(&mut fx, d, measured);
    case.done();
}

/// §7.8 row 2 (fact 2): an inline `<img>` with a decoded picture is one `InlineItem::Atomic`
/// (`inline_child`, `is_atomic_inline_element`); so is an inline `<iframe>`.
#[test]
fn check_inline_image_and_iframe_are_atomic_items() {
    let mut fx = Fx::new();
    let d = fx.d();
    fx.img(d, |s| s.display = Display::Inline);
    let d2 = fx.d();
    fx.iframe(d2, |_| {});
    let mut case = Case::new("§7.8 row 2");
    for (what, d) in [("inline img", d), ("inline iframe", d2)] {
        let list = items(&fx, d);
        let atomic = matches!(list.as_slice(), [InlineItem::Atomic { .. }]);
        case.holds(what, list.len(), atomic);
    }
    case.done();
}

/// §7.8 row 3 (fact 3): an `inline-block` with a set width, alone on a wide line, has a margin
/// box of its own width.
#[test]
fn check_sized_inline_block_takes_its_own_width_on_a_line() {
    let mut fx = Fx::new();
    let d = fx.d();
    let ib = fx.ib(d, 40.0);
    fx.layout(d, 400.0);
    let width = fx
        .dom
        .world()
        .get::<&LayoutBox>(ib)
        .map(|lb| lb.margin_box().size.width)
        .expect("a LayoutBox");
    let mut case = Case::new("§7.8 row 3");
    case.eq1("margin box of ib(40) on a 400px line", width, 40.0);
    case.done();
}

/// §7.8 rows 4 and 5 (fact 4): a preserved line feed under `white-space: pre`, and a `<br>`,
/// each reach the item list as a mandatory break inside a text item.
#[test]
fn check_line_feed_and_br_are_breaks_in_text_items() {
    let mut fx = Fx::new();
    let pre = fx.d_with(|s| s.white_space = WhiteSpace::Pre);
    fx.text(pre, "a\nb");
    let br_parent = fx.d();
    fx.text(br_parent, "a");
    fx.el(Some(br_parent), "br", st(Display::Inline));
    fx.text(br_parent, "b");
    let mut case = Case::new("§7.8 rows 4, 5");
    for (what, d) in [
        ("row 4: line feed under pre", pre),
        ("row 5: <br>", br_parent),
    ] {
        let texts: Vec<String> = items(&fx, d)
            .into_iter()
            .map(|item| match item {
                InlineItem::Text(run) => run.text,
                InlineItem::Atomic { .. } => "<atomic>".into(),
                InlineItem::Placeholder(_) => "<placeholder>".into(),
            })
            .collect();
        let ok = texts.iter().any(|t| t.contains('\n'));
        case.holds(what, texts, ok);
    }
    case.done();
}

/// §7.8 row 6: whether layout wraps under `white-space: nowrap` and `pre`. Holds (case 19 is
/// written) when the second atomic stays on the first line in a container too narrow for both.
#[test]
#[ignore = "#11-white-space-nowrap-ignored-by-line-breaking: layout wraps under nowrap and pre"]
fn check_layout_does_not_wrap_under_nowrap_or_pre() {
    let mut fx = Fx::new();
    let mut case = Case::new("§7.8 row 6");
    for ws in [WhiteSpace::NoWrap, WhiteSpace::Pre] {
        let d = fx.d_with(|s| s.white_space = ws);
        let a = fx.ib(d, 30.0);
        fx.text(d, " ");
        let b = fx.ib(d, 30.0);
        fx.layout(d, 40.0);
        let y = |e| {
            fx.dom
                .world()
                .get::<&LayoutBox>(e)
                .map(|lb| lb.content.origin.y)
                .expect("a LayoutBox")
        };
        let (ya, yb) = (y(a), y(b));
        case.holds(
            &format!("{ws:?}: both atomics on one line"),
            (ya, yb),
            ya == yb,
        );
    }
    case.done();
}
