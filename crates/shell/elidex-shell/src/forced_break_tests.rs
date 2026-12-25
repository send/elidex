//! Forced line breaks from markup to boxes and painted text: a preserved line feed ends its
//! line wherever its text node ends (CSS Text 3 §5.5), and so does `<br>` (HTML §15.3.4).

use super::{build_pipeline_interactive, re_render, PipelineResult};
use elidex_plugin::{Point, Rect};
use elidex_render::DisplayItem;

/// The default family `serif` has no font on the Linux CI, and text without a font is not painted.
const CSS: &str = "* { font-family: Arial, Liberation Sans, DejaVu Sans, Noto Sans } \
    body, pre, p { margin: 0 } pre, p { line-height: 20px } \
    #a { position: absolute; width: 5px; height: 5px } \
    #b { display: inline-block; width: 30px; height: 10px }";

fn page(html: &str) -> PipelineResult {
    build_pipeline_interactive(html, CSS)
}

/// The painted text runs: number of glyphs, x, and line.
fn runs(p: &PipelineResult) -> Vec<(usize, f32, usize)> {
    p.display_list
        .ungrouped_items()
        .filter_map(|item| match item {
            DisplayItem::Text { glyphs, .. } => {
                let Point { x, y } = glyphs[0].position;
                // Baselines are 20px apart; the first one is within the first line.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                Some((glyphs.len(), x, (y / 20.) as usize))
            }
            _ => None,
        })
        .collect()
}

#[track_caller]
fn rect(p: &PipelineResult, name: &str) -> Rect {
    let entity = p.dom.find_by_id(p.document, name).expect("an element");
    p.dom
        .screen_geometry()
        .expect("a completed layout")
        .union_border_boxes(entity)
        .expect("a box")
}

#[track_caller]
fn assert_lines(html: &str, height: f32, lines: &[usize]) {
    assert_lines_in("pre", html, height, lines);
}

#[track_caller]
fn assert_lines_in(tag: &str, html: &str, height: f32, lines: &[usize]) {
    let p = page(&format!("<{tag} id='p'>{html}</{tag}>"));
    assert_eq!(rect(&p, "p").size.height, height, "{html:?}");
    let runs = runs(&p);
    let found: Vec<usize> = runs.iter().map(|run| run.2).collect();
    assert_eq!(found, lines, "{html:?}: {runs:?}");
    for pair in runs.windows(2) {
        // The first run of a line starts at its left edge.
        assert!(
            pair[0].2 == pair[1].2 || pair[1].1 == 0.,
            "{html:?}: {runs:?}"
        );
    }
}

#[test]
fn every_span_of_highlighted_code_keeps_its_line() {
    assert_lines(
        "<b>let</b> x;\n<b>let</b> y;\n<b>let</b> z;",
        60.,
        &[0, 0, 1, 1, 2, 2],
    );
}

#[test]
fn a_line_feed_at_the_end_of_an_element_breaks_the_line() {
    assert_lines("<i>one\n</i><i>two\n</i><i>three</i>", 60., &[0, 1, 2]);
    // Cell 15k of the line-box plan: the end edge stays on the first line.
    assert_lines("<b>a\n</b>c", 40., &[0, 1]);
}

#[test]
fn a_blank_line_between_elements_stays() {
    assert_lines("<i>one\n</i>\n<i>two</i>", 60., &[0, 2]);
    assert_lines("one\n<i>\n</i>two", 60., &[0, 2]);
}

#[test]
fn a_line_feed_is_not_drawn() {
    for html in ["one\ntwo", "<i>one\n</i>two", "\none\n\ntwo"] {
        let p = page(&format!("<pre id='p'>{html}</pre>"));
        let glyphs: Vec<usize> = runs(&p).iter().map(|run| run.0).collect();
        assert_eq!(glyphs, [3, 3], "{html:?}");
    }
}

#[test]
fn the_last_line_feed_opens_no_line() {
    assert_lines("one\n", 20., &[0]);
    // The third markup of cell 19b.
    assert_lines("<code>one\n</code>", 20., &[0]);
    assert_lines("<code>one\n</code><i></i>", 20., &[0]);
}

#[test]
fn collapsed_line_feeds_do_not_break() {
    let p = page("<p style='margin: 0; line-height: 20px' id='p'>one\n<i>two</i>\nthree</p>");
    assert_eq!(rect(&p, "p").size.height, 20.);
}

#[test]
fn a_box_after_a_line_feed_is_on_the_next_line() {
    let p = page("<pre id='p'>one\n<span id='b'></span></pre>");
    assert_eq!(rect(&p, "b").origin, Point::new(0., 20.));
    // An out-of-flow box opens no line.
    let p = page("<pre id='p'>one\n<span id='a'></span></pre>");
    assert_eq!(rect(&p, "p").size.height, 20.);
}

#[test]
fn pre_line_breaks_at_the_end_of_an_element() {
    let p = page(
        "<p id='p' style='margin: 0; line-height: 20px; white-space: pre-line'>\
         <i>one \n</i> <i>two</i></p>",
    );
    assert_eq!(rect(&p, "p").size.height, 40.);
    assert_eq!(
        runs(&p)
            .iter()
            .map(|run| (run.1, run.2))
            .collect::<Vec<_>>(),
        [(0., 0), (0., 1)]
    );
}

#[test]
fn br_ends_its_line() {
    for tag in ["p", "pre"] {
        assert_lines_in(tag, "one<br>two", 40., &[0, 1]);
        assert_lines_in(tag, "<i>one<b>two<br></b></i>three", 40., &[0, 0, 1]);
        // At the start, and two together: each makes a line of its own.
        assert_lines_in(tag, "<br>one<br><br>two", 80., &[1, 3]);
        // At the end it opens no line, but alone it has one.
        assert_lines_in(tag, "one<br>", 20., &[0]);
        assert_lines_in(tag, "<br>", 20., &[]);
        assert_lines_in(tag, "", 0., &[]);
    }
}

#[test]
fn white_space_beside_br_collapses() {
    // A space after the break would move the second line to the right.
    assert_lines_in("p", "one <br> two", 40., &[0, 1]);
    assert_lines_in("p", "one<br>\n  ", 20., &[0]);
}

#[test]
fn br_breaks_where_lines_do_not_wrap() {
    let p = page("<p id='p' style='white-space: nowrap'>one<br>two</p>");
    assert_eq!(rect(&p, "p").size.height, 40.);
}

#[test]
fn a_forced_break_ends_a_line_that_overflows() {
    for (html, white_space, height) in [
        ("one<br>two", "normal", 40.),
        ("one<br>", "normal", 20.),
        ("one<br><br>two", "normal", 60.),
        ("<b>one</b>\n<b>two</b>", "pre-wrap", 40.),
        ("<b>one</b>  \ntwo", "pre-wrap", 40.),
    ] {
        let p = page(&format!(
            "<p id='p' style='width: 1px; white-space: {white_space}'>{html}</p>"
        ));
        assert_eq!(rect(&p, "p").size.height, height, "{html:?}");
    }
}

#[test]
fn br_without_a_box_does_not_break() {
    let p = page("<p id='p'>one<br style='display: none'>two</p>");
    assert_eq!(rect(&p, "p").size.height, 20.);
}

#[test]
fn a_shrink_to_fit_box_is_as_wide_as_its_widest_line() {
    let width = |html: &str, css: &str| {
        let p = page(&format!(
            "<div style='position: relative'><p id='p' style='{css}'>{html}</p></div>"
        ));
        rect(&p, "p").size
    };
    for css in ["float: left", "display: inline-block", "position: absolute"] {
        let wide = width("seven", css);
        assert!(wide.width > 0.);
        for html in [
            "one<br>seven",
            "seven<br>one",
            "<span>one<br>seven</span><br>two",
        ] {
            let size = width(html, css);
            assert!(
                (size.width - wide.width).abs() < 0.01,
                "{css} {html}: {size:?} {wide:?}"
            );
        }
        assert_eq!(width("one<br>seven", css).height, 40., "{css}");
        let pre = format!("{css}; white-space: pre");
        let size = width("one\nseven\ntwo", &pre);
        assert!(
            (size.width - wide.width).abs() < 0.01,
            "{css}: {size:?} {wide:?}"
        );
        assert_eq!(size.height, 60., "{css}");
    }
}

#[test]
fn br_after_a_float_makes_a_line() {
    let p = page("<div style='float: left; width: 40px; height: 50px'></div><p id='p'><br>one</p>");
    assert_eq!(rect(&p, "p").size.height, 40.);
    assert_eq!(runs(&p)[0].2, 1);
}

#[test]
fn a_word_can_be_broken_at_wbr() {
    let narrow = "style='width: 1px'";
    let p = page(&format!("<p id='p' {narrow}>one<wbr>two<wbr>three</p>"));
    assert_eq!(rect(&p, "p").size.height, 60.);
    let p = page("<p id='p'>one<wbr>two</p>");
    assert_eq!(rect(&p, "p").size.height, 20.);
}

#[test]
fn script_can_add_and_remove_br() {
    let mut p = page("<p id='p'>one<br id='x'>two</p>");
    for (script, height) in [
        ("window.br = document.getElementById('x'); br.remove()", 20.),
        (
            "document.getElementById('p').insertBefore(br, document.getElementById('p').lastChild)",
            40.,
        ),
    ] {
        let result = p.eval_script(script);
        assert!(result.error.is_none(), "{:?}", result.error);
        re_render(&mut p);
        assert_eq!(rect(&p, "p").size.height, height);
    }
}
