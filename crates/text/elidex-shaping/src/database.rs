//! Font database wrapping [`fontdb`] for font discovery and metric queries.

mod answers;
pub(crate) use answers::Probe;
mod font_data;
mod matcher;

#[cfg(test)]
thread_local! {
    pub(crate) static READS:std::cell::RefCell<Vec<fontdb::ID>>=const{std::cell::RefCell::new(Vec::new())};
}
use font_data::FontFiles;
use linebender_resource_handle::FontData;
use matcher::Index;
use std::sync::{Arc, OnceLock};

/// Wraps [`fontdb::Database`] for font lookup and metric extraction.
pub struct FontDatabase {
    db: Arc<fontdb::Database>,
    index: Arc<Index>,
    files: Arc<FontFiles>,
    pub(crate) shapes: Option<crate::shaping::Memo>,
}

impl std::fmt::Debug for FontDatabase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontDatabase").finish_non_exhaustive()
    }
}

/// Font metrics scaled to pixel units for a given font size.
#[derive(Clone, Copy, Debug)]
pub struct FontMetrics {
    /// Ascent in pixels (positive, above baseline).
    pub ascent: f32,
    /// Descent in pixels (negative, below baseline).
    pub descent: f32,
    /// Line gap in pixels.
    pub line_gap: f32,
}

/// Compute pixel scale factor from a parsed font face and desired font size.
///
/// Returns `None` if `units_per_em` is not a valid `u16` (should not happen
/// for well-formed fonts, since the OpenType spec defines it as `u16`).
pub(crate) fn pixel_scale(face: &rustybuzz::Face, font_size: f32) -> Option<f32> {
    let upem = u16::try_from(face.units_per_em()).ok()?;
    Some(font_size / f32::from(upem))
}

impl FontMetrics {
    pub(crate) fn from_face(face: &rustybuzz::Face<'_>, size: f32) -> Option<Self> {
        let scale = pixel_scale(face, size)?;
        Some(Self {
            ascent: f32::from(face.ascender()) * scale,
            descent: f32::from(face.descender()) * scale,
            line_gap: f32::from(face.line_gap()) * scale,
        })
    }
}

impl FontDatabase {
    /// The system fonts, read once per process.
    ///
    /// Document handles share the font list, matching caches and font files
    /// from this original. Each handle starts with its own empty shaping table.
    /// A font installed later is found after a restart.
    #[must_use]
    pub fn system() -> &'static Arc<Self> {
        static SYSTEM: OnceLock<Arc<FontDatabase>> = OnceLock::new();
        SYSTEM.get_or_init(|| Arc::new(Self::load_system()))
    }

    /// A separate copy of the system fonts, for tests only: other code would read
    /// the fonts again, so it takes [`FontDatabase::system`].
    #[cfg(any(test, feature = "fixtures"))]
    #[must_use]
    pub fn new() -> Self {
        Self::load_system()
    }

    /// Share the immutable font set and start an empty table for one rendering owner.
    #[must_use]
    pub fn for_document(&self) -> Self {
        self.with_shaping_limit(4 * 1024 * 1024)
    }

    /// Allow a larger memory budget for the top-level document while
    /// keeping the per-frame memory limit small.
    #[must_use]
    pub fn for_top_level_document(&self) -> Self {
        self.with_shaping_limit(16 * 1024 * 1024)
    }

    fn with_shaping_limit(&self, limit: usize) -> Self {
        Self {
            db: Arc::clone(&self.db),
            index: Arc::clone(&self.index),
            files: Arc::clone(&self.files),
            shapes: Some(crate::shaping::Memo::new(limit)),
        }
    }

    /// Stop retaining family selections and shaped text even if a layout reader still holds the handle.
    pub fn retire_document(&self) {
        if let Some(memo) = &self.shapes {
            memo.retire();
        }
    }

    /// Maximum retained shaping data for this rendering owner, in bytes.
    #[cfg(any(test, feature = "fixtures"))]
    #[must_use]
    pub fn shaping_limit(&self) -> Option<usize> {
        self.shapes.as_ref().map(|memo| memo.limit)
    }

    /// Successful shaped text reads by this rendering owner.
    #[cfg(any(test, feature = "fixtures"))]
    #[must_use]
    pub fn shaping_hits(&self) -> usize {
        self.shapes.as_ref().map_or(0, crate::shaping::Memo::hits)
    }

    fn load_system() -> Self {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Self::from_db(db)
    }

    fn from_db(mut db: fontdb::Database) -> Self {
        let shared: Vec<_> = db
            .faces()
            .filter(|face| matches!(face.source, fontdb::Source::SharedFile(..)))
            .map(|face| face.id)
            .collect();
        for id in shared {
            db.make_face_data_unshared(id);
        }
        Self {
            index: Arc::new(Index::new(&db)),
            files: Arc::new(FontFiles::new(&db)),
            db: Arc::new(db),
            shapes: None,
        }
    }

    /// Construct an isolated database containing only the supplied fixture font.
    #[cfg(any(test, feature = "fixtures"))]
    #[must_use]
    pub fn from_fixture(data: &[u8]) -> Self {
        Self::from_fixtures(&[data], "")
    }

    /// Load only the declared faces, with an explicit generic serif mapping.
    #[cfg(any(test, feature = "fixtures"))]
    #[must_use]
    pub fn from_fixtures(fonts: &[&[u8]], serif: &str) -> Self {
        let mut db = fontdb::Database::new();
        for bytes in fonts {
            db.load_font_data(bytes.to_vec());
        }
        db.set_serif_family(serif);
        Self::from_db(db)
    }

    /// Returns `true` if the database contains at least one font face.
    #[must_use]
    pub fn has_fonts(&self) -> bool {
        self.db.faces().next().is_some()
    }

    /// Queries for a font matching any of the given family names, weight, and style.
    ///
    /// CSS generic family names (`serif`, `sans-serif`, `monospace`,
    /// `cursive`, `fantasy`) are mapped to the corresponding `fontdb`
    /// generic variants. All other names are treated as specific font
    /// family names.
    ///
    /// `weight` is the CSS font-weight value (100-900). Pass `400` for normal.
    /// `style` is the fontdb style (Normal, Italic, Oblique).
    ///
    /// Returns the first match found, or `None` if no font matches.
    #[must_use]
    pub fn query(
        &self,
        families: &[&str],
        weight: u16,
        style: fontdb::Style,
    ) -> Option<fontdb::ID> {
        families.iter().find_map(|&name| {
            let select = || self.index.family(&self.db, name, weight, style);
            match &self.shapes {
                Some(memo) => memo.family(name, weight, style, select),
                None => select(),
            }
        })
    }

    /// Check whether the font with the given ID contains a glyph for `ch`.
    #[must_use]
    pub fn has_glyph(&self, id: fontdb::ID, ch: char) -> bool {
        self.probe_face(id, |face| face.has(ch, None))
            .unwrap_or(false)
    }

    /// Returns pixel-scaled font metrics for the given font and size.
    ///
    /// Pixel conversion: `pixel = design_units * font_size / units_per_em`
    #[must_use]
    pub fn font_metrics(&self, id: fontdb::ID, font_size: f32) -> Option<FontMetrics> {
        FontMetrics::from_face(self.face(id)?, font_size)
    }

    pub(crate) fn face(&self, id: fontdb::ID) -> Option<&rustybuzz::Face<'_>> {
        self.files.selected(&self.db, id)
    }

    /// The face's font file and its index in it, for painting.
    ///
    /// The file is read at most once per database. Faces of one file share one
    /// [`Blob`](linebender_resource_handle::Blob), so its id identifies the contents.
    /// Returns `None` if the ID is invalid or the file could not be read.
    #[must_use]
    pub fn font_data(&self, id: fontdb::ID) -> Option<FontData> {
        let (file, index) = self.files.get(&self.db, id)?;
        Some(FontData::new(file.clone(), index))
    }

    /// The same file as [`font_data`](Self::font_data), borrowed: from the
    /// [`system`](Self::system) database it lives as long as the process.
    #[must_use]
    pub fn font_file(&self, id: fontdb::ID) -> Option<(&[u8], u32)> {
        let (file, index) = self.files.get(&self.db, id)?;
        Some((file.data(), index))
    }

    /// Borrow the same file as painting for a selected face.
    ///
    /// The callback receives the font binary data and the face index within the
    /// font collection. Returns `None` for an invalid ID or unreadable file.
    #[must_use]
    pub fn with_face_data<R>(&self, id: fontdb::ID, f: impl FnOnce(&[u8], u32) -> R) -> Option<R> {
        // Tests also detect shaping paths that bypass the prepared face.
        #[cfg(test)]
        READS.with_borrow_mut(|ids| ids.push(id));
        let (data, index) = self.font_file(id)?;
        Some(f(data, index))
    }

    /// Inspect a candidate without retaining the files of every fallback.
    pub(crate) fn probe_face<R>(
        &self,
        id: fontdb::ID,
        f: impl FnMut(&mut Probe<'_, '_>) -> Option<R>,
    ) -> Option<R> {
        self.files.probe(&self.db, id, false, f)
    }
}

/// Convert [`elidex_plugin::FontStyle`] to [`fontdb::Style`].
///
/// CSS Fonts 4 §5.2 style matching happens in the family index.
#[must_use]
pub fn to_fontdb_style(fs: elidex_plugin::FontStyle) -> fontdb::Style {
    match fs {
        elidex_plugin::FontStyle::Normal => fontdb::Style::Normal,
        elidex_plugin::FontStyle::Italic => fontdb::Style::Italic,
        elidex_plugin::FontStyle::Oblique => fontdb::Style::Oblique,
    }
}

#[cfg(any(test, feature = "fixtures"))]
impl Default for FontDatabase {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_thread_gets_the_same_system_database() {
        let here = FontDatabase::system();
        let there = std::thread::spawn(FontDatabase::system).join().unwrap();
        assert!(Arc::ptr_eq(here, there));
    }

    #[test]
    fn new_does_not_panic() {
        let _db = FontDatabase::new();
    }

    #[test]
    fn nonexistent_font_returns_none() {
        let db = FontDatabase::new();
        assert!(db
            .query(
                &["__nonexistent_font_family_12345__"],
                400,
                fontdb::Style::Normal
            )
            .is_none());
    }

    #[test]
    fn query_system_font() {
        let db = FontDatabase::new();
        let Some(id) = db.query(crate::TEST_FONT_FAMILIES, 400, fontdb::Style::Normal) else {
            // CI environment may not have fonts installed
            return;
        };
        // If we found a font, metrics should also work
        let metrics = db.font_metrics(id, 16.0);
        assert!(metrics.is_some());
    }

    #[test]
    fn font_metrics_pixel_scaling() {
        let db = FontDatabase::new();
        let Some(id) = db.query(crate::TEST_FONT_FAMILIES, 400, fontdb::Style::Normal) else {
            return;
        };
        let metrics = db.font_metrics(id, 16.0).unwrap();
        // Ascent should be positive
        assert!(metrics.ascent > 0.0);
        // Descent should be negative (below baseline)
        assert!(metrics.descent < 0.0);
    }

    #[test]
    fn query_with_bold_weight() {
        let db = FontDatabase::new();
        // Bold font query (weight 700) should also succeed.
        let Some(_id) = db.query(crate::TEST_FONT_FAMILIES, 700, fontdb::Style::Normal) else {
            // Some CI environments may not have bold variants.
            return;
        };
    }

    #[test]
    fn query_with_normal_weight() {
        let db = FontDatabase::new();
        // Normal weight (400) is the standard default.
        // If any font is available at all, 400 should work.
        let Some(_id) = db.query(crate::TEST_FONT_FAMILIES, 400, fontdb::Style::Normal) else {
            return;
        };
    }

    #[test]
    fn query_with_italic_style() {
        let db = FontDatabase::new();
        // Italic query should succeed (fontdb falls back to closest match).
        let Some(_id) = db.query(crate::TEST_FONT_FAMILIES, 400, fontdb::Style::Italic) else {
            return;
        };
    }

    #[test]
    fn has_glyph_ascii() {
        let db = FontDatabase::new();
        let Some(id) = db.query(crate::TEST_FONT_FAMILIES, 400, fontdb::Style::Normal) else {
            return;
        };
        // ASCII 'A' should be present in any system font.
        assert!(db.has_glyph(id, 'A'));
    }
}
