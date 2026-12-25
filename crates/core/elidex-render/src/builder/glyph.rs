//! Glyph placement helpers.

use elidex_plugin::Point;
use elidex_text::{FontDatabase, ShapedTextWithFonts};

use crate::display_list::{DisplayItem, DisplayList, GlyphEntry};

/// Sanitize a float value: replace NaN/infinity with `0.0`.
#[inline]
fn sanitize_float(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

/// Emit visual runs on one baseline. The shaper already applied spacing
/// across cluster and face boundaries. Keep the pen relative to the origin
/// so alignment does not change rounding at each successive glyph.
pub(super) fn emit_horizontal(
    shaped: &ShapedTextWithFonts,
    origin: Point,
    font_size: f32,
    color: elidex_plugin::CssColor,
    font_db: &FontDatabase,
    dl: &mut DisplayList,
) {
    let y = sanitize_float(origin.y);
    let mut pen = 0.0;
    for run in &shaped.runs {
        let glyphs = run
            .glyphs
            .iter()
            .map(|glyph| {
                let x = pen + glyph.x_offset;
                pen += glyph.x_advance;
                GlyphEntry {
                    glyph_id: u32::from(glyph.glyph_id),
                    position: Point::new(origin.x + x, y - glyph.y_offset),
                }
            })
            .collect();
        if let Some(font) = font_db.font_data(run.font_id) {
            dl.push(DisplayItem::Text {
                glyphs,
                font,
                font_size,
                color,
            });
        }
    }
}

/// Place shaped glyphs vertically (top-to-bottom), advancing `cursor_y`.
///
/// Each glyph is positioned at `(center_x + x_offset, cursor_y + y_offset)` and
/// the cursor advances by `y_advance`. Used for vertical writing modes.
#[must_use]
pub(crate) fn place_glyphs_vertical(
    shaped_glyphs: &[elidex_text::ShapedGlyph],
    center_x: f32,
    cursor_y: &mut f32,
) -> Vec<GlyphEntry> {
    // Sanitize: NaN/infinity would corrupt glyph coordinates.
    let cx = sanitize_float(center_x);
    let mut glyphs = Vec::with_capacity(shaped_glyphs.len());
    for glyph in shaped_glyphs {
        let x = cx + glyph.x_offset;
        let y = *cursor_y + glyph.y_offset;
        glyphs.push(GlyphEntry {
            glyph_id: u32::from(glyph.glyph_id),
            position: Point::new(x, y),
        });
        *cursor_y += glyph.y_advance;
    }
    glyphs
}

/// Convert a `Vec<String>` of font family names to a `Vec<&str>` for font queries.
#[must_use]
pub(crate) fn families_as_refs(families: &[String]) -> Vec<&str> {
    families.iter().map(String::as_str).collect()
}
