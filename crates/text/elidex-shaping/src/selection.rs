//! CSS Fonts 4 §5.2 steps 6–8 and §5.3 whole-cluster matching.
use crate::{
    is_word_separator, shaping::shape_span, FontDatabase, FontId, FontMetrics, ShapedGlyph,
    TextMeasureParams,
};
use elidex_plugin::{TextOrientation, WritingMode};
use icu_properties::{
    props::{DefaultIgnorableCodePoint, VariationSelector},
    CodePointSetData,
};
use rustybuzz::{Direction, Face, UnicodeBuffer};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

fn ignorable(c: char) -> bool {
    CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(c)
}
fn private(c: char) -> bool {
    matches!(u32::from(c), 0xe000..=0xf8ff | 0x000f_0000..=0x000f_fffd | 0x0010_0000..=0x0010_fffd)
}

// CSS Fonts 4 §5.3. A cmap match for the components of an emoji ZWJ sequence
// can still precede a font with a ligature for the complete sequence.
fn coverage(face: &mut crate::database::Probe<'_, '_>, cluster: &str) -> Option<usize> {
    let mut base = None;
    for (offset, c) in cluster.char_indices() {
        if CodePointSetData::new::<VariationSelector>().contains(c) {
            if let Some(b) = base {
                if !face.has(b, Some(c))? {
                    return Some(offset);
                }
            }
        } else if !ignorable(c) {
            if !face.has(c, None)? {
                if c.len_utf8() != cluster.len() {
                    let mut normalized = cluster.nfc();
                    if let Some(n) = normalized.next() {
                        if normalized.next().is_none() && face.has(n, None)? {
                            return Some(cluster.len());
                        }
                    }
                }
                return Some(offset);
            }
            base = Some(c);
        }
    }
    Some(cluster.len())
}

struct Cluster<'a> {
    start: usize,
    text: &'a str,
    named_only: bool,
    best: Option<FontId>,
    covered: usize,
}
impl Cluster<'_> {
    // Negative pages only rule out single scalars. Multi-scalar clusters
    // can match after NFC composition or through a format 14 mapping.
    fn may_match(&self, db: &FontDatabase, id: FontId, named: bool) -> bool {
        if self.complete() || (self.named_only && !named) {
            return false;
        }
        let mut chars = self.text.chars();
        let Some(ch) = chars.next() else {
            return false;
        };
        chars.next().is_some() || ignorable(ch) || db.may_cover(id, ch)
    }

    fn complete(&self) -> bool {
        self.covered == self.text.len()
    }
}

/// Whether installed fonts can add nothing: they never match private-use text.
fn resolved(clusters: &[Cluster<'_>]) -> bool {
    clusters.iter().all(|c| c.named_only || c.complete())
}

/// Axis used by both the line packer and the paint pen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeAxis {
    Horizontal,
    Upright,
    Sideways,
}

impl ShapeAxis {
    #[must_use]
    pub fn vertical(orientation: TextOrientation) -> Self {
        if orientation == TextOrientation::Sideways {
            Self::Sideways
        } else {
            Self::Upright
        }
    }
    #[must_use]
    pub fn from_mode(mode: WritingMode, orientation: TextOrientation) -> Self {
        match mode {
            WritingMode::HorizontalTb => Self::Horizontal,
            WritingMode::SidewaysLr | WritingMode::SidewaysRl => Self::Sideways,
            _ => Self::vertical(orientation),
        }
    }
}

/// One face span in visual order. Glyph cluster offsets are absolute byte indices.
#[derive(Debug)]
pub struct ShapedRun {
    pub range: Range<usize>,
    pub font_id: FontId,
    pub glyphs: Vec<ShapedGlyph>,
}

/// Glyph advances include spacing. Consumers must not add it again.
#[derive(Debug)]
pub struct ShapedTextWithFonts {
    pub first_face: FontId,
    pub metrics: FontMetrics,
    pub runs: Vec<ShapedRun>,
    pub total_advance: f32,
}

struct Span {
    order: usize,
    range: Range<usize>,
    missing: bool,
}

struct Segment<'a> {
    db: &'a FontDatabase,
    text: &'a str,
    size: f32,
    direction: Direction,
    axis: ShapeAxis,
}

impl Segment<'_> {
    fn shape(
        &self,
        face: &mut Face<'_>,
        id: FontId,
        range: Range<usize>,
        missing: bool,
    ) -> Option<ShapedRun> {
        // CSS Fonts 4 §5.4: even the metrics must come from .notdef if the
        // first available font happens to map an unrequested private glyph.
        if missing {
            let notdef = rustybuzz::ttf_parser::GlyphId(0);
            let scale = crate::database::pixel_scale(face, self.size)?;
            let advance = if self.axis == ShapeAxis::Upright {
                face.glyph_ver_advance(notdef)
            } else {
                face.glyph_hor_advance(notdef)
            }
            .map_or(self.size, |v| f32::from(v) * scale);
            let mut glyphs = Vec::new();
            for (offset, _) in self.text[range.clone()].grapheme_indices(true) {
                glyphs.push(ShapedGlyph {
                    glyph_id: 0,
                    x_offset: 0.,
                    y_offset: 0.,
                    x_advance: if self.axis == ShapeAxis::Horizontal {
                        advance
                    } else {
                        0.
                    },
                    y_advance: if self.axis == ShapeAxis::Horizontal {
                        0.
                    } else {
                        advance
                    },
                    cluster: u32::try_from(range.start + offset).ok()?,
                });
            }
            if self.direction == Direction::RightToLeft {
                glyphs.reverse();
            }
            return Some(ShapedRun {
                range,
                font_id: id,
                glyphs,
            });
        }
        let context = Some((
            self.direction,
            &self.text[..range.start],
            &self.text[range.end..],
        ));
        let mut glyphs = shape_span(
            face,
            self.size,
            &self.text[range.clone()],
            self.axis == ShapeAxis::Upright,
            context,
        )?
        .glyphs;
        elidex_plugin::tally::shaper_ran(
            (
                id,
                self.size.to_bits(),
                self.text,
                [range.start, range.end],
                self.axis == ShapeAxis::Upright,
                format!("{:?}", self.direction),
            ),
            self.text.len(),
            glyphs.len(),
        );
        for g in &mut glyphs {
            g.cluster = g.cluster.checked_add(u32::try_from(range.start).ok()?)?;
            if self.axis == ShapeAxis::Sideways {
                g.y_advance = g.x_advance;
                g.x_advance = 0.0;
            }
        }
        Some(ShapedRun {
            range,
            font_id: id,
            glyphs,
        })
    }

    fn consider(&self, id: FontId, named: bool, clusters: &mut [Cluster<'_>]) {
        // Apply tentative coverage only after the mapping passes both
        // stamp checks. The selected fast path needs no scratch space.
        let mut pending = Vec::new();
        if self
            .db
            .probe_face(id, |face| {
                pending.clear();
                for (index, c) in clusters.iter_mut().enumerate() {
                    if c.complete() || (c.named_only && !named) {
                        continue;
                    }
                    let n = coverage(face, c.text)?;
                    if n > c.covered {
                        if !face.retained() {
                            pending.push((index, n));
                            continue;
                        }
                        c.best = Some(id);
                        c.covered = n;
                    }
                }
                Some(())
            })
            .is_some()
        {
            for (at, n) in pending {
                clusters[at].best = Some(id);
                clusters[at].covered = n;
            }
        }
    }

    fn select(&self, p: &TextMeasureParams<'_>) -> Option<(FontId, FontMetrics, Vec<ShapedRun>)> {
        let mut excluded = HashSet::new();
        loop {
            let mut clusters: Vec<_> = self
                .text
                .grapheme_indices(true)
                .map(|(start, text)| Cluster {
                    start,
                    text,
                    named_only: text.chars().any(private),
                    best: None,
                    covered: 0,
                })
                .collect();
            let mut first = None;
            let mut seen = HashSet::new();
            let mut visit = |id,
                             named: bool,
                             first: &mut Option<(FontId, FontMetrics)>,
                             clusters: &mut [Cluster<'_>]| {
                if excluded.contains(&id) || !seen.insert((id, named)) {
                    return;
                }
                if first.is_some() && !clusters.iter().any(|c| c.may_match(self.db, id, named)) {
                    return;
                }
                if first.is_none() {
                    // The first available face supplies metrics even for empty text.
                    let Some(metrics) = self.db.font_metrics(id, self.size) else {
                        return;
                    };
                    *first = Some((id, metrics));
                }
                self.consider(id, named, clusters);
            };
            for name in p.families {
                if let Some(id) = self.db.query(&[name], p.weight, p.style) {
                    visit(
                        id,
                        !FontDatabase::is_generic(name),
                        &mut first,
                        &mut clusters,
                    );
                    if first.is_some() && clusters.iter().all(Cluster::complete) {
                        break;
                    }
                }
            }
            // Only search installed fonts for unresolved public text or to obtain
            // first-available metrics and the missing glyph.
            if first.is_none() || !resolved(&clusters) {
                for (id, last_resort) in self.db.fallback_order(p.weight, p.style) {
                    if last_resort && first.is_some() {
                        break;
                    }
                    visit(id, false, &mut first, &mut clusters);
                    if first.is_some() && resolved(&clusters) {
                        break;
                    }
                }
            }
            let (first, metrics) = first?;
            // Metrics already pinned this file. With no fallback winner
            // there is no provisional file to validate and just one span,
            // even in RTL. Keep missing private characters on the span path.
            if !clusters.is_empty()
                && clusters
                    .iter()
                    .all(|c| c.best == Some(first) && c.complete())
            {
                let mut face = self.db.face(first)?.clone();
                let run = self.shape(&mut face, first, 0..self.text.len(), false)?;
                return Some((first, metrics, vec![run]));
            }
            let mut by_face: HashMap<FontId, Vec<Span>> = HashMap::new();
            let mut count = 0;
            // CSS Fonts 4 §5.3 step 3: the unmatched combining suffix still
            // shares the longest prefix's face. Independent matching and spacing
            // across that boundary belong to #11-font-unmatched-combining-marks.
            for c in clusters {
                let spans = by_face.entry(c.best.unwrap_or(first)).or_default();
                let missing = c.named_only && c.best.is_none();
                let end = c.start + c.text.len();
                if let Some(last) = spans.last_mut() {
                    if last.range.end == c.start && missing == last.missing {
                        last.range.end = end;
                        continue;
                    }
                }
                spans.push(Span {
                    order: count,
                    range: c.start..end,
                    missing,
                });
                count += 1;
            }
            // Selection can race with replacement of an unselected file.
            // Restart from the first family to recover earlier partial matches.
            if let Some(id) = by_face
                .keys()
                .copied()
                .find(|&id| id != first && self.db.face(id).is_none())
            {
                if !excluded.insert(id) {
                    return None;
                }
                continue;
            }
            return Some((first, metrics, self.shape_selected(by_face, count)?));
        }
    }

    fn shape_selected(
        &self,
        by_face: HashMap<FontId, Vec<Span>>,
        count: usize,
    ) -> Option<Vec<ShapedRun>> {
        // Only the run-local copy gets a pixels-per-em setting.
        let mut runs: Vec<_> = (0..count).map(|_| None).collect();
        for (id, spans) in by_face {
            let mut face = self.db.face(id)?.clone();
            for span in spans {
                runs[span.order] = Some(self.shape(&mut face, id, span.range, span.missing)?);
            }
        }
        if self.direction == Direction::RightToLeft {
            runs.reverse();
        }
        runs.into_iter().collect()
    }
}

/// Shape a complete logical segment. Both pens use these exact glyph advances.
#[must_use]
pub fn shape_runs(
    db: &FontDatabase,
    p: &TextMeasureParams<'_>,
    text: &str,
    axis: ShapeAxis,
) -> Option<ShapedTextWithFonts> {
    let begun = std::time::Instant::now();
    let shaped = shape_runs_now(db, p, text, axis);
    let key = (
        text,
        p.families,
        p.weight,
        [p.font_size, p.letter_spacing, p.word_spacing].map(f32::to_bits),
        format!("{:?}{axis:?}", p.style),
    );
    elidex_plugin::tally::shaped(key, begun.elapsed());
    shaped
}

fn shape_runs_now(
    db: &FontDatabase,
    p: &TextMeasureParams<'_>,
    text: &str,
    axis: ShapeAxis,
) -> Option<ShapedTextWithFonts> {
    if !p.font_size.is_finite() || p.font_size < 0.0 {
        return None;
    }
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let direction = if axis == ShapeAxis::Upright {
        Direction::TopToBottom
    } else {
        buffer.direction()
    };
    let segment = Segment {
        db,
        text,
        size: p.font_size,
        direction,
        axis,
    };
    let (first_face, metrics, mut runs) = segment.select(p)?;
    let visible = |cluster: u32| {
        text.get(cluster as usize..)
            .and_then(|s| s.chars().next())
            .is_some_and(|c| !ignorable(c))
    };
    let last_visible = runs
        .iter()
        .rev()
        .flat_map(|r| r.glyphs.iter().rev())
        .find(|g| visible(g.cluster))
        .map(|g| g.cluster);
    let mut total_advance = 0.0;
    let mut glyphs = runs.iter_mut().flat_map(|r| r.glyphs.iter_mut()).peekable();
    while let Some(g) = glyphs.next() {
        let advance = if axis == ShapeAxis::Horizontal {
            &mut g.x_advance
        } else {
            &mut g.y_advance
        };
        if glyphs.peek().is_none_or(|next| next.cluster != g.cluster) {
            if p.word_spacing.is_finite()
                && text
                    .get(g.cluster as usize..)?
                    .chars()
                    .next()
                    .is_some_and(is_word_separator)
            {
                *advance += p.word_spacing;
            }
            if visible(g.cluster) && Some(g.cluster) != last_visible && p.letter_spacing.is_finite()
            {
                *advance += p.letter_spacing;
            }
        }
        total_advance += *advance;
    }
    total_advance.is_finite().then_some(ShapedTextWithFonts {
        first_face,
        metrics,
        runs,
        total_advance,
    })
}

#[cfg(test)]
mod tests;
