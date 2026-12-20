//! Inline content measurement (min/max content, segment widths).

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::ComputedStyle;
use elidex_text::{
    find_break_opportunities, measure_on_axis, trim_mandatory_break, BreakOpportunity,
    FontDatabase, ShapeAxis, TextMeasureParams,
};

use super::{collect_inline_items, InlineItem};

/// Compute min-content inline size (maximum word width) for intrinsic sizing.
///
/// Min-content = the width of the longest unbreakable segment.
/// Text is split by whitespace; each word's width is measured individually.
/// Atomic inline-level boxes contribute zero (their intrinsic width
/// is not yet computed at this stage).
pub fn min_content_inline_size(
    dom: &EcsDom,
    children: &[Entity],
    parent_style: &ComputedStyle,
    parent_entity: Entity,
    font_db: &FontDatabase,
) -> f32 {
    let (items, ..) = collect_inline_items(dom, children, parent_style, parent_entity, false);
    let axis = ShapeAxis::from_mode(parent_style.writing_mode, parent_style.text_orientation);
    let mut max_word = 0.0_f32;
    for item in &items {
        if let InlineItem::Text(run) = item {
            let families = run.family_refs();
            let params = run.measure_params(&families);
            // Split by whitespace and measure each word individually.
            for word in run.text.split_whitespace() {
                if let Some(m) = measure_on_axis(font_db, &params, word, axis) {
                    max_word = max_word.max(m.width);
                }
            }
        }
    }
    max_word
}

/// Compute max-content inline size (no soft wrapping) for shrink-to-fit width.
///
/// Forced line breaks stay (CSS Sizing 3 §2.1), so this is the widest of the lines they
/// make. Atomic inline-level boxes contribute zero (their intrinsic width
/// is not yet computed at this stage).
pub fn max_content_inline_size(
    dom: &EcsDom,
    children: &[Entity],
    parent_style: &ComputedStyle,
    parent_entity: Entity,
    font_db: &FontDatabase,
) -> f32 {
    let (items, ..) = collect_inline_items(dom, children, parent_style, parent_entity, false);
    let axis = ShapeAxis::from_mode(parent_style.writing_mode, parent_style.text_orientation);
    let mut widest = 0.0_f32;
    let mut line = 0.0_f32;
    for item in &items {
        if let InlineItem::Text(run) = item {
            let families = run.family_refs();
            let params = run.measure_params(&families);
            let mut measure = |text: &str| {
                let shown = trim_mandatory_break(text);
                if let Some(m) = measure_on_axis(font_db, &params, shown, axis) {
                    line += m.width;
                }
                widest = widest.max(line);
                if shown.len() < text.len() {
                    line = 0.0;
                }
            };
            let mut start = 0;
            for (end, kind) in find_break_opportunities(&run.text) {
                if kind == BreakOpportunity::Mandatory {
                    measure(&run.text[start..end]);
                    start = end;
                }
            }
            measure(&run.text[start..]);
        }
    }
    widest
}

/// Measure a segment's full and trimmed widths.
///
/// Returns `(full_width, trimmed_width)` where `trimmed_width` excludes trailing
/// *collapsible* white space per CSS Text Level 3 §4.1.2 (trailing spaces/tabs
/// "hang" and don't trigger line overflow). Only collapsible white space
/// (ASCII space/tab, via [`super::is_collapsible_space`]) hangs — non-collapsible
/// characters such as a no-break space (U+00A0) count toward overflow, so Rust's
/// Unicode-aware `trim_end` (which would also strip NBSP) is not used here.
pub(super) fn measure_segment_widths(
    font_db: &FontDatabase,
    params: &TextMeasureParams<'_>,
    segment: &str,
    axis: ShapeAxis,
) -> (f32, f32) {
    #[cfg(test)]
    PACK_BYTES.with(|n| n.set(n.get() + segment.len()));
    let seg_width = measure_on_axis(font_db, params, segment, axis).map_or(0.0, |m| m.width);
    let trimmed = segment.trim_end_matches(super::is_collapsible_space);
    let trimmed_width = if trimmed.len() == segment.len() {
        seg_width
    } else if trimmed.is_empty() {
        0.0
    } else {
        #[cfg(test)]
        PACK_BYTES.with(|n| n.set(n.get() + trimmed.len()));
        measure_on_axis(font_db, params, trimmed, axis).map_or(0.0, |m| m.width)
    };
    (seg_width, trimmed_width)
}

#[cfg(test)]
thread_local! {
    pub(super) static PACK_BYTES:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
}
