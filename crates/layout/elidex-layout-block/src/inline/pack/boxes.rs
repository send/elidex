//! Inline-element box assignment: the [`EntityBounds`]/[`InlineLineRect`] geometry the
//! [`LinePacker`](super::LinePacker) accumulates per line, and [`assign_inline_layout_boxes`],
//! the pass that folds those bounds into each inline element's `LayoutBox` +
//! `InlineClientRects` (`getClientRects()`). Split out of `pack.rs` to keep the line
//! packer under the repo's ~1000-line convention.

use std::collections::{HashMap, HashSet};

use elidex_ecs::{EcsDom, Entity, Placement};
use elidex_plugin::{ComputedStyle, EdgeSizes, LayoutBox, Point, Rect};
use elidex_text::{measure_text, to_fontdb_style, FontDatabase, TextMeasureParams};

// ---------------------------------------------------------------------------
// Line box geometry — per-line rectangles for inline entities
// ---------------------------------------------------------------------------

/// Per-line rectangle for an inline entity (used by `getClientRects()`).
#[derive(Clone, Debug)]
pub struct InlineLineRect {
    pub(super) ordinal: usize,
    /// Inline-axis start on this line.
    pub inline_start: f32,
    /// Inline-axis end on this line.
    pub inline_end: f32,
    /// Block-axis offset of this line.
    pub block_start: f32,
    /// Block-axis size of this line.
    pub block_size: f32,
}

/// Aligned rectangles in line order, one per occupied line.
#[derive(Default)]
pub(in crate::inline) struct EntityBounds {
    pub(super) line_rects: Vec<InlineLineRect>,
}

impl EntityBounds {
    pub(super) fn truncate_fragment(&mut self, line_count: usize) {
        self.line_rects
            .truncate(self.line_rects.partition_point(|r| r.ordinal < line_count));
    }

    /// CSS 2 §10.6.1: size the content area from the box owner's font.
    /// Horizontal glyphs start at line top + ascent, vertical glyphs use
    /// the column center (render's emit_text_segment and emit_vertical_text_segment).
    fn fit_content(&mut self, style: &ComputedStyle, db: &FontDatabase, vertical: bool) {
        let size = if vertical {
            style.font_size
        } else {
            let families: Vec<_> = style.font_family.iter().map(String::as_str).collect();
            let params = TextMeasureParams {
                families: &families,
                font_size: style.font_size,
                weight: style.font_weight,
                style: to_fontdb_style(style.font_style),
                letter_spacing: 0.,
                word_spacing: 0.,
            };
            // The first available face supplies the baseline even for fallback runs.
            measure_text(db, &params, "").map_or(style.font_size, |m| m.ascent - m.descent)
        };
        for line in &mut self.line_rects {
            if vertical {
                line.block_start += (line.block_size - size) / 2.;
            }
            line.block_size = size;
        }
    }

    /// Fold only the lines kept in this fragment, before converting to physical axes.
    fn logical_rect(&self) -> Option<Rect> {
        let (first, rest) = self.line_rects.split_first()?;
        let mut start = first.inline_start;
        let mut end = first.inline_end;
        let mut top = first.block_start;
        let mut bottom = top + first.block_size;
        for line in rest {
            start = start.min(line.inline_start);
            end = end.max(line.inline_end);
            top = top.min(line.block_start);
            bottom = bottom.max(line.block_start + line.block_size);
        }
        Some(Rect::new(start, top, end - start, bottom - top))
    }
}

/// Assign `LayoutBox` to inline elements based on their bounding rects.
///
/// Each entity that has a `ComputedStyle` (i.e. is an element, not a text node)
/// and was tracked during line packing receives a `LayoutBox` with its
/// bounding rectangle in layout coordinates. An element with `display: contents` is not
/// tracked: its text counts for the element around it (`StyledRun::box_element`).
///
/// Every pass writes the boxes anew: what is shifted after the inline layout (by
/// `vertical-align` in a cell or a relative offset) is shifted from here again.
/// Two kinds of entity keep the box they have: an atomic inline (a key of `atomics`),
/// whose own layout made it, and an element that has `begun` in an earlier fragment of
/// its inline context, which keeps the box of that fragment.
///
/// `laid_out`, if there is one, gets the elements that got their box here.
#[allow(clippy::too_many_arguments)]
pub(in crate::inline) fn assign_inline_layout_boxes(
    dom: &mut EcsDom,
    entity_bounds: &mut HashMap<Entity, EntityBounds>,
    font_db: &FontDatabase,
    content_origin: Point,
    is_vertical: bool,
    layout_generation: u32,
    atomics: &HashMap<Entity, Point>,
    begun: &HashSet<Entity>,
    placement: Placement,
    mut laid_out: Option<&mut Vec<Entity>>,
) {
    let (origin_x, origin_y) = (content_origin.x, content_origin.y);
    for (entity, bounds) in entity_bounds {
        if atomics.contains_key(entity)
            || (begun.contains(entity) && dom.output::<LayoutBox>(*entity).is_some())
        {
            continue;
        }
        {
            let Ok(style) = dom.world().get::<&ComputedStyle>(*entity) else {
                continue;
            };
            bounds.fit_content(&style, font_db, is_vertical);
        }
        let Some(rect) = bounds.logical_rect() else {
            continue;
        };
        let (x, y, w, h) = if is_vertical {
            (
                origin_x + rect.origin.y,
                origin_y + rect.origin.x,
                rect.size.height,
                rect.size.width,
            )
        } else {
            (
                origin_x + rect.origin.x,
                origin_y + rect.origin.y,
                rect.size.width,
                rect.size.height,
            )
        };
        let lb = LayoutBox {
            content: Rect::new(x, y, w, h),
            padding: EdgeSizes::default(),
            border: EdgeSizes::default(),
            margin: EdgeSizes::default(),
            first_baseline: None,
            layout_generation,
        };
        dom.put_output(*entity, lb, placement);
        dom.put_output(*entity, elidex_ecs::NonAtomicInlineBox, placement);
        if let Some(laid_out) = &mut laid_out {
            laid_out.push(*entity);
        }

        // Store per-line rects for getClientRects() (CSSOM View §6): one border-box
        // fragment per line. A single-line element (`len() == 1` after the per-line
        // merge) exposes its one rect via the LayoutBox border box (the getClientRects
        // fallback), so no component is stored.
        if bounds.line_rects.len() > 1 {
            let rects: Vec<elidex_plugin::Rect> = bounds
                .line_rects
                .iter()
                .map(|lr| {
                    if is_vertical {
                        elidex_plugin::Rect::new(
                            origin_x + lr.block_start,
                            origin_y + lr.inline_start,
                            lr.block_size,
                            lr.inline_end - lr.inline_start,
                        )
                    } else {
                        elidex_plugin::Rect::new(
                            origin_x + lr.inline_start,
                            origin_y + lr.block_start,
                            lr.inline_end - lr.inline_start,
                            lr.block_size,
                        )
                    }
                })
                .collect();
            dom.put_output(*entity, elidex_plugin::InlineClientRects(rects), placement);
        } else {
            dom.take_output::<elidex_plugin::InlineClientRects>(*entity, placement);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragment_keeps_only_the_first_of_two_lines_at_the_same_offset() {
        let mut bounds = EntityBounds {
            line_rects: vec![
                InlineLineRect {
                    ordinal: 0,
                    inline_start: 4.,
                    inline_end: 9.,
                    block_start: 12.,
                    block_size: 0.,
                },
                InlineLineRect {
                    ordinal: 1,
                    inline_start: 1.,
                    inline_end: 17.,
                    block_start: 12.,
                    block_size: 8.,
                },
            ],
        };
        assert_eq!(bounds.logical_rect(), Some(Rect::new(1., 12., 16., 8.)));
        bounds.truncate_fragment(1);
        assert_eq!(bounds.logical_rect(), Some(Rect::new(4., 12., 5., 0.)));
        bounds.truncate_fragment(0);
        assert_eq!(bounds.logical_rect(), None);
    }
}
