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

impl super::LinePacker {
    /// Earlier fragments retain their published boxes. Fit the new fragment's
    /// temporary line data for paint where box assignment will skip the element.
    pub(in crate::inline) fn fit_continuations(
        &mut self,
        dom: &EcsDom,
        begun: &HashSet<Entity>,
        fonts: &FontDatabase,
        vertical: bool,
    ) {
        for element in begun {
            let Some(bounds) = self.entity_bounds.get_mut(element) else {
                continue;
            };
            if dom.output::<LayoutBox>(*element).is_none() {
                continue;
            }
            if let Ok(style) = dom.world().get::<&ComputedStyle>(*element) {
                bounds.fit_content(&style, fonts, vertical);
            }
        }
    }

    /// After line fitting, take a copy in the fragment's own coordinates.
    /// Keep the fitted range local to its own line member. Subtracting a
    /// distant indented run and adding it back loses low bits on other lines.
    pub(in crate::inline) fn attach_flow_rects(&mut self) {
        for lines in self.flow_lines.values_mut() {
            let mut starts = HashMap::<Entity, usize>::new();
            for (_, line) in lines {
                for start in &mut line.boxes {
                    let rect = &self.entity_bounds[&start.element].line_rects[start.fragment];
                    let anchor = line
                        .runs
                        .get(start.before_run)
                        .map_or(0., elidex_ecs::InlineFlowRun::inline_start);
                    start.rect = Rect::new(
                        rect.inline_start - anchor,
                        rect.block_start - line.block_start,
                        rect.inline_end - rect.inline_start,
                        rect.block_size,
                    );
                    // A forced empty line can have a client rect without a
                    // paint start. Count only starts in this flow fragment.
                    if start.geometry_only {
                        continue;
                    }
                    let next = starts.entry(start.element).or_default();
                    start.fragment = *next;
                    *next += 1;
                }
            }
        }
    }

    /// Commit this line's inline-element rectangles into `entity_bounds` in PAINTED
    /// coordinates, merged to one box fragment per line per element.
    ///
    /// `getClientRects()` (CSSOM VIEW 1 §6 Extensions to the Element Interface) returns
    /// one border-box fragment per line per inline element, in painted coordinates. The
    /// per-break-segment rects `place_item` collected at the natural cursor are folded
    /// per entity into a single `[min start, max end]` line rect, then mapped
    /// natural→painted by the SAME per-line transform the persisted runs / positioned
    /// atomics use: `offset` (the line-level `text-align` shift) plus `cum_at` (CSS Text 3
    /// §6.4.1 Expanding and Compressing Text — the cumulative inter-word justify expansion
    /// to the left of a position; the trailing collapsible-space hang is already excluded
    /// from `cum_at`, §4.1.2). This is
    /// the 4th consumer of that one transform — runs (via [`super::justify::bake_justify`]), sub-flow
    /// runs, and positioned atomics being the other three (one-issue-one-way: a single
    /// natural→painted map, not a 4th ad-hoc shift). For non-justify lines `cum_at ≡ 0`,
    /// so the rect is a uniform per-line translation by `offset` (correct for
    /// center/right); for start-aligned lines it is the identity.
    ///
    /// Folding *before* the transform makes it exact at element granularity:
    /// `cum_at(max_end)` counts the element's own interior separators (the element's run
    /// start `< max_end`), so the rect widens by its internal justify expansion, while
    /// `cum_at(min_start)` counts only separators to the element's left. The union into
    /// `entity_bounds` therefore runs over merged rects only (one per line) — a
    /// multi-segment line contributes exactly one `line_rects` entry, matching the CSSOM
    /// one-fragment-per-line shape and keeping the single-line fallback (`len() == 1` →
    /// `LayoutBox` border box in `getClientRects`).
    pub(super) fn commit_aligned_entity_rects(
        &mut self,
        line_height: f32,
        offset: f32,
        cum_at: impl Fn(f32) -> f32,
    ) {
        // Fold this line's per-break-segment rects into one (min_start, max_end,
        // block_start) per entity. All segments on a line share `block_start` (the
        // `current_block_offset` snapshot at place time), so any segment's is the line's.
        // A small Vec (not a HashMap) keeps deterministic order and is cheap — at most a
        // handful of distinct inline elements per line.
        let mut merged: Vec<(Entity, InlineLineRect, Option<super::MemberPosition>)> = Vec::new();
        for (entity, rect, position) in self.current_line_entity_rects.drain(..) {
            if let Some(m) = merged.iter_mut().find(|(e, ..)| *e == entity) {
                m.2 = m.2.filter(|p| !p.geometry_only).or(position).or(m.2);
                m.1.inline_start = m.1.inline_start.min(rect.inline_start);
                m.1.inline_end = m.1.inline_end.max(rect.inline_end);
            } else {
                merged.push((entity, rect, position));
            }
        }
        for (entity, rect, position) in merged {
            let InlineLineRect {
                inline_start: min_start,
                inline_end: max_end,
                block_start,
                ..
            } = rect;
            let painted = InlineLineRect {
                ordinal: self.line_boxes.len() - 1,
                inline_start: min_start + offset + cum_at(min_start),
                inline_end: max_end + offset + cum_at(max_end),
                block_start,
                block_size: line_height,
            };
            let lines = &mut self.entity_bounds.entry(entity).or_default().line_rects;
            if let Some(position) = position {
                self.current_line_runs
                    .entry(position.group)
                    .or_default()
                    .boxes
                    .push(elidex_ecs::InlineBoxStart {
                        next: None,
                        geometry_only: position.geometry_only,
                        element: entity,
                        rect: Rect::default(),
                        before_run: position.before_run,
                        fragment: lines.len(),
                    });
            }
            lines.push(painted);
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
