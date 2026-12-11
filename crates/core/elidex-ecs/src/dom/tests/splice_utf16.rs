//! Unit offsets, clamping and exact surrogate preservation through ECS writes.
use crate::{EcsDom, TextContent};
use elidex_plugin::DomString;

#[test]
fn splice_text_data_by_code_units() {
    for (input, offset, count, replacement, expected) in [
        ("hello", 1, 3, "XY", "hXYo"),
        ("hello", 5, 0, "!", "hello!"),
        ("hello", 1, 3, "", "ho"),
        ("hello", 2, 100, "X", "heX"),
    ] {
        let mut dom = EcsDom::new();
        let node = dom.create_text_ownerless_fixture(input);
        let len = dom.replace_text_data(node, offset, count, &replacement.into());
        assert_eq!(len, Some(expected.encode_utf16().count()));
        assert_eq!(
            dom.world().get::<&TextContent>(node).unwrap().0,
            DomString::from(expected)
        );
    }
}

#[test]
fn deleting_high_surrogate_preserves_low_unit() {
    let mut dom = EcsDom::new();
    let node = dom.create_text_ownerless_fixture("😀");
    assert_eq!(
        dom.replace_text_data(node, 0, 1, &DomString::default()),
        Some(1)
    );
    assert_eq!(
        dom.world()
            .get::<&TextContent>(node)
            .unwrap()
            .0
            .units()
            .collect::<Vec<_>>(),
        [0xde00]
    );
}
