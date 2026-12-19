//! A preserved line feed ends its line wherever its text node ends (CSS Text 3 §5.5):
//! from markup to boxes and painted text.

use super::{build_pipeline_interactive, PipelineResult};
use elidex_plugin::{Point, Rect};
use elidex_render::DisplayItem;

const CSS: &str = "body, pre { margin: 0 } pre { line-height: 20px } \
    #a { position: absolute; width: 5px; height: 5px } \
    #b { display: inline-block; width: 30px; height: 10px }";

fn page(html: &str) -> PipelineResult {
    build_pipeline_interactive(html, CSS)
}

/// The painted text runs: number of glyphs, x, and line.
fn runs(p: &PipelineResult) -> Vec<(usize, f32, usize)> {
    p.display_list
        .iter()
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
    let p = page(&format!("<pre id='p'>{html}</pre>"));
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
    // An out-of-flow box takes that place, but the line it would open has no height.
    let p = page("<pre id='p'>one\n<span id='a'></span></pre>");
    assert_eq!(rect(&p, "a").origin, Point::new(0., 20.));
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
