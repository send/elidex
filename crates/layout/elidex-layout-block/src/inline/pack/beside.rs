//! CSS 2 §9.5. Determine the room for one line before committing its
//! rectangles, baselines, source positions or paint runs.
use super::{
    fit, Cursor, EcsDom, FlushReason, FontDatabase, InlineItem, LinePacker, PackItem, Step,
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
    segments: Vec<Step>,
    growth: usize,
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
            cache: fit::Cache::new(self.lookahead_bytes),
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
            #[cfg(test)]
            let before_commit = (self.line_boxes.len(), pieces.len());
            for segment in line.segments {
                let (index, start) = pieces[0].source();
                // Breaks are settled. Reuse the exact measured text rather than
                // fitting it again in the smaller remaining lookahead budget.
                let n = self.pack(
                    pieces,
                    items,
                    dom,
                    fonts,
                    f32::INFINITY,
                    vertical,
                    Some(segment),
                );
                pieces = &pieces[n..];
                if let Some(records) = &mut placements {
                    records.push((self.placed_line, index, start));
                }
            }
            if pieces.is_empty() {
                self.finish();
            } else if self.cursor.on_line || self.empty_box.is_some() {
                self.flush_line(FlushReason::SoftWrap);
                self.cursor.on_line = false;
            }
            #[cfg(test)]
            {
                assert_eq!(before_commit.1 - pieces.len(), line.count);
                assert!(self.line_boxes.len() - before_commit.0 <= 1);
            }
        }
    }

    fn select_line(&mut self, pieces: &[PackItem], input: &mut Input<'_>) -> (Candidate, Band) {
        #[cfg(test)]
        let n = input.floats.count();
        #[cfg(test)]
        let (mut drops, mut queries) = (0usize, 0usize);
        loop {
            let y = self.current_block_offset;
            let mut band = input.floats.band(input.reach, y, 0.);
            let mut limit = pieces.len();
            let mut last_growth = 0;
            #[cfg(test)]
            let (mut intervals, mut cuts) = (std::collections::HashSet::new(), 0usize);
            #[cfg(test)]
            {
                queries += 1;
            }
            loop {
                #[cfg(test)]
                {
                    TRIALS.with(|t| {
                        let (lines, tries, bytes) = t.get();
                        t.set((lines, tries + 1, bytes));
                    });
                    assert!(intervals.insert((band.start.to_bits(), band.end.to_bits())));
                    assert!(intervals.len() <= n + 1);
                    queries += 1;
                    assert!(queries <= 2 * (n + 1).pow(2) * (pieces.len() + 1));
                }
                let line = self.try_line(pieces, input, band.width(), limit);
                let actual = input.floats.band(input.reach, y, line.height);
                if actual.start == band.start && actual.end == band.end {
                    if let Some(next) = actual.next.filter(|_| line.overflow) {
                        #[cfg(test)]
                        {
                            drops += 1;
                            assert!(drops <= n && next > y);
                        }
                        self.current_block_offset = next;
                        break;
                    }
                    return (line, actual);
                }
                // A narrower interval dropped the tall suffix. Retry up to
                // the break BEFORE that suffix, not the shorter trial's end.
                if actual.start < band.start || actual.end > band.end {
                    if last_growth == 0 || last_growth >= limit {
                        return (line, actual);
                    }
                    limit = last_growth;
                    #[cfg(test)]
                    {
                        cuts += 1;
                        assert!(cuts <= pieces.len());
                        intervals.clear();
                    }
                }
                last_growth = line.growth;
                band = actual;
            }
        }
    }

    fn try_line(
        &mut self,
        pieces: &[PackItem],
        input: &mut Input<'_>,
        width: f32,
        limit: usize,
    ) -> Candidate {
        let mut line = Candidate::default();
        let mut cursor = Cursor::default();
        let mut empty: f32 = 0.;
        let mut boundary = 0;
        while line.count < limit {
            let remaining = &pieces[line.count..];
            let item = &input.items[remaining[0].source().0];
            let step = self.step(
                remaining,
                input.items,
                input.fonts,
                input.vertical,
                width,
                cursor,
                Some(&mut input.cache),
            );
            if step.wrap_before {
                break;
            }
            if item.can_start_line() && cursor.on_line {
                boundary = line.count;
            }
            line.overflow |= step.overflow;
            let ends_line = step.text.as_ref().is_some_and(|s| s.forced || s.wrap);
            if let Some(text) = &step.text {
                cursor.advance(text.full, step.height, step.content || text.forced);
            } else if let InlineItem::Atomic { inline_size, .. } = item {
                cursor.advance(*inline_size, step.height, true);
            } else {
                empty = empty.max(step.height);
            }
            let height = cursor.actual_height(empty);
            if height > line.height {
                line.growth = boundary;
            }
            line.height = height;
            line.count += step.text.as_ref().map_or(1, |s| s.count);
            line.segments.push(step);
            if ends_line {
                break;
            }
        }
        line
    }
}
