//! Text shaping via [`rustybuzz`] (HarfBuzz-compatible OpenType shaping).

use crate::database::{pixel_scale, FontDatabase};

/// A single shaped glyph with positioning information.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedGlyph {
    /// Glyph ID in the font.
    pub glyph_id: u16,
    /// Horizontal advance in pixels.
    pub x_advance: f32,
    /// Vertical advance in pixels (used for vertical text).
    pub y_advance: f32,
    /// Horizontal offset in pixels.
    pub x_offset: f32,
    /// Vertical offset in pixels.
    pub y_offset: f32,
    /// Cluster index mapping back to the input string.
    pub cluster: u32,
}

/// Result of shaping a text string.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapedText {
    /// Individual shaped glyphs.
    pub glyphs: Vec<ShapedGlyph>,
    /// Total advance width of the entire string in pixels.
    pub total_advance: f32,
}

/// Shapes `text` using the specified font and returns glyph positions.
///
/// Uses `fontdb::Database::with_face_data` to access the font binary, then
/// creates a `rustybuzz::Face` and runs OpenType shaping.
///
/// Returns `None` if the font data cannot be accessed or the face cannot be
/// parsed.
#[must_use]
pub fn shape_text(
    db: &FontDatabase,
    font_id: fontdb::ID,
    font_size: f32,
    text: &str,
) -> Option<ShapedText> {
    shape_with_options(db, font_id, font_size, text, false)
}

/// Shapes `text` for vertical (top-to-bottom) layout.
///
/// Enables the OpenType `vert` feature for vertical glyph substitution.
/// `total_advance` represents the total vertical advance (sum of `y_advance`).
///
/// When `sideways` is true (CSS `text-orientation: sideways`), shapes
/// horizontally and returns x-advances as y-advances so that the caller
/// can place glyphs in a vertically-flowing column. This is used when
/// the entire text should be rotated 90° CW.
///
/// Returns `None` if the font data cannot be accessed or the face cannot be parsed.
#[must_use]
pub fn shape_text_vertical(
    db: &FontDatabase,
    font_id: fontdb::ID,
    font_size: f32,
    text: &str,
) -> Option<ShapedText> {
    shape_with_options(db, font_id, font_size, text, true)
}

/// Shapes `text` for vertical layout with `text-orientation: sideways`.
///
/// Shapes horizontally and converts x-advances to y-advances so glyphs
/// flow top-to-bottom while remaining in their horizontal orientation
/// (rotated 90° CW as a group by the renderer).
#[must_use]
pub fn shape_text_vertical_sideways(
    db: &FontDatabase,
    font_id: fontdb::ID,
    font_size: f32,
    text: &str,
) -> Option<ShapedText> {
    // Shape horizontally, then convert x-advance → y-advance for vertical flow.
    let mut shaped = shape_with_options(db, font_id, font_size, text, false)?;
    let mut total_advance = 0.0;
    for g in &mut shaped.glyphs {
        g.y_advance = g.x_advance;
        g.x_advance = 0.0;
        total_advance += g.y_advance;
    }
    shaped.total_advance = total_advance;
    Some(shaped)
}

/// Internal shaping implementation shared by horizontal and vertical paths.
///
/// When `vertical` is true, sets the buffer direction to top-to-bottom,
/// enables the `vert` OpenType feature, and accumulates `y_advance` for
/// `total_advance`. Otherwise uses left-to-right with `x_advance`.
fn shape_with_options(
    db: &FontDatabase,
    font_id: fontdb::ID,
    font_size: f32,
    text: &str,
    vertical: bool,
) -> Option<ShapedText> {
    shape_span(db, font_id, font_size, text, vertical, None)
}

/// Face boundaries must not reset segment direction or joining context.
pub(crate) fn shape_span(
    db: &FontDatabase,
    font_id: fontdb::ID,
    font_size: f32,
    text: &str,
    vertical: bool,
    context: Option<(rustybuzz::Direction, &str, &str)>,
) -> Option<ShapedText> {
    db.with_face_data(font_id, |data, face_index| {
        let mut face = rustybuzz::Face::from_slice(data, face_index)?;
        // Clamp font_size to valid range: non-negative, finite, within u16 ppem range.
        // NaN.is_finite() is false, so this also handles NaN inputs.
        if !font_size.is_finite() || font_size < 0.0 {
            return None;
        }
        let clamped_size = font_size.min(f32::from(u16::MAX));
        let scale = pixel_scale(&face, clamped_size)?;

        // Set ppem for hinting.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ppem = (clamped_size.round() as u16).max(1);
        face.set_pixels_per_em(Some((ppem, ppem)));

        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        if let Some((direction, pre, post)) = context {
            buffer.set_direction(direction);
            buffer.set_pre_context(pre);
            buffer.set_post_context(post);
        }

        let features;
        let feature_slice: &[rustybuzz::Feature] = if vertical {
            buffer.set_direction(rustybuzz::Direction::TopToBottom);
            features =
                rustybuzz::Feature::new(rustybuzz::ttf_parser::Tag::from_bytes(b"vert"), 1, ..);
            std::slice::from_ref(&features)
        } else {
            &[]
        };

        let output = rustybuzz::shape(&face, feature_slice, buffer);

        let infos = output.glyph_infos();
        let positions = output.glyph_positions();

        let mut glyphs = Vec::with_capacity(infos.len());
        let mut total_advance = 0.0;

        #[allow(clippy::cast_precision_loss)]
        for (info, pos) in infos.iter().zip(positions.iter()) {
            let x_advance = (pos.x_advance as f32) * scale;
            let x_offset = (pos.x_offset as f32) * scale;

            // rustybuzz uses font coordinate space where y-axis points upward.
            // In TTB mode, downward advance produces negative y_advance/y_offset.
            // Negate to convert to screen coordinates (y-axis points downward).
            let y_advance = if vertical {
                -((pos.y_advance as f32) * scale)
            } else {
                (pos.y_advance as f32) * scale
            };
            let y_offset = if vertical {
                -((pos.y_offset as f32) * scale)
            } else {
                (pos.y_offset as f32) * scale
            };

            // rustybuzz guarantees glyph_id <= u16::MAX.
            debug_assert!(u16::try_from(info.glyph_id).is_ok());
            #[allow(clippy::cast_possible_truncation)]
            let glyph_id = info.glyph_id as u16;

            glyphs.push(ShapedGlyph {
                glyph_id,
                x_advance,
                y_advance,
                x_offset,
                y_offset,
                cluster: info.cluster,
            });

            total_advance += if vertical { y_advance } else { x_advance };
        }

        Some(ShapedText {
            glyphs,
            total_advance,
        })
    })?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: try to find a system font for testing.
    fn test_font(db: &FontDatabase) -> Option<fontdb::ID> {
        db.query(crate::TEST_FONT_FAMILIES, 400, fontdb::Style::Normal)
    }

    #[test]
    fn empty_string_zero_advance() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        let result = shape_text(&db, id, 16.0, "");
        // Empty string still produces a ShapedText (rustybuzz returns empty output)
        if let Some(shaped) = result {
            assert!(shaped.glyphs.is_empty());
            assert!((shaped.total_advance - 0.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn ascii_text_produces_glyphs() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        let shaped = shape_text(&db, id, 16.0, "Hello").unwrap();
        assert_eq!(shaped.glyphs.len(), 5);
        assert!(shaped.total_advance > 0.0);
    }

    #[test]
    fn total_advance_positive() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        let shaped = shape_text(&db, id, 16.0, "The quick brown fox").unwrap();
        assert!(shaped.total_advance > 0.0);
        // Longer text should have larger advance
        let shaped_short = shape_text(&db, id, 16.0, "Hi").unwrap();
        assert!(shaped.total_advance > shaped_short.total_advance);
    }

    #[test]
    fn valid_font_returns_some() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        assert!(shape_text(&db, id, 16.0, "test").is_some());
    }

    // --- M3.5-4: Vertical shaping ---

    #[test]
    fn y_advance_zero_for_horizontal() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        let shaped = shape_text(&db, id, 16.0, "Hello").unwrap();
        // Horizontal shaping: y_advance should be 0 for all glyphs.
        for g in &shaped.glyphs {
            assert!(
                g.y_advance.abs() < f32::EPSILON,
                "horizontal glyph y_advance should be 0, got {}",
                g.y_advance
            );
        }
    }

    #[test]
    fn vertical_shaping_returns_some() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        // shape_text_vertical should produce valid output for ASCII text.
        let result = shape_text_vertical(&db, id, 16.0, "Hello");
        assert!(result.is_some(), "vertical shaping should not fail");
        let shaped = result.unwrap();
        assert_eq!(shaped.glyphs.len(), 5);
    }

    #[test]
    fn vertical_shaping_has_nonzero_total_advance() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        let shaped = shape_text_vertical(&db, id, 16.0, "Hello").unwrap();
        // Total advance (vertical) should be positive (screen-coordinate downward).
        // Note: total_advance for vertical shaping is the sum of y_advances.
        assert!(
            shaped.total_advance > f32::EPSILON,
            "vertical total_advance should be positive, got {}",
            shaped.total_advance
        );
    }

    #[test]
    fn vertical_empty_string() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        let result = shape_text_vertical(&db, id, 16.0, "");
        if let Some(shaped) = result {
            assert!(shaped.glyphs.is_empty());
        }
    }

    // --- text-orientation: sideways ---

    #[test]
    fn sideways_vertical_converts_x_to_y_advance() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        let horiz = shape_text(&db, id, 16.0, "Hello").unwrap();
        let sideways = shape_text_vertical_sideways(&db, id, 16.0, "Hello").unwrap();

        // Same number of glyphs.
        assert_eq!(horiz.glyphs.len(), sideways.glyphs.len());

        // Sideways: x_advance should be 0, y_advance should equal horizontal x_advance.
        for (h, s) in horiz.glyphs.iter().zip(sideways.glyphs.iter()) {
            assert!(
                s.x_advance.abs() < f32::EPSILON,
                "sideways x_advance should be 0, got {}",
                s.x_advance
            );
            assert!(
                (s.y_advance - h.x_advance).abs() < f32::EPSILON,
                "sideways y_advance ({}) should match horizontal x_advance ({})",
                s.y_advance,
                h.x_advance
            );
        }

        // Total advance should match horizontal total.
        assert!(
            (sideways.total_advance - horiz.total_advance).abs() < f32::EPSILON,
            "sideways total ({}) should match horizontal total ({})",
            sideways.total_advance,
            horiz.total_advance
        );
    }

    #[test]
    fn sideways_vertical_empty_string() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        let result = shape_text_vertical_sideways(&db, id, 16.0, "");
        if let Some(shaped) = result {
            assert!(shaped.glyphs.is_empty());
            assert!(shaped.total_advance.abs() < f32::EPSILON);
        }
    }

    #[test]
    fn shape_text_nan_font_size_returns_none() {
        let db = FontDatabase::new();
        let Some(id) = test_font(&db) else {
            return;
        };
        assert!(shape_text(&db, id, f32::NAN, "hello").is_none());
        assert!(shape_text(&db, id, f32::INFINITY, "hello").is_none());
        assert!(shape_text(&db, id, f32::NEG_INFINITY, "hello").is_none());
        assert!(shape_text(&db, id, -1.0, "hello").is_none());
    }
}
