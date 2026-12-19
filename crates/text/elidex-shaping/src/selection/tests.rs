use super::*;
use crate::FontStyle;

const LATIN: &[u8] = include_bytes!("../../tests/fixtures/latin.ttf");
const ALT: &[u8] = include_bytes!("../../tests/fixtures/alternate.ttf");
const MEDIUM: &[u8] = include_bytes!("../../tests/fixtures/medium.ttf");
const KANA: &[u8] = include_bytes!("../../tests/fixtures/kana.ttf");

fn params() -> TextMeasureParams<'static> {
    TextMeasureParams {
        families: &["serif", "Kana"],
        font_size: 10.0,
        weight: 400,
        style: FontStyle::Normal,
        letter_spacing: 0.0,
        word_spacing: 0.0,
    }
}

#[test]
fn localized_names_weight_and_ties() {
    let db = FontDatabase::from_fixtures(&[LATIN, MEDIUM, KANA], "Straße Å");
    let query = |name: &str, w| db.query(&[name], w, FontStyle::Normal);
    assert_eq!(
        query("STRASSE Å書体", 400).unwrap(),
        query("serif", 400).unwrap()
    );
    assert!(query("STRASSE A\u{30a}", 400).is_none());
    let mut p = params();
    p.weight = 450;
    let result = shape_runs(&db, &p, "漢", ShapeAxis::Horizontal).unwrap();
    assert_eq!(result.runs[0].font_id, query("serif", 500).unwrap());
    p.weight = 400;
    assert_eq!(
        shape_runs(&db, &p, "漢", ShapeAxis::Horizontal)
            .unwrap()
            .runs[0]
            .font_id,
        query("Kana", 400).unwrap()
    );
    let chosen = |fonts: &[&[u8]]| {
        let db = FontDatabase::from_fixtures(fonts, "Straße Å");
        let id = db.query(&["serif"], 400, FontStyle::Normal).unwrap();
        db.with_face_data(id, |bytes, index| (bytes.to_vec(), index))
            .unwrap()
    };
    assert_eq!(chosen(&[LATIN, ALT]), chosen(&[ALT, LATIN]));
}

#[test]
fn authored_and_installed_match_with_absolute_clusters() {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "Straße Å");
    for families in [&["serif", "Kana"][..], &["serif"], &["missing", "serif"]] {
        let p = TextMeasureParams {
            families,
            letter_spacing: 1.0,
            ..params()
        };
        let shaped = shape_runs(&db, &p, "Aあ漢B", ShapeAxis::Horizontal).unwrap();
        let runs = &shaped.runs;
        assert_eq!(
            runs.iter().map(|r| r.range.clone()).collect::<Vec<_>>(),
            [0..1, 1..7, 7..8]
        );
        assert_eq!(runs[0].font_id, runs[2].font_id);
        assert_eq!(runs[1].glyphs[1].cluster, 4);
        assert_eq!(runs[1].glyphs[1].glyph_id, 3);
        assert!(runs.iter().flat_map(|r| &r.glyphs).all(|g| g.glyph_id != 0));
        assert!((shaped.total_advance - 29.0).abs() < 0.001);
        assert!(db
            .with_face_data(runs[1].font_id, |b, i| b == KANA && i == 0)
            .unwrap());
    }
}

#[test]
fn axes_and_visual_order() {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "Straße Å");
    let shape = |text: &str, axis| shape_runs(&db, &params(), text, axis).unwrap();
    assert!((shape("あ", ShapeAxis::Sideways).total_advance - 8.0).abs() < 0.001);
    assert!((shape("あ", ShapeAxis::Upright).total_advance - 10.0).abs() < 0.001);
    let rtl = shape("אבג", ShapeAxis::Horizontal);
    assert_eq!(
        rtl.runs.iter().map(|r| r.range.start).collect::<Vec<_>>(),
        [4, 2, 0]
    );
}

#[test]
fn explicit_fixture_sets() {
    for fonts in [&[LATIN][..], &[b"invalid".as_slice(), LATIN]] {
        let db = FontDatabase::from_fixtures(fonts, "Straße Å");
        let p = TextMeasureParams {
            families: &["absent"],
            ..params()
        };
        let shape = |text: &str| shape_runs(&db, &p, text, ShapeAxis::Horizontal).unwrap();
        assert!(shape("").runs.is_empty());
        assert!(db.font_metrics(shape("").first_face, 10.0).is_some());
        assert_eq!(shape("A").runs[0].glyphs[0].glyph_id, 2);
        assert_eq!(shape("漢").runs[0].glyphs[0].glyph_id, 0);
        assert!(shape("漢").total_advance > 0.0);
    }
}

#[test]
fn composed_cluster_keeps_the_source_range_across_a_face_change() {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "Straße Å");
    let p = TextMeasureParams {
        letter_spacing: 1.,
        ..params()
    };
    for input in ["A\u{30a}あ", "A\u{fe0f}あ"] {
        let result = shape_runs(&db, &p, input, ShapeAxis::Horizontal).unwrap();
        let split = input.find('あ').unwrap();
        assert_eq!(result.runs.len(), 2);
        assert_eq!(result.runs[0].range, 0..split);
        assert_eq!(result.runs[1].range, split..input.len());
        assert!(result.runs[0]
            .glyphs
            .iter()
            .all(|g| g.cluster == 0 && g.glyph_id != 0));
        assert!((result.total_advance - 14.).abs() < 0.001);
    }
}

#[test]
fn cmap_coverage_precedes_shaper_substitutions() {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "Straße Å");
    let shape = |s: &str| shape_runs(&db, &params(), s, ShapeAxis::Horizontal).unwrap();
    let kana = db.query(&["Kana"], 400, FontStyle::Normal).unwrap();
    for input in ["漢\u{301}", "\u{a0}", "❤\u{fe0f}"] {
        let run = shape(input);
        assert_eq!(run.runs[0].font_id, kana, "{input}");
        assert_ne!(run.runs[0].glyphs[0].glyph_id, 0);
    }
    assert_eq!(shape("❤\u{fe0f}").runs[0].glyphs[0].glyph_id, 3);
    assert_ne!(shape("❤").runs[0].font_id, kana);
    assert!((shape("\u{a0}").total_advance - 8.).abs() < 0.001);
}

#[test]
fn private_use_requires_explicit_family() {
    for generic in ["Kana", "Straße Å"] {
        let db = FontDatabase::from_fixtures(&[LATIN, KANA], generic);
        let glyph = |families: &[&str]| {
            let result = shape_runs(
                &db,
                &TextMeasureParams {
                    families,
                    ..params()
                },
                "\u{e001}",
                ShapeAxis::Horizontal,
            )
            .unwrap();
            let id = result.runs[0].glyphs[0].glyph_id;
            let expected = if id == 0 { 7. } else { 8. };
            assert!((result.total_advance - expected).abs() < 0.001);
            id
        };
        assert_eq!(glyph(&["serif"]), 0);
        assert_eq!(glyph(&["Straße Å"]), 0);
        assert_ne!(glyph(&["serif", "Kana"]), 0);
    }
}

#[test]
fn ignorable_does_not_add_tracking() {
    let db = FontDatabase::from_fixtures(&[LATIN], "Straße Å");
    let p = TextMeasureParams {
        letter_spacing: 2.,
        ..params()
    };
    for input in ["A\u{200b}B", "\u{200b}AB", "AB\u{200b}"] {
        let result = shape_runs(&db, &p, input, ShapeAxis::Horizontal).unwrap();
        assert!((result.total_advance - 12.).abs() < 0.001);
    }
}

#[test]
fn malformed_head_does_not_supply_first_face() {
    let mut broken = LATIN.to_vec();
    let head = broken[12..]
        .as_chunks::<16>()
        .0
        .iter()
        .find(|table| &table[..4] == b"head")
        .unwrap();
    let offset = u32::from_be_bytes(head[8..12].try_into().unwrap()) as usize;
    broken[offset + 18..offset + 20].fill(0);
    let db = FontDatabase::from_fixtures(&[&broken, KANA], "Straße Å");
    assert!(db.query(&["serif"], 400, FontStyle::Normal).is_some());
    let valid = db.query(&["Kana"], 400, FontStyle::Normal).unwrap();
    for input in ["", "漢", "A"] {
        let shaped = shape_runs(&db, &params(), input, ShapeAxis::Horizontal).unwrap();
        assert_eq!(shaped.first_face, valid);
        assert!(shaped.runs.iter().all(|r| r.font_id == valid));
    }
}

#[test]
fn warmed_absent_page_skips_fallback_file() {
    use crate::database::READS;
    let db = FontDatabase::from_fixtures(&[KANA, LATIN], "Kana");
    let latin = db.query(&["Straße Å"], 400, FontStyle::Normal).unwrap();
    let p = TextMeasureParams {
        families: &["Kana"],
        ..params()
    };
    let missing = || shape_runs(&db, &p, "語", ShapeAxis::Horizontal).unwrap();
    READS.with_borrow_mut(Vec::clear);
    assert_eq!(missing().runs[0].glyphs[0].glyph_id, 0);
    assert!(READS.with_borrow(|ids| ids.contains(&latin)));
    READS.with_borrow_mut(Vec::clear);
    assert_eq!(missing().runs[0].glyphs[0].glyph_id, 0);
    assert!(!READS.with_borrow(|ids| ids.contains(&latin)));
}
