use super::*;
use crate::{shape_text, FontStyle};

fn fixture() -> (FontDatabase, FontId) {
    let data = include_bytes!("../../../tests/fixtures/latin.ttf");
    let kana = include_bytes!("../../../tests/fixtures/kana.ttf");
    let db = FontDatabase::from_fixtures(&[data, kana], "Straße Å");
    let id = db.query(&["serif"], 400, FontStyle::Normal).unwrap();
    (db, id)
}

fn sample(id: FontId) -> Key<'static> {
    Key {
        id,
        text: "A",
        size: 12f32.to_bits(),
        vertical: false,
        context: None,
    }
}

fn value() -> ShapedText {
    ShapedText {
        glyphs: Vec::new(),
        total_advance: 1.,
    }
}

#[test]
fn exact_inputs_and_owned_results() {
    let (db, id) = fixture();
    let owner = db.for_document();
    let k = sample(id);
    let other = db.query(&["Kana"], 400, FontStyle::Normal).unwrap();
    assert_ne!(other, id);
    let left = Direction::LeftToRight;
    for key in [
        k,
        Key { id: other, ..k },
        Key { text: "a", ..k },
        Key {
            vertical: true,
            ..k
        },
        Key {
            size: 12.1_f32.to_bits(),
            ..k
        },
        Key {
            context: Some((left, "", "")),
            ..k
        },
        Key {
            context: Some((Direction::RightToLeft, "", "")),
            ..k
        },
        Key {
            context: Some((left, "a", "")),
            ..k
        },
        Key {
            context: Some((left, "", "a")),
            ..k
        },
    ] {
        let before = owner.shaping_hits();
        let shape = |db: &FontDatabase| {
            SelectedFace::new(db, key.id, 2, 1)
                .unwrap()
                .shape(
                    f32::from_bits(key.size),
                    key.text,
                    key.vertical,
                    key.context,
                )
                .unwrap()
        };
        let expected = shape(&db);
        let mut first = shape(&owner);
        assert_eq!(first, expected);
        assert_eq!(owner.shaping_hits(), before);
        first.glyphs.clear();
        let actual = shape(&owner);
        assert_eq!(owner.shaping_hits(), before + 1);
        assert_eq!(actual, expected);
        assert_eq!(
            actual.total_advance.to_bits(),
            expected.total_advance.to_bits()
        );
    }
    assert!(SelectedFace::new(&owner, id, LIMIT, 1)
        .unwrap()
        .memo
        .is_none());
    assert!(SelectedFace::new(&owner, id, 20, MAX_SCANS + 1)
        .unwrap()
        .memo
        .is_none());
    assert!(k.charge(usize::MAX).is_none());
}

#[test]
fn simultaneous_misses_charge_once() {
    let (_, id) = fixture();
    let key = sample(id);
    let memo = Memo::default();
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                memo.get_or_shape(key, || {
                    barrier.wait();
                    Some(value())
                })
                .unwrap()
            });
        }
    });
    assert_eq!(
        memo.table.lock().unwrap().as_ref().unwrap().bytes,
        ARRAY + key.charge(0).unwrap()
    );
    assert!(memo
        .get_or_shape(key, || panic!("already computed"))
        .is_some());
    let _ = std::panic::catch_unwind(|| {
        let _guard = memo.table.lock().unwrap();
        panic!("poison");
    });
    let mut calls = 0;
    assert_eq!(
        memo.get_or_shape(key, || {
            calls += 1;
            Some(value())
        }),
        Some(value())
    );
    assert_eq!(calls, 1);
    memo.retire();
}

#[test]
fn replacement_at_the_byte_limit() {
    let (_, id) = fixture();
    let key = sample(id);
    let make = |text: &str| {
        let k = Key { text, ..key };
        Arc::new(Entry {
            id,
            size: k.size,
            text: text.into(),
            vertical: false,
            context: None,
            glyphs: Box::default(),
            total: 1.,
            charge: k.charge(0).unwrap(),
        })
    };
    let entry = make("A");
    let longer = make("BB");
    let third = make("CCC");
    let mut table = Table::default();
    let home = SLOTS - 1;
    drop(table.insert(home, Stored::Span(entry.clone()), LIMIT));
    for i in 1..PROBES {
        let name = i.to_string();
        let family = Family {
            charge: size_of::<Family>() + name.len(),
            name: name.into(),
            weight: 400,
            style: FontStyle::Normal,
            selected: None,
        };
        drop(table.insert(home, Stored::Family(Box::new(family)), LIMIT));
    }
    assert!(table.find(home, Lookup::Span(longer.key())).is_none());
    let limit = table.bytes - entry.charge + longer.charge;
    let (old, cleared) = table.insert(home, Stored::Span(longer.clone()), limit);
    assert!(matches!(old, Some(Stored::Span(e)) if Arc::ptr_eq(&e, &entry)));
    assert!(cleared.is_empty());
    assert_eq!(table.bytes, limit);
    let name = Lookup::Family("1", 400, FontStyle::Normal);
    assert!(table.find(home, name).is_some());
    // A displaced insertion exceeds the budget by one byte. Its new
    // home must remain reachable after the whole table is cleared.
    let (_, cleared) = table.insert(0, Stored::Span(third.clone()), limit + third.charge - 1);
    assert_eq!(table.bytes, ARRAY + third.charge);
    assert!(table.find(home, name).is_none());
    assert!(table.find(home, Lookup::Span(longer.key())).is_none());
    assert!(table.find(0, Lookup::Span(third.key())).is_some());
    assert!(matches!(&cleared[home], Some(Stored::Span(e)) if Arc::ptr_eq(e, &longer)));
    assert_eq!(entry.text.as_ref(), "A");
}

#[test]
fn rendering_owner_lifetime() {
    let (db, id) = fixture();
    let root = db.for_document();
    let draw = |owner| shape_text(owner, id, 12., "A").unwrap();
    let expected = draw(&root);
    let owners: Vec<_> = (0..256).map(|_| root.for_document()).collect();
    let allocated = || {
        owners
            .iter()
            .map(|db| {
                db.shapes
                    .as_ref()
                    .unwrap()
                    .table
                    .lock()
                    .unwrap()
                    .as_ref()
                    .map_or(0, |t| t.bytes)
            })
            .sum::<usize>()
    };
    let baseline = allocated();
    for owner in &owners {
        assert_eq!(draw(owner), expected);
        assert_eq!(owner.shaping_hits(), 0);
        assert_eq!(draw(owner), expected);
        assert_eq!(owner.shaping_hits(), 1);
    }
    let peak = allocated();
    assert!(peak > baseline && peak <= LIMIT * owners.len());
    for owner in &owners {
        owner.retire_document();
        assert_eq!(draw(owner), expected);
        assert_eq!(owner.shaping_hits(), 1);
    }
    assert_eq!(allocated(), baseline);
    assert_eq!(draw(&root), expected);
    assert_eq!(root.shaping_hits(), 1);
}

#[test]
fn selected_face_clones_only_for_computation() {
    let (db, id) = fixture();
    let owner = db.for_document();
    let mut first = SelectedFace::new(&owner, id, 1, 1).unwrap();
    assert!(matches!(&first.face, Cow::Borrowed(_)));
    let result = first.shape(12., "A", false, None).unwrap();
    assert!(matches!(&first.face, Cow::Owned(_)));
    let mut second = SelectedFace::new(&owner, id, 1, 1).unwrap();
    assert_eq!(second.shape(12., "A", false, None).unwrap(), result);
    assert!(matches!(&second.face, Cow::Borrowed(_)));
    assert_eq!(
        second.shape(16., "A", false, None),
        shape_text(&db, id, 16., "A")
    );
    assert!(matches!(&second.face, Cow::Owned(_)));
}

#[test]
fn document_queries_distinguish_family_weights() {
    let latin = include_bytes!("../../../tests/fixtures/latin.ttf");
    let medium = include_bytes!("../../../tests/fixtures/medium.ttf");
    let db = FontDatabase::from_fixtures(&[latin, medium], "Straße Å");
    let owner = db.for_document();
    let names = &["serif"];
    let regular = db.query(names, 400, FontStyle::Normal).unwrap();
    let heavier = db.query(names, 500, FontStyle::Normal).unwrap();
    assert_ne!(regular, heavier);
    for (weight, expected) in [(400, regular), (500, heavier), (400, regular)] {
        assert_eq!(
            owner.query(names, weight, FontStyle::Normal),
            Some(expected)
        );
    }
}

#[test]
fn family_selection_inputs_and_order() {
    let (db, id) = fixture();
    let owner = db.for_document();
    let memo = owner.shapes.as_ref().unwrap();
    let normal = FontStyle::Normal;
    for (name, weight, style) in [
        ("serif", 400, normal),
        ("SERIF", 400, normal),
        ("serif", 700, normal),
        ("serif", 400, FontStyle::Italic),
        ("Straße Å", 400, normal),
        ("", 400, normal),
        ("absent", 400, normal),
    ] {
        let expected = db.query(&[name], weight, style);
        let mut called = false;
        assert_eq!(
            memo.family(name, weight, style, || {
                called = true;
                expected
            }),
            expected
        );
        assert!(called);
        assert_eq!(
            memo.family(name, weight, style, || panic!("unexpected selection")),
            expected
        );
    }
    let kana = db.query(&["Kana"], 400, normal).unwrap();
    for (names, expected) in [
        (["absent", "Kana", "serif"], kana),
        (["absent", "serif", "Kana"], id),
    ] {
        assert_eq!(owner.query(&names, 400, normal), Some(expected));
    }
    let other = FontDatabase::from_fixtures(
        &[include_bytes!("../../../tests/fixtures/kana.ttf")],
        "Kana",
    );
    let reader = other.for_document();
    assert_eq!(reader.query(&["Straße Å"], 400, normal), None);
    assert_eq!(
        reader.query(&["serif"], 400, normal),
        other.query(&["Kana"], 400, normal)
    );
}

#[test]
fn family_results_belong_to_the_rendering_owner() {
    let (db, id) = fixture();
    let a = db.for_document();
    let b = a.for_document();
    let normal = FontStyle::Normal;
    for (name, expected) in [("serif", Some(id)), ("missing", None)] {
        for owner in [&a, &b] {
            let memo = owner.shapes.as_ref().unwrap();
            assert_eq!(
                memo.table.lock().unwrap().as_ref().unwrap().bytes,
                if name == "serif" {
                    0
                } else {
                    ARRAY + size_of::<Family>() + "serif".len()
                }
            );
            assert_eq!(owner.query(&[name], 400, normal), expected);
            assert_eq!(
                memo.family(name, 400, normal, || panic!("unexpected selection")),
                expected
            );
        }
    }
    let memo = a.shapes.as_ref().unwrap();
    let huge = "x".repeat(LIMIT - ARRAY - size_of::<Family>());
    let too_long = format!("{huge}x");
    assert_eq!(memo.family(&too_long, 400, normal, || None), None);
    assert_eq!(memo.family("serif", 400, normal, || panic!()), Some(id));
    assert_eq!(memo.family(&huge, 400, normal, || None), None);
    assert_eq!(memo.table.lock().unwrap().as_ref().unwrap().bytes, LIMIT);
    for (name, expected) in [("serif", Some(id)), ("missing", None)] {
        assert_eq!(
            b.shapes
                .as_ref()
                .unwrap()
                .family(name, 400, normal, || panic!()),
            expected
        );
    }
    a.retire_document();
    assert_eq!(a.query(&["serif"], 400, normal), Some(id));
    assert!(memo.table.lock().unwrap().is_none());
}

#[test]
fn simultaneous_family_selections() {
    let memo = Memo::default();
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                memo.family("missing", 400, FontStyle::Normal, || {
                    barrier.wait();
                    None
                })
            });
        }
    });
    let guard = memo.table.lock().unwrap();
    let table = guard.as_ref().unwrap();
    assert_eq!(table.bytes, ARRAY + size_of::<Family>() + "missing".len());
    assert_eq!(
        table.bytes,
        ARRAY
            + table
                .slots
                .iter()
                .flatten()
                .map(Stored::charge)
                .sum::<usize>()
    );
}

#[test]
fn retirement_during_family_selection() {
    let (db, id) = fixture();
    let reader = db.for_document();
    let memo = reader.shapes.as_ref().unwrap();
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let selection = scope.spawn(|| {
            memo.family("serif", 400, FontStyle::Normal, || {
                barrier.wait();
                barrier.wait();
                Some(id)
            })
        });
        barrier.wait();
        reader.retire_document();
        barrier.wait();
        assert_eq!(selection.join().unwrap(), Some(id));
    });
    assert!(memo.table.lock().unwrap().is_none());
}
