//! Min-content takes every soft wrap opportunity of the text (CSS Sizing 3 §2.1), at the
//! places where layout breaks it (CSS Text 3 §5). Every character is 10px wide.

use super::indent::fixture;
use super::*;
use crate::inline::measure::{ASKED, MEASURE_CALLS, WORD_MEASURES};
use elidex_ecs::InlineFlowRun;
use WhiteSpace::{NoWrap, Normal, Pre, PreLine, PreWrap};

const MODES: [WhiteSpace; 5] = [Normal, NoWrap, Pre, PreWrap, PreLine];

fn font(s: &mut ComputedStyle) {
    s.font_family = vec!["Elidex Test Digits".into()];
    s.font_size = 20.0;
}

fn div(fx: &mut Fx, white_space: WhiteSpace, indent: f32, text: &str) -> Entity {
    let d = fx.d_with(|s| {
        font(s);
        s.white_space = white_space;
        s.text_indent.amount = px(indent);
    });
    fx.text(d, text);
    d
}

/// `(white-space, text-indent, text, min-content, max-content)`.
type Row = (WhiteSpace, f32, &'static str, f32, f32);

#[track_caller]
fn check(name: &'static str, rows: &[Row]) {
    let mut case = Case::new(name);
    for &(white_space, indent, text, min, max) in rows {
        let mut fx = fixture();
        let d = div(&mut fx, white_space, indent, text);
        let what = format!("{white_space:?} {indent} {text:?}");
        case.eq(&what, fx.measure(d), (min, max));
    }
    case.done();
}

/// CSS Text 3 §5: in Chinese and Japanese a line can break between most characters.
#[test]
fn a_line_can_break_between_ideographs() {
    check("ideographs", &[(Normal, 0.0, "日本語", 10.0, 30.0)]);
}

#[test]
fn a_line_does_not_break_before_closing_punctuation() {
    check("punctuation", &[(Normal, 0.0, "日本。", 20.0, 30.0)]);
}

#[test]
fn a_line_can_break_after_a_hyphen() {
    check("hyphen", &[(Normal, 0.0, "foo-bar", 40.0, 70.0)]);
}

#[test]
fn a_line_does_not_break_at_a_no_break_space() {
    check("no-break space", &[(Normal, 0.0, "AB\u{a0}CD", 50.0, 50.0)]);
}

#[test]
fn text_that_does_not_wrap_keeps_only_its_forced_breaks() {
    check(
        "no wrap",
        &[
            (NoWrap, 0.0, "日本 foo-bar", 100.0, 100.0),
            (Pre, 0.0, "日本 foo-bar", 100.0, 100.0),
            (Pre, 0.0, "日本語\nfoo-bar", 70.0, 70.0),
        ],
    );
}

/// CSS Text 3 §8.1: only the first line, here the first character, has the indent. Preserved
/// spaces before a word are content of that line; the word after them can go to the next one.
#[test]
fn the_indent_is_added_to_the_first_piece_only() {
    check(
        "indent",
        &[
            (Normal, 5.0, "日本", 15.0, 25.0),
            (PreWrap, 10.0, "  1234", 40.0, 70.0),
        ],
    );
}

/// What counts at the end of a line is what layout asks room for there: not the spaces and tabs
/// that hang (CSS Text 3 §4.1.2), which are none under `pre`. By step 4 an ideographic space hangs
/// too, except under `pre` (`#11-line-end-space-in-align-justify-decoration`); U+00A0 does not.
#[test]
fn spaces_at_the_end_of_a_line_count_as_layout_counts_them() {
    let mut case = Case::new("end of a line");
    for mode in MODES {
        let hanging = if mode == Pre { 30.0 } else { 20.0 };
        for (space, min) in [(" ", hanging), ("\u{3000}", 30.0), ("\u{a0}", 30.0)] {
            let mut fx = fixture();
            let d = div(&mut fx, mode, 0.0, &format!("AB{space}"));
            case.eq1(&format!("{mode:?} AB{space:?}"), fx.measure(d).0, min);
        }
    }
    case.done();
}

/// CSS Text 3 §8.1: `hanging` indents every line but the first. With the break taken, the lines
/// are 10 and 40 + 10, so the min is 50. The one forced line is 20, and the max is not below the
/// min. The width of a float asks for the max only.
#[test]
fn a_hanging_indent_on_a_later_piece_raises_both_sizes() {
    let mut fx = fixture();
    let parent = fx.d();
    let d = fx.block(parent, |s| {
        font(s);
        s.text_indent.amount = px(40.0);
        s.text_indent.hanging = true;
        s.float = Float::Left;
    });
    fx.text(d, "日本");
    let mut case = Case::new("hanging indent");
    case.eq("both sizes", fx.measure(d), (50.0, 50.0));
    fx.layout(parent, 100.0);
    case.eq1("max only: the float", fx.width_of(d), 50.0);
    case.done();
}

/// CSS Text 3 §7: negative spacing takes 15 or 25 from between the two characters of the forced
/// line, which is 5 wide. Each piece is 10, and the max is not below the min, also where the max
/// only is asked for.
#[test]
fn negative_spacing_does_not_make_the_max_less_than_a_piece() {
    let mut case = Case::new("negative spacing");
    for (letter, word, text) in [(-15.0, 0.0, "日本"), (0.0, -25.0, "日 本")] {
        let mut fx = fixture();
        let parent = fx.d();
        let d = fx.block(parent, |s| {
            font(s);
            s.letter_spacing = Some(letter);
            s.word_spacing = Some(word);
            s.float = Float::Left;
        });
        fx.text(d, text);
        case.eq(text, fx.measure(d), (10.0, 10.0));
        fx.layout(parent, 100.0);
        case.eq1(&format!("{text}, the float"), fx.width_of(d), 10.0);
    }
    case.done();
}

/// An inline box in `d` with this text.
fn span(fx: &mut Fx, d: Entity, white_space: WhiteSpace, text: &str) -> Entity {
    let mut style = crate::get_style(&fx.dom, d);
    style.display = Display::Inline;
    style.white_space = white_space;
    let span = fx.el(Some(d), "span", style);
    fx.text(span, text);
    span
}

/// No line starts between the two items, so the last piece of one and the first of the other
/// are together.
#[test]
fn pieces_join_across_items_where_no_line_can_start() {
    let mut case = Case::new("items");
    for (before, inner, after, min, max) in [
        ("AB", "日本", "", 30.0, 40.0),
        ("AB", "日本", "CD", 30.0, 60.0),
        ("", "日本 ", "CD", 20.0, 50.0),
        ("AB ", "foo-bar", "", 70.0, 100.0),
    ] {
        let mut fx = fixture();
        let d = div(&mut fx, NoWrap, 0.0, before);
        span(&mut fx, d, Normal, inner);
        fx.text(d, after);
        let what = format!("{before:?} {inner:?} {after:?}");
        case.eq(&what, fx.measure(d), (min, max));
    }
    case.done();
}

/// What a line advances by at its end: not by the spaces and tabs that hang there, except those of
/// `pre`.
fn kept(text: &str, white_space: WhiteSpace) -> &str {
    if white_space == Pre {
        text
    } else {
        text.trim_end_matches([' ', '\t'])
    }
}

/// Where the content of a line ends: its last member of which something counts there. A line of
/// white space alone ends where it starts.
fn line_end(fx: &Fx, runs: &[InlineFlowRun]) -> f32 {
    for run in runs.iter().rev() {
        match run {
            InlineFlowRun::Text { entity, text, .. } => {
                let style = crate::get_style(&fx.dom, *entity);
                let text = kept(text, style.white_space);
                if text.is_empty() {
                    continue;
                }
                let families: Vec<_> = style.font_family.iter().map(String::as_str).collect();
                let params = TextMeasureParams {
                    families: &families,
                    font_size: style.font_size,
                    weight: style.font_weight,
                    style: elidex_text::FontStyle::Normal,
                    letter_spacing: 0.0,
                    word_spacing: 0.0,
                };
                let axis = ShapeAxis::Horizontal;
                let measured = elidex_text::measure_on_axis(&fx.fonts, &params, text, axis);
                return run.inline_start() + measured.unwrap().width;
            }
            InlineFlowRun::AtomicBox { entity, .. } => {
                let layout = fx.dom.output::<LayoutBox>(*entity).expect("a LayoutBox");
                return run.inline_start() + layout.margin_box().size.width;
            }
        }
    }
    runs.first().map_or(0.0, InlineFlowRun::inline_start)
}

/// Where each line of `d` ends, from the start of its content box.
fn line_ends(fx: &Fx, d: Entity) -> Vec<f32> {
    let start = fx.dom.output::<LayoutBox>(d).unwrap().content.origin.x;
    let mut ends = Vec::new();
    for child in fx.dom.composed_children(d) {
        if let Some(flow) = fx.dom.output::<InlineFlow>(child) {
            let lines = flow.fragments.iter().flat_map(|f| &f.lines);
            ends.extend(lines.map(|line| line_end(fx, &line.runs) - start));
        }
    }
    assert!(!ends.is_empty(), "lines");
    ends
}

/// The furthest end of a line of `d`.
fn furthest_end(fx: &Fx, d: Entity) -> f32 {
    line_ends(fx, d).into_iter().fold(0.0, f32::max)
}

/// A box of its min-content width has no line that is wider, and a narrower box has one: the
/// box could not be smaller without overflow.
fn check_lines(case: &mut Case, what: &str, fx: &mut Fx, d: Entity) {
    let outer = fx.measure(d).0;
    let padding = fx.layout(d, outer).padding;
    let min = outer - padding.left - padding.right;
    let end = furthest_end(fx, d);
    case.holds(&format!("{what} in {min}"), end, end <= min + 0.01);
    fx.layout(d, 0.0);
    case.eq1(&format!("{what} in 0"), furthest_end(fx, d), min);
}

const TEXTS: [&str; 13] = [
    "日本語の文",
    "日本。「東京」へ、行く",
    "foo-bar baz",
    "AB\u{a0}CD EF",
    "http://a.example/b?c=d&e",
    "一 二\n三四 5",
    "か\u{3099}き ABC",
    "AB\u{200b}CDE",
    "  1234 語",
    "AB\u{3000}日本",
    "A(日本)B 100%",
    "日本 AB\u{3000}",
    "日 AB ",
];

#[test]
fn the_min_content_width_is_the_smallest_that_holds_every_line() {
    let mut case = Case::new("min-content and lines");
    for text in TEXTS {
        for white_space in MODES {
            for indent in [0.0, 5.0] {
                let mut fx = fixture();
                let d = div(&mut fx, white_space, indent, text);
                let what = format!("{white_space:?} {indent} {text:?}");
                check_lines(&mut case, &what, &mut fx, d);
            }
        }
    }
    case.done();
}

/// The most that a line of `d` asks room for in a box of this width, as layout itself says it.
fn asked(fx: &mut Fx, d: Entity, width: f32) -> f32 {
    ASKED.set(0.0);
    fx.layout(d, width);
    ASKED.get()
}

/// The measure and layout have one rule for the end of a line. The one exception: layout does not
/// ask for room for the spaces of `pre` there, and advances by them
/// (`#11-line-end-space-in-align-justify-decoration`). A box of width 0 has one line for each piece
/// that the measure cuts.
#[test]
fn layout_asks_for_the_min_content_width_and_no_more() {
    let mut case = Case::new("min-content and what layout asks for");
    for text in TEXTS {
        for white_space in MODES {
            for indent in [0.0, 5.0] {
                let spaces_of_pre = if white_space == Pre && text.ends_with(' ') {
                    10.0
                } else {
                    0.0
                };
                let mut fx = fixture();
                let d = div(&mut fx, white_space, indent, text);
                MEASURE_CALLS.set(0);
                WORD_MEASURES.set(0);
                let min = fx.measure(d).0;
                let pieces = WORD_MEASURES.get() / MEASURE_CALLS.get();
                let what = format!("{white_space:?} {indent} {text:?}");
                let wide = asked(&mut fx, d, min);
                case.holds(&format!("{what} in {min}"), wide, wide <= min + 0.01);
                let lines = line_ends(&fx, d).len();
                case.holds(&format!("{what}: lines"), lines, lines <= pieces);
                let narrow = asked(&mut fx, d, 0.0);
                case.eq1(&format!("{what} in 0"), narrow, min - spaces_of_pre);
                let lines = line_ends(&fx, d).len();
                case.holds(&format!("{what} in 0: lines"), lines, lines == pieces);
            }
        }
    }
    case.done();
}

/// The space after "A" is between "A" and the box, so the piece is 本, "A", the space and the box.
/// Layout takes a box of width 0 for nothing and does not ask for room for the space before it; the
/// box then needs 40 (`#11-space-before-zero-width-atomic-dropped`).
#[test]
fn layout_forgets_the_space_before_an_atomic_of_no_width() {
    let mut fx = fixture();
    let d = div(&mut fx, NoWrap, 0.0, "");
    span(&mut fx, d, Normal, "日本");
    fx.text(d, "A ");
    fx.ib(d, 0.0);
    assert_eq!(fx.measure(d).0, 30.0);
    assert_eq!(asked(&mut fx, d, 30.0), 40.0);
}

/// By CSS Text 3 §4.1.2 step 4 the ideographic space hangs: a min-content of 10 and 3 lines in 20.
/// Layout asks for room for it, so the measure counts it
/// (`#11-line-end-space-in-align-justify-decoration`).
#[test]
fn an_ideographic_space_before_a_forced_break_takes_room() {
    let mut fx = fixture();
    let d = div(&mut fx, PreLine, 0.0, "日本\u{3000}\n中国語");
    assert_eq!(fx.measure(d), (20.0, 30.0));
    fx.layout(d, 20.0);
    assert_eq!(line_ends(&fx, d), [10.0, 20.0, 20.0, 10.0]);
}

/// `(text-indent, each-line, hanging)`, CSS Text 3 §8.1.
#[test]
fn the_min_content_width_holds_every_line_of_each_kind_of_indent() {
    let mut case = Case::new("indents and lines");
    for text in TEXTS {
        for white_space in MODES {
            for (indent, each_line, hanging) in [
                (-5.0, false, false),
                (5.0, true, false),
                (5.0, false, true),
                (-5.0, false, true),
                (5.0, true, true),
            ] {
                let mut fx = fixture();
                let d = fx.d_with(|s| {
                    font(s);
                    s.white_space = white_space;
                    s.text_indent.amount = px(indent);
                    s.text_indent.each_line = each_line;
                    s.text_indent.hanging = hanging;
                });
                fx.text(d, text);
                let what = format!("{white_space:?} {indent} {each_line} {hanging} {text:?}");
                check_lines(&mut case, &what, &mut fx, d);
            }
        }
    }
    case.done();
}

/// The space of `pre` counts at the end of the last line, so that line is 20 wide. In a box of that
/// width layout does not yet ask for room for the space, and puts the text of `pre` after another
/// character (`#11-line-end-space-in-align-justify-decoration`): by CSS Text 3 §4.1.2 the line
/// would be 20.
#[test]
fn the_space_of_pre_after_other_text_counts_in_min_content_and_not_yet_in_layout() {
    let mut case = Case::new("pre after normal");
    let mut fx = fixture();
    let d = div(&mut fx, Normal, 0.0, "日本語");
    span(&mut fx, d, Pre, "字 ");
    case.eq1("min-content", fx.measure(d).0, 20.0);
    fx.layout(d, 20.0);
    case.eq1("the furthest end of a line", furthest_end(&fx, d), 30.0);
    case.done();
}

#[test]
fn the_min_content_width_holds_a_run_of_white_space_between_texts() {
    let mut case = Case::new("white space between texts");
    for outer in [Normal, NoWrap] {
        for inner in MODES {
            if (outer, inner) == (Normal, Pre) {
                // The test above has this combination.
                continue;
            }
            for space in [" ", "\u{3000}"] {
                let mut fx = fixture();
                let d = div(&mut fx, outer, 0.0, "日本");
                span(&mut fx, d, inner, space);
                fx.text(d, "語字");
                let what = format!("{outer:?} {inner:?} {space:?}");
                check_lines(&mut case, &what, &mut fx, d);
            }
        }
    }
    case.done();
}

#[test]
fn the_min_content_width_holds_an_atomic_between_texts() {
    let mut case = Case::new("atomic between texts");
    for white_space in MODES {
        for (before, after) in [("日本", "語字"), ("AB ", " CD"), ("AB\u{3000}", "CD ")] {
            let mut fx = fixture();
            let d = div(&mut fx, white_space, 0.0, before);
            fx.ib(d, 25.0);
            fx.text(d, after);
            let what = format!("{white_space:?} {before:?} {after:?}");
            check_lines(&mut case, &what, &mut fx, d);
        }
    }
    case.done();
}

#[test]
fn the_min_content_width_of_a_padded_box_holds_every_line() {
    let mut case = Case::new("padding");
    for text in TEXTS {
        let mut fx = fixture();
        let d = fx.d_with(|s| {
            font(s);
            s.padding.left = px(3.0);
            s.padding.right = px(4.0);
        });
        fx.text(d, text);
        check_lines(&mut case, text, &mut fx, d);
    }
    case.done();
}

/// The measure counts the padding of an inline box and layout gives it no advance yet (PR-1b of
/// the line-box plan), so the lines are not as wide as the box.
#[test]
fn the_min_content_width_holds_a_padded_inline_box() {
    let mut case = Case::new("inline padding");
    for white_space in MODES {
        let mut fx = fixture();
        let d = div(&mut fx, white_space, 0.0, "日本");
        let inner = span(&mut fx, d, white_space, "語字 ");
        let mut style = crate::get_style(&fx.dom, inner);
        style.padding.left = px(3.0);
        fx.dom.world_mut().insert_one(inner, style).unwrap();
        let (min, _) = fx.measure(d);
        fx.layout(d, min);
        let end = furthest_end(&fx, d);
        case.holds(&format!("{white_space:?} in {min}"), end, end <= min + 0.01);
    }
    case.done();
}

/// The float is narrower than each text, so the width is that of the text, below the float. The
/// exception is a space of `pre` at the end: layout does not ask for room for it, so the 40 before
/// it fit in the 45 beside the float, and the line ends at 55 and not at 50
/// (`#11-line-end-space-in-align-justify-decoration`).
#[test]
fn the_min_content_width_holds_the_lines_beside_a_float() {
    let mut case = Case::new("float");
    for white_space in MODES {
        for text in TEXTS {
            let mut fx = fixture();
            let d = fx.d_with(|s| {
                font(s);
                s.white_space = white_space;
            });
            fx.block(d, |s| {
                s.float = Float::Left;
                s.width = px(5.0);
                s.height = px(10.0);
            });
            fx.text(d, text);
            let what = format!("{white_space:?} {text:?}");
            if (white_space, text) == (Pre, "日 AB ") {
                let min = fx.measure(d).0;
                case.eq1(&what, min, 50.0);
                fx.layout(d, min);
                case.eq1(&format!("{what}, the line"), furthest_end(&fx, d), 55.0);
                continue;
            }
            check_lines(&mut case, &what, &mut fx, d);
        }
    }
    case.done();
}
