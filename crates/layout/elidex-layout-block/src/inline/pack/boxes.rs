//! Inline-element box assignment: the [`EntityBounds`]/[`InlineLineRect`] geometry the
//! [`LinePacker`](super::LinePacker) accumulates per line, and [`assign_inline_layout_boxes`],
//! the pass that folds those bounds into each inline element's `LayoutBox` +
//! `InlineClientRects` (`getClientRects()`). Split out of `pack.rs` to keep the line
//! packer under the repo's ~1000-line convention.

use std::collections::{HashMap, HashSet};

use elidex_ecs::{EcsDom, Entity, Placement};
use elidex_plugin::{ComputedStyle, EdgeSizes, LayoutBox, Point, Rect};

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

/// Tracks the bounding rectangle of an inline entity across line boxes.
pub(in crate::inline) struct EntityBounds {
    /// Inline-axis start on the first line.
    pub(super) inline_start: f32,
    /// Inline-axis end on the last line.
    pub(super) inline_end: f32,
    /// Block-axis offset of the first line.
    pub(super) block_start: f32,
    /// Block-axis offset + size of the last line.
    pub(super) block_end: f32,
    /// Per-line rectangles for `getClientRects()`.
    pub line_rects: Vec<InlineLineRect>,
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
    entity_bounds: &HashMap<Entity, EntityBounds>,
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
        if dom.world().get::<&ComputedStyle>(*entity).is_err() {
            continue;
        }
        if atomics.contains_key(entity)
            || (begun.contains(entity) && dom.output::<LayoutBox>(*entity).is_some())
        {
            continue;
        }
        let (x, y, w, h) = if is_vertical {
            (
                origin_x + bounds.block_start,
                origin_y + bounds.inline_start,
                bounds.block_end - bounds.block_start,
                bounds.inline_end - bounds.inline_start,
            )
        } else {
            (
                origin_x + bounds.inline_start,
                origin_y + bounds.block_start,
                bounds.inline_end - bounds.inline_start,
                bounds.block_end - bounds.block_start,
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
