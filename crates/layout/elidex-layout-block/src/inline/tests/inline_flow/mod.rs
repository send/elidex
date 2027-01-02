//! Tests for `InlineFlow` persistence — the converged inline-text geometry that
//! render consumes (slice 1 of the render↔layout inline-pipeline convergence).
//!
//! Split into focused topic submodules (persist / align / atomic / justify /
//! transform / fragment / vertical) to keep each under the repo's ~1000-line
//! convention; the shared helpers (`env`, `run_start`, `layout_vertical`) stay here
//! and reach the submodules through their `use super::*`.

use super::*;

mod align;
mod atomic;
mod content_area;
mod fragment;
mod fragment_cursor;
mod indent;
mod indent_placement;
mod justify;
mod persist;
mod run_baseline;
mod transform;
mod vertical;

/// Build a `LayoutEnv` for the test font db. `pub(super)` so the sibling
/// `relpos_subflow` test module can reuse it.
pub(super) fn env(font_db: &FontDatabase) -> crate::LayoutEnv<'_> {
    crate::LayoutEnv {
        font_db,
        dispatch: crate::BLOCK_ONLY,
        depth: 0,
        scroll_limits: crate::ScrollLimits::default(),
        viewport: None,
        layout_generation: 0,
        probe: crate::Probe::No,
        no_probe: crate::NoProbe::Off,
        in_cell_question: false,
        measures_cell: false,
    }
}

/// The run-start key = the first composed child of the parent (render's run[0]).
fn run_start(dom: &EcsDom, parent: Entity) -> Entity {
    dom.composed_children(parent)[0]
}

/// Lay out `text` under writing mode `wm` and return `(dom, parent, run-start key)`.
/// `containing_inline_size` is the inline-axis extent (height for vertical modes).
fn layout_vertical(
    text: &str,
    wm: WritingMode,
    containing_inline_size: f32,
    origin: Point,
) -> Option<(EcsDom, Entity, Entity)> {
    let (mut dom, parent, mut style, font_db) = setup_inline_test(text)?;
    style.writing_mode = wm;
    let _ = dom.world_mut().insert_one(parent, style);
    let children = dom.composed_children(parent);
    let key = run_start(&dom, parent);
    layout_inline_context(
        &mut dom,
        &children,
        containing_inline_size,
        parent,
        origin,
        &env(&font_db),
    );
    Some((dom, parent, key))
}

/// Build `<p style="text-align:{align}"><span>{text}</span></p>`, lay it out at
/// `width`, and return `(dom, parent, span, font_db)`. The inner text's run is owned
/// by the span (its nearest styled ancestor), so the span gets an `entity_bounds`
/// rect → `LayoutBox` / `InlineClientRects`. `InlineFlow` persists on the span (the
/// run-start key) so a test can compare painted run geometry to the span's box.
/// Shared by the `align` and `justify` submodules (getClientRects ↔ paint).
pub(super) fn setup_span_align(
    text: &str,
    align: elidex_plugin::TextAlign,
    width: f32,
) -> Option<(EcsDom, Entity, Entity, FontDatabase)> {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    let span_text = dom.create_text_ownerless_fixture(text);
    dom.append_child(span, span_text);
    dom.append_child(parent, span);
    let font_db = FontDatabase::new();
    let params = TextMeasureParams {
        families: TEST_FAMILIES,
        font_size: ComputedStyle::default().font_size,
        weight: 400,
        style: elidex_text::FontStyle::Normal,
        letter_spacing: 0.0,
        word_spacing: 0.0,
    };
    measure_text(&font_db, &params, "x")?;
    let style = ComputedStyle {
        font_family: TEST_FAMILIES.iter().map(|&s| s.to_string()).collect(),
        text_align: align,
        direction: elidex_plugin::Direction::Ltr,
        ..Default::default()
    };
    let _ = dom.world_mut().insert_one(parent, style.clone());
    let _ = dom.world_mut().insert_one(span, style);
    let children = dom.composed_children(parent);
    layout_inline_context(
        &mut dom,
        &children,
        width,
        parent,
        Point::ZERO,
        &env(&font_db),
    );
    Some((dom, parent, span, font_db))
}
