//! Line packing: the [`LinePacker`] state machine and its [`FlowAlign`] context.
//!
//! Supporting concerns live in submodules to keep this file under the repo's
//! ~1000-line convention:
//! - pack-item construction (`PackItem`/`FlowMember`/`build_pack_items`) → [`items`]
//! - inline-element box assignment (`EntityBounds`/`InlineLineRect`/
//!   `assign_inline_layout_boxes`) → [`boxes`]
//! - fragmentation slice + rebase (`truncate_fragment`) → [`fragment`]
//! - the `text-align`/`text-align: justify` math (`FlushReason`, alignment resolution,
//!   justification opportunity counting + baking) → [`justify`]

use std::collections::HashMap;

use elidex_ecs::{EcsDom, Entity, InlineFlowLine, InlineFlowRun};
use elidex_plugin::{Direction, LayoutBox, Point, TextAlign};
use elidex_text::{
    measure_text, trim_mandatory_break, BreakOpportunity, FontDatabase, TextMeasureParams,
};

use super::measure::measure_segment_widths;
use super::InlineItem;

pub(super) mod beside;
use beside::{Room, Space};
mod boxes;
mod fit;
mod fragment;
mod items;
mod justify;

pub(super) use boxes::assign_inline_layout_boxes;
use boxes::{EntityBounds, InlineLineRect};
pub(super) use items::{build_pack_items, joined_widths};
use items::{FlowMember, PackItem};
use justify::{align_offset, bake_justify, justify_opportunity_counts, FlushReason};

/// Inline-alignment context for recording an [`InlineFlow`](elidex_ecs::InlineFlow)'s
/// lines (whether a recorded run persists is the caller's post-pack decision).
///
/// `LinePacker` records per-line positioned text runs with `text-align` baked into
/// each run's `inline_start` — **including `justify`** (the 4th alignment; CSS Text 3
/// §6), whose between-run expansion is baked here and whose within-run amount is
/// persisted per line as [`InlineFlowLine::justify_word_spacing`](elidex_ecs::InlineFlowLine).
/// Writing-mode-agnostic: the resolution operates on the **inline axis**
/// (`Left/Start → inline-start`, `Right/End → inline-end`, `Center → mid`), and
/// `containing_inline_size` is the inline-axis extent (content width for horizontal,
/// height for vertical), so the same logic positions both horizontal and vertical text
/// along their inline axis.
#[derive(Clone, Copy)]
pub(super) struct FlowAlign {
    pub axis: elidex_text::ShapeAxis,
    pub text_align: TextAlign,
    pub indents: super::indent::Indents,
    pub direction: Direction,
    pub containing_inline_size: f32,
    /// The top-level run-group key (`first_eligible_child` of the IFC parent — render's
    /// `run[0]`). `text-align: justify` *distributes* free space within the **top-level
    /// group's** word-separators only (it is the group whose `InlineFlowLine` carries
    /// `justify_word_spacing > 0`). Converged `position:relative`/`sticky` sub-flow
    /// groups (keyed differently) do NOT justify internally — `justify_word_spacing = 0`
    /// — since per-flow justify of a sparse sub-flow over the parent's full
    /// `containing_inline_size` would over-stretch it (that line-unified case is slot
    /// `#11-justify-subflow-line-unified`). They ARE, however, shifted by the cumulative
    /// top-level justify expansion at their inline position (`flush_line`'s `cum_at`), so
    /// positioned content rides the same justification as the surrounding text and does
    /// not overlap it. `None` when the top-level run is itself unrecorded (no
    /// justification target).
    pub top_level_key: Option<Entity>,
    /// Whether the IFC's writing mode is vertical — read in `flush_line` to suppress
    /// `text-align: justify` in vertical writing modes. (CSS Text 3 §6 justifies along
    /// the *inline* axis, which is vertical here, so vertical justify IS spec-valid;
    /// implementing it needs word-spacing in render's vertical glyph path
    /// (`place_glyphs_vertical`, which has none) + a vertical bake — tracked as slot
    /// `#11-justify-vertical-writing-mode`. Until then a vertical line stays
    /// start-aligned with `justify_word_spacing = 0`, matching legacy [which never
    /// justified vertical text], so persisting it is non-regression.) Lives here — not
    /// directly on `LinePacker` — because its only consumer is justify resolution (an
    /// alignment-resolution input like `text_align`).
    pub is_vertical: bool,
}

// ---------------------------------------------------------------------------
// Line box — a positioned line within an inline formatting context
// ---------------------------------------------------------------------------

/// A positioned line box produced during inline layout.
pub(super) struct LineBox {
    /// Block end including any descent past floats.
    pub end: f32,
}

// ---------------------------------------------------------------------------
// Line packer
// ---------------------------------------------------------------------------

/// Line packer state — extracted to keep the main function under the line limit.
pub(super) struct LinePacker {
    pub line_boxes: Vec<LineBox>,
    pub placed_line: usize,
    pub indent_line: super::IndentLine,
    pub entity_bounds: HashMap<Entity, EntityBounds>,
    /// Static positions for absolutely positioned placeholders
    /// (CSS 2.1 §10.3.7 left/right / §10.6.4 top, mapped to logical axes).
    /// Stored as `Point(inline_pos, block_pos)` in logical coordinates.
    pub static_positions: HashMap<Entity, (usize, Point)>,
    lookahead_bytes: usize,
    /// From [`joined_widths`]; empty if no item has to stay on the line before it.
    pub joined: Vec<Option<items::Joined>>,
    room: Option<Room>,
    pending_positions: Vec<Entity>,
    #[cfg(test)]
    counts: beside::Counts,
    current_inline: f32,
    current_line_height: f32,
    // CSS Text 3 §4.1.2: a separate space run only adds height if followed by ink or a box.
    pending_space_height: f32,
    current_block_offset: f32,
    on_line: bool,
    /// Whether the current line has emitted any rendered content — a non-collapsible
    /// character (a rendered glyph, including a zero-advance one such as U+200B or a
    /// no-break space), an atomic inline box, or a forced break. The test is
    /// content presence, not advance width. A line whose content is only collapsible
    /// white space (which collapses away) generates no box and contributes zero
    /// block size (CSS 2 §9.2.2.1 anonymous inline boxes; §9.4.2 zero-height line
    /// boxes).
    ///
    /// §9.4.2 also keeps a line whose only content is an empty inline box with a non-zero
    /// margin, padding or border: `empty_box` is that part. The rectangle of such a box, and
    /// the width of its edges, are slot `#11-line-box-decorated-inline-content`.
    any_rendered_content: bool,
    /// The empty inline box on the current line that needs the largest line: the block size
    /// it needs, and its baseline in it. Read only where the line has no other content.
    empty_box: Option<(f32, Option<f32>)>,
    /// Per-entity rectangles tentatively collected for the current line. Committed
    /// into `entity_bounds` only when the line is flushed with rendered content;
    /// discarded if the line is suppressed (collapsible-whitespace-only), so a
    /// whitespace-only inline element does not get a phantom `getClientRects()`
    /// rectangle on a line that generates no box.
    current_line_entity_rects: Vec<(Entity, InlineLineRect)>,
    parent_entity: Entity,
    /// First baseline offset from the inline formatting context top.
    /// Captured from the first text run on the first line.
    pub first_baseline: Option<f32>,
    /// Alignment-resolution inputs for the per-line natural→painted bake
    /// (`flush_line`): `text-align`/justify resolution and the recording of
    /// collapsed + positioned runs into `flow_lines` (the `InlineFlow` source,
    /// consumed by render).
    flow_align: FlowAlign,
    /// Per-line positioned members tentatively collected for the current line,
    /// **bucketed by render-run-group key** (the run-start `run[0]` each group's
    /// `InlineFlow` persists on — the top-level run-start or a `position:relative`/
    /// `sticky` inline's sub-flow key; see `StyledRun::group_key`). Committed into
    /// `flow_lines` on a rendered-content flush (the same commit-on-content seam as
    /// `current_line_entity_rects`), discarded on a suppressed line. The line's
    /// `text-align` offset is shared across all groups on the line (line-level).
    current_line_runs: HashMap<Entity, Vec<InlineFlowRun>>,
    /// Trailing collapsible-whitespace "hang" of the last segment placed on the
    /// current line (`full_width − trimmed_width`), subtracted from the line
    /// advance to get the trimmed line width for `text-align` (CSS Text 3 §4.1.2
    /// trailing spaces do not count toward alignment).
    current_line_last_hang: f32,
    /// Persisted per-line positioned runs in IFC-local coordinates, **bucketed by
    /// render-run-group key**: one entry per group (top-level + each converged
    /// positioned-inline sub-flow). The caller folds each to absolute and persists
    /// one `InlineFlow` per key.
    pub flow_lines: HashMap<Entity, Vec<(usize, InlineFlowLine)>>,
    /// `position:relative`/`sticky` atomic boxes tentatively placed on the current
    /// line, `(entity, IFC-local inline_start)`. Committed into
    /// `relpos_atomic_placements` on a rendered-content flush (same commit-on-content
    /// seam as `current_line_runs`), discarded on a suppressed line. A **flat
    /// line-level `Vec`, NOT group-keyed** like `current_line_runs`: `text-align` is
    /// one line-level offset shared across all groups, so a positioned atomic's align
    /// shift equals every group's regardless of which (sub-)flow it sits inside.
    current_line_relpos_atomics: Vec<(Entity, f32)>,
    /// Committed `position:relative`/`sticky` atomic placements,
    /// `(entity, IFC-local inline_start, IFC-local block_start)` with the per-line
    /// `text-align` offset already baked into `inline_start`. The `inline_start` is
    /// **IFC-root-local** (an atomic shares the parent IFC's cursor; it never
    /// establishes a sub-flow of its own line geometry), so the caller folds it with
    /// the **IFC-root** `content_origin` — like `static_positions`, NOT a sub-flow
    /// origin — then repositions each box (NOT a flow member; render Layer 6 paints
    /// it from the box). slice 3p-b-2.
    pub relpos_atomic_placements: Vec<(usize, Entity, f32, f32)>,
}

/// The baseline of a font from the top of a line of this height (CSS 2 §10.8.1): half the
/// leading, then the ascent.
fn baseline_in_line(
    font_db: &FontDatabase,
    params: &TextMeasureParams<'_>,
    line_height: f32,
) -> Option<f32> {
    let metrics = measure_text(font_db, params, "")?;
    let em_height = metrics.ascent - metrics.descent;
    // Guard: em_height can be 0/negative (malformed font metrics) or line_height can be
    // NaN/inf from bad CSS — sanitize to avoid propagating NaN into layout geometry.
    let half_leading = if em_height > 0.0 && line_height.is_finite() {
        (line_height - em_height) / 2.0
    } else {
        0.0
    };
    Some(half_leading + metrics.ascent)
}

fn break_only(text: &str, mode: elidex_plugin::WhiteSpace) -> bool {
    let shown = trim_mandatory_break(text);
    shown.len() < text.len() && super::collapses_away(shown, mode)
}

impl LinePacker {
    fn indent(&self) -> f32 {
        self.flow_align.indents.for_line(self.indent_line)
    }

    pub fn new(parent_entity: Entity, flow_align: FlowAlign) -> Self {
        Self {
            placed_line: 0,
            indent_line: super::IndentLine::First,
            line_boxes: Vec::new(),
            entity_bounds: HashMap::new(),
            static_positions: HashMap::new(),
            lookahead_bytes: 0,
            joined: Vec::new(),
            room: None,
            pending_positions: Vec::new(),
            #[cfg(test)]
            counts: beside::Counts::default(),
            current_inline: 0.0,
            current_line_height: 0.0,
            pending_space_height: 0.,
            current_block_offset: 0.0,
            on_line: false,
            any_rendered_content: false,
            empty_box: None,
            current_line_entity_rects: Vec::new(),
            parent_entity,
            first_baseline: None,
            flow_align,
            current_line_runs: HashMap::new(),
            current_line_last_hang: 0.0,
            flow_lines: HashMap::new(),
            current_line_relpos_atomics: Vec::new(),
            relpos_atomic_placements: Vec::new(),
        }
    }

    // CSS 2 §10.3.7: map each inline placeholder's natural cursor to the line.
    fn commit_static_positions(
        &mut self,
        offset: f32,
        block_start: f32,
        cum_at: impl Fn(f32) -> f32,
    ) {
        for entity in self.pending_positions.drain(..) {
            if let Some((_, point)) = self.static_positions.get_mut(&entity) {
                point.x += offset + cum_at(point.x);
                point.y = block_start;
            }
        }
    }

    /// Emit the current line as a line box, then reset line state. A line with no
    /// rendered content — only collapsible white space that collapses away —
    /// generates no box at all (CSS 2 §9.2.2.1 / §9.4.2): it is not pushed and
    /// does not advance the block cursor, so it does not skew `line_count` or
    /// fragmentation.
    // A cohesive per-line commit: line box, entity-rect bounds, and the per-group
    // text-align/justify flow-line bake (incl. cross-flow `cum_at` positioning) — long
    // like the sibling `pack` / `layout_inline_context_fragmented`. (The justify math
    // helpers it calls live in the `justify` submodule.)
    #[allow(clippy::too_many_lines)]
    fn flush_line(&mut self, reason: FlushReason) {
        #[cfg(test)]
        let prior = self.line_boxes.len();
        let empty_box = self.empty_box.take();
        let left = self.room.map_or(0., |r| r.band.start);
        let indent = self.indent();
        let block_start = self.current_block_offset;
        if let Some((block_size, baseline)) = empty_box.filter(|_| !self.any_rendered_content) {
            self.any_rendered_content = true;
            self.current_line_height = self.current_line_height.max(block_size);
            self.first_baseline = self
                .first_baseline
                .or(baseline.map(|baseline| self.current_block_offset + baseline));
        }
        if self.any_rendered_content {
            let ordinal = self.line_boxes.len();
            self.line_boxes.push(LineBox {
                end: self.current_block_offset + self.current_line_height,
            });
            // Commit this line's inline-element rectangles into entity_bounds (→ each
            // inline element's LayoutBox / getClientRects geometry). The commit is done
            // below: the rects ride the SAME per-line natural→painted transform as the
            // runs (`offset` + justify `cum_at`), merged to one box fragment per line
            // per element (`commit_aligned_entity_rects`). Each fragment takes the
            // line's *final* height (it may have grown after the fragment was placed);
            // per-entity bounds union all committed fragments (a multi-line inline's
            // box must enclose every line).
            let line_height = self.current_line_height;
            // Commit the line's positioned members into flow_lines, per group,
            // baking the per-line text-align offset into each run's inline_start.
            // The offset is line-level (computed once from the whole line's trimmed
            // width — excluding the trailing collapsible-whitespace hang of the last
            // segment, CSS Text 3 §4.1.2), so every group on the line shifts by the
            // same amount. Each group with runs appends one InlineFlowLine to its own
            // flow_lines bucket.
            let fa = self.flow_align;
            // Trimmed line width / free space — trailing collapsible spaces hang and
            // count toward neither alignment NOR justification (CSS Text 3 §4.1.2).
            let line_width = self.current_inline - self.current_line_last_hang;
            let remaining = self
                .room
                .map_or(fa.containing_inline_size - indent, |r| r.available)
                - line_width;
            let free = remaining.max(0.0);
            // `text-align: justify` (CSS Text 3 §6.4) is suppressed on the block's
            // last line / a forced-break line (§6.3/§6.1 → start-aligned) and in
            // vertical writing modes (pre-existing render-capability limit — the
            // vertical path lacks word-spacing; see `is_vertical`), matching legacy.
            // Only the TOP-LEVEL run group *distributes* free space within itself
            // (`justify_word_spacing > 0`); a sub-flow group does NOT justify
            // internally (per-flow justify of a sparse sub-flow over the parent's
            // full width would over-stretch it — that line-unified case is slot
            // `#11-justify-subflow-line-unified`). But sub-flow groups + positioned
            // atomics ARE shifted by the cumulative top-level expansion at their
            // inline position (`cum_at` below), so positioned content rides the same
            // justification as the surrounding text and never overlaps it.
            let justify_eligible = fa.text_align == TextAlign::Justify
                && !fa.is_vertical
                && reason == FlushReason::SoftWrap;
            // Per-run justification opportunities of the top-level group (interior
            // word-separators; the trailing collapsible hang of the last run is
            // excluded, §4.1.2). A justify line with zero opportunities (a single
            // word, or a word before an inline-block that forced the wrap) is
            // *unexpandable* — §6.4.3 falls back to `text-align-last` = start.
            // Computed before the drain so it drives BOTH the offset and the bake.
            // Where the last content of the other groups (a sub-flow run or a positioned
            // atomic) starts. A space of the top-level group before it precedes more
            // inline-level content, so it does not hang and stays an opportunity. White
            // space alone is no content: it hangs as well at the end of the line.
            let others_start = self
                .current_line_runs
                .iter()
                .filter(|(k, _)| Some(**k) != fa.top_level_key)
                .flat_map(|(_, r)| r.iter())
                .filter(|run| {
                    run.text()
                        .is_none_or(|text| !text.chars().all(super::is_collapsible_space))
                })
                .map(InlineFlowRun::inline_start)
                .chain(self.current_line_relpos_atomics.iter().map(|(_, s)| *s))
                .fold(f32::NEG_INFINITY, f32::max);
            let top_run_opportunities = justify_eligible
                .then(|| {
                    fa.top_level_key
                        .and_then(|k| self.current_line_runs.get(&k))
                })
                .flatten()
                .map(|runs| justify_opportunity_counts(runs, others_start));
            let distribute = top_run_opportunities
                .as_ref()
                .is_some_and(|c| c.iter().sum::<usize>() > 0);
            // Line-level start/center/end offset, baked into every run's
            // `inline_start`. A *distributed* justify line resolves to `Justify` →
            // `align_offset` 0 (it fills the box from the start edge; `bake_justify`
            // does the distribution). Any other justify line — suppressed
            // (last/forced/vertical) OR unexpandable (zero opportunities) — is
            // start-aligned per §6.3/§6.4.3 (`text-align-last: auto` → `start`), NOT
            // left-pinned, so an RTL such line lands on the right (start) edge.
            // CSS Text 3 §§6.1, 8.1: overflow on an indented line falls back to start.
            let offset_align = if (indent != 0. && remaining < 0.)
                || (fa.text_align == TextAlign::Justify && !distribute)
            {
                TextAlign::Start.resolve_direction(fa.direction)
            } else {
                fa.text_align.resolve_direction(fa.direction)
            };
            // Indenting narrows the start side. Keep signed overflow on
            // indented lines, but never distribute negative justification.
            let offset = if indent == 0. {
                left + align_offset(offset_align, free)
            } else {
                let start = if fa.direction == Direction::Ltr {
                    indent
                } else {
                    0.
                };
                left + start + align_offset(offset_align, remaining)
            };
            // Cross-flow justify coordination. When distributing, capture the
            // top-level group's (natural `inline_start`, opportunity count) pairs and
            // `extra = free / Σ opportunities`. `cum_at(pos)` is the cumulative
            // expansion of all top-level opportunities *before* `pos` — the same `cum`
            // `bake_justify` accrues for the top-level runs, exposed position-keyed so
            // sub-flow groups + positioned atomics ride the identical justification
            // (they shift right with the surrounding text instead of staying at their
            // natural cursor and being overlapped). `None` (non-distributing line) →
            // `cum_at` is 0 and every group gets only the line-level `offset`.
            let justify_dist = distribute.then(|| {
                let per_run = top_run_opportunities.as_ref().expect("distribute ⇒ Some");
                #[allow(clippy::cast_precision_loss)] // opportunity count is small
                let extra = free / per_run.iter().sum::<usize>() as f32;
                let positions: Vec<(f32, usize)> = fa
                    .top_level_key
                    .and_then(|k| self.current_line_runs.get(&k))
                    .map(|runs| {
                        runs.iter()
                            .map(InlineFlowRun::inline_start)
                            .zip(per_run.iter().copied())
                            .collect()
                    })
                    .unwrap_or_default();
                (extra, positions)
            });
            let cum_at = |pos: f32| -> f32 {
                justify_dist.as_ref().map_or(0.0, |(extra, positions)| {
                    #[allow(clippy::cast_precision_loss)]
                    let seps = positions
                        .iter()
                        .filter(|(start, _)| *start < pos)
                        .map(|(_, n)| *n)
                        .sum::<usize>() as f32;
                    extra * seps
                })
            };
            // Preserve the old float-only adjustment on zero-indent lines.
            if indent == 0. {
                self.commit_static_positions(left, block_start, |_| 0.);
            } else {
                self.commit_static_positions(offset, block_start, cum_at);
            }
            let extra = justify_dist.as_ref().map(|(e, _)| *e);
            // Commit this line's inline-element rects (getClientRects / LayoutBox) in
            // painted coords — the 4th consumer of the same per-line natural→painted
            // transform the runs (`bake_justify`) and relpos placements use (`offset`
            // + `cum_at`), merged to one box fragment per line per element.
            self.commit_aligned_entity_rects(line_height, offset, cum_at);
            for (group_key, mut runs) in self.current_line_runs.drain() {
                if runs.is_empty() {
                    continue;
                }
                let justify_word_spacing =
                    if let (true, Some(e)) = (Some(group_key) == fa.top_level_key, extra) {
                        // Top-level distributing group: line offset + `bake_justify`'s
                        // sequential `cum` (== `cum_at` at each run's position). jws = extra.
                        for r in &mut runs {
                            *r.inline_start_mut() += offset;
                        }
                        bake_justify(&mut runs, e, top_run_opportunities.as_ref().expect("Some"));
                        e
                    } else {
                        // Sub-flow group (or any non-distributing group): line offset +
                        // the cumulative top-level expansion at the run's natural position,
                        // so it rides the justification (no overlap). No internal justify.
                        for r in &mut runs {
                            let shift = offset + cum_at(r.inline_start());
                            *r.inline_start_mut() += shift;
                        }
                        0.0
                    };
                self.flow_lines.entry(group_key).or_default().push((
                    ordinal,
                    InlineFlowLine {
                        inline_end: offset + line_width + if distribute { free } else { 0. },
                        block_start,
                        block_size: line_height,
                        runs,
                        justify_word_spacing,
                    },
                ));
            }
            // Commit the line's positioned-atomic placements (relpos/sticky): line
            // `offset` + the cumulative top-level justify expansion at the atomic's
            // natural position (`cum_at`), so the box rides the same justification as
            // the surrounding text (slice 3p-b-2 + justify). A flat list, not
            // group-keyed: the caller folds with the IFC-root origin and repositions
            // each box; these are NOT flow members (render Layer 6 paints the
            // positioned box, so a flow member would double-paint).
            for (entity, inline_start) in self.current_line_relpos_atomics.drain(..) {
                self.relpos_atomic_placements.push((
                    ordinal,
                    entity,
                    inline_start + offset + cum_at(inline_start),
                    block_start,
                ));
            }
            self.current_block_offset += self.current_line_height;
            self.indent_line = match reason {
                FlushReason::Forced => super::IndentLine::AfterForcedBreak,
                FlushReason::SoftWrap | FlushReason::LastLine => super::IndentLine::Continuation,
            };
        } else {
            // Suppressed line (collapsible whitespace only): discard its rects so no
            // phantom getClientRects geometry is produced (CSS 2 §9.2.2.1). Likewise
            // discard the tentative flow runs + relpos-atomic placements (no box on a
            // no-box line, so nothing to reposition).
            self.current_line_entity_rects.clear();
            self.current_line_runs.clear();
            self.current_line_relpos_atomics.clear();
            self.commit_static_positions(left, block_start, |_| 0.);
        }
        #[cfg(test)]
        self.check_line(prior);
        self.room = None;
        self.current_inline = 0.0;
        self.current_line_height = 0.0;
        self.pending_space_height = 0.;
        self.current_line_last_hang = 0.0;
        self.any_rendered_content = false;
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
    /// the 4th consumer of that one transform — runs (via [`bake_justify`]), sub-flow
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
    fn commit_aligned_entity_rects(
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
        let mut merged: Vec<(Entity, f32, f32, f32)> = Vec::new();
        for (entity, rect) in self.current_line_entity_rects.drain(..) {
            if let Some(m) = merged.iter_mut().find(|(e, ..)| *e == entity) {
                m.1 = m.1.min(rect.inline_start);
                m.2 = m.2.max(rect.inline_end);
            } else {
                merged.push((entity, rect.inline_start, rect.inline_end, rect.block_start));
            }
        }
        for (entity, min_start, max_end, block_start) in merged {
            let painted = InlineLineRect {
                ordinal: self.line_boxes.len() - 1,
                inline_start: min_start + offset + cum_at(min_start),
                inline_end: max_end + offset + cum_at(max_end),
                block_start,
                block_size: line_height,
            };
            self.entity_bounds
                .entry(entity)
                .or_default()
                .line_rects
                .push(painted);
        }
    }

    #[cfg(test)]
    fn asked_for(&self, needed: f32) {
        use super::measure::ASKED;
        ASKED.set(
            ASKED
                .get()
                .max(self.indent() + self.current_inline + needed),
        );
    }

    pub fn reserve_lookahead(&mut self, pieces: &[PackItem]) {
        self.lookahead_bytes = pieces
            .iter()
            .map(|p| match p {
                PackItem::Text { text, .. } => text.len(),
                _ => 0,
            })
            .sum::<usize>()
            .saturating_mul(8);
    }

    // A per-PackItem dispatch (Text / Atomic / Placeholder) with baseline capture +
    // the static-vs-positioned atomic routing inline — naturally long, like the
    // sibling `layout_inline_context_fragmented` / `layout_atomic_items`.
    #[allow(clippy::too_many_lines)]
    pub fn pack(
        &mut self,
        pieces: &[PackItem],
        items: &[InlineItem],
        dom: &EcsDom,
        font_db: &FontDatabase,
        space: Space<'_>,
        is_vertical: bool,
    ) -> usize {
        self.placed_line = self.line_boxes.len();
        // An item that cannot start a line starts on this one, whatever its size. Its later
        // pieces follow a break inside it, so nothing is on the line before them.
        let index = pieces[0].source().0;
        let joined = self.joined.get(index).copied().flatten();
        let tail = joined.and_then(|j| j.width);
        let tail_height = joined.map_or(0., |j| j.height);
        let can_wrap = items[index].can_start_line();
        #[cfg(test)]
        self.count_step();
        match &pieces[0] {
            PackItem::Text {
                item_index,
                text: first,
                ..
            } => {
                let InlineItem::Text(run) = &items[*item_index] else {
                    return 1;
                };
                let fam = run.family_refs();
                let params = run.measure_params(&fam);
                let seg_line_advance = if is_vertical {
                    run.font_size
                } else {
                    run.line_height
                };
                let axis = self.flow_align.axis;
                let measure = |s: &str| {
                    measure_segment_widths(font_db, &params, trim_mandatory_break(s), axis)
                };
                let single = pieces.get(1).is_none_or(|p| p.source().0 != index);
                let first_widths = measure(first);
                let space_only = single && super::collapses_away(first, run.white_space);
                let after_space = !space_only && !break_only(first, run.white_space);
                let first_height = if space_only { 0. } else { seg_line_advance };
                let height = if single {
                    first_height.max(tail_height)
                } else {
                    first_height
                };
                let first_needed = if single {
                    tail.map_or(first_widths.1, |w| first_widths.0 + w)
                } else {
                    first_widths.1
                };
                let line = loop {
                    let candidate = if after_space {
                        height.max(self.pending_space_height)
                    } else {
                        height
                    };
                    let mut room = self.room_for(space, candidate);
                    self.descend(space, &mut room, first_needed);
                    let available = room.available - self.current_inline;
                    // A multi-piece run only joins its successor at the last cut.
                    // Check that cut against the taller band, without refitting.
                    let mut end_room = room;
                    let mut budget = self.lookahead_bytes;
                    let line = fit::fit(
                        pieces,
                        index,
                        available,
                        tail,
                        &mut budget,
                        first_widths,
                        || {
                            if tail_height > room.height {
                                end_room = self.room_for(space, tail_height);
                            }
                            end_room.available - self.current_inline
                        },
                        measure,
                    );
                    self.lookahead_bytes = budget;
                    // UAX #14 LB6 and LB7, CSS Text 3 §4.1.2.
                    let removed = super::collapses_away(&line.text, run.white_space);
                    // A leading space may fit alone before the word wraps.
                    // Its rejected word must not narrow the preceding line.
                    if removed && line.wrap {
                        break line;
                    }
                    let hangs = removed
                        || line.trimmed <= 0.
                            && trim_mandatory_break(&line.text).len() < line.text.len();
                    if self.on_line
                        && can_wrap
                        && !hangs
                        && self.current_inline + line.needed > room.available
                    {
                        self.flush_line(FlushReason::SoftWrap);
                        self.on_line = false;
                        #[cfg(test)]
                        self.count_step();
                        if super::allows_soft_wraps(run.white_space) {
                            continue;
                        }
                        room = self.room_for(space, height);
                        self.descend(space, &mut room, line.needed);
                        end_room = room;
                    }
                    #[cfg(test)]
                    if !hangs {
                        self.asked_for(line.needed);
                    }
                    self.accept(room);
                    if !line.wrap && end_room.height > room.height {
                        self.accept(end_room);
                    }
                    break line;
                };
                let text = line.text.as_str();
                // Keep the break for line generation, but exclude it from measurement and paint.
                let shown = trim_mandatory_break(text);

                // Whether this segment gives the line its height (generates a box).
                // For preserved white-space (`pre`/`pre-wrap`) every non-empty segment
                // is rendered content and occupies a line — including a lone preserved
                // segment break at the end. For collapsible white-space a segment of only
                // collapsible white space hangs / collapses away and generates no box
                // (CSS 2 §9.2.2.1); rendered content is "has a non-collapsible character
                // after trimming ASCII space/tab", independent of measured advance — a
                // zero-advance glyph (U+200B) or a no-break space (U+00A0) is content.
                let contributes_content = !super::collapses_away(text, run.white_space);

                // Capture first baseline from the first text segment that actually
                // generates a line box (CSS 2.1 §10.8.1: baseline = line_y +
                // half_leading + ascent). Gating on `contributes_content` skips
                // suppressed collapsible-whitespace segments, so the baseline reflects
                // the first rendered line rather than whitespace that generates no box.
                if contributes_content && self.first_baseline.is_none() && !is_vertical {
                    self.first_baseline = baseline_in_line(font_db, &params, run.line_height)
                        .map(|baseline| self.current_block_offset + baseline);
                }

                let advance = if !contributes_content {
                    self.pending_space_height = self.pending_space_height.max(seg_line_advance);
                    0.
                } else if break_only(text, run.white_space) {
                    seg_line_advance
                } else {
                    seg_line_advance.max(std::mem::take(&mut self.pending_space_height))
                };
                self.place_item(
                    line.full,
                    // CSS Text 3 §4.1.2: trailing spaces in pre do not hang.
                    if run.white_space == elidex_plugin::WhiteSpace::Pre {
                        line.full
                    } else {
                        line.trimmed
                    },
                    advance,
                    run.entity,
                    run.box_element,
                    contributes_content,
                    FlowMember::Text(shown),
                    run.group_key.filter(|_| !shown.is_empty()),
                );

                // A final preserved break has no following piece to set the
                // mandatory flag. It still precedes a later run across a float.
                if line.forced || shown.len() < text.len() {
                    self.force_break();
                } else if line.wrap {
                    self.flush_line(FlushReason::SoftWrap);
                    self.on_line = false;
                }
                return line.count;
            }
            PackItem::Atomic { item_index } => {
                let InlineItem::Atomic {
                    entity,
                    inline_size,
                    block_size,
                    group_key,
                    positioned,
                    ..
                } = &items[*item_index]
                else {
                    return 1;
                };

                let needed = inline_size + tail.unwrap_or_default();
                let height = block_size.max(tail_height);
                let mut room = self.room_for(space, height.max(self.pending_space_height));
                if self.on_line && can_wrap && self.current_inline + needed > room.available {
                    self.flush_line(FlushReason::SoftWrap);
                    self.on_line = false;
                    #[cfg(test)]
                    self.count_step();
                    room = self.room_for(space, height);
                }
                self.descend(space, &mut room, needed);
                #[cfg(test)]
                self.asked_for(needed);
                self.accept(room);
                // Capture baseline from atomic box if no text baseline yet.
                // CSS 2.1 §10.8.1: atomic inline boxes use their own first_baseline,
                // or fall back to the margin-box bottom edge.
                if self.first_baseline.is_none() && !is_vertical {
                    if let Some(child_lb) = dom.output::<LayoutBox>(*entity) {
                        // Fallback: content-bottom + padding.bottom + border.bottom + margin.bottom
                        // (the remaining distance from content top to margin-box bottom).
                        let bl = child_lb.first_baseline.unwrap_or(
                            child_lb.content.size.height
                                + child_lb.padding.bottom
                                + child_lb.border.bottom
                                + child_lb.margin.bottom,
                        );
                        self.first_baseline = Some(
                            self.current_block_offset
                                + child_lb.margin.top
                                + child_lb.border.top
                                + child_lb.padding.top
                                + bl,
                        );
                    }
                }

                // Atomic boxes don't break internally; treat as a single unit. An
                // atomic inline box is always rendered content.
                // - a *static* atomic → `place_item` records an `AtomicBox` member in
                //   this atomic's group bucket; render paints it by `walk()`-ing the
                //   entity at the `LayoutBox` layout repositions to the member's
                //   `inline_start` (slice 3p-a). A `None` group key records nothing.
                // - a *positioned* (relpos/sticky) atomic → `FlowMember::PositionedAtomic`
                //   records its on-line position in the flat reposition bucket (NOT a
                //   flow member; render Layer 6 paints it, so a member would
                //   double-paint), and layout repositions its box preserving the
                //   applied relative offset (slice 3p-b-2).
                let advance = block_size.max(std::mem::take(&mut self.pending_space_height));
                self.place_item(
                    *inline_size,
                    *inline_size,
                    advance,
                    *entity,
                    *entity,
                    true,
                    if *positioned {
                        FlowMember::PositionedAtomic
                    } else {
                        FlowMember::Atomic
                    },
                    *group_key,
                );
            }
            PackItem::EmptyBox { item_index } => {
                // It takes no width yet, and gives no break opportunity: neither the cursor
                // nor `on_line` changes, so content after it stays on this line.
                let InlineItem::Text(run) = &items[*item_index] else {
                    return 1;
                };
                let block_size = run.empty_box.unwrap_or(0.0);
                if self.empty_box.is_none_or(|(most, _)| block_size > most) {
                    let families = run.family_refs();
                    let params = run.measure_params(&families);
                    let baseline = (!is_vertical)
                        .then(|| baseline_in_line(font_db, &params, block_size))
                        .flatten();
                    self.empty_box = Some((block_size, baseline));
                }
            }
            PackItem::Placeholder { entity, .. } => {
                // CSS 2.1 §10.3.7 / §10.6.4: record static position at current inline/block position.
                // Zero-width, zero-height — does not advance cursor_x.
                if space.frame.is_some() || self.indent() != 0. {
                    self.pending_positions.push(*entity);
                }
                self.static_positions.insert(
                    *entity,
                    (
                        self.line_boxes.len(),
                        Point::new(self.current_inline, self.current_block_offset),
                    ),
                );
            }
        }
        1
    }

    #[allow(clippy::too_many_arguments)]
    fn place_item(
        &mut self,
        full_width: f32,
        trimmed_width: f32,
        block_advance: f32,
        entity: Entity,
        box_element: Entity,
        contributes_content: bool,
        member: FlowMember<'_>,
        group_key: Option<Entity>,
    ) {
        self.placed_line = self.line_boxes.len();
        let seg_inline_start = self.current_inline;
        self.current_inline += full_width;
        self.current_line_height = self.current_line_height.max(block_advance);
        self.on_line = true;
        self.any_rendered_content |= contributes_content;
        // Trailing collapsible-whitespace hang of this (now last-placed) segment,
        // used by flush_line for the trimmed line width (text-align). White space alone
        // adds to the hang that is already at the end of the line.
        if contributes_content {
            self.current_line_last_hang = 0.0;
        }
        self.current_line_last_hang += (full_width - trimmed_width).max(0.0);

        if box_element != self.parent_entity {
            // Collect tentatively for the current line; flush_line commits these into
            // entity_bounds only if the line has rendered content (else discards them).
            self.current_line_entity_rects.push((
                box_element,
                InlineLineRect {
                    ordinal: self.line_boxes.len(),
                    inline_start: seg_inline_start.min(self.current_inline),
                    inline_end: seg_inline_start.max(self.current_inline),
                    block_start: self.current_block_offset,
                    block_size: self.current_line_height,
                },
            ));
        }

        // Record this placed item (recorded unconditionally and optimistically —
        // where a recorded run goes is the caller's `persist_flow` routing: persisted,
        // carried per column, or — for a probe only — discarded):
        // - PositionedAtomic (relpos/sticky): its on-line position goes into the flat
        //   `current_line_relpos_atomics` reposition bucket — NOT a group flow member
        //   (render Layer 6 paints it; a member would double-paint), so it ignores
        //   `group_key`. Layout repositions its box preserving the offset (3p-b-2).
        // - Text / static Atomic: into the render-run-group bucket, but only with a
        //   group key (a positioned subtree with a direct block child has `None`,
        //   records nothing → render legacy). Preserve the
        //   exact span measured by fit, including boundaries between text
        //   nodes sharing an entity: joining them here could change kerning.
        match member {
            FlowMember::PositionedAtomic => {
                self.current_line_relpos_atomics
                    .push((entity, seg_inline_start));
            }
            FlowMember::Text(text) => {
                if let Some(gk) = group_key {
                    self.current_line_runs
                        .entry(gk)
                        .or_default()
                        .push(InlineFlowRun::Text {
                            entity,
                            text: text.to_owned(),
                            inline_start: seg_inline_start,
                        });
                }
            }
            FlowMember::Atomic => {
                if let Some(gk) = group_key {
                    self.current_line_runs
                        .entry(gk)
                        .or_default()
                        .push(InlineFlowRun::AtomicBox {
                            entity,
                            inline_start: seg_inline_start,
                        });
                }
            }
        }
    }

    fn force_break(&mut self) {
        // A forced break (a preserved segment break under `white-space: pre*`, or a
        // `<br>`) always produces a real line, even when blank — e.g. a blank line in
        // `<pre>` has height. With normal/nowrap collapsing, segment breaks are
        // transformed to spaces upstream, so this path is reached only for genuine
        // forced breaks; mark the line as rendered content so it keeps its height.
        self.any_rendered_content = true;
        self.flush_line(FlushReason::Forced);
        self.on_line = false;
    }

    pub fn finish(&mut self, space: Space<'_>) {
        // A decorated empty box determines the height only if no other
        // content generated this line (CSS 2 §9.4.2).
        if let Some((height, _)) = self.empty_box.filter(|_| !self.any_rendered_content) {
            let room = self.room_for(space, height);
            self.accept(room);
        }
        if self.on_line || self.empty_box.is_some() {
            self.flush_line(FlushReason::LastLine);
        }
    }
}
