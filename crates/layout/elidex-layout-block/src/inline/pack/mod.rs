//! Line packing: the [`LinePacker`] state machine and its [`FlowAlign`] context.
//!
//! Supporting concerns live in submodules to keep this file under the repo's
//! ~1000-line convention:
//! - pack-item construction (`PackItem`/`FlowMember`/`build_pack_items`) → [`items`]
//! - inline-element box assignment (`EntityBounds`/`InlineLineRect`/
//!   `assign_inline_layout_boxes`) → [`boxes`]
//! - fragmentation slice + rebase (`truncate_fragment`) → [`fragment`]
//! - the commit of a line (`flush_line`, `force_break`) → [`flush`]
//! - the `text-align`/`text-align: justify` math (`FlushReason`, alignment resolution,
//!   justification opportunity counting + baking) → [`justify`]

use std::collections::HashMap;

use elidex_ecs::{EcsDom, Entity, InlineBoxStarts, InlineFlowLine, InlineFlowRun};
use elidex_plugin::{Direction, LayoutBox, Point, TextAlign};
use elidex_text::{
    measure_text, trim_mandatory_break, BreakOpportunity, FontDatabase, TextMetrics,
};

use super::measure::measure_segment_widths;
use super::InlineItem;

pub(super) mod beside;
use beside::{Room, Space};
mod boxes;
mod fit;
mod flush;
mod fragment;
mod items;
mod justify;

pub(super) use boxes::assign_inline_layout_boxes;
use boxes::{EntityBounds, InlineLineRect};
pub(super) use items::{build_pack_items, joined_widths};
use items::{FlowMember, PackItem};
use justify::FlushReason;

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
    /// The top-level run-group key (`run_key` of the IFC parent's children).
    /// `text-align: justify` *distributes* free space within the **top-level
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

#[derive(Default)]
struct LineMembers {
    runs: Vec<InlineFlowRun>,
    boxes: InlineBoxStarts,
}

#[derive(Clone, Copy)]
struct MemberPosition {
    group: Entity,
    geometry_only: bool,
    before_run: usize,
}

/// Line packer state — extracted to keep the main function under the line limit.
pub(super) struct LinePacker {
    pub(super) column: bool,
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
    /// By item, the first measurement of its text, for the metrics of its font.
    pub metrics: Vec<Option<TextMetrics>>,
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
    current_line_entity_rects: Vec<(Entity, InlineLineRect, Option<MemberPosition>)>,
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
    current_line_runs: HashMap<Entity, LineMembers>,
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
fn baseline_in_line(metrics: Option<TextMetrics>, line_height: f32) -> Option<f32> {
    let metrics = metrics?;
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
            metrics: Vec::new(),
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
            column: false,
            flow_lines: HashMap::new(),
            current_line_relpos_atomics: Vec::new(),
            relpos_atomic_placements: Vec::new(),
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
                let (first_widths, font) = measure(first);
                let font = self.metrics[index].or(font);
                self.metrics[index] = font;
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
                        |s| measure(s).0,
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
                    self.first_baseline = baseline_in_line(font, run.line_height)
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
                    FlowMember::Text(shown, font.map_or(0., |font| font.ascent)),
                    run.group_key,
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
                        .then(|| baseline_in_line(measure_text(font_db, &params, ""), block_size))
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
        let position = match member {
            FlowMember::PositionedAtomic => {
                self.current_line_relpos_atomics
                    .push((entity, seg_inline_start));
                None
            }
            FlowMember::Text(text, baseline) => group_key
                .filter(|_| self.column || !text.is_empty() || full_width > 0.)
                .map(|group| {
                    let runs = &mut self.current_line_runs.entry(group).or_default().runs;
                    let before_run = runs.len();
                    if !text.is_empty() {
                        runs.push(InlineFlowRun::Text {
                            entity,
                            text: text.to_owned(),
                            inline_start: seg_inline_start,
                            baseline,
                        });
                    }
                    MemberPosition {
                        group,
                        before_run,
                        geometry_only: text.is_empty() && full_width <= 0.,
                    }
                }),
            FlowMember::Atomic => {
                if let Some(gk) = group_key {
                    self.current_line_runs.entry(gk).or_default().runs.push(
                        InlineFlowRun::AtomicBox {
                            entity,
                            inline_start: seg_inline_start,
                        },
                    );
                }
                None
            }
        };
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
                position,
            ));
        }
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
