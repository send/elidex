//! CSS Grid 2 §8.3. Keep declared integers exact until the engine's placement limit.
use super::*;
use elidex_css::{parse_declaration_block_with_registry, serialize_declaration_value_for_storage};

#[test]
fn grid_integers_survive_declaration_storage() {
    for registry in [None, Some(default_css_property_registry())] {
        for (name, value) in [
            ("grid-row-start", "16777217"),
            ("grid-column-start", "-16777217"),
            ("grid-row-end", "span 16777217"),
            ("grid-column-end", "span 16777217 header"),
            ("grid-column", "header 16777217 / -16777217 footer"),
            ("grid-row", "16777217 / span 16777217"),
            (
                "grid-area",
                "16777217 / -16777217 / span 16777217 / span 16777217 header",
            ),
        ] {
            let parsed =
                parse_declaration_block_with_registry(&format!("{name}:{value}"), registry);
            assert_eq!(parsed.len(), value.split(" / ").count(), "{name}:{value}");
            for (d, expected) in parsed.iter().zip(value.split(" / ")) {
                let stored =
                    serialize_declaration_value_for_storage(&d.property, &d.value, registry);
                assert_eq!(stored, expected, "{name}");
                let again = parse_declaration_block_with_registry(
                    &format!("{}:{stored}", d.property),
                    registry,
                );
                assert_eq!(again[0].value, d.value);
            }
        }
    }
}

#[test]
fn grid_integers_clamp_at_computation() {
    let (mut dom, _, html, body) = build_simple_dom();
    let sheet = elidex_css::parse_stylesheet_with_registry(
        "html { grid-area: 16777217 / -16777217 / span 16777217 / span header 16777217 }
         body { grid-area: inherit }",
        Origin::Author,
        default_css_property_registry(),
    );
    resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
    for entity in [html, body] {
        let style = get_style(&dom, entity);
        for (name, expected) in [
            ("grid-row-start", "10000"),
            ("grid-column-start", "-10000"),
            ("grid-row-end", "span 10000"),
            ("grid-column-end", "span 10000 header"),
        ] {
            assert_eq!(serialize_resolved_value(name, &style), expected, "{name}");
        }
    }
}
