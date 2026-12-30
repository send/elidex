//! Pack-item construction: [`PackItem`], [`FlowMember`], and [`build_pack_items`].
//!
//! Splits each `InlineItem` into the break-opportunity-delimited pieces the
//! [`LinePacker`](super::LinePacker) greedily packs. Split out of `pack.rs` to keep
//! the line packer under the repo's ~1000-line convention; all items are
//! pack-internal.

use elidex_ecs::Entity;
use elidex_text::{trim_mandatory_break, BreakOpportunity, FontDatabase, ShapeAxis};

use super::{measure_segment_widths, InlineItem};

// ---------------------------------------------------------------------------
// Break segment — a piece of a StyledRun between break opportunities
// ---------------------------------------------------------------------------

/// A piece of inline content for line packing — either a text segment or an atomic box.
pub(in crate::inline) enum PackItem {
    /// Text segment between break opportunities.
    Text {
        /// Index into the items array for style lookup.
        item_index: usize,
        /// The text of this segment.
        text: String,
        start: crate::source_progress::SourcePosition,
        /// Break opportunity at the end of this segment, if any.
        break_after: Option<BreakOpportunity>,
    },
    /// An atomic inline box (no break inside).
    Atomic {
        /// Index into the items array.
        item_index: usize,
    },
    /// An inline box with no content that makes a line (`StyledRun::empty_box`).
    EmptyBox {
        /// Index into the items array.
        item_index: usize,
    },
    /// Absolutely positioned placeholder — records static position, zero-width.
    Placeholder { entity: Entity, item_index: usize },
}

impl PackItem {
    pub(in crate::inline) fn after_consumed(
        &self,
        line: crate::inline::IndentLine,
        item: &InlineItem,
    ) -> crate::inline::IndentLine {
        if let (Self::Text { text, .. }, InlineItem::Text(run)) = (self, item) {
            if super::super::collapses_away(text, run.white_space) {
                return line;
            }
            return crate::inline::IndentLine::after_text(text);
        }
        line.after_item(item)
    }

    pub(in crate::inline) fn source(&self) -> (usize, crate::source_progress::SourcePosition) {
        match self {
            Self::Text {
                item_index, start, ..
            } => (*item_index, *start),
            Self::Atomic { item_index }
            | Self::EmptyBox { item_index }
            | Self::Placeholder { item_index, .. } => (
                *item_index,
                crate::source_progress::SourcePosition::default(),
            ),
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::inline) struct Joined {
    pub width: Option<f32>,
    pub height: f32,
}

/// For each item, the width that must fit after it because no line can start there: up to the
/// next place where one can, without the white space that the end of the line removes (CSS
/// Text 3 §4.1.2). `None` if a line can end after the item.
pub(in crate::inline) fn joined_widths(
    pieces: &[PackItem],
    items: &[InlineItem],
    font_db: &FontDatabase,
    axis: ShapeAxis,
    vertical: bool,
) -> Vec<Option<Joined>> {
    let mut joined = vec![None; items.len()];
    let mut next: Option<Joined> = None;
    for chunk in pieces.chunk_by(|a, b| a.source().0 == b.source().0).rev() {
        let index = chunk[0].source().0;
        let forced = Some(BreakOpportunity::Mandatory);
        joined[index] = match &chunk[chunk.len() - 1] {
            PackItem::EmptyBox { .. } | PackItem::Placeholder { .. } => continue,
            PackItem::Text { break_after, .. } if *break_after == forced => None,
            _ => next,
        };
        next = None;
        // Nothing is before the first item, so its width is not asked for.
        if index == pieces[0].source().0 {
            continue;
        }
        // LB6: a preserved break alone stays with its predecessor, even
        // when the wrapping mode would otherwise allow a new line here.
        let break_only = matches!((&items[index], &chunk[0]),
            (InlineItem::Text(run), PackItem::Text { text, .. })
                if super::break_only(text, run.white_space));
        if items[index].can_start_line() && !break_only {
            continue;
        }
        let ((full, trimmed), height) = match (&items[index], &chunk[0]) {
            (InlineItem::Text(run), PackItem::Text { text, .. }) => {
                let families = run.family_refs();
                let params = run.measure_params(&families);
                (
                    measure_segment_widths(font_db, &params, trim_mandatory_break(text), axis),
                    if super::super::collapses_away(text, run.white_space)
                        && joined[index].and_then(|j| j.width).is_none()
                    {
                        0.
                    } else if vertical {
                        run.font_size
                    } else {
                        run.line_height
                    },
                )
            }
            (
                InlineItem::Atomic {
                    inline_size,
                    block_size,
                    ..
                },
                _,
            ) => ((*inline_size, *inline_size), *block_size),
            _ => continue,
        };
        // Only the first piece joins. White space alone at the end adds nothing.
        let rest = joined[index].filter(|_| chunk.len() == 1);
        let last = (trimmed != 0.0).then_some(trimmed);
        next = Some(Joined {
            width: rest.and_then(|r| r.width).map(|w| full + w).or(last),
            height: height.max(rest.map_or(0., |r| r.height)),
        });
    }
    joined
}

/// What `place_item` records for a placed item (recorded unconditionally; where a
/// recorded run goes is the caller's `persist_flow` routing — persisted, carried
/// per column, or, for a probe only, discarded). A text segment coalesces into a
/// contiguous same-entity
/// [`InlineFlowRun::Text`]; a *static* atomic inline-level box becomes its own
/// [`InlineFlowRun::AtomicBox`] flow member (render `walk()`s it at its
/// repositioned `LayoutBox`); a *positioned* (relative/sticky) atomic is recorded
/// in the separate `relpos_atomic_placements` reposition bucket — NOT a flow
/// member, because render paints it in Layer 6 and a flow member would double-paint
/// (`emit_inline_flow` walks every member in Layer 5 too; slice 3p-b-2).
///
/// [`InlineFlowRun::Text`]: elidex_ecs::InlineFlowRun
/// [`InlineFlowRun::AtomicBox`]: elidex_ecs::InlineFlowRun
#[derive(Clone, Copy)]
pub(super) enum FlowMember<'a> {
    /// A text segment that contributes its `&str` to a text run.
    Text(&'a str),
    /// A static atomic inline-level box (no text; carries its own box geometry).
    Atomic,
    /// A `position:relative`/`sticky` atomic inline-level box: in-flow (advances the
    /// cursor) but painted in render Layer 6 from its own `LayoutBox`. Recorded in
    /// the reposition bucket, not a flow member (avoids double-paint, slice 3p-b-2).
    PositionedAtomic,
}

/// Build pack items from inline items.
///
/// Text runs are split at break opportunities. Atomic boxes become single pack items.
///
/// A segment break at the end of a run is a forced line break like any other (CSS Text 3
/// §5.5) when something follows it. The last one of the content opens no line.
pub(in crate::inline) fn build_pack_items(items: &[InlineItem]) -> Vec<PackItem> {
    use elidex_text::{find_break_opportunities, UnicodeSegmentation};
    let mut pack_items: Vec<PackItem> = Vec::new();
    // The last item ends in a segment break, and nothing has followed it yet.
    let mut pending_break = false;
    for (idx, item) in items.iter().enumerate() {
        if matches!(item, InlineItem::Text(run) if run.text.is_empty() && run.empty_box.is_none()) {
            continue;
        }
        if std::mem::take(&mut pending_break) {
            if let Some(PackItem::Text { break_after, .. }) = pack_items.last_mut() {
                *break_after = Some(BreakOpportunity::Mandatory);
            }
        }
        match item {
            InlineItem::Text(run) if run.text.is_empty() => {
                pack_items.push(PackItem::EmptyBox { item_index: idx });
            }
            InlineItem::Text(run) => {
                debug_assert!(run.empty_box.is_none(), "an empty box is a run of its own");
                let breaks = find_break_opportunities(&run.text);
                let mut prev_pos = 0;
                let mut scalar_index = 0;
                let mut start_of = |piece: &str| {
                    run.source_positions
                        .as_ref()
                        .map_or_else(Default::default, |positions| {
                            // Break pieces partition the mapped run on UTF-8 boundaries.
                            // cargo test -p elidex-layout-block fragment_cursor
                            let start = positions[scalar_index];
                            scalar_index += piece.chars().count();
                            start
                        })
                };
                let mut clusters = run
                    .text
                    .grapheme_indices(true)
                    .map(|(offset, _)| offset)
                    .peekable();
                for &(bp, kind) in &breaks {
                    if kind != BreakOpportunity::Mandatory
                        && !crate::inline::allows_soft_wraps(run.white_space)
                    {
                        continue;
                    }
                    while clusters.peek().is_some_and(|&offset| offset < bp) {
                        clusters.next();
                    }
                    if bp != run.text.len() && clusters.peek() != Some(&bp) {
                        continue;
                    }
                    if bp > prev_pos {
                        pack_items.push(PackItem::Text {
                            item_index: idx,
                            text: run.text[prev_pos..bp].to_string(),
                            start: start_of(&run.text[prev_pos..bp]),
                            break_after: Some(kind),
                        });
                    }
                    prev_pos = bp;
                }
                if prev_pos < run.text.len() {
                    pack_items.push(PackItem::Text {
                        item_index: idx,
                        text: run.text[prev_pos..].to_string(),
                        start: start_of(&run.text[prev_pos..]),
                        break_after: None,
                    });
                }
                pending_break = trim_mandatory_break(&run.text).len() < run.text.len();
            }
            InlineItem::Atomic { .. } => {
                pack_items.push(PackItem::Atomic { item_index: idx });
            }
            InlineItem::Placeholder(entity) => {
                pack_items.push(PackItem::Placeholder {
                    entity: *entity,
                    item_index: idx,
                });
            }
        }
    }
    pack_items
}
