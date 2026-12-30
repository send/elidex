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

/// `KANA` under a family name that sorts before it, with a cmap that maps every
/// character to one glyph, as the last-resort font of a system does.
fn last_resort_font() -> Vec<u8> {
    let mut font = KANA.to_vec();
    let name = b"\0K\0a\0n\0a";
    for at in 0..font.len() - name.len() {
        if font[at..].starts_with(name) {
            font[at + 1] = b'A';
        }
    }
    let mut cmap = Vec::new();
    for half in [0_u16, 1, 0, 4] {
        cmap.extend_from_slice(&half.to_be_bytes());
    }
    cmap.extend_from_slice(&12_u32.to_be_bytes());
    cmap.extend_from_slice(&[0, 13, 0, 0]);
    for word in [28_u32, 0, 1, 0, 0x0010_ffff, 3] {
        cmap.extend_from_slice(&word.to_be_bytes());
    }
    let offset = u32::try_from(font.len()).unwrap();
    let length = u32::try_from(cmap.len()).unwrap();
    let record = (12..)
        .step_by(16)
        .find(|&at| font[at..].starts_with(b"cmap"))
        .unwrap();
    font[record + 8..record + 12].copy_from_slice(&offset.to_be_bytes());
    font[record + 12..record + 16].copy_from_slice(&length.to_be_bytes());
    font.extend(cmap);
    font
}

#[test]
fn a_last_resort_font_is_not_a_fallback_match() {
    let last = last_resort_font();
    let db = FontDatabase::from_fixtures(&[LATIN, &last, KANA], "Straße Å");
    let shape = |families: &[&str], text: &str| {
        let p = TextMeasureParams {
            families,
            ..params()
        };
        let run = shape_runs(&db, &p, text, ShapeAxis::Horizontal)
            .unwrap()
            .runs
            .remove(0);
        (run.font_id, run.glyphs[0].glyph_id)
    };
    let id = |name: &str| db.query(&[name], 400, FontStyle::Normal).unwrap();
    let placeholder = id("Aana");
    // Another installed font has the character.
    assert_eq!(shape(&["serif"], "漢").0, id("Kana"));
    assert_eq!(shape(&["serif"], "漢\u{301}").0, id("Kana"));
    // No font has it: the missing glyph of the first available font.
    assert_eq!(shape(&["serif"], "ก"), (id("serif"), 0));
    // It does not supply the first available font either.
    assert_ne!(shape(&["absent"], "ก").0, placeholder);
    // An author who names the font gets it.
    assert_eq!(shape(&["Aana"], "ก"), (placeholder, 3));

    let only = FontDatabase::from_fixtures(&[&last], "");
    let shaped = shape_runs(&only, &params(), "ก", ShapeAxis::Horizontal).unwrap();
    assert_eq!(shaped.runs[0].glyphs[0].glyph_id, 3);
}

#[test]
fn repeated_runs_keep_local_clusters_and_unspaced_advances() {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "Straße Å");
    let owner = db.for_document();
    let bits = |g: &ShapedGlyph| {
        (
            g.glyph_id,
            g.cluster,
            [g.x_advance, g.y_advance, g.x_offset, g.y_offset].map(f32::to_bits),
        )
    };
    for text in ["A漢A", "A A", "漢", "A\u{e000}", "אA", ""] {
        for axis in [
            ShapeAxis::Horizontal,
            ShapeAxis::Sideways,
            ShapeAxis::Upright,
        ] {
            for spacing in [0., 1.25, -0.5] {
                let p = TextMeasureParams {
                    letter_spacing: spacing,
                    word_spacing: spacing,
                    ..params()
                };
                let expected = shape_runs(&db, &p, text, axis).unwrap();
                for _ in 0..2 {
                    let got = shape_runs(&owner, &p, text, axis).unwrap();
                    assert_eq!(got.first_face, expected.first_face);
                    assert_eq!(
                        got.total_advance.to_bits(),
                        expected.total_advance.to_bits()
                    );
                    assert_eq!(got.runs.len(), expected.runs.len());
                    for (a, b) in got.runs.iter().zip(&expected.runs) {
                        assert_eq!(a.range, b.range);
                        assert_eq!(a.font_id, b.font_id);
                        assert!(a.glyphs.iter().map(bits).eq(b.glyphs.iter().map(bits)));
                    }
                }
            }
        }
    }
    assert!(owner.shaping_hits() > 0);
}
