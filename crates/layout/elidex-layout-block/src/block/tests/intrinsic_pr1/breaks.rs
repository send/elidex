//! Min-content takes every soft wrap opportunity of the text (CSS Sizing 3 §2.1), at the
//! places where layout breaks it (CSS Text 3 §5). Every character is 10px wide.

use super::indent::fixture;
use super::*;
use WhiteSpace::{NoWrap, Normal, Pre, PreLine, PreWrap};

const MODES: [WhiteSpace; 5] = [Normal, NoWrap, Pre, PreWrap, PreLine];

fn div(fx: &mut Fx, white_space: WhiteSpace, indent: f32, text: &str) -> Entity {
    let d = fx.d_with(|s| {
        s.font_family = vec!["Elidex Test Digits".into()];
        s.font_size = 20.0;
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
        let mut style = crate::get_style(&fx.dom, d);
        style.display = Display::Inline;
        style.white_space = Normal;
        let span = fx.el(Some(d), "span", style);
        fx.text(span, inner);
        fx.text(d, after);
        let what = format!("{before:?} {inner:?} {after:?}");
        case.eq(&what, fx.measure(d), (min, max));
    }
    case.done();
}

/// The furthest end of a line of `d`, without the spaces at the end of the line.
fn furthest_end(fx: &Fx, d: Entity) -> f32 {
    let style = crate::get_style(&fx.dom, d);
    let families: Vec<_> = style.font_family.iter().map(String::as_str).collect();
    let params = TextMeasureParams {
        families: &families,
        font_size: style.font_size,
        weight: style.font_weight,
        style: elidex_text::FontStyle::Normal,
        letter_spacing: 0.0,
        word_spacing: 0.0,
    };
    let key = fx.dom.composed_children(d)[0];
    let flow = fx.dom.output::<InlineFlow>(key).expect("lines");
    let runs = flow.fragments[0].lines.iter().flat_map(|line| &line.runs);
    runs.map(|run| {
        let text = run.text().unwrap().trim_end_matches(' ');
        run.inline_start()
            + elidex_text::measure_on_axis(&fx.fonts, &params, text, ShapeAxis::Horizontal)
                .unwrap()
                .width
    })
    .fold(0.0, f32::max)
}

/// A box of its min-content width has no line that is wider, and a narrower box has one: the
/// box could not be smaller without overflow.
#[test]
fn the_min_content_width_is_the_smallest_that_holds_every_line() {
    let mut case = Case::new("min-content and lines");
    for text in [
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
    ] {
        for white_space in MODES {
            for indent in [0.0, 5.0] {
                let mut fx = fixture();
                let d = div(&mut fx, white_space, indent, text);
                let (min, _) = fx.measure(d);
                let what = format!("{white_space:?} {indent} {text:?}");
                fx.layout(d, min);
                let end = furthest_end(&fx, d);
                case.holds(&format!("{what} in {min}"), end, end <= min + 0.01);
                fx.layout(d, 0.0);
                case.eq1(&format!("{what} in 0"), furthest_end(&fx, d), min);
            }
        }
    }
    case.done();
}
