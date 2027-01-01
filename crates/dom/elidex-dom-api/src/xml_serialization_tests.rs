use crate::xml_serialization::{push_xml_attribute_value, push_xml_text};

#[test]
fn xml_text_replacements() {
    for (data, expected) in [
        ("&", "&amp;"),
        ("<", "&lt;"),
        (">", "&gt;"),
        ("a&<>\u{a0}\"b", "a&amp;&lt;&gt;\u{a0}\"b"),
    ] {
        let mut out = Vec::new();
        push_xml_text(&mut out, data.encode_utf16()).unwrap();
        assert_eq!(out, expected.encode_utf16().collect::<Vec<_>>(), "{data:?}");
    }
}

#[test]
fn xml_text_literal_units() {
    for unit in [0x22, 0xa0, 9, 10, 13, 0xd800, 0xdc00] {
        let mut out = vec![1];
        push_xml_text(&mut out, std::iter::once(unit)).unwrap();
        assert_eq!(out, [1, unit]);
    }
}

#[test]
fn xml_attribute_replacements() {
    for (data, expected) in [
        ("&", "&amp;"),
        ("\"", "&quot;"),
        ("<", "&lt;"),
        ("\t", "&#9;"),
        ("\n", "&#xA;"),
        ("\r", "&#xD;"),
        (
            "a&\"<\t\n\r>\u{a0}b",
            "a&amp;&quot;&lt;&#9;&#xA;&#xD;>\u{a0}b",
        ),
    ] {
        let mut out = Vec::new();
        push_xml_attribute_value(&mut out, data.encode_utf16()).unwrap();
        assert_eq!(out, expected.encode_utf16().collect::<Vec<_>>(), "{data:?}");
    }
}

#[test]
fn xml_attribute_literal_units() {
    for unit in [0x3e, 0xa0, 0xd800, 0xdc00] {
        let mut out = vec![1];
        push_xml_attribute_value(&mut out, std::iter::once(unit)).unwrap();
        assert_eq!(out, [1, unit]);
    }
}
