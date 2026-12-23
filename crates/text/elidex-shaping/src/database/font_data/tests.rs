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
    assert!(db.font_data(id).is_none());
    std::fs::write(&file.0, LATIN).unwrap();
    assert!(db.font_data(id).is_none());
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
