//! Inline content measurement (min/max content, segment widths).

use elidex_ecs::Entity;
use elidex_plugin::WhiteSpace;
use elidex_text::{
    measure_on_axis, trim_mandatory_break, BreakOpportunity, FontDatabase, ShapeAxis,
    TextMeasureParams, TextMetrics,
};

use super::{indent::Indents, IndentLine, InlineItem};
use crate::intrinsic::ContentSizes;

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

    /// `trimmed` is the width of what counts at the end of a line, `None` if nothing does: the
    /// line then still ends at what is before.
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
/// line and its min-content contribution to its piece; a placeholder adds nothing. Both are
/// floored by zero at the end and not per item, so a negative margin takes from its line as it
/// does in layout. The max returned is the larger of the widest forced line and the min, which
/// can be larger where only the lines after a soft break have the indent (CSS Text 3 §8.1).
///
/// A run ends a line. Only the collected line-making items decide whether
/// that line exists (CSS 2 §9.4.2), including a decorated empty inline.
/// Forced breaks close lines within a run. A soft break closes only a piece.
///
/// `wanted` is what [`wanted_of_run`] gives. [`Wanted::Max`] measures no pieces of text.
pub(crate) fn inline_content_sizes(
    items: &[InlineItem],
    font_db: &FontDatabase,
    axis: ShapeAxis,
    wanted: Wanted,
    indent: &elidex_plugin::TextIndent,
    start: &mut IndentLine,
    atomic: &mut dyn FnMut(Entity) -> ContentSizes,
) -> ContentSizes {
    #[cfg(test)]
    MEASURE_CALLS.set(MEASURE_CALLS.get() + 1);
    // CSS Text 3 §8.1: percentage indentation contributes zero to intrinsic
    // sizes, including the percentage term of a mixed length.
    let values = Indents::resolve(indent, 0.);
    let first = values.for_line(IndentLine::First);
    let continuation = values.for_line(IndentLine::Continuation);
    let indents = (first != 0. || continuation != 0.).then_some(values);
    let want_min = wanted == Wanted::Both;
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
                let width = |text: &str| {
                    measure_on_axis(font_db, &params, text, axis).map_or(0.0, |m| m.width)
                };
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
                        // What layout asks for at the end of a line, except that a line
                        // advances by the spaces of `pre` there.
                        let pre = run.white_space == WhiteSpace::Pre;
                        let kept = shown.trim_end_matches(super::is_collapsible_space);
                        // Nothing follows on a piece that ends here: the rest has no use.
                        let used = if soft && !pre { kept } else { shown };
                        let ((full, trimmed), _) =
                            measure_segment_widths(font_db, &params, used, axis);
                        let at_end = if pre {
                            Some(full)
                        } else {
                            (!kept.is_empty()).then_some(trimmed)
                        };
                        piece.add(full, at_end, occupies(shown));
                    }
                    if soft {
                        piece.finish(indents, false);
                        continue;
                    }
                    // A forced line, or the end of the run. Max-content is the measure of the
                    // whole text: only forced breaks are taken (CSS Sizing 3 §2.1). It counts the
                    // spaces that hang at the end (`#11-max-content-counts-hanging-spaces`).
                    let whole = &run.text[line_start..range.start + shown.len()];
                    let full = width(whole);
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
                    let min = sizes.both().min_content;
                    piece.add(min, Some(min), true);
                }
                line.add(sizes.max, Some(sizes.max), true);
            }
            InlineItem::Placeholder(_) => {}
        }
    }
    // The end of content ends the last forced line.
    finish_line(&mut line, &mut piece, empty_box, false);
    *start = line.kind;
    ContentSizes {
        min: want_min.then_some(piece.widest),
        max: line.widest.max(piece.widest),
    }
}

/// The sizes to measure of the run `items` for a question for `wanted`: both where a piece can be
/// wider than its forced line, which is then not the whole max-content (CSS Sizing 3 §2.1). That
/// takes a larger indent after a soft wrap (CSS Text 3 §8.1), or something negative in the line:
/// spacing (CSS Text 3 §7), or the margins of an atomic, which `negative_margins` tells.
pub(crate) fn wanted_of_run(
    items: &[InlineItem],
    wanted: Wanted,
    indent: &elidex_plugin::TextIndent,
    negative_margins: impl Fn(Entity) -> bool,
) -> Wanted {
    let indents = Indents::resolve(indent, 0.);
    let negative = |item: &InlineItem| match item {
        InlineItem::Text(run) => run.letter_spacing < 0. || run.word_spacing < 0.,
        InlineItem::Atomic { entity, .. } => negative_margins(*entity),
        InlineItem::Placeholder(_) => false,
    };
    if indents.for_line(IndentLine::Continuation) > indents.for_line(IndentLine::First)
        || items.iter().any(negative)
    {
        Wanted::Both
    } else {
        wanted
    }
}

/// Which content sizes the asker of a measure reads.
///
/// An answer does not depend on what else was asked: the max-content for [`Self::Max`] is that
/// for [`Self::Both`]. No max-content is less than the min-content, so a measure whose max-content
/// can need that floor measures both. A box asks the boxes in it for what it reads of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Wanted {
    /// Min-content and max-content.
    Both,
    /// Max-content only.
    Max,
}

/// Measure a segment's full and trimmed widths.
///
/// Returns `((full_width, trimmed_width), metrics)` where `trimmed_width` excludes trailing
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
) -> ((f32, f32), Option<TextMetrics>) {
    #[cfg(test)]
    PACK_BYTES.with(|n| n.set(n.get() + segment.len()));
    let measured = measure_on_axis(font_db, params, segment, axis);
    let seg_width = measured.map_or(0.0, |m| m.width);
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
    ((seg_width, trimmed_width), measured)
}

#[cfg(test)]
thread_local! {
    pub(super) static PACK_BYTES:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
    /// Calls of [`inline_content_sizes`] (plan §7.7 case 17).
    pub(crate) static MEASURE_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The most that a line asked room for ([`super::pack`]), from the start of the line.
    pub(crate) static ASKED: std::cell::Cell<f32> = const { std::cell::Cell::new(0.) };
    /// Pieces of text [`inline_content_sizes`] measures for min-content.
    pub(crate) static WORD_MEASURES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
