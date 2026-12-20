//! Atomic inline-level boxes on a line, from markup to boxes and paint: each takes the
//! width of its own margin box (CSS 2 §10.3.2, §10.3.9, §10.3.10).

use super::{build_pipeline_interactive, PipelineResult};
use elidex_plugin::{Point, Rect};
use elidex_render::DisplayItem;

/// The default family `serif` has no font on the Linux CI, and text without a font is not painted.
const BASE: &str = "* { font-family: Arial, Liberation Sans, DejaVu Sans, Noto Sans } \
    body, p { margin: 0 } p { width: 400px } \
    span { display: inline-block; height: 10px }";

fn page(html: &str, css: &str) -> PipelineResult {
    build_pipeline_interactive(html, &format!("{BASE} {css}"))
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

/// Where the painted text run of `glyphs` glyphs starts.
#[track_caller]
fn text_start(p: &PipelineResult, glyphs: usize) -> Point {
    let starts: Vec<Point> = p
        .display_list
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Text { glyphs: run, .. } if run.len() == glyphs => Some(run[0].position),
            _ => None,
        })
        .collect();
    assert_eq!(starts.len(), 1, "one run of {glyphs} glyphs: {starts:?}");
    starts[0]
}

#[track_caller]
fn assert_near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 0.01, "{actual}, not {expected}");
}

#[test]
fn a_control_stays_between_the_words_around_it() {
    for control in [
        "<button id='b'>x</button>",
        "<input id='b'>",
        "<input id='b' type='checkbox'>",
        "<select id='b'><option>x</option></select>",
        "<span id='b' style='width: 30px'></span>",
    ] {
        let p = page(&format!("<p>AA{control}CCC</p>"), "#b { margin: 0 }");
        let (before, after) = (text_start(&p, 2), text_start(&p, 3));
        assert_eq!(after.y, before.y, "{control}: one line");
        let control = rect(&p, "b");
        assert!(before.x < control.origin.x);
        assert_near(after.x, control.right());
    }
}

#[test]
fn boxes_with_a_set_width_follow_each_other() {
    let p = page(
        "<p><span id='a'></span><span id='b'></span><span id='c'></span></p>",
        "#a { width: 30px; margin: 0 7px 0 5px } #b { width: 25% } #c { width: 20px }",
    );
    assert_eq!(rect(&p, "a"), Rect::new(5., 0., 30., 10.));
    assert_eq!(rect(&p, "b"), Rect::new(42., 0., 100., 10.));
    assert_eq!(rect(&p, "c"), Rect::new(142., 0., 20., 10.));
}

#[test]
fn auto_margins_of_an_inline_level_box_are_zero() {
    let p = page(
        "<p><span id='a'></span><span id='b'></span></p><p id='block'></p>",
        "span { width: 30px; margin: 0 auto } #b { direction: rtl } \
         #block { width: 30px; height: 10px; margin: 0 auto }",
    );
    assert_eq!(rect(&p, "a").origin.x, 0.);
    assert_eq!(rect(&p, "b").origin.x, 30.);
    // A block-level box is still centred.
    let body = p.viewport.width;
    assert_eq!(rect(&p, "block").origin.x, (body - 30.) / 2.);
}

#[test]
fn a_box_that_does_not_fit_goes_to_the_next_line() {
    let p = page(
        "<p><span id='a'></span><span id='b'></span><span id='c'></span></p>",
        "p { width: 100px } span { width: 40px }",
    );
    let [a, b, c] = ["a", "b", "c"].map(|name| rect(&p, name).origin);
    assert_eq!((a, b), (Point::new(0., 0.), Point::new(40., 0.)));
    assert_eq!(c.x, 0.);
    assert!(c.y >= 10.);
}

#[test]
fn boxes_follow_each_other_down_a_vertical_line() {
    let p = page(
        "<p><span id='a'></span><span id='b'></span></p>",
        "p { writing-mode: vertical-lr; height: 300px } span { width: 10px; height: 30px }",
    );
    assert_eq!(rect(&p, "a"), Rect::new(0., 0., 10., 30.));
    assert_eq!(rect(&p, "b"), Rect::new(0., 30., 10., 30.));
}
