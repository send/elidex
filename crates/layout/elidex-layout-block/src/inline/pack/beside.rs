//! CSS 2 §9.5. Determine the room for one line before committing its
//! rectangles, baselines, source positions or paint runs.
use super::{
    fit, measure_segment_widths, trim_mandatory_break, EcsDom, FlushReason, FontDatabase,
    InlineItem, LinePacker, PackItem,
};
use crate::block::float::{Band, FloatFrame};
use crate::source_progress::SourcePosition;

#[cfg(test)]
thread_local! {
    // Number of lines selected, total trials and speculative shaping bytes.
    pub(in crate::inline) static TRIALS: std::cell::Cell<(usize, usize, usize)> = const { std::cell::Cell::new((0, 0, 0)) };
}

type Placements = Vec<(usize, usize, SourcePosition)>;

struct Input<'a> {
    items: &'a [InlineItem],
    fonts: &'a FontDatabase,
    vertical: bool,
    floats: FloatFrame<'a>,
    reach: [f32; 2],
    cache: fit::Cache,
}

#[derive(Default)]
struct Candidate {
    segments: Vec<Option<fit::Fit>>,
    count: usize,
    height: f32,
    overflow: bool,
}

impl LinePacker {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::inline) fn pack_beside_floats(
        &mut self,
        mut pieces: &[PackItem],
        items: &[InlineItem],
        dom: &EcsDom,
        fonts: &FontDatabase,
        floats: FloatFrame<'_>,
        vertical: bool,
        mut placements: Option<&mut Placements>,
    ) {
        let mut input = Input {
            items,
            fonts,
            vertical,
            floats,
            reach: [0., self.flow_align.containing_inline_size],
            cache: fit::Cache::default(),
        };
        while !pieces.is_empty() {
            #[cfg(test)]
            let before = self.lookahead_bytes;
            let (line, band) = self.select_line(pieces, &mut input);
            #[cfg(test)]
            TRIALS.with(|t| {
                let (lines, tries, bytes) = t.get();
                t.set((lines + 1, tries, bytes + before - self.lookahead_bytes));
            });
            self.line_left = band.start;
            self.flow_align.containing_inline_size = band.width();
            for segment in line.segments {
                let (index, start) = pieces[0].source();
                // Breaks are settled. Reuse the exact measured text rather than
                // fitting it again in the smaller remaining lookahead budget.
                let n = self.pack(pieces, items, dom, fonts, f32::INFINITY, vertical, segment);
                pieces = &pieces[n..];
                if let Some(records) = &mut placements {
                    records.push((self.placed_line, index, start));
                }
            }
            if pieces.is_empty() {
                self.finish();
            } else if self.on_line || self.empty_box.is_some() {
                self.flush_line(FlushReason::SoftWrap);
                self.on_line = false;
            }
        }
    }

    fn select_line(&mut self, pieces: &[PackItem], input: &mut Input<'_>) -> (Candidate, Band) {
        loop {
            let y = self.current_block_offset;
            let mut band = input.floats.band(input.reach, y, 0.);
            let mut limit = pieces.len();
            loop {
                #[cfg(test)]
                TRIALS.with(|t| {
                    let (lines, tries, bytes) = t.get();
                    t.set((lines, tries + 1, bytes));
                });
                let line = self.try_line(&pieces[..limit], input, band.width());
                let actual = input.floats.band(input.reach, y, line.height);
                if actual.start == band.start && actual.end == band.end {
                    if let Some(next) = actual.next.filter(|_| line.overflow) {
                        self.current_block_offset = next;
                        break;
                    }
                    return (line, actual);
                }
                // At a fixed top, increasing height only narrows the interval.
                // A wider answer means the new cut dropped the tall suffix.
                // Keep this shorter prefix when retrying at that width.
                if actual.width() > band.width() {
                    limit = line.count;
                }
                band = actual;
            }
        }
    }

    fn try_line(&mut self, pieces: &[PackItem], input: &mut Input<'_>, width: f32) -> Candidate {
        let mut line = Candidate::default();
        let mut cursor = 0.;
        let mut on_line = false;
        let mut rendered = false;
        let mut empty: f32 = 0.;
        while let Some(piece) = pieces.get(line.count) {
            let index = piece.source().0;
            let item = &input.items[index];
            let joined = self.joined.get(index).copied().flatten();
            let mut segment = None;
            let mut stop = false;
            let mut content = true;
            let (advance, needed, height) = match (piece, item) {
                (PackItem::Text { .. }, InlineItem::Text(run)) => {
                    let families = run.family_refs();
                    let params = run.measure_params(&families);
                    let mut text = fit::fit(
                        &pieces[line.count..],
                        index,
                        width - cursor,
                        joined,
                        &mut self.lookahead_bytes,
                        |s| {
                            measure_segment_widths(
                                input.fonts,
                                &params,
                                trim_mandatory_break(s),
                                self.flow_align.axis,
                            )
                        },
                        Some(&mut input.cache),
                    );
                    content =
                        !super::super::collapses_away(&text.text, run.white_space) || text.forced;
                    let needed = if !content || text.forced && text.trimmed <= 0. {
                        0.
                    } else {
                        text.needed
                    };
                    let height = if input.vertical {
                        run.font_size
                    } else {
                        run.line_height
                    };
                    stop = text.forced || text.wrap;
                    text.wrap = false;
                    let advance = text.full;
                    segment = Some(text);
                    (advance, needed, height)
                }
                (
                    PackItem::Atomic { .. },
                    InlineItem::Atomic {
                        inline_size,
                        block_size,
                        ..
                    },
                ) => (
                    *inline_size,
                    *inline_size + joined.unwrap_or_default(),
                    *block_size,
                ),
                (PackItem::EmptyBox { .. }, InlineItem::Text(run)) => {
                    empty = empty.max(run.empty_box.unwrap_or_default());
                    (0., 0., 0.)
                }
                (PackItem::Placeholder { .. }, _) => (0., 0., 0.),
                _ => unreachable!("piece and inline item have matching kinds"),
            };
            if matches!(piece, PackItem::Text { .. } | PackItem::Atomic { .. }) {
                if needed > 0. && cursor + needed > width {
                    if on_line && item.can_start_line() {
                        break;
                    }
                    line.overflow = true;
                }
                cursor += advance;
                on_line = true;
                rendered |= content;
                line.height = line.height.max(height);
            }
            line.count += segment.as_ref().map_or(1, |s| s.count);
            line.segments.push(segment);
            if stop {
                break;
            }
        }
        if !rendered {
            line.height = line.height.max(empty);
        }
        line
    }
}
