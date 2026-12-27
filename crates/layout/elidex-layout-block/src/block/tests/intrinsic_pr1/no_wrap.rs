//! Min-content of runs whose `white-space` does not let lines wrap (CSS Text 3 §3, §5.5): the
//! widest piece between the places where layout can start a line. Every expected width is a sum
//! of the widths of whole one-line texts.

use super::*;

/// Content of the measured `<div>`.
#[derive(Clone, Copy, Debug)]
enum Part {
    /// Text of the `<div>` itself.
    Text(&'static str),
    /// Text in an inline `<span>` with its own `white-space`.
    Span(WhiteSpace, &'static str),
    Br,
    /// An `inline-block` of this width and height, so of this inline size in any mode.
    Atomic(f32),
    /// An absolutely positioned box, which leaves a placeholder.
    OutOfFlow,
    /// An inline box with `padding-top` and no content.
    EmptyBox,
}
use Part::{Atomic, Br, EmptyBox, OutOfFlow, Span, Text};
use WhiteSpace::{NoWrap, Normal, Pre, PreLine, PreWrap};

fn fill(fx: &mut Fx, d: Entity, parts: &[Part]) -> Vec<Entity> {
    let inherited = crate::get_style(&fx.dom, d).white_space;
    let inline = |white_space| {
        let mut style = st(Display::Inline);
        style.white_space = white_space;
        style
    };
    let mut add = |part: &Part| match *part {
        Text(text) => fx.text(d, text),
        Span(white_space, text) => {
            let span = fx.el(Some(d), "span", inline(white_space));
            fx.text(span, text);
            span
        }
        Br => fx.el(Some(d), "br", inline(inherited)),
        Atomic(size) => fx.ib_with(d, size, |s| s.height = px(size)),
        OutOfFlow => fx.ib_with(d, 70.0, |s| s.position = Position::Absolute),
        EmptyBox => {
            let mut style = inline(inherited);
            style.padding.top = px(1.0);
            fx.el(Some(d), "span", style)
        }
    };
    parts.iter().map(&mut add).collect()
}

/// One piece: its texts, and the sum of its atomics.
type Piece = (&'static [&'static str], f32);

/// `(white-space of the div, content, the piece that is the widest)`.
type Row = (WhiteSpace, &'static [Part], Piece);

/// The min-content is the width of the piece; layout at zero width has a line that wide, and
/// layout at the min-content width has none that is wider.
#[track_caller]
fn check(name: &'static str, mode: WritingMode, rows: &[Row]) {
    let mut case = Case::new(name);
    for (white_space, parts, (texts, atomics)) in rows {
        let mut fx = Fx::new();
        fx.font();
        let d = fx.d_with(|s| {
            s.white_space = *white_space;
            s.writing_mode = mode;
        });
        fill(&mut fx, d, parts);
        let axis = ShapeAxis::from_mode(mode, crate::get_style(&fx.dom, d).text_orientation);
        let want = texts.iter().map(|text| fx.advance(text, axis)).sum::<f32>() + atomics;
        let what = format!("{white_space:?} {parts:?}");
        let (min, _) = fx.measure(d);
        case.eq1(&format!("{what}: min-content"), min, want);
        fx.layout(d, 0.0);
        case.eq1(&format!("{what}: line at zero"), fx.widest_line(d), want);
        fx.layout(d, min + 0.01);
        case.eq1(
            &format!("{what}: line at min-content"),
            fx.widest_line(d),
            min,
        );
    }
    case.done();
}

const TEXT: &[Row] = &[
    (NoWrap, &[Text("AA AA AA")], (&["AA AA AA"], 0.0)),
    (Pre, &[Text("AA AA AA")], (&["AA AA AA"], 0.0)),
    (NoWrap, &[Text("AA BB ")], (&["AA BB"], 0.0)),
    // Forced breaks cut, wherever the longer line is.
    (Pre, &[Text("A\nBB BB BB")], (&["BB BB BB"], 0.0)),
    (Pre, &[Text("BB BB BB\nA")], (&["BB BB BB"], 0.0)),
    (
        NoWrap,
        &[Text("BB BB"), Br, Text("A AA AA A")],
        (&["A AA AA A"], 0.0),
    ),
    // Values that wrap keep their words.
    (Normal, &[Text("A BBB CC")], (&["BBB"], 0.0)),
    (PreWrap, &[Text("A BBB CC")], (&["BBB"], 0.0)),
    (PreLine, &[Text("A BBB\nCC")], (&["BBB"], 0.0)),
];

#[test]
fn text_that_does_not_wrap_is_one_piece() {
    check("one run", WritingMode::HorizontalTb, TEXT);
}

#[test]
fn text_that_does_not_wrap_is_one_piece_in_a_vertical_writing_mode() {
    check("one run, vertical", WritingMode::VerticalRl, TEXT);
    check("atomics, vertical", WritingMode::VerticalRl, ATOMICS);
}

#[test]
fn a_run_joins_what_is_before_it_only_in_a_parent_that_does_not_wrap() {
    check(
        "text runs",
        WritingMode::HorizontalTb,
        &[
            (
                Normal,
                &[Text("AAA "), Span(NoWrap, "BB BB"), Text(" C")],
                (&["BB BB"], 0.0),
            ),
            (
                Normal,
                &[Span(NoWrap, "BB BB "), Span(NoWrap, "C C")],
                (&["BB BB"], 0.0),
            ),
            (
                NoWrap,
                &[Text("AA "), Span(NoWrap, "BB BB")],
                (&["AA ", "BB BB"], 0.0),
            ),
            (
                NoWrap,
                &[Text("AA "), Span(Pre, "BB BB\nC")],
                (&["AA ", "BB BB"], 0.0),
            ),
            // The span can start a line and break inside; the text after it joins its last word.
            (
                NoWrap,
                &[Text("AA "), Span(Normal, "B CCC"), Text("DD")],
                (&["CCC", "DD"], 0.0),
            ),
            (
                NoWrap,
                &[Text("AA "), Span(Normal, "B CCC "), Text("DD")],
                (&["CCC ", "DD"], 0.0),
            ),
            // White space alone starts no line.
            (
                NoWrap,
                &[Text("AA"), Span(Normal, " "), Text("BB")],
                (&["AA", " ", "BB"], 0.0),
            ),
            (
                NoWrap,
                &[Text("AA"), OutOfFlow, EmptyBox, Text("BB")],
                (&["AA", "BB"], 0.0),
            ),
        ],
    );
}

const ATOMICS: &[Row] = &[
    (
        NoWrap,
        &[Atomic(20.0), Text("AA BB"), Atomic(30.0)],
        (&["AA BB"], 50.0),
    ),
    (Pre, &[Atomic(20.0), Atomic(30.0)], (&[], 50.0)),
    (
        NoWrap,
        &[Atomic(20.0), OutOfFlow, EmptyBox, Atomic(30.0), Text(" ")],
        (&[], 50.0),
    ),
    (NoWrap, &[Atomic(20.0), Br, Atomic(30.0)], (&[], 30.0)),
    (
        Normal,
        &[Atomic(20.0), Span(NoWrap, "AA BB"), Atomic(30.0)],
        (&["AA BB"], 0.0),
    ),
    (Normal, &[Atomic(20.0), Atomic(30.0)], (&[], 30.0)),
];

#[test]
fn an_atomic_starts_a_line_only_in_a_parent_that_wraps() {
    check("atomics", WritingMode::HorizontalTb, ATOMICS);
}

#[test]
fn text_and_an_atomic_stay_on_the_line_of_a_narrow_parent_that_does_not_wrap() {
    let mut fx = Fx::new();
    fx.font();
    let d = fx.d_with(|s| {
        s.white_space = NoWrap;
        s.width = px(10.0);
    });
    let atomic = fill(&mut fx, d, &[Text("A"), Atomic(8.0)])[1];
    let both = fx.w("A") + 8.0;
    fx.layout(d, 400.0);
    let origin = fx
        .dom
        .world()
        .get::<&LayoutBox>(atomic)
        .unwrap()
        .content
        .origin;
    let mut case = Case::new("A ib(8) in 10px");
    case.eq1("inline start of the atomic", origin.x, both - 8.0);
    case.eq1("block start of the atomic", origin.y, 0.0);
    let same = fx.d_with(|s| s.white_space = NoWrap);
    fill(&mut fx, same, &[Text("A"), Atomic(8.0)]);
    case.eq("sizes", fx.measure(same), (both, both));
    case.done();
}

/// Preserved spaces at the end of a line are not removed (CSS Text 3 §4.1.2), so they count.
#[test]
fn preserved_spaces_at_the_end_count() {
    let mut fx = Fx::new();
    fx.font();
    let d = fx.d_with(|s| s.white_space = Pre);
    fx.text(d, "AA  ");
    let width = fx.w("AA  ");
    let mut case = Case::new("pre, spaces at the end");
    case.eq("sizes", fx.measure(d), (width, width));
    case.done();
}
