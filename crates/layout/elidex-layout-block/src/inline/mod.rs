//! Inline formatting context layout algorithm.
//!
//! Handles text measurement and line breaking for inline content.
//! Text is collected as styled runs that preserve per-element style
//! (font-size, font-weight, font-family, spacing), then greedily
//! packed into line boxes that fit the containing block width.

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;

mod atomic;
mod indent;
mod line_start;
pub use indent::IndentLine;

#[cfg(test)]
thread_local! {
    pub(crate) static LAST_RUN: std::cell::Cell<Option<(Entity, IndentLine)>> = const { std::cell::Cell::new(None) };
}
pub(crate) mod measure;
mod pack;

mod collect;
mod reconcile;
pub mod rendered_text;
mod styled_run;
mod whitespace;

use std::collections::HashMap;

use elidex_ecs::{ColumnFlowSlice, EcsDom, Entity, InColumn, InlineFlow, InlineFlowRun, Placement};
use elidex_plugin::Point;
// Kept as its own statement: the C-3a LayoutBox reader-audit allowlist tracks this
// line verbatim, so folding the other test-only re-exports into it would show up as
// a migrated reader and force allowlist + inventory churn for a move that touches no
// `LayoutBox` reader at all.
#[cfg(test)]
pub(crate) use elidex_plugin::LayoutBox;
#[cfg(test)]
pub(crate) use elidex_plugin::{ComputedStyle, Display};
use elidex_text::measure_text;
#[cfg(test)]
pub(crate) use elidex_text::{FontDatabase, TextMeasureParams};

pub(crate) use measure::{inline_content_sizes, Wanted};

// Re-exported so descendants (`atomic`, `measure`, `pack`, `tests`) keep reaching
// these as `super::…` / `super::super::…` — the split moved the definitions, not
// the paths callers use. The `#[cfg(test)]` re-exports above serve the same purpose
// for the `tests` submodules' `use super::*`: `ComputedStyle` / `Display` /
// `TextMeasureParams` left with the collection and styled-run code, so they are
// re-exported for the reason `LayoutBox` and `FontDatabase` already were.
pub(crate) use collect::{collect_inline_items, makes_line_box};
pub use collect::{inline_child, with_text_style, InlineChild};
pub(crate) use styled_run::InlineItem;
pub use styled_run::StyledRun;
pub use whitespace::collapses_away;
pub(in crate::inline) use whitespace::{allows_soft_wraps, is_collapsible_space};

/// Static inline boxes can follow their lines without moving a positioned text layer.
pub(crate) fn is_static_inline(style: &elidex_plugin::ComputedStyle) -> bool {
    style.display == elidex_plugin::Display::Inline
        && style.position == elidex_plugin::Position::Static
}

// ---------------------------------------------------------------------------
// Inline layout entry point
// ---------------------------------------------------------------------------

/// Result of inline layout, including static positions for absolutely positioned descendants.
pub struct InlineLayoutResult {
    /// Total block-axis dimension consumed by all line boxes.
    pub height: f32,
    /// Static positions for absolutely positioned placeholders
    /// (CSS 2.1 §10.3.7 left/right / §10.6.4 top). Already projected to PHYSICAL x/y
    /// here (see the `is_vertical` mapping below) — unlike `LinePacker::static_positions`,
    /// which is logical. Content-area-relative.
    pub static_positions: HashMap<Entity, Point>,
    /// First baseline offset from content box top edge.
    ///
    /// CSS 2.1 §10.8.1: computed from the first line box's text run baseline,
    /// accounting for half-leading distribution.
    pub first_baseline: Option<f32>,
    /// Total number of line boxes produced.
    pub line_count: usize,
    /// Source coverage at the committed break, if more content remains.
    pub continuation: Option<crate::source_progress::SourceProgress>,
}

/// Fragmentation constraint for inline layout (CSS Fragmentation L3 §3.3
/// "Breaks Between Lines: orphans, widows").
pub struct InlineFragConstraint {
    /// Available block-axis space from the current cursor position.
    pub available_block: f32,
    /// CSS orphans value (inherited, default 2).
    pub orphans: u32,
    /// CSS widows value (inherited, default 2).
    pub widows: u32,
    /// Previously consumed source in this run.
    pub progress: Option<crate::source_progress::SourceProgress>,
    /// Which fragmentation engine this run is inside, carried from
    /// [`FragmentainerContext::fragmentation_type`](crate::FragmentainerContext).
    /// Drives the fragmentation term of the persist gate: `Page` runs persist an
    /// `InlineFlow` per page (slice 4 / I-paged — per-page slice + continuation rebase,
    /// consumed via the page generation); `Column` (multicol) runs persist only when
    /// **whole in their column** (slice 4 / I-multicol — no incoming progress and no
    /// fragment break). The lines of a run that breaks between columns go through
    /// `ColumnFlowSlice`, and the multicol container writes their flow.
    pub fragmentation_type: crate::FragmentationType,
}

/// Layout inline content (text nodes, inline elements, and atomic inline
/// boxes) within line boxes.
///
/// Returns the total block-axis dimension consumed by all line boxes
/// and static positions for absolutely positioned descendants.
/// For `horizontal-tb` this is the total height; for vertical writing
/// modes (`vertical-rl`/`vertical-lr`) this is the total width.
///
/// `containing_inline_size` is the available inline-axis space
/// (width for horizontal, height for vertical).
///
/// `content_origin` is the position of the parent's content area
/// in layout coordinates, used to assign absolute positions to inline elements.
///
/// `env.dispatch` lays out atomic inline-level boxes
/// (e.g. `display: inline-block`).
///
/// Each line box's height is the maximum `line_height` of all runs on
/// that line (CSS 2.1 §10.8). Atomic inline boxes contribute their
/// margin-box height.
///
/// Inline elements (entities with `ComputedStyle` that are not the parent)
/// receive a `LayoutBox` with their bounding rectangle across line boxes.
pub fn layout_inline_context(
    dom: &mut EcsDom,
    children: &[Entity],
    containing_inline_size: f32,
    parent_entity: Entity,
    content_origin: Point,
    env: &crate::LayoutEnv<'_>,
) -> InlineLayoutResult {
    layout_inline_context_fragmented(
        dom,
        children,
        containing_inline_size,
        Some(containing_inline_size),
        parent_entity,
        None,
        None,
        content_origin,
        env,
        None,
    )
}

/// Layout inline content with optional fragmentation constraint.
///
/// `inline_reference` is the inline size of the container if it is definite, for percentages
/// of the margins and padding of inline boxes. `containing_block_size` is its block size if
/// that is definite, for percentages of the atomic inline-level boxes. `known_block_size` is
/// that size also where it is not definite, for the space of those boxes.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn layout_inline_context_fragmented(
    dom: &mut EcsDom,
    children: &[Entity],
    containing_inline_size: f32,
    inline_reference: Option<f32>,
    parent_entity: Entity,
    containing_block_size: Option<f32>,
    known_block_size: Option<f32>,
    content_origin: Point,
    env: &crate::LayoutEnv<'_>,
    frag_constraint: Option<&InlineFragConstraint>,
) -> InlineLayoutResult {
    layout_with_floats(
        dom,
        children,
        containing_inline_size,
        inline_reference,
        parent_entity,
        containing_block_size,
        known_block_size,
        content_origin,
        env,
        frag_constraint,
        None,
    )
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(crate) fn layout_with_floats(
    dom: &mut EcsDom,
    children: &[Entity],
    containing_inline_size: f32,
    inline_reference: Option<f32>,
    parent_entity: Entity,
    containing_block_size: Option<f32>,
    known_block_size: Option<f32>,
    content_origin: Point,
    env: &crate::LayoutEnv<'_>,
    frag_constraint: Option<&InlineFragConstraint>,
    floats: Option<crate::block::float::FloatFrame<'_>>,
) -> InlineLayoutResult {
    let parent_style = crate::get_style(dom, parent_entity);
    layout_styled_context(
        dom,
        children,
        containing_inline_size,
        inline_reference,
        parent_entity,
        containing_block_size,
        known_block_size,
        content_origin,
        env,
        frag_constraint,
        &parent_style,
        floats,
        &mut IndentLine::First,
    )
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(crate) fn layout_styled_context(
    dom: &mut EcsDom,
    children: &[Entity],
    containing_inline_size: f32,
    inline_reference: Option<f32>,
    parent_entity: Entity,
    containing_block_size: Option<f32>,
    known_block_size: Option<f32>,
    content_origin: Point,
    env: &crate::LayoutEnv<'_>,
    frag_constraint: Option<&InlineFragConstraint>,
    parent_style: &elidex_plugin::ComputedStyle,
    floats: Option<crate::block::float::FloatFrame<'_>>,
    line: &mut IndentLine,
) -> InlineLayoutResult {
    let font_db = env.font_db;
    let (mut items, candidate_keys, top_level_key) = collect_inline_items(
        dom,
        children,
        parent_style,
        parent_entity,
        inline_reference,
        frag_constraint.is_some(),
    );
    // The columns that an earlier layout recorded for the boxes of this run: every one of them
    // is in the list, as the child of an element of the run. Not in the collection itself,
    // which also serves callers that only read.
    if !env.is_probe {
        for &child in &candidate_keys {
            dom.take_output::<InColumn>(child, env.placement());
        }
    }
    let progress = frag_constraint.and_then(|c| c.progress.as_ref());
    let track_indent = parent_style.text_indent.amount != elidex_plugin::Dimension::ZERO;
    let source_index = progress.map(crate::source_progress::SourceProgress::index);
    if let Some(cursor) = &source_index {
        items.retain(|item| {
            let finished = cursor.is_finished(parent_entity, item.source().0);
            if finished && track_indent {
                *line = line.after_item(item);
            }
            !finished
        });
    }
    // Staleness clear set: when nothing persists (here and the no-font return
    // below), clear `InlineFlow` on every candidate key (no persisted keys to
    // keep). `clear_inline_flows` removes the component on each — a no-op on
    // entities that never had one. The candidate set is a superset of every
    // entity that could have been a run-start key in a prior pass (§ reconcile).
    let no_persisted: std::collections::HashSet<Entity> = std::collections::HashSet::new();
    if items.is_empty() {
        if !env.is_probe {
            clear_inline_flows(dom, &candidate_keys, &no_persisted, env.placement());
            dom.take_output::<ColumnFlowSlice>(parent_entity, env.placement());
        }
        return InlineLayoutResult {
            height: 0.0,
            static_positions: HashMap::new(),
            first_baseline: None,
            line_count: 0,
            continuation: None,
        };
    }

    let is_vertical = !parent_style.writing_mode.is_horizontal();
    // Layout atomic inline boxes and fill in their dimensions. Returns each atomic's
    // un-offset margin-box origin (the reposition delta basis — see the
    // `reposition_atomic_box` calls in `reconcile`; preserves a relpos atomic's
    // offset).
    let flow = env
        .scroll_limits
        .flow_for_children(dom, parent_entity, parent_style);
    let unoffset_origins = atomic::layout_atomic_items(
        dom,
        &mut items,
        containing_inline_size,
        containing_block_size,
        known_block_size,
        content_origin,
        env,
        flow,
    );

    // Verify at least one text run has a usable font (atomics don't need fonts).
    let has_text = items.iter().any(|item| matches!(item, InlineItem::Text(_)));
    if has_text {
        let any_font = items.iter().any(|item| match item {
            InlineItem::Text(run) => {
                let fam = run.family_refs();
                let p = run.measure_params(&fam);
                measure_text(font_db, &p, "").is_some()
            }
            InlineItem::Atomic { .. } | InlineItem::Placeholder(_) => false,
        });
        if !any_font && !items.iter().any(|i| matches!(i, InlineItem::Atomic { .. })) {
            if !env.is_probe {
                clear_inline_flows(dom, &candidate_keys, &no_persisted, env.placement());
                dom.take_output::<ColumnFlowSlice>(parent_entity, env.placement());
            }
            return InlineLayoutResult {
                height: 0.0,
                static_positions: HashMap::new(),
                first_baseline: None,
                line_count: 0,
                continuation: None,
            };
        }
    }

    // The packer records `flow_lines`/`relpos_atomic_placements` unconditionally and
    // OPTIMISTICALLY: whether a multicol run persists needs `break_after_line`/
    // incoming progress, so the routing is `persist_flow`'s below —
    // a run that resolves mid-break is not persisted; its recorded lines leave via the
    // `ColumnFlowSlice` carrier instead (only a probe's are discarded).
    // Recording never perturbs box geometry — `entity_bounds`/`static_positions`/
    // `line_boxes`/the break computation are committed independently of it. (Vertical
    // writing modes persist too — the packer is axis-agnostic, the origin fold swaps
    // axes.)
    let flow_align = pack::FlowAlign {
        axis: elidex_text::ShapeAxis::from_mode(
            parent_style.writing_mode,
            parent_style.text_orientation,
        ),
        text_align: parent_style.text_align,
        indents: indent::Indents::resolve(&parent_style.text_indent, containing_inline_size),
        direction: parent_style.direction,
        containing_inline_size,
        top_level_key,
        is_vertical,
    };

    let mut pack_items = pack::build_pack_items(&items);

    // Greedy line packing.
    let mut packer = pack::LinePacker::new(parent_entity, flow_align);
    packer.indent_line = *line;
    let mut placements = Vec::new();
    // Record elements that already contributed text in a previous fragment.
    let mut begun = std::collections::HashSet::new();
    pack_items.retain(|pi| {
        let (index, start) = pi.source();
        let skipped = source_index
            .as_ref()
            .is_some_and(|p| p.contains(parent_entity, items[index].source().0, start));
        if skipped {
            if track_indent {
                packer.indent_line = pi.after_consumed(packer.indent_line, &items[index]);
            }
            if let InlineItem::Text(run) = &items[index] {
                begun.insert(run.box_element);
            }
        }
        !skipped
    });
    #[cfg(test)]
    LAST_RUN.set(children.first().map(|&key| (key, packer.indent_line)));
    let frame = floats.filter(|frame| frame.active(containing_inline_size));
    if frame.is_some() || items.iter().any(InlineItem::joins_line) {
        packer.joined =
            pack::joined_widths(&pack_items, &items, font_db, flow_align.axis, is_vertical);
    }
    let mut remaining = pack_items.as_slice();
    packer.reserve_lookahead(remaining);
    let space = pack::beside::Space {
        width: containing_inline_size,
        frame,
    };
    while let Some(pi) = remaining.first() {
        let (index, start) = pi.source();
        let consumed = packer.pack(remaining, &items, dom, font_db, space, is_vertical);
        remaining = &remaining[consumed..];
        if frag_constraint.is_some() {
            placements.push((packer.placed_line, index, start));
        }
    }
    packer.finish(space);

    let line_count = packer.line_boxes.len();

    // --- Fragmentation: orphans/widows enforcement (CSS Fragmentation L3 §3.3) ---
    let break_after_line = if let Some(constraint) = frag_constraint {
        let break_line = packer
            .line_boxes
            .iter()
            .position(|line| line.end > constraint.available_block);
        if let Some(bl) = break_line {
            let total = line_count;
            let orphans = constraint.orphans as usize;
            let widows = constraint.widows as usize;
            // orphans: at least `orphans` lines must stay in this fragment.
            let mut actual_break = bl.max(orphans);
            // widows: at least `widows` lines must go to the next fragment.
            if total > actual_break && total - actual_break < widows {
                actual_break = total.saturating_sub(widows);
            }
            // If orphans + widows > total lines, treat as monolithic.
            if actual_break < orphans || actual_break >= total {
                None // cannot satisfy constraints or all lines fit
            } else {
                Some(actual_break)
            }
        } else {
            None // all lines fit
        }
    } else {
        None
    };

    // Compute total block using only lines up to break point (if fragmented).
    let effective_line_count = break_after_line.unwrap_or(line_count);
    // Only a completed run can precede another sibling in this fragment.
    // A truncated run resumes from source coverage, never the speculative tail.
    if break_after_line.is_none() && line_count != 0 {
        *line = packer.indent_line;
    }
    let continuation = break_after_line.map(|line| {
        // Each rendered line is flushed by a placed item. Verify forced and soft wraps:
        // cargo test -p elidex-layout-block fragment_cursor
        let (_, index, start) = placements
            .iter()
            .find(|(placed, ..)| *placed >= line)
            .expect("break precedes a packed line");
        let mut cursor = progress.cloned().unwrap_or_default();
        let prefix = |entity| {
            source_index
                .as_ref()
                .map_or_else(crate::source_progress::SourcePosition::default, |i| {
                    i.prefix_end(parent_entity, entity)
                })
        };
        for item in &items[..*index] {
            let (entity, len) = item.source();
            cursor.consume(
                parent_entity,
                entity,
                prefix(entity)..crate::source_progress::SourcePosition::byte(len),
            );
            cursor.finish_item(parent_entity, entity);
        }
        cursor.consume(
            parent_entity,
            items[*index].source().0,
            prefix(items[*index].source().0)..*start,
        );
        cursor
    });

    // Persistence gate — the ONLY gate left; there is NO cross-cutting legacy route:
    // the three text-feature gates that once forced render's legacy
    // collect/collapse/emit path — text-transform, bidi, and **justify** — have all
    // converged into the packer (text-transform applied in-place before packing; RTL
    // runs persisted in logical order and reordered at paint, UAX #9 L2; justify
    // positions baked in `flush_line`/`bake_justify`, like the other three alignments
    // — CSS Text 3 §6), and member-kind divergences are likewise gone (slice 3p-a
    // static-atomic / 3p-b relpos/sticky inline / 3p-b-2 relative/sticky atomic).
    // Every run persists here — non-fragmented, **paged** (slice 4 / I-paged: the per-page
    // slice + continuation rebase below model the per-page geometry, fragment stamped
    // with the page generation), **multicol whole-in-column** (slice 4 / I-multicol) —
    // except a multicol run that is NOT whole in its column. Whole = the run starts at
    // line 0 (not a continuation carried from a prior column) AND is not truncated by a
    // fragment break.
    let frag_is_paged =
        frag_constraint.is_some_and(|c| c.fragmentation_type == crate::FragmentationType::Page);
    let frag_is_column =
        frag_constraint.is_some_and(|c| c.fragmentation_type == crate::FragmentationType::Column);
    let column_is_whole = progress.is_none() && break_after_line.is_none();
    let persist_flow = !frag_is_column || column_is_whole;
    // A run that breaks between columns: the lines of this column, at their place, wait in the
    // transient `ColumnFlowSlice` on `parent_entity`. The multicol fill takes them when the column
    // ends, and `commit_columns` writes the `InlineFlow` with a fragment per column. The next
    // column lays the block container out again, which clears its flows, so the flow is complete
    // only after the last one. `do_carrier = !persist_flow` is one bit: no both-true or neither
    // state exists.
    let do_carrier = !persist_flow;
    let total_block = packer.line_boxes[..effective_line_count]
        .last()
        .map_or(0., |line| line.end);

    // The suffix starts at the fragment origin. Clip its tail consistently for
    // page paint, column carriers, CSSOM geometry and positioned descendants.
    if frag_is_paged || do_carrier {
        packer.truncate_fragment(effective_line_count);
    }

    // Only a run that breaks between columns needs the names (`ColumnFlowSlice`).
    let mut laid_out = (do_carrier && !env.is_probe).then(Vec::new);
    // A continuation can keep the box of an earlier column. Its line
    // indices belong only to the fragment that actually placed that box.
    // Only static inline backgrounds need fresh page geometry. Positioned
    // boxes also gate text in the layer walk, so retain their previous box.
    begun.retain(|entity| {
        dom.output::<elidex_plugin::LayoutBox>(*entity)
            .is_some_and(|lb| {
                (frag_is_column && lb.layout_generation == env.layout_generation)
                    || !dom
                        .world()
                        .get::<&elidex_plugin::ComputedStyle>(*entity)
                        .is_ok_and(|style| is_static_inline(&style))
            })
    });
    if !begun.is_empty() {
        for (_, line) in packer.flow_lines.values_mut().flatten() {
            line.boxes.retain(|start| !begun.contains(&start.element));
        }
    }

    pack::assign_inline_layout_boxes(
        dom,
        &mut packer.entity_bounds,
        font_db,
        content_origin,
        is_vertical,
        env.layout_generation,
        &unoffset_origins,
        &begun,
        env.placement(),
        laid_out.as_mut(),
    );

    // Convert static positions from packer-relative to layout coordinates.
    let static_positions: HashMap<Entity, Point> = packer
        .static_positions
        .into_iter()
        .map(|(entity, (_, logical_pos))| {
            if is_vertical {
                (
                    entity,
                    Point::new(
                        content_origin.x + logical_pos.y,
                        content_origin.y + logical_pos.x,
                    ),
                )
            } else {
                (
                    entity,
                    Point::new(
                        content_origin.x + logical_pos.x,
                        content_origin.y + logical_pos.y,
                    ),
                )
            }
        })
        .collect();

    if let Some(laid_out) = &mut laid_out {
        laid_out.extend(unoffset_origins.keys().copied());
    }
    reconcile::reconcile_flows(
        dom,
        parent_entity,
        content_origin,
        env,
        is_vertical,
        persist_flow,
        &candidate_keys,
        &unoffset_origins,
        packer.flow_lines,
        &packer.relpos_atomic_placements,
        laid_out,
    );

    InlineLayoutResult {
        height: total_block,
        static_positions,
        first_baseline: packer.first_baseline.filter(|_| effective_line_count > 0),
        line_count: effective_line_count,
        continuation,
    }
}

/// Reposition an atomic inline's `LayoutBox` (and its descendants) from the
/// `content_origin` placement `layout_atomic_items` gave it to its packed on-line
/// position. `inline_abs`/`block_abs` are the absolute (writing-mode-folded) inline
/// start and line block-start; the atomic's margin-box origin is moved there so
/// render — which paints the atomic by `walk()`-ing it at its `LayoutBox` — sees
/// the correct rect (CSS 2 §9.2.2 inline-level box at its IFC position). Descendants
/// shift rigidly with the box (`shift_descendants`), the same operation relative
/// positioning uses (`elidex-layout::layout` apply-relative-offset). Block-axis is
/// the line top (baseline-naive; `vertical-align` within the line box is deferred).
///
/// `unoffset_origin` is the atomic's margin-box origin BEFORE any relative offset
/// (captured from the un-offset `LayoutBox` `layout_atomic_items` returned) and is
/// the delta basis: `delta = target − unoffset_origin`. For a **static**/**sticky**
/// atomic (no offset baked) this equals `target − current box origin` → the box
/// lands exactly at `target` (identical to slice 3p-a). For a **relative** atomic
/// the current box already carries the baked `apply_relative_offset`, so the box
/// lands at `target + offset` — the relative offset is preserved, not stripped
/// (slice 3p-b-2). Using the captured un-offset origin (NOT `content_origin`) keeps
/// a vertical-rl asymmetric box correct (its un-offset origin ≠ `content_origin`).
/// `None` (atomic absent from the map — should not happen for a laid-out atomic)
/// skips the reposition.
fn reposition_atomic_box(
    dom: &mut EcsDom,
    atomic: Entity,
    inline_abs: f32,
    block_abs: f32,
    is_vertical: bool,
    unoffset_origin: Option<Point>,
    is_probe: bool,
) {
    let Some(unoffset_origin) = unoffset_origin else {
        return;
    };
    // `Some(unoffset_origin)` ⟹ the atomic was laid out by `layout_atomic_items`
    // (which inserts the map entry and the `LayoutBox` together), so the box exists;
    // the final `content.origin` write is `if let Ok`-guarded regardless, so no
    // separate box-existence guard is needed here.
    // inline-axis → physical x (horizontal) or y (vertical); block-axis → the other.
    let target = if is_vertical {
        Point::new(block_abs, inline_abs)
    } else {
        Point::new(inline_abs, block_abs)
    };
    let delta = target - unoffset_origin;
    if delta.x.abs() <= f32::EPSILON && delta.y.abs() <= f32::EPSILON {
        return;
    }
    let children = dom.composed_children(atomic);
    crate::block::shift_descendants(dom, &children, delta, is_probe);
    if let Some(mut lb) =
        dom.output_mut::<elidex_plugin::LayoutBox>(atomic, Placement::from_probe(is_probe))
    {
        lb.content.origin += delta;
    }
}

/// Build the atomic-reposition records for the **static** atomics (`AtomicBox` flow
/// members) in `lines`: `(entity, inline_abs, block_abs, basis)` at the lines' own
/// (IFC-absolute) coords — the on-line inline target is the run's `inline_start`, the block
/// target the line's `block_start`, and the delta basis the atomic's un-offset margin-box
/// origin. An atomic absent from `unoffset_origins` is skipped (its reposition would no-op on a
/// `None` basis anyway).
fn static_atomic_reposition_records(
    lines: &[elidex_ecs::InlineFlowLine],
    unoffset_origins: &HashMap<Entity, Point>,
) -> Vec<(Entity, f32, f32, Point)> {
    let mut records = Vec::new();
    for line in lines {
        for run in &line.runs {
            if let InlineFlowRun::AtomicBox {
                entity: atomic,
                inline_start,
            } = run
            {
                if let Some(basis) = unoffset_origins.get(atomic).copied() {
                    records.push((*atomic, *inline_start, line.block_start, basis));
                }
            }
        }
    }
    records
}

/// Build the atomic-reposition records for the **relpos/sticky** atomics (NOT flow
/// members) from the packer's IFC-root-local `placements`, folded to IFC-absolute
/// with `(inline_origin, block_origin)`. Same `(entity, inline_abs, block_abs, basis)`
/// shape as [`static_atomic_reposition_records`].
fn relpos_atomic_reposition_records(
    placements: &[(usize, Entity, f32, f32)],
    inline_origin: f32,
    block_origin: f32,
    unoffset_origins: &HashMap<Entity, Point>,
) -> Vec<(Entity, f32, f32, Point)> {
    placements
        .iter()
        .filter_map(|&(_, atomic, inline_local, block_local)| {
            unoffset_origins.get(&atomic).copied().map(|basis| {
                (
                    atomic,
                    inline_local + inline_origin,
                    block_local + block_origin,
                    basis,
                )
            })
        })
        .collect()
}

/// Remove stale [`InlineFlow`] components for an IFC: clear it from every candidate
/// key that was not persisted this pass. `candidates` is a superset of every entity
/// that could have carried this IFC's flow in any prior pass (every run-parent's raw
/// direct children); `persisted` is the set just written. `remove_one` on an entity
/// without the component is a cheap no-op. This is the single staleness reconciler
/// (F9 — `layout_generation` is constant 0 non-paged, so removal, not comparison).
/// See the reconcile comment in [`reconcile::reconcile_flows`].
fn clear_inline_flows(
    dom: &mut EcsDom,
    candidates: &[Entity],
    persisted: &std::collections::HashSet<Entity>,
    placement: Placement,
) {
    for &c in candidates {
        if !persisted.contains(&c) {
            dom.take_output::<InlineFlow>(c, placement);
        }
    }
}
