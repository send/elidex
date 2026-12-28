//! Which `white-space` decides whether a line can start between two items (CSS Text 3 §5.5):
//! that of the box around a space that disappears at the break, else that of the nearest
//! common ancestor of the two. Every expected width is a sum of the widths of whole texts.

use super::*;

/// Content of the measured `<div>`.
#[derive(Clone, Copy, Debug)]
enum Node {
    Text(&'static str),
    /// An inline `<span>` with its own `white-space`.
    Span(WhiteSpace, &'static [Node]),
    /// A `<span>` with `display: contents`, so without a box.
    Contents(WhiteSpace, &'static [Node]),
    /// An `inline-block` of this width.
    Atomic(f32),
    /// An absolutely positioned box, which leaves a placeholder.
    OutOfFlow,
}
use Node::{Atomic, Contents, OutOfFlow, Span, Text};
use WhiteSpace::{NoWrap, Normal, Pre, PreWrap};

/// What a line holds, in order.
#[derive(Clone, Copy, Debug)]
enum On {
    T(&'static str),
    A(f32),
}
use On::{A, T};

type Lines = &'static [&'static [On]];

/// `(white-space of the div, content, lines)`.
type Row = (WhiteSpace, &'static [Node], Lines);

fn fill(fx: &mut Fx, parent: Entity, nodes: &[Node]) {
    for node in nodes {
        let (display, white_space, children) = match *node {
            Text(text) => {
                fx.text(parent, text);
                continue;
            }
            Atomic(width) => {
                fx.ib(parent, width);
                continue;
            }
            OutOfFlow => {
                fx.ib_with(parent, 70.0, |s| s.position = Position::Absolute);
                continue;
            }
            Span(white_space, children) => (Display::Inline, white_space, children),
            Contents(white_space, children) => (Display::Contents, white_space, children),
        };
        let mut style = st(display);
        style.white_space = white_space;
        let span = fx.el(Some(parent), "span", style);
        fill(fx, span, children);
    }
}

fn div(fx: &mut Fx, white_space: WhiteSpace, nodes: &[Node]) -> Entity {
    let d = fx.d_with(|s| s.white_space = white_space);
    fill(fx, d, nodes);
    d
}

/// The members of a line, without the white space at its end.
fn shown(members: impl Iterator<Item = String>) -> Vec<String> {
    let mut members: Vec<_> = members.collect();
    while let Some(last) = members.pop() {
        let kept = last.trim_end();
        if !kept.is_empty() {
            members.push(kept.to_owned());
            break;
        }
    }
    members
}

fn want(lines: Lines) -> Vec<Vec<String>> {
    let member = |on: &On| match on {
        T(text) => (*text).to_owned(),
        A(width) => format!("[{width}]"),
    };
    lines
        .iter()
        .map(|line| shown(line.iter().map(member)))
        .collect()
}

/// The lines of `node` and of everything in it, after layout.
fn lines(fx: &Fx, node: Entity) -> Vec<Vec<String>> {
    let mut all = Vec::new();
    if let Ok(flow) = fx.dom.world().get::<&InlineFlow>(node) {
        for line in flow.fragments.iter().flat_map(|f| f.lines.iter()) {
            all.push(shown(line.runs.iter().map(|run| match run {
                elidex_ecs::InlineFlowRun::Text { text, .. } => text.clone(),
                elidex_ecs::InlineFlowRun::AtomicBox { entity, .. } => {
                    format!("[{}]", fx.width_of(*entity))
                }
            })));
        }
    }
    for child in fx.dom.composed_children(node) {
        all.extend(lines(fx, child));
    }
    all
}

fn width(fx: &Fx, line: &[On]) -> f32 {
    line.iter()
        .map(|on| match on {
            T(text) => fx.w(text),
            A(width) => *width,
        })
        .sum()
}

/// Layout makes the lines of the row at width 1 and at the min-content width, and the
/// min-content width is that of the widest of them.
#[track_caller]
fn check(name: &'static str, rows: &[Row]) {
    let mut case = Case::new(name);
    for &(white_space, nodes, expected) in rows {
        let mut fx = Fx::new();
        fx.font();
        let d = div(&mut fx, white_space, nodes);
        let what = format!("{white_space:?} {nodes:?}");
        let widest = expected
            .iter()
            .map(|line| width(&fx, line))
            .fold(0.0, f32::max);
        let (min, _) = fx.measure(d);
        case.eq1(&format!("{what}: min-content"), min, widest);
        for at in [1.0, min + 0.01] {
            fx.layout(d, at);
            let got = lines(&fx, d);
            let same = got == want(expected);
            case.holds(&format!("{what}: lines at {at}"), got, same);
        }
    }
    case.done();
}

/// Layout makes the lines of the row where 1 more than `room` is there, and none wider than
/// the min-content width where that is there.
#[track_caller]
fn check_at(room: &[On], (white_space, nodes, expected): Row) {
    let mut fx = Fx::new();
    fx.font();
    let d = div(&mut fx, white_space, nodes);
    let at = width(&fx, room) + 1.0;
    fx.layout(d, at);
    let mut case = Case::new("lines in a given room");
    let got = lines(&fx, d);
    let same = got == want(expected);
    case.holds(&format!("{nodes:?}: lines at {at}"), got, same);
    let (min, _) = fx.measure(d);
    fx.layout(d, min + 0.01);
    let widest = fx.widest_line(d);
    case.holds(
        &format!("{nodes:?}: widest line at min-content {min}"),
        widest,
        widest <= min + 0.05,
    );
    case.done();
}

#[test]
fn the_nearest_common_ancestor_or_the_box_of_the_space_decides() {
    check(
        "text, §5.5",
        &[
            (
                NoWrap,
                &[Text("AA"), Span(Normal, &[Text("BB")])],
                &[&[T("AA"), T("BB")]],
            ),
            (
                NoWrap,
                &[Text("AA "), Span(Normal, &[Text("BB")])],
                &[&[T("AA "), T("BB")]],
            ),
            (
                NoWrap,
                &[Span(Normal, &[Text("B CCC ")]), Text("DD")],
                &[&[T("B")], &[T("CCC")], &[T("DD")]],
            ),
            (
                Normal,
                &[Span(NoWrap, &[Text("AA"), Atomic(20.0), Atomic(30.0)])],
                &[&[T("AA"), A(20.0), A(30.0)]],
            ),
            (
                NoWrap,
                &[Text("AA"), Span(Normal, &[Atomic(20.0), Atomic(30.0)])],
                &[&[T("AA"), A(20.0)], &[A(30.0)]],
            ),
            (
                Normal,
                &[Text("AA"), Span(NoWrap, &[Text(" BB")])],
                &[&[T("AA"), T(" BB")]],
            ),
            (
                Normal,
                &[Span(NoWrap, &[Text("AA"), Span(NoWrap, &[Text("BB")])])],
                &[&[T("AA"), T("BB")]],
            ),
        ],
    );
}

#[test]
fn an_atomic_asks_the_same_ancestor_as_text() {
    check(
        "atomics, §5.5",
        &[
            (
                NoWrap,
                &[Atomic(20.0), Span(Normal, &[Atomic(30.0)])],
                &[&[A(20.0), A(30.0)]],
            ),
            (
                NoWrap,
                &[Atomic(20.0), Span(Normal, &[Text("BB CC")])],
                &[&[A(20.0), T("BB")], &[T("CC")]],
            ),
            (
                NoWrap,
                &[Span(Normal, &[Text("B CCC ")]), Atomic(20.0)],
                &[&[T("B")], &[T("CCC")], &[A(20.0)]],
            ),
            (
                NoWrap,
                &[Span(Normal, &[Atomic(20.0), Text(" ")]), Atomic(30.0)],
                &[&[A(20.0)], &[A(30.0)]],
            ),
            (
                NoWrap,
                &[Atomic(20.0), Span(Normal, &[Text(" BB")])],
                &[&[A(20.0)], &[T("BB")]],
            ),
            (
                Normal,
                &[Span(NoWrap, &[Atomic(20.0), Span(NoWrap, &[Atomic(30.0)])])],
                &[&[A(20.0), A(30.0)]],
            ),
            // The opportunity before the atomic is not that of the space.
            (
                Normal,
                &[Span(NoWrap, &[Text("AA ")]), Atomic(20.0)],
                &[&[T("AA")], &[A(20.0)]],
            ),
            (
                Normal,
                &[Span(NoWrap, &[Text("AA "), Atomic(20.0)])],
                &[&[T("AA "), A(20.0)]],
            ),
        ],
    );
}

#[test]
fn an_element_without_a_box_is_no_common_ancestor() {
    check(
        "display: contents",
        &[
            (
                Normal,
                &[Contents(NoWrap, &[Atomic(20.0), Atomic(30.0)])],
                &[&[A(20.0)], &[A(30.0)]],
            ),
            (
                Normal,
                &[Span(NoWrap, &[Atomic(20.0), Atomic(30.0)])],
                &[&[A(20.0), A(30.0)]],
            ),
            // Its text still has its own `white-space`, which decides at its space.
            (
                Normal,
                &[Span(
                    Normal,
                    &[Contents(NoWrap, &[Text("AA ")]), Text("BB")],
                )],
                &[&[T("AA "), T("BB")]],
            ),
            (
                Normal,
                &[Span(
                    Normal,
                    &[Contents(NoWrap, &[Atomic(20.0), Atomic(30.0)])],
                )],
                &[&[A(20.0)], &[A(30.0)]],
            ),
        ],
    );
}

#[test]
fn an_item_without_content_between_two_items_changes_nothing() {
    check(
        "items without content",
        &[
            (
                NoWrap,
                &[Text("AA"), OutOfFlow, Span(Normal, &[Text("BB")])],
                &[&[T("AA"), T("BB")]],
            ),
            (
                Normal,
                &[
                    Span(NoWrap, &[Atomic(20.0), OutOfFlow]),
                    Span(NoWrap, &[OutOfFlow, Atomic(30.0)]),
                ],
                &[&[A(20.0)], &[A(30.0)]],
            ),
            // The second space collapses into the first, which decides.
            (
                NoWrap,
                &[
                    Span(Normal, &[Text("AA ")]),
                    Text(" "),
                    Span(Normal, &[Text("BB")]),
                ],
                &[&[T("AA")], &[T("BB")]],
            ),
            // A space that stays is content.
            (
                NoWrap,
                &[Text("AA"), Span(Normal, &[Text(" ")]), Text("BB")],
                &[&[T("AA")], &[T("BB")]],
            ),
        ],
    );
}

#[test]
fn preserved_spaces_decide_as_the_spaces_of_their_box() {
    check(
        "preserved spaces",
        &[
            // The spaces of `pre` do not disappear: the common ancestor decides after them.
            (
                Normal,
                &[Span(Pre, &[Text("AA ")]), Span(NoWrap, &[Text("BB")])],
                &[&[T("AA ")], &[T("BB")]],
            ),
            (
                NoWrap,
                &[Span(PreWrap, &[Text("AA ")]), Text("BB")],
                &[&[T("AA")], &[T("BB")]],
            ),
            // The last space decides, and the one before it takes room.
            (
                Normal,
                &[
                    Span(PreWrap, &[Text("CCC ")]),
                    Span(NoWrap, &[Text(" ")]),
                    Text("BB"),
                ],
                &[&[T("CCC "), T(" "), T("BB")]],
            ),
        ],
    );
}

/// The opportunity after an atomic is there in front of a space too.
#[test]
fn a_line_can_start_after_an_atomic_in_front_of_a_space() {
    let mut fx = Fx::new();
    fx.font();
    let nodes = &[Atomic(20.0), Span(NoWrap, &[Text(" BB")])];
    let d = div(&mut fx, Normal, nodes);
    fx.layout(d, 1.0);
    let got = lines(&fx, d);
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got[0], ["[20]"]);
}

#[test]
fn a_picture_and_text_in_a_span_that_does_not_wrap_stay_together_in_a_paragraph() {
    check_at(
        &[T("aaa bbb")],
        (
            Normal,
            &[
                Text("aaa bbb "),
                Span(NoWrap, &[Atomic(20.0), Text(" ccc")]),
                Text(" ddd"),
            ],
            &[&[T("aaa bbb ")], &[A(20.0), T(" ccc")], &[T("ddd")]],
        ),
    );
}

#[test]
fn look_ahead_breaks_before_the_word_that_a_space_in_nowrap_follows() {
    check_at(
        &[T("aaa bbb")],
        (
            Normal,
            &[Text("aaa bbb"), Span(NoWrap, &[Text(" cc")])],
            &[&[T("aaa")], &[T("bbb"), T(" cc")]],
        ),
    );
}

#[test]
fn look_ahead_breaks_before_a_nowrap_span_that_ends_with_a_space() {
    check_at(
        &[T("aaa bb")],
        (
            Normal,
            &[Text("aaa "), Span(NoWrap, &[Text("bb ")]), Text("cc")],
            &[&[T("aaa")], &[T("bb "), T("cc")]],
        ),
    );
}

#[test]
fn look_ahead_breaks_before_the_word_that_an_atomic_joins() {
    check_at(
        &[T("bb"), A(20.0)],
        (
            NoWrap,
            &[Span(Normal, &[Text("a bb")]), Atomic(20.0)],
            &[&[T("a")], &[T("bb"), A(20.0)]],
        ),
    );
}

#[test]
fn look_ahead_breaks_before_the_word_that_text_joins() {
    check_at(
        &[T("bb"), T("cc")],
        (
            NoWrap,
            &[Span(Normal, &[Text("a bb")]), Span(Normal, &[Text("cc")])],
            &[&[T("a")], &[T("bb"), T("cc")]],
        ),
    );
}

#[test]
fn look_ahead_breaks_before_an_atomic_that_text_joins() {
    check_at(
        &[T("aaa "), A(20.0)],
        (
            Normal,
            &[Text("aaa "), Span(NoWrap, &[Atomic(20.0), Text(" bb")])],
            &[&[T("aaa")], &[A(20.0), T(" bb")]],
        ),
    );
}

/// Only the first word of `bb ccc` joins `aa`.
#[test]
fn look_ahead_counts_text_that_joins_up_to_its_first_break() {
    check_at(
        &[T("d "), T("aa"), T("bb")],
        (
            NoWrap,
            &[
                Span(Normal, &[Text("d aa")]),
                Span(Normal, &[Text("bb ccc")]),
            ],
            &[&[T("d aa"), T("bb ")], &[T("ccc")]],
        ),
    );
}

#[test]
fn a_piece_that_is_too_wide_with_what_joins_it_makes_no_empty_line() {
    check(
        "too wide at the start of a line",
        &[
            (
                NoWrap,
                &[Span(Normal, &[Text("AA")]), Text(" BB")],
                &[&[T("AA"), T(" BB")]],
            ),
            (
                Normal,
                &[Text("x "), Span(NoWrap, &[Text("AA"), Atomic(20.0)])],
                &[&[T("x")], &[T("AA"), A(20.0)]],
            ),
            (
                Normal,
                &[Text("x "), Span(NoWrap, &[Atomic(20.0), Text("AA")])],
                &[&[T("x")], &[A(20.0), T("AA")]],
            ),
        ],
    );
}

#[test]
fn an_atomic_without_width_does_not_cut_what_joins() {
    check_at(
        &[T("d AA")],
        (
            NoWrap,
            &[Span(Normal, &[Text("d AA")]), Atomic(0.0), Text("BB")],
            &[&[T("d")], &[T("AA"), A(0.0), T("BB")]],
        ),
    );
}

/// The box is exactly as wide as the text without the spaces at its end.
#[test]
fn white_space_alone_that_joins_needs_no_room() {
    const ROWS: &[(&[Node], Lines)] = &[
        (
            &[Text("a aaa "), Span(NoWrap, &[Text(" ")])],
            &[&[T("a aaa")]],
        ),
        (
            &[Text("a aaa"), Span(NoWrap, &[Text(" ")])],
            &[&[T("a aaa")]],
        ),
        (
            &[Text("a aaa "), Span(NoWrap, &[Text(" ")]), Text("bbb")],
            &[&[T("a aaa")], &[T("bbb")]],
        ),
    ];
    let mut case = Case::new("white space alone joins");
    for &(nodes, expected) in ROWS {
        let mut fx = Fx::new();
        fx.font();
        let d = div(&mut fx, Normal, nodes);
        let room = fx.w("a aaa");
        fx.layout(d, room);
        let got = lines(&fx, d);
        let same = got == want(expected);
        case.holds(&format!("{nodes:?}"), got, same);
    }
    case.done();
}

/// The second page resumes inside the first run, whose last word ` ee` joins.
#[test]
fn look_ahead_is_right_after_a_page_break_inside_a_run() {
    let mut fx = Fx::new();
    fx.font();
    let nodes = &[Text("aaa bbb ccc ddd"), Span(NoWrap, &[Text(" ee")])];
    let d = div(&mut fx, Normal, nodes);
    let width = fx.w("aaa bbb") + 1.0;
    let children = fx.dom.composed_children(d);
    let mut progress = None;
    let mut pages = Vec::new();
    for _ in 0..3 {
        let page = crate::inline::InlineFragConstraint {
            available_block: 1.0,
            orphans: 1,
            widows: 1,
            progress,
            fragmentation_type: crate::FragmentationType::Page,
        };
        progress = crate::inline::layout_inline_context_fragmented(
            &mut fx.dom,
            &children,
            width,
            Some(width),
            d,
            None,
            None,
            elidex_plugin::Point::ZERO,
            &env(&fx.fonts),
            Some(&page),
        )
        .continuation;
        pages.extend(lines(&fx, d));
    }
    assert!(progress.is_none());
    let expected: Lines = &[&[T("aaa bbb")], &[T("ccc")], &[T("ddd"), T(" ee")]];
    assert_eq!(pages, want(expected));
}

#[test]
fn lines_that_look_ahead_breaks_end_at_the_end_edge() {
    let mut fx = Fx::new();
    fx.font();
    let nodes = &[Text("aaa bbb"), Span(NoWrap, &[Text(" cc")])];
    let d = fx.d_with(|s| s.text_align = elidex_plugin::TextAlign::End);
    fill(&mut fx, d, nodes);
    let room = fx.w("aaa bbb") + 1.0;
    fx.layout(d, room);
    let first = fx.dom.composed_children(d)[0];
    let starts: Vec<f32> = {
        let flow = fx.dom.world().get::<&InlineFlow>(first).unwrap();
        let lines = flow.fragments.iter().flat_map(|f| f.lines.iter());
        lines.map(|line| line.runs[0].inline_start()).collect()
    };
    let mut case = Case::new("text-align: end");
    case.count("lines", starts.len(), 2);
    case.eq1("first line", starts[0], room - fx.w("aaa"));
    case.eq1("last line", starts[1], room - fx.w("bbb") - fx.w(" cc"));
    case.done();
}
