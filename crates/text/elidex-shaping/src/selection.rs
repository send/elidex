//! CSS Fonts 4 §5.2 steps 6–8 and §5.3 whole-cluster matching.
use crate::{
    is_word_separator, shaping::shape_span, FontDatabase, FontId, ShapedGlyph, TextMeasureParams,
};
use elidex_plugin::{TextOrientation, WritingMode};
use rustybuzz::{Direction, UnicodeBuffer};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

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
    pub runs: Vec<ShapedRun>,
    pub total_advance: f32,
}

struct Segment<'a> {
    db: &'a FontDatabase,
    text: &'a str,
    size: f32,
    direction: Direction,
    axis: ShapeAxis,
}

impl Segment<'_> {
    fn shape(&self, id: FontId, range: Range<usize>) -> Option<ShapedRun> {
        let context = Some((
            self.direction,
            &self.text[..range.start],
            &self.text[range.end..],
        ));
        let mut glyphs = shape_span(
            self.db,
            id,
            self.size,
            &self.text[range.clone()],
            self.axis == ShapeAxis::Upright,
            context,
        )?
        .glyphs;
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

    fn select(&self, faces: &[FontId], first: FontId) -> Option<Vec<ShapedRun>> {
        let mut spans: Vec<(Range<usize>, FontId)> = Vec::new();
        for (start, cluster) in self.text.grapheme_indices(true) {
            let range = start..start + cluster.len();
            let single = cluster
                .chars()
                .next()
                .filter(|ch| ch.len_utf8() == cluster.len());
            let id = faces
                .iter()
                .copied()
                .find(|&id| {
                    // Do not reject a decomposed sequence by testing its scalars.
                    if single.is_some_and(|ch| !self.db.may_cover(id, ch)) {
                        return false;
                    }
                    self.shape(id, range.clone())
                        .is_some_and(|run| run.glyphs.iter().all(|g| g.glyph_id != 0))
                })
                .unwrap_or(first);
            if let Some((previous, prev_id)) = spans.last_mut() {
                if *prev_id == id {
                    previous.end = range.end;
                    continue;
                }
            }
            spans.push((range, id));
        }
        if self.direction == Direction::RightToLeft {
            spans.reverse();
        }
        spans
            .into_iter()
            .map(|(range, id)| self.shape(id, range))
            .collect()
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
    if !p.font_size.is_finite() || p.font_size < 0.0 {
        return None;
    }
    let mut faces: Vec<_> = p
        .families
        .iter()
        .filter_map(|name| db.query(&[name], p.weight, p.style))
        .collect();
    let mut installed = std::cell::OnceCell::new();
    let first_face = faces.first().copied().or_else(|| {
        installed
            .get_or_init(|| db.installed(p.weight, p.style))
            .first()
            .copied()
    })?;
    if text.is_empty() {
        return Some(ShapedTextWithFonts {
            first_face,
            runs: vec![],
            total_advance: 0.0,
        });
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
    let mut runs = if let Some(full) = segment
        .shape(first_face, 0..text.len())
        .filter(|r| r.glyphs.iter().all(|g| g.glyph_id != 0))
    {
        vec![full]
    } else {
        faces.extend(
            installed
                .take()
                .unwrap_or_else(|| db.installed(p.weight, p.style))
                .iter()
                .copied(),
        );
        segment.select(&faces, first_face)?
    };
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
            if glyphs.peek().is_some() && p.letter_spacing.is_finite() {
                *advance += p.letter_spacing;
            }
        }
        total_advance += *advance;
    }
    total_advance.is_finite().then_some(ShapedTextWithFonts {
        first_face,
        runs,
        total_advance,
    })
}

#[cfg(test)]
mod tests;
