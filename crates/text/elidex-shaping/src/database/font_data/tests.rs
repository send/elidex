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

fn two_files(first: &TempFont, second: &TempFont) -> FontDatabase {
    let mut db = fontdb::Database::new();
    db.load_font_file(&first.0).unwrap();
    db.load_font_file(&second.0).unwrap();
    FontDatabase::from_db(db)
}

fn shape(db: &FontDatabase, families: &[&str], text: &str) -> crate::ShapedTextWithFonts {
    let params = crate::TextMeasureParams {
        families,
        font_size: 16.,
        weight: 400,
        style: crate::FontStyle::Normal,
        letter_spacing: 0.,
        word_spacing: 0.,
    };
    crate::shape_runs(db, &params, text, crate::ShapeAxis::Horizontal).unwrap()
}

fn slot(db: &FontDatabase, id: fontdb::ID) -> &super::Slot {
    &db.files.slots[db.files.slot_of[&id].file]
}

#[test]
fn reading_the_file_first_does_not_publish_a_malformed_face() {
    let file = TempFont::new("malformed-file", LATIN);
    let db = file_database(&file.0);
    let id = ids(&db)[0];
    std::fs::write(&file.0, b"invalid").unwrap();
    assert!(db.font_file(id).is_none());
    std::fs::write(&file.0, LATIN).unwrap();
    assert!(db.font_metrics(id, 16.).is_some());
    assert_eq!(db.font_file(id), Some((LATIN, 0)));
}

#[test]
fn a_repaired_second_candidate_is_not_filtered_by_an_empty_page_summary() {
    let latin = TempFont::new("repair-first", LATIN);
    let kana = TempFont::new("repair-second", KANA);
    let db = two_files(&latin, &kana).for_document();
    let families = &["Straße Å", "Kana"];
    std::fs::write(&kana.0, b"invalid").unwrap();
    assert_eq!(shape(&db, families, "あ").runs[0].glyphs[0].glyph_id, 0);
    std::fs::write(&kana.0, KANA).unwrap();
    let run = shape(&db, families, "あ").runs.remove(0);
    assert_eq!(run.font_id, ids(&db)[1]);
    assert_ne!(run.glyphs[0].glyph_id, 0);
}

use std::sync::atomic::Ordering::Relaxed;

#[test]
fn repeated_questions_in_a_populated_page_do_not_reopen_the_file() {
    let file = TempFont::new("hole", LATIN);
    let db = file_database(&file.0);
    let id = ids(&db)[0];
    assert!(db.has_glyph(id, 'A'));
    assert!(!db.has_glyph(id, '\0'));
    let candidate = slot(&db, id);
    assert_eq!(candidate.maps.load(Relaxed), 2);
    assert!(db.has_glyph(id, 'A'));
    assert!(!db.has_glyph(id, '\0'));
    assert_eq!(candidate.maps.load(Relaxed), 2);
    assert_eq!(candidate.reads.load(Relaxed), 0);
}

fn table_offset(font: &[u8], tag: [u8; 4]) -> usize {
    let record = font[12..]
        .as_chunks::<16>()
        .0
        .iter()
        .find(|t| t[..4] == tag)
        .unwrap();
    u32::from_be_bytes(record[8..12].try_into().unwrap()) as usize
}

#[test]
fn malformed_first_face_is_never_read_in_full() {
    let mut broken = LATIN.to_vec();
    let at = table_offset(&broken, *b"head") + 18;
    broken[at..at + 2].fill(0);
    let latin = TempFont::new("broken-head", &broken);
    let kana = TempFont::new("sound", KANA);
    let db = two_files(&latin, &kana);
    let list = ids(&db);
    let run = || shape(&db, &["Straße Å", "Kana"], "A");
    for _ in 0..2 {
        assert_eq!(run().first_face, list[1]);
    }
    assert_eq!(slot(&db, list[0]).reads.load(Relaxed), 0);
    std::fs::write(&latin.0, LATIN).unwrap();
    assert_eq!(run().first_face, list[0]);
    assert_eq!(slot(&db, list[0]).reads.load(Relaxed), 1);
}

#[test]
fn changed_collection_is_excluded_for_all_indices_even_after_restoration() {
    let mut wider = LATIN.to_vec();
    let at = table_offset(&wider, *b"hmtx") + 4;
    wider[at..at + 2].copy_from_slice(&900_u16.to_be_bytes());
    let original = collection(LATIN);
    for rename in [true, false] {
        let latin = TempFont::new("changed-collection", &original);
        let kana = TempFont::new("chosen", KANA);
        let db = two_files(&kana, &latin);
        let list = ids(&db);
        let missing = || shape(&db, &["Kana", "Straße Å"], "語");
        let old = missing();
        assert!(db.has_glyph(list[1], 'A'));
        let mut changed = collection(&wider);
        if rename {
            let replacement = TempFont::new("replacement", &changed);
            #[cfg(unix)]
            std::fs::File::options()
                .write(true)
                .open(&replacement.0)
                .unwrap()
                .set_modified(latin.0.metadata().unwrap().modified().unwrap())
                .unwrap();
            #[cfg(not(unix))]
            std::fs::OpenOptions::new()
                .write(true)
                .open(&replacement.0)
                .unwrap()
                .set_len(changed.len() as u64 + 1)
                .unwrap();
            std::fs::rename(&replacement.0, &latin.0).unwrap();
        } else {
            changed.push(0);
            std::fs::write(&latin.0, &changed).unwrap();
        }
        let again = missing();
        assert_eq!(old.first_face, again.first_face);
        assert_eq!(old.runs[0].glyphs, again.runs[0].glyphs);
        assert_eq!(old.total_advance, again.total_advance);
        assert!(db.font_data(list[2]).is_none());
        assert!(!db.has_glyph(list[1], 'A'));
        let fresh = file_database(&latin.0);
        let before = FontDatabase::from_fixtures(&[LATIN], "Straße Å");
        assert_ne!(
            shape(&fresh, &["Straße Å"], "A").total_advance,
            shape(&before, &["Straße Å"], "A").total_advance
        );
        assert_eq!(
            &fresh.font_file(ids(&fresh)[0]).unwrap().0[..changed.len()],
            changed
        );
        std::fs::write(&latin.0, &original).unwrap();
        assert!(db.font_metrics(list[1], 16.).is_none());
        assert_eq!(slot(&db, list[1]).reads.load(Relaxed), 0);
    }
}

#[test]
fn concurrent_first_queries_share_one_mapping_and_one_answer() {
    let file = TempFont::new("first-query", &collection(LATIN));
    let db = file_database(&file.0);
    let list = ids(&db);
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let query = || {
            start.wait();
            db.has_glyph(list[0], 'A')
        };
        let other = scope.spawn(query);
        assert!(query());
        assert!(other.join().unwrap());
    });
    assert_eq!(slot(&db, list[0]).maps.load(Relaxed), 1);
    std::thread::scope(|scope| {
        let guard = slot(&db, list[0]).cold.lock().unwrap();
        let sibling = scope.spawn(|| {
            start.wait();
            db.has_glyph(list[1], 'B')
        });
        start.wait();
        std::fs::write(&file.0, KANA).unwrap();
        drop(guard);
        assert!(!sibling.join().unwrap());
    });
    assert!(!db.has_glyph(list[0], 'A'));
}

// Give the two partial matches distinct family names without changing cmap.
fn renamed(data: &[u8], letter: u8) -> Vec<u8> {
    let mut font = data.to_vec();
    let family: Vec<_> = "Straße Å"
        .encode_utf16()
        .flat_map(u16::to_be_bytes)
        .collect();
    for at in 0..font.len() - family.len() {
        if font[at..].starts_with(&family) {
            font[at + 1] = letter;
        }
    }
    font
}

#[test]
fn losing_the_nfc_winner_restores_the_earliest_partial_match() {
    let metrics = TempFont::new("metrics", KANA);
    let partial = TempFont::new(
        "partial",
        &renamed(
            include_bytes!("../../../tests/fixtures/alternate.ttf"),
            b'P',
        ),
    );
    let winner = TempFont::new("nfc", LATIN);
    let later = TempFont::new(
        "later",
        &renamed(include_bytes!("../../../tests/fixtures/medium.ttf"), b'L'),
    );
    let mut fonts = fontdb::Database::new();
    for file in [&metrics, &partial, &winner, &later] {
        fonts.load_font_file(&file.0).unwrap();
    }
    let db = FontDatabase::from_db(fonts);
    let list = ids(&db);
    let path = winner.0.clone();
    *slot(&db, list[2]).after_read.lock().unwrap() = Some(Box::new(move || {
        std::fs::write(path, KANA).unwrap();
    }));
    for _ in 0..2 {
        let actual = shape(
            &db,
            &["Kana", "Ptraße Å", "Straße Å", "Ltraße Å"],
            "A\u{30a}",
        );
        assert_eq!(actual.first_face, list[0]);
        assert_eq!(actual.runs[0].font_id, list[1]);
    }
    assert_eq!(slot(&db, list[2]).reads.load(Relaxed), 1);
    assert!(db.font_file(list[2]).is_none());
    assert_eq!(slot(&db, list[3]).reads.load(Relaxed), 0);
}

#[test]
fn a_cached_candidate_cannot_be_adopted_after_replacement() {
    let first = TempFont::new("first-cached", LATIN);
    let next = TempFont::new("next-cached", KANA);
    let db = two_files(&first, &next);
    let id = ids(&db)[1];
    assert!(db.may_cover(id, 'あ'));
    assert!(db.has_glyph(id, 'あ'));
    let mut replacement = KANA.to_vec();
    replacement.push(0);
    std::fs::write(&next.0, replacement).unwrap();
    let fresh = file_database(&next.0);
    assert!(fresh.has_glyph(ids(&fresh)[0], 'あ'));
    for _ in 0..2 {
        let actual = shape(&db, &["Straße Å", "Kana"], "あ");
        assert_eq!(actual.runs[0].font_id, actual.first_face);
        assert_eq!(actual.runs[0].glyphs[0].glyph_id, 0);
    }
    assert_eq!(slot(&db, id).reads.load(Relaxed), 0);
    assert!(!db.has_glyph(id, 'あ'));
}

#[test]
fn a_full_database_keeps_old_answers_and_rechecks_new_pages() {
    let file = TempFont::new("bounded", LATIN);
    let db = file_database(&file.0);
    let id = ids(&db)[0];
    let candidate = slot(&db, id);
    assert!(db.has_glyph(id, 'A'));
    db.files.remaining.store(0, Relaxed);
    for _ in 0..2 {
        assert!(db.has_glyph(id, 'A'));
        assert!(!db.has_glyph(id, 'あ'));
    }
    assert_eq!(candidate.maps.load(Relaxed), 3);
    std::fs::write(&file.0, KANA).unwrap();
    assert!(db.has_glyph(id, 'A'));
    assert!(!db.has_glyph(id, 'あ'));
    assert!(!db.has_glyph(id, 'A'));
    assert_eq!(candidate.maps.load(Relaxed), 3);
}

#[test]
fn selectors_do_not_alias_ordinary_answers() {
    let file = TempFont::new("selectors", KANA);
    let db = file_database(&file.0);
    let id = ids(&db)[0];
    let expected = rustybuzz::ttf_parser::Face::parse(KANA, 0).unwrap();
    for _ in 0..2 {
        for selector in ['\u{fe0e}', '\u{fe0f}', '\u{e0100}'] {
            assert_eq!(
                db.probe_face(id, |face| face.has('❤', Some(selector))),
                Some(expected.glyph_variation_index('❤', selector).is_some())
            );
        }
        assert!(db.has_glyph(id, '❤'));
    }
    assert_eq!(slot(&db, id).maps.load(Relaxed), 4);
}

#[test]
fn interrupted_probe_cannot_mix_unpublished_answers_with_another_file() {
    for select_first in [false, true] {
        let file = TempFont::new("interrupted", &collection(LATIN));
        let db = file_database(&file.0);
        let list = ids(&db);
        let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            db.probe_face::<()>(list[0], |face| {
                assert!(face.has('A', None)?);
                panic!("interrupt before checking the stamp");
            })
        }));
        assert!(interrupted.is_err());
        let remaining = db.files.remaining.load(Relaxed);
        assert!(remaining < super::DATABASE_LIMIT);
        std::fs::write(&file.0, collection(KANA)).unwrap();
        if select_first {
            assert!(db.font_file(list[1]).is_none());
        }
        assert!(!db.has_glyph(list[0], 'A'));
        assert!(!db.has_glyph(list[1], 'あ'));
        assert!(db.font_file(list[1]).is_none());
        assert_eq!(db.files.remaining.load(Relaxed), remaining);
        assert_eq!(slot(&db, list[0]).reads.load(Relaxed), 0);
    }
}
