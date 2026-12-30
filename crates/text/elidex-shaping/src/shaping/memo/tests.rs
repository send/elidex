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
    let limit = ARRAY + longer.charge + third.charge;
    let mut table = Table::default();
    drop(table.insert(0, entry.clone(), limit));
    assert!(table.find(0, longer.key()).is_none());
    let (old, cleared) = table.insert(0, longer.clone(), limit);
    assert!(Arc::ptr_eq(&old.unwrap(), &entry));
    assert!(cleared.is_empty());
    assert_eq!(table.bytes, ARRAY + longer.charge);
    drop(table.insert(1, third.clone(), limit));
    assert_eq!(table.bytes, limit);
    drop(table.insert(1, entry.clone(), limit));
    let (_, cleared) = table.insert(1, third.clone(), limit - 1);
    assert_eq!(table.bytes, ARRAY + third.charge);
    assert!(table.find(0, longer.key()).is_none());
    assert!(Arc::ptr_eq(cleared[0].as_ref().unwrap(), &longer));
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
