//! Fonts for the characters of the browser's own UI that egui's fonts lack.
//!
//! egui draws with the fonts it bundles (Latin, Greek, Cyrillic, emoji) and
//! shows a box for any other character. The font for such a character is chosen
//! as for page text, from the same database. It is added when the character is
//! first drawn, so a script that never appears costs nothing.

use std::collections::HashSet;

use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use egui::epaint::ClippedShape;
use egui::{FontData, FontFamily, Shape};
use elidex_text::{FontDatabase, FontId, FontStyle, ShapeAxis, TextMeasureParams};

#[derive(Default)]
pub(super) struct ChromeFonts {
    /// Characters already looked up, found or not. Each is looked up once.
    seen: HashSet<char>,
    added: HashSet<FontId>,
    fonts: Option<FontDatabase>,
}

impl ChromeFonts {
    /// Give egui a font for each character in `shapes` that it cannot draw.
    ///
    /// Returns whether a font was added. egui uses it from the next frame, so the
    /// caller then draws one more.
    pub(super) fn add_missing(
        &mut self,
        ctx: &egui::Context,
        shapes: &[ClippedShape],
        database: impl Fn() -> &'static FontDatabase,
    ) -> bool {
        let mut missing = Vec::new();
        ctx.fonts_mut(|fonts| {
            for_each_char(
                shapes.iter().map(|clipped| &clipped.shape),
                &mut |font, c| {
                    if !fonts.has_glyph(font, c) && self.seen.insert(c) {
                        missing.push(c);
                    }
                },
            );
        });
        let mut added = false;
        for c in missing {
            let db = database();
            let fonts = self.fonts.get_or_insert_with(|| db.for_document());
            let Some(id) = font_for(fonts, c) else {
                continue;
            };
            if !self.added.insert(id) {
                continue;
            }
            let Some((file, index)) = db.font_file(id) else {
                continue;
            };
            let mut data = FontData::from_static(file);
            data.index = index;
            let families = [FontFamily::Proportional, FontFamily::Monospace]
                .map(|family| InsertFontFamily {
                    family,
                    priority: FontPriority::Lowest,
                })
                .into();
            ctx.add_font(FontInsert::new(&format!("system {id}"), data, families));
            added = true;
        }
        added
    }
}

/// Call `f` for each visible character of the text in `shapes`, with its font.
fn for_each_char<'a>(
    shapes: impl Iterator<Item = &'a Shape>,
    f: &mut impl FnMut(&egui::FontId, char),
) {
    for shape in shapes {
        match shape {
            Shape::Vec(children) => for_each_char(children.iter(), f),
            Shape::Text(text) => {
                let job = &text.galley.job;
                for section in &job.sections {
                    for c in job.text[section.byte_range.clone()].chars() {
                        if !c.is_control() {
                            f(&section.format.font_id, c);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// The font page text in `sans-serif` would use for `c`, if one has it.
fn font_for(db: &FontDatabase, c: char) -> Option<FontId> {
    let params = TextMeasureParams {
        families: &["sans-serif"],
        font_size: 16.0,
        weight: 400,
        style: FontStyle::Normal,
        letter_spacing: 0.0,
        word_spacing: 0.0,
    };
    let shaped = elidex_text::shape_runs(
        db,
        &params,
        c.encode_utf8(&mut [0; 4]),
        ShapeAxis::Horizontal,
    )?;
    let run = shaped.runs.first()?;
    run.glyphs
        .first()
        .is_some_and(|glyph| glyph.glyph_id != 0)
        .then_some(run.font_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KANA: &[u8] = include_bytes!("../../../../text/elidex-shaping/tests/fixtures/kana.ttf");

    fn fixture() -> &'static FontDatabase {
        Box::leak(Box::new(FontDatabase::from_fixture(KANA)))
    }

    #[test]
    fn repeated_character_uses_the_same_shape() {
        let db = fixture();
        let fonts = db.for_document();
        let id = font_for(&fonts, '漢').unwrap();
        assert_eq!(fonts.shaping_hits(), 0);
        assert_eq!(font_for(&fonts, '漢'), Some(id));
        assert_eq!(fonts.shaping_hits(), 1);
        assert!(db.font_file(id).is_some());
    }

    fn draw(ctx: &egui::Context, text: &str) -> Vec<ClippedShape> {
        ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.label(text);
        })
        .shapes
    }

    fn can_draw(ctx: &egui::Context, text: &str) -> bool {
        [FontFamily::Proportional, FontFamily::Monospace]
            .into_iter()
            .all(|family| {
                ctx.fonts_mut(|fonts| fonts.has_glyphs(&egui::FontId::new(14.0, family), text))
            })
    }

    #[test]
    fn a_missing_character_is_drawn_in_the_next_frame() {
        let ctx = egui::Context::default();
        let mut fonts = ChromeFonts::default();
        let db = fixture();
        let shapes = draw(&ctx, "title 漢");
        assert!(!can_draw(&ctx, "漢"), "egui's own fonts lack it");
        assert!(fonts.add_missing(&ctx, &shapes, || db));
        let shapes = draw(&ctx, "title 漢");
        assert!(can_draw(&ctx, "title 漢"));
        assert!(!fonts.add_missing(&ctx, &shapes, || db));
    }

    #[test]
    fn a_character_no_font_has_is_looked_up_once() {
        let ctx = egui::Context::default();
        let mut fonts = ChromeFonts::default();
        let db = fixture();
        let calls = std::cell::Cell::new(0);
        for _ in 0..3 {
            let shapes = draw(&ctx, "\u{20b9f}\u{20b9f}");
            let added = fonts.add_missing(&ctx, &shapes, || {
                calls.set(calls.get() + 1);
                db
            });
            assert!(!added);
        }
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn text_egui_can_draw_does_not_open_the_database() {
        let ctx = egui::Context::default();
        let shapes = draw(&ctx, "https://example.com/ \u{2014} Страница");
        assert!(!ChromeFonts::default().add_missing(&ctx, &shapes, || unreachable!()));
    }
}
