//! Form controls on a line: which are atomic inlines and which keep their children.
//!
//! A widget of HTML §15.5 renders as an `inline-block` box (`inline_is_atomic`), but only the
//! controls the engine draws itself have their content substituted (`is_replaced`): a
//! `<button>` with children, `<meter>` and `<progress>` lay out their children, and `<output>`
//! and a hidden `<input>` are ordinary inline elements. Glyphs are compared by id against a
//! control page, never by a font metric.

use super::{build_pipeline_interactive, PipelineResult};
use elidex_ecs::Entity;
use elidex_plugin::{Point, Rect};
use elidex_render::DisplayItem;

/// The default family `serif` has no font on the Linux CI, and text without a font is not painted.
const BASE: &str = "* { font-family: Arial, Liberation Sans, DejaVu Sans, Noto Sans } \
    body, p { margin: 0 } p { width: 400px }";

fn page(html: &str, css: &str) -> PipelineResult {
    build_pipeline_interactive(html, &format!("{BASE} {css}"))
}

fn node(p: &PipelineResult, name: &str) -> Entity {
    p.dom.find_by_id(p.document, name).expect("an element")
}

fn rect_of(p: &PipelineResult, name: &str) -> Option<Rect> {
    p.dom
        .screen_geometry()
        .expect("a completed layout")
        .union_border_boxes(node(p, name))
}

/// Each painted text run: its glyph ids and where it starts.
fn runs(p: &PipelineResult) -> Vec<(Vec<u32>, Point)> {
    p.display_list
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Text { glyphs, .. } if !glyphs.is_empty() => Some((
                glyphs.iter().map(|g| g.glyph_id).collect(),
                glyphs[0].position,
            )),
            _ => None,
        })
        .collect()
}

/// The glyph ids of `text` painted alone in a paragraph.
#[track_caller]
fn ids_of(text: &str) -> Vec<u32> {
    let found = runs(&page(&format!("<p>{text}</p>"), ""));
    assert_eq!(found.len(), 1, "{text}: one run, {found:?}");
    found[0].0.clone()
}

/// Where the runs painting `ids` start.
fn starts_of(p: &PipelineResult, ids: &[u32]) -> Vec<Point> {
    runs(p)
        .into_iter()
        .filter(|(run, _)| run == ids)
        .map(|(_, start)| start)
        .collect()
}

fn contains(rect: Rect, point: Point) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.right()
        && point.y >= rect.origin.y
        && point.y <= rect.bottom()
}

/// `<output>` is an ordinary inline element (HTML §4.10.12): its result text sits on the line
/// as a `<span>`'s would.
#[test]
fn an_output_shows_its_text_inline() {
    let p = page("<p>AA<output id='o'>42</output>CCC</p>", "");
    let control = page("<p>AA<span id='o'>42</span>CCC</p>", "");
    assert_eq!(runs(&p), runs(&control));
    assert_eq!(rect_of(&p, "o"), rect_of(&control, "o"));
}

/// A `<button>` uses button layout (HTML §15.5.3–4): an atomic box that lays out its children.
/// Its label is "Cancel", not its `value`.
#[track_caller]
fn assert_button_shows_its_children(p: &PipelineResult) {
    let (cancel, delete) = (ids_of("Cancel"), ids_of("delete"));
    let button = rect_of(p, "b").expect("a box");
    let starts = starts_of(p, &cancel);
    assert_eq!(starts.len(), 1, "Cancel painted once: {:?}", runs(p));
    assert!(contains(button, starts[0]), "{starts:?} in {button:?}");
    assert!(starts_of(p, &delete).is_empty(), "the value is painted");
}

#[test]
fn an_inline_button_lays_out_its_children() {
    let p = page(
        "<p><button id='b' style='display: inline' value='delete'>Cancel</button></p>",
        "",
    );
    assert_button_shows_its_children(&p);
}

#[test]
fn an_inline_block_button_lays_out_its_children() {
    let p = page("<p><button id='b' value='delete'>Cancel</button></p>", "");
    assert_button_shows_its_children(&p);
}

/// A hidden `<input>` is not a widget (HTML §15.5): with `display: inline` it is an empty
/// inline element and takes no room on the line.
#[test]
fn an_inline_hidden_input_takes_no_room() {
    let p = page(
        "<p>AA<input type='hidden' style='display: inline; width: 80px'>CCC</p>",
        "",
    );
    let control = page("<p>AA<span></span>CCC</p>", "");
    assert_eq!(runs(&p), runs(&control));
}

/// `<meter>` and `<progress>` (HTML §15.5.14–15) keep their fallback text until their gauge is
/// painted (`#11-meter-progress-not-painted`): each lays out its text as an `inline-block`
/// `<span>` does, boxes and runs alike.
#[track_caller]
fn assert_meter_and_progress_keep_their_text(p: &PipelineResult) {
    let control = page(
        "<p><span id='m'>50%</span><span id='g'>50%</span></p>",
        "span { display: inline-block }",
    );
    assert_eq!(runs(p), runs(&control));
    for name in ["m", "g"] {
        assert_eq!(rect_of(p, name), rect_of(&control, name), "{name}");
    }
}

#[test]
fn an_inline_meter_and_progress_keep_their_text() {
    let p = page(
        "<p><meter id='m' style='display: inline' value='0.5'>50%</meter>\
         <progress id='g' style='display: inline' value='0.5'>50%</progress></p>",
        "",
    );
    assert_meter_and_progress_keep_their_text(&p);
}

#[test]
fn a_default_meter_and_progress_keep_their_text() {
    let p = page(
        "<p><meter id='m' value='0.5'>50%</meter><progress id='g' value='0.5'>50%</progress></p>",
        "",
    );
    assert_meter_and_progress_keep_their_text(&p);
}
