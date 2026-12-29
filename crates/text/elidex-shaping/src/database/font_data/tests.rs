use std::path::{Path, PathBuf};

use crate::FontDatabase;

const LATIN: &[u8] = include_bytes!("../../../tests/fixtures/latin.ttf");
const KANA: &[u8] = include_bytes!("../../../tests/fixtures/kana.ttf");

/// A two-face collection whose faces share the tables of `font`.
fn collection(font: &[u8]) -> Vec<u8> {
    const HEADER: u32 = 20;
    let mut out = b"ttcf".to_vec();
    for word in [0x0001_0000, 2, HEADER, HEADER] {
        out.extend_from_slice(&u32::to_be_bytes(word));
    }
    let start = out.len();
    out.extend_from_slice(font);
    let tables = u16::from_be_bytes([font[4], font[5]]);
    for table in 0..usize::from(tables) {
        // Table offsets count from the start of the file.
        let at = start + 12 + 16 * table + 8;
        let offset = u32::from_be_bytes(out[at..at + 4].try_into().unwrap()) + HEADER;
        out[at..at + 4].copy_from_slice(&offset.to_be_bytes());
    }
    out
}

struct TempFont(PathBuf);

impl TempFont {
    fn new(name: &str, data: &[u8]) -> Self {
        let path =
            std::env::temp_dir().join(format!("elidex-shaping-{}-{name}.ttf", std::process::id()));
        std::fs::write(&path, data).unwrap();
        Self(path)
    }
}

impl Drop for TempFont {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn file_database(path: &Path) -> FontDatabase {
    let mut db = fontdb::Database::new();
    db.load_font_file(path).unwrap();
    FontDatabase::from_db(db)
}

fn ids(db: &FontDatabase) -> Vec<fontdb::ID> {
    db.db.faces().map(|face| face.id).collect()
}

#[test]
fn faces_of_one_file_share_one_blob() {
    let data = collection(LATIN);
    let file = TempFont::new("collection", &data);
    for db in [
        file_database(&file.0),
        FontDatabase::from_fixtures(&[&data], ""),
    ] {
        let ids = ids(&db);
        assert_eq!(ids.len(), 2);
        let first = db.font_data(ids[0]).unwrap();
        let second = db.font_data(ids[1]).unwrap();
        assert_eq!((first.index, second.index), (0, 1));
        assert_eq!(first.data.id(), second.data.id());
        assert_eq!(first.data.data(), data.as_slice());
        assert_eq!(
            db.with_face_data(ids[1], |bytes, index| (
                std::ptr::eq(bytes, first.data.data()),
                index
            )),
            Some((true, 1))
        );
    }
}

#[test]
fn separate_fonts_have_separate_blobs() {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "");
    let ids = ids(&db);
    let latin = db.font_data(ids[0]).unwrap();
    let kana = db.font_data(ids[1]).unwrap();
    assert_ne!(latin.data.id(), kana.data.id());
    assert_eq!(latin.data.data(), LATIN);
    assert_eq!(kana.data.data(), KANA);
}

#[test]
fn a_failed_read_is_remembered() {
    let file = TempFont::new("gone", LATIN);
    let db = file_database(&file.0);
    let id = ids(&db)[0];
    std::fs::remove_file(&file.0).unwrap();
    assert_eq!(db.with_face_data(id, |_, _| ()), None);
    assert!(db.font_metrics(id, 16.).is_none());
    assert!(!db.has_glyph(id, 'A'));
    assert!(db.font_data(id).is_none());
    std::fs::write(&file.0, LATIN).unwrap();
    assert_eq!(db.with_face_data(id, |_, _| ()), None);
    assert!(db.font_data(id).is_none());
}

/// The width of a text must not change while the database lives, so a candidate that could not
/// be read stays out also when its file is back.
#[test]
fn a_candidate_that_could_not_be_read_is_not_tried_again() {
    use crate::{shape_runs, FontStyle, ShapeAxis, TextMeasureParams};
    let [first, second] = ["first", "second"].map(|name| TempFont::new(name, LATIN));
    let mut fonts = fontdb::Database::new();
    fonts.load_font_file(&first.0).unwrap();
    fonts.load_font_file(&second.0).unwrap();
    let db = FontDatabase::from_db(fonts);
    let params = TextMeasureParams {
        families: &["Straße Å"],
        font_size: 16.,
        weight: 400,
        style: FontStyle::Normal,
        letter_spacing: 0.,
        word_spacing: 0.,
    };
    let candidate = db.query(params.families, 400, FontStyle::Normal).unwrap();
    let file = [&first, &second][usize::from(candidate != ids(&db)[0])];
    let selected = |db: &FontDatabase| {
        let shaped = shape_runs(db, &params, "A", ShapeAxis::Horizontal);
        shaped.map(|shaped| shaped.first_face)
    };
    std::fs::remove_file(&file.0).unwrap();
    let without = selected(&db);
    assert_ne!(without, Some(candidate), "control: it could not be read");
    std::fs::write(&file.0, LATIN).unwrap();
    assert_eq!(selected(&db), without);
    assert!(!db.has_glyph(candidate, 'A'));

    let mut fonts = fontdb::Database::new();
    fonts.load_font_file(&file.0).unwrap();
    let new = FontDatabase::from_db(fonts);
    assert!(
        new.has_glyph(ids(&new)[0], 'A'),
        "control: a new database reads it"
    );
}

#[test]
fn shaping_keeps_the_file_for_glyphs_metrics_and_painting() {
    let file = TempFont::new("shaping", LATIN);
    let db = file_database(&file.0);
    let id = ids(&db)[0];
    let shape = || crate::shape_text(&db, id, 16., "A").unwrap();
    let first = shape();
    std::fs::remove_file(&file.0).unwrap();
    assert!(db.has_glyph(id, 'A'));
    assert!(db.font_metrics(id, 16.).is_some());
    assert_eq!(db.font_file(id), Some((LATIN, 0)));
    assert_eq!(shape().total_advance, first.total_advance);
}

#[test]
fn contents_are_freed_with_the_database_and_the_last_user() {
    let file = TempFont::new("freed", LATIN);
    for db in [file_database(&file.0), FontDatabase::from_fixture(LATIN)] {
        let font = db.font_data(ids(&db)[0]).unwrap();
        let weak = font.data.downgrade();
        drop(db);
        assert!(weak.upgrade().is_some());
        drop(font);
        assert!(weak.upgrade().is_none());
    }
}

#[test]
fn missing_character_retains_only_the_selected_file() {
    use crate::{shape_runs, FontStyle, ShapeAxis, TextMeasureParams};
    let latin = TempFont::new("missing-latin", LATIN);
    let kana = TempFont::new("missing-kana", KANA);
    let mut fonts = fontdb::Database::new();
    fonts.load_font_file(&latin.0).unwrap();
    fonts.load_font_file(&kana.0).unwrap();
    let db = FontDatabase::from_db(fonts);
    let params = TextMeasureParams {
        families: &["Kana"],
        font_size: 16.,
        weight: 400,
        style: FontStyle::Normal,
        letter_spacing: 0.,
        word_spacing: 0.,
    };
    let unused = db.query(&["Straße Å"], 400, FontStyle::Normal).unwrap();
    assert!(db.has_glyph(unused, 'A'));
    let shaped = shape_runs(&db, &params, "語", ShapeAxis::Horizontal).unwrap();
    assert_eq!(shaped.runs[0].glyphs[0].glyph_id, 0);
    assert_ne!(shaped.first_face, unused);
    std::fs::remove_file(&latin.0).unwrap();
    std::fs::remove_file(&kana.0).unwrap();
    assert!(db.font_file(unused).is_none());
    assert_eq!(db.font_file(shaped.first_face), Some((KANA, 0)));
}

#[test]
fn selected_faces_are_shared_across_sizes_and_repeated_shaping() {
    use crate::database::READS;
    use crate::{shape_runs, FontStyle, ShapeAxis, TextMeasureParams};
    fn shared<T: Send + Sync>() {}
    shared::<super::ParsedFace>();
    shared::<FontDatabase>();
    let latin = TempFont::new("warm-latin", LATIN);
    let kana = TempFont::new("warm-kana", KANA);
    let mut fonts = fontdb::Database::new();
    fonts.load_font_file(&latin.0).unwrap();
    fonts.load_font_file(&kana.0).unwrap();
    let db = FontDatabase::from_db(fonts);
    let params = TextMeasureParams {
        families: &["Straße Å", "Kana"],
        font_size: 16.,
        weight: 400,
        style: FontStyle::Normal,
        letter_spacing: 0.,
        word_spacing: 0.,
    };
    let shape = || shape_runs(&db, &params, "Aあ", ShapeAxis::Horizontal).unwrap();
    super::PARSES.with_borrow_mut(Vec::clear);
    let first = shape();
    assert_eq!(first.runs.len(), 2);
    super::PARSES.with_borrow(|parsed| {
        assert_eq!(parsed, &[first.runs[0].font_id, first.runs[1].font_id]);
    });
    READS.with_borrow_mut(Vec::clear);
    for (run, ch) in first.runs.iter().zip(['A', 'あ']) {
        assert!(db.has_glyph(run.font_id, ch));
        assert!(db.font_metrics(run.font_id, 20.).is_some());
        assert!(crate::shape_text(&db, run.font_id, 32., &ch.to_string()).is_some());
    }
    let second = shape();
    assert_eq!(first.total_advance, second.total_advance);
    assert_eq!(first.runs[0].glyphs, second.runs[0].glyphs);
    super::PARSES.with_borrow(|parsed| {
        assert_eq!(parsed, &[first.runs[0].font_id, first.runs[1].font_id]);
    });
    assert!(READS.with_borrow(Vec::is_empty));
}

#[test]
fn a_malformed_candidate_does_not_pin_the_broken_file() {
    use crate::{shape_runs, FontStyle, ShapeAxis, TextMeasureParams};
    let file = TempFont::new("malformed", LATIN);
    let db = file_database(&file.0);
    let params = TextMeasureParams {
        families: &["Straße Å"],
        font_size: 16.,
        weight: 400,
        style: FontStyle::Normal,
        letter_spacing: 0.,
        word_spacing: 0.,
    };
    let shape = || shape_runs(&db, &params, "A", ShapeAxis::Horizontal);
    std::fs::write(&file.0, b"not a font").unwrap();
    assert!(shape().is_none());
    std::fs::write(&file.0, LATIN).unwrap();
    let result = shape().unwrap();
    assert_ne!(result.runs[0].glyphs[0].glyph_id, 0);
    assert_eq!(db.font_file(result.first_face), Some((LATIN, 0)));
}
