//! Inline content measurement (min/max content, segment widths).

use elidex_ecs::Entity;
use elidex_plugin::WhiteSpace;
use elidex_text::{
    measure_on_axis, trim_mandatory_break, BreakOpportunity, FontDatabase, ShapeAxis,
    TextMeasureParams,
};

use super::{indent::Indents, is_collapsible_space, IndentLine, InlineItem};
use crate::IntrinsicSizes;

/// A min-content piece or a max-content forced line. Accumulate signed
/// contributions before applying the indent and flooring the result at zero.
/// An empty piece does not consume the first line (CSS Text 3 §8.1).
struct MeasureLine {
    kind: IndentLine,
    full: f32,
    trimmed: f32,
    occupied: bool,
    widest: f32,
}

impl MeasureLine {
    fn new(kind: IndentLine) -> Self {
        Self {
            kind,
            full: 0.,
            trimmed: 0.,
            occupied: false,
            widest: 0.,
        }
    }

    /// `trimmed` is the width without the white space that the end of a line removes, `None`
    /// if nothing is left: the line then still ends at what is before.
    fn add(&mut self, width: f32, trimmed: Option<f32>, occupied: bool) {
        if let Some(trimmed) = trimmed {
            self.trimmed = self.full + trimmed;
        }
        self.full += width;
        self.occupied |= occupied;
    }

    fn finish(&mut self, indents: Option<Indents>, forced: bool) {
        let indent = indents
            .filter(|_| self.occupied)
            .map_or(0., |values| values.for_line(self.kind));
        self.widest = self.widest.max(self.trimmed + indent);
        if forced {
            self.kind = IndentLine::AfterForcedBreak;
        } else if self.occupied {
            self.kind = IndentLine::Continuation;
        }
        self.full = 0.;
        self.trimmed = 0.;
        self.occupied = false;
    }
}

/// Min-content and max-content inline sizes of the items of one inline run (CSS Sizing 3
/// §5.1), on the inline axis `axis` of the run's formatting context.
///
/// `items` is the list [`super::collect_inline_items`] returned, the list layout packs.
/// `atomic` gives the outer contribution of an atomic inline on this context's inline axis.
///
/// The items are cut into forced lines at each forced break. Max-content is the largest
/// forced line, a line being the sum of its text and atomics, negative ones included, taken
/// only where the line ends (a forced break or the end of content). Min-content is the largest
/// piece, a piece being a stretch in which layout starts no line: a piece of text
/// ([`super::StyledRun::pieces`]) or an atomic, and what joins it because it cannot start a
/// line ([`InlineItem::can_start_line`]). An atomic adds its max-content contribution to a
/// line and its min-content contribution to its piece; a placeholder adds nothing. The
/// result's max is floored by its min, and both by zero, at the end and not per item, so a
/// negative margin takes from its line as it does in layout.
///
/// A run ends a line. Only the collected line-making items decide whether
/// that line exists (CSS 2 §9.4.2), including a decorated empty inline.
/// Forced breaks close lines within a run. A soft break closes only a piece.
/// [`Wanted::Max`] does not measure the pieces of text unless wrapping can increase indentation.
pub(crate) fn inline_content_sizes(
    items: &[InlineItem],
    font_db: &FontDatabase,
    axis: ShapeAxis,
    wanted: Wanted,
    indent: &elidex_plugin::TextIndent,
    start: &mut IndentLine,
    atomic: &mut dyn FnMut(Entity) -> IntrinsicSizes,
) -> IntrinsicSizes {
    #[cfg(test)]
    MEASURE_CALLS.set(MEASURE_CALLS.get() + 1);
    // CSS Text 3 §8.1: percentage indentation contributes zero to intrinsic
    // sizes, including the percentage term of a mixed length.
    let values = Indents::resolve(indent, 0.);
    let first = values.for_line(IndentLine::First);
    let continuation = values.for_line(IndentLine::Continuation);
    let indents = (first != 0. || continuation != 0.).then_some(values);
    // CSS Sizing 3 §2.1: even a max-only request needs the min-content
    // floor when a soft wrap can increase the indent.
    let want_min = wanted == Wanted::Both || continuation > first;
    let mut piece = MeasureLine::new(*start);
    let mut line = MeasureLine::new(*start);
    // A decorated empty box alone counts in both measures, but never
    // consumes the first piece before a word on the same forced line.
    let mut empty_box = false;
    let finish_line = |line: &mut MeasureLine, piece: &mut MeasureLine, empty: bool, forced| {
        piece.occupied |= empty && !line.occupied;
        line.occupied |= empty;
        line.finish(indents, forced);
        piece.finish(indents, forced);
    };
    for item in items {
        if item.can_start_line() {
            piece.finish(indents, false);
        }
        match item {
            InlineItem::Text(run) => {
                let families = run.family_refs();
                let params = run.measure_params(&families);
                let occupies =
                    |text: &str| indents.is_some() && !super::collapses_away(text, run.white_space);
                let mut line_start = 0;
                for (range, break_after) in run.pieces() {
                    let text = &run.text[range.clone()];
                    let soft = break_after == Some(BreakOpportunity::Allowed);
                    let shown = if soft {
                        text
                    } else {
                        trim_mandatory_break(text)
                    };
                    if want_min {
                        #[cfg(test)]
                        WORD_MEASURES.set(WORD_MEASURES.get() + 1);
                        let (full, trimmed) = measure_segment_widths(font_db, &params, shown, axis);
                        // The spaces of `pre` stay at the end of a line (CSS Text 3 §4.1.2).
                        let kept = match run.white_space {
                            WhiteSpace::Pre if !shown.is_empty() => Some(full),
                            _ if shown.chars().all(is_collapsible_space) => None,
                            _ => Some(trimmed),
                        };
                        piece.add(full, kept, occupies(shown));
                    }
                    if soft {
                        piece.finish(indents, false);
                        continue;
                    }
                    // A forced line, or the end of the run. Max-content is the measure of the
                    // whole text: only forced breaks are taken (CSS Sizing 3 §2.1).
                    let whole = &run.text[line_start..range.start + shown.len()];
                    let full =
                        measure_on_axis(font_db, &params, whole, axis).map_or(0., |m| m.width);
                    line.add(full, Some(full), occupies(whole));
                    line_start = range.end;
                    // Only now is the sum of the line final.
                    if shown.len() < text.len() {
                        finish_line(&mut line, &mut piece, std::mem::take(&mut empty_box), true);
                    }
                }
                empty_box |= run.empty_box.is_some();
            }
            InlineItem::Atomic { entity, .. } => {
                let sizes = atomic(*entity);
                if want_min {
                    piece.add(sizes.min_content, Some(sizes.min_content), true);
                }
                line.add(sizes.max_content, Some(sizes.max_content), true);
            }
            InlineItem::Placeholder(_) => {}
        }
    }
    // The end of content ends the last forced line.
    finish_line(&mut line, &mut piece, empty_box, false);
    *start = line.kind;
    IntrinsicSizes {
        min_content: piece.widest,
        max_content: line.widest.max(piece.widest),
    }
}

/// Which content sizes a caller of [`inline_content_sizes`] reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Wanted {
    /// Min-content and max-content.
    Both,
    /// Max-content only.
    Max,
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
    /// Calls of [`inline_content_sizes`] (plan §7.7 case 17).
    pub(crate) static MEASURE_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Pieces of text [`inline_content_sizes`] measures for min-content.
    pub(crate) static WORD_MEASURES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
