//! Form controls on a line: which are atomic inlines and which keep their children.
//!
//! A widget of HTML §15.5 renders as an `inline-block` box (`is_atomic_inline_element`), but
//! only the controls the engine draws itself have their content substituted (`is_replaced`): a
//! `<button>` is sized as a replaced box from its natural size but lays out its children,
//! `<meter>` and `<progress>` lay out their children, and `<output>` and a hidden `<input>` are
//! ordinary inline elements. Glyphs are compared by id against a control page, never by a
//! font metric.

use super::{build_pipeline_interactive, PipelineResult};
use elidex_ecs::Entity;
use elidex_plugin::{Point, Rect, Size};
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

/// The value of a script expression, as a string.
fn read(p: &mut PipelineResult, expression: &str) -> String {
    let script =
        format!("document.documentElement.setAttribute('data-answer', String({expression}))");
    let result = p.eval_script(&script);
    assert!(result.error.is_none(), "{expression}: {:?}", result.error);
    let root = p.dom.query_by_tag("html")[0];
    p.dom
        .get_attribute(root, "data-answer")
        .expect("an answer")
        .to_scalar()
        .into_owned()
}

fn resolved_width(p: &mut PipelineResult, name: &str) -> String {
    read(
        p,
        &format!("getComputedStyle(document.getElementById('{name}')).width"),
    )
}

/// `width` applies to an atomic inline (CSS 2 §10.2), so its resolved value is the used width
/// (CSSOM §9) — the same as the element's with `display: inline-block`. It does not apply to a
/// non-replaced inline box, so a `<span>` keeps the computed `auto`.
#[test]
fn a_script_reads_the_used_width_of_an_inline_widget() {
    let markup = |display: &str| {
        format!(
            "<p><button id='b' style='display: {display}'>Cancel</button>\
             <meter id='m' style='display: {display}' value='0.5'>50%</meter>\
             <progress id='g' style='display: {display}' value='0.5'>50%</progress>\
             <span id='s'>span</span></p>"
        )
    };
    let mut inline = page(&markup("inline"), "");
    let mut control = page(&markup("inline-block"), "");
    for name in ["b", "m", "g"] {
        let used = resolved_width(&mut control, name);
        assert!(used.ends_with("px"), "{name}: {used}");
        assert_eq!(resolved_width(&mut inline, name), used, "{name}");
    }
    assert_eq!(resolved_width(&mut inline, "s"), "auto");
}

/// The natural size of a `<button>` (`elidex_form::form_intrinsic_size`): engine-defined until
/// button layout sizes the box from its children (HTML §15.5.3, `#11-button-layout`).
const BUTTON: Size = Size {
    width: 54.0,
    height: 21.0,
};

fn size_of(p: &PipelineResult, name: &str) -> Size {
    rect_of(p, name).expect("a box").size
}

/// An empty `<button>` keeps its natural size (`BUTTON`) and the UA padding and border, 7px
/// and 2px wide in all, and does not paint its `value`: that is the submission value, not a
/// label.
#[test]
fn an_empty_button_does_not_paint_its_value() {
    let p = page("<p><button id='b' value='x'></button></p>", "");
    assert_eq!(
        size_of(&p, "b"),
        Size::new(BUTTON.width + 14.0, BUTTON.height + 4.0)
    );
    assert!(starts_of(&p, &ids_of("x")).is_empty(), "{:?}", runs(&p));
}

/// A `<button>` without padding or border whose child is as large as its natural size.
fn button_page(container: &str, button: &str) -> PipelineResult {
    page(
        &format!(
            "<div style='position: relative; width: 400px; {container}'>\
             <button id='b' value='x' style='padding: 0; border: 0; margin: 0; {button}'>\
             <span id='s' style='display: block; width: 54px; height: 21px'></span>\
             </button></div>"
        ),
        "",
    )
}

/// A `<button>` is sized as a replaced box from its natural size (`BUTTON`) in every
/// formatting context, but lays out its children inside that box and never paints its
/// `value`.
#[track_caller]
fn assert_button_box(p: &PipelineResult) {
    assert_eq!(size_of(p, "b"), BUTTON);
    assert_eq!(size_of(p, "s"), BUTTON, "the child is laid out");
    assert!(starts_of(p, &ids_of("x")).is_empty(), "{:?}", runs(p));
}

#[test]
fn a_block_button_keeps_its_natural_width() {
    assert_button_box(&button_page("", "display: block"));
}

#[test]
fn an_absolutely_positioned_button_keeps_its_natural_width() {
    assert_button_box(&button_page("", "position: absolute; left: 0; right: 0"));
}

/// With `align-self: normal` a grid item with a natural size is not stretched (CSS Grid 2
/// §6.2), so the button keeps its natural height in a 100px row.
#[test]
fn a_grid_button_keeps_its_natural_height() {
    assert_button_box(&button_page(
        "display: grid; grid-template-rows: 100px",
        "align-self: normal; width: 54px",
    ));
}

/// A hidden `<input>` laid out as a block keeps its natural size zero
/// (`elidex_form::form_intrinsic_size`): its specified `height` and red background make no
/// band. That it has no box at all (HTML §15.3.1) is `#11-ua-sheet-hidden-elements-incomplete`.
#[test]
fn a_block_hidden_input_has_no_width() {
    let p = page(
        "<div style='width: 400px'><input id='h' type='hidden' style='display: block; \
         padding: 0; border: 0; height: 10px; background: red'></div>",
        "",
    );
    assert_eq!(size_of(&p, "h").width, 0.0);
    let painted: Vec<_> = p
        .display_list
        .iter()
        .filter(|item| matches!(item, DisplayItem::SolidRect { rect, .. } if rect.size.width > 0.0))
        .collect();
    assert!(painted.is_empty(), "{painted:?}");
}

/// `width` does not apply to table rows and row groups (CSS 2 §10.2), so their resolved
/// `width` is the computed `auto`; `transform-origin` applies to them (transformable elements,
/// CSS Transforms 1 §1.2, §4), so its resolved value is the used value: the centre of the
/// box's border box (`transform-origin: 50% 50%`).
#[test]
fn a_script_reads_width_and_transform_origin_of_table_rows() {
    let mut p = page(
        "<table style='border-spacing: 0'><tbody id='g'><tr id='r'>\
         <td style='padding: 0; width: 100px; height: 20px'></td></tr></tbody></table>",
        "",
    );
    for name in ["r", "g"] {
        assert_eq!(resolved_width(&mut p, name), "auto", "{name}");
        let origin = read(
            &mut p,
            &format!("getComputedStyle(document.getElementById('{name}')).transformOrigin"),
        );
        let row = size_of(&p, name);
        let centre = format!("{}px, {}px", row.width / 2.0, row.height / 2.0);
        assert_eq!(origin, centre, "{name}");
        assert_eq!(row.height, 20.0, "{name}");
    }
}

/// An `<input>` button's label is its `value` (HTML §15.5.12), drawn inside its box.
#[test]
fn an_input_button_paints_its_value() {
    let p = page("<p><input id='b' type='button' value='x'></p>", "");
    let button = rect_of(&p, "b").expect("a box");
    let starts = starts_of(&p, &ids_of("x"));
    assert_eq!(starts.len(), 1, "x painted once: {:?}", runs(&p));
    assert!(contains(button, starts[0]), "{starts:?} in {button:?}");
}

/// A block `<output>` is an ordinary element (HTML §4.10.12): its box is as tall as its text,
/// as a `<div>`'s is — not a drawn control's default height.
#[test]
fn a_block_output_lays_out_its_text() {
    let p = page("<output id='o' style='display: block'>42</output>", "");
    let control = page("<div id='o'>42</div>", "");
    assert_eq!(runs(&p), runs(&control));
    assert_eq!(rect_of(&p, "o"), rect_of(&control, "o"));
}
