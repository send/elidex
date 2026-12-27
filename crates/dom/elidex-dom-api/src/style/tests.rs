use super::*;
use elidex_ecs::Attributes;

fn setup() -> (EcsDom, Entity, SessionCore) {
    let mut dom = EcsDom::new();
    let elem = dom.create_element_ownerless_fixture("div", Attributes::default());
    let session = SessionCore::new();
    (dom, elem, session)
}

#[test]
fn registered_background_round_trip_and_removal() {
    let (mut dom, elem, mut session) = setup();
    let property = JsValue::String("background".into());
    let args = [
        property.clone(),
        JsValue::String("url(a.png) center / cover no-repeat".into()),
        JsValue::String("important".into()),
    ];
    StyleSetProperty
        .invoke(elem, &args, &mut session, &mut dom)
        .unwrap();
    let key = [property];
    assert_eq!(
        StyleGetPropertyPriority
            .invoke(elem, &key, &mut session, &mut dom)
            .unwrap(),
        JsValue::String("important".into())
    );
    let value = StyleGetPropertyValue
        .invoke(elem, &key, &mut session, &mut dom)
        .unwrap();
    assert!(
        matches!(&value, JsValue::String(s) if s.to_scalar().contains("a.png") && s.to_scalar().contains("cover"))
    );
    assert_eq!(
        StyleRemoveProperty
            .invoke(elem, &key, &mut session, &mut dom)
            .unwrap(),
        value
    );
    assert_eq!(inline_property_value(&dom, elem, "background-image"), "");
}

#[test]
fn registered_transition_priority_and_removal_use_all_four_members() {
    let (mut dom, elem, mut session) = setup();
    dom.set_attribute(elem, "style", "transition: initial !important; color: red");
    let property = [JsValue::String("transition".into())];
    assert_eq!(
        StyleGetPropertyPriority
            .invoke(elem, &property, &mut session, &mut dom)
            .unwrap(),
        JsValue::String("important".into())
    );
    let removed = StyleRemoveProperty
        .invoke(elem, &property, &mut session, &mut dom)
        .unwrap();
    assert_eq!(removed, JsValue::String("initial".into()));
    assert_eq!(
        dom.world().get::<&Attributes>(elem).unwrap().get("style"),
        Some(&"color: #ff0000".into())
    );
}

#[test]
fn set_and_get_property() {
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("red".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let result = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    // Canonical §6.6.1 parse: the `red` keyword stores in hex form.
    assert_eq!(result, JsValue::String("#ff0000".into()));
}

#[test]
fn set_property_with_important_priority_round_trips_to_attribute() {
    // CSSOM §6.6.1 setProperty third argument + the cascade-visible
    // write-back: `sync_to_attribute` must re-emit `!important` so
    // the cascade's attribute re-parse keeps the priority.
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("red".into()),
                JsValue::String("important".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let priority = StyleGetPropertyPriority
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(priority, JsValue::String("important".into()));

    // getPropertyValue returns the value only (no priority text).
    let value = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(value, JsValue::String("#ff0000".into()));

    let attrs = dom.world().get::<&Attributes>(elem).unwrap();
    assert_eq!(
        attrs.get("style"),
        Some(&"color: #ff0000 !important".into())
    );
}

#[test]
fn set_property_invalid_priority_is_no_op() {
    // CSSOM §6.6.1 setProperty step 4: a priority that is neither
    // empty nor "important" returns without effect.
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("red".into()),
                JsValue::String("very-important".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let value = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(value, JsValue::String(String::new().into()));
}

#[test]
fn set_property_clears_prior_importance() {
    // setProperty with empty priority resets the flag (§6.6.1).
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("red".into()),
                JsValue::String("IMPORTANT".into()), // ASCII-case-insensitive
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("blue".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let priority = StyleGetPropertyPriority
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(priority, JsValue::String(String::new().into()));
}

#[test]
fn parser_important_survives_unrelated_mutation() {
    // The regression this PR closes: a parser-derived (hydrated)
    // `!important` declaration must survive the attribute rewrite
    // triggered by an unrelated `el.style.*` write.
    let (mut dom, elem, mut session) = setup();
    let _ = dom.set_attribute(elem, "style", "color: red !important");
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("width".into()),
                JsValue::String("10px".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let attrs = dom.world().get::<&Attributes>(elem).unwrap();
    assert_eq!(
        attrs.get("style"),
        Some(&"color: #ff0000 !important; width: 10px".into())
    );
}

#[test]
fn get_nonexistent_property() {
    let (mut dom, elem, mut session) = setup();
    let result = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String(String::new().into()));
}

#[test]
fn remove_property() {
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("blue".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let result = StyleRemoveProperty
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String("#0000ff".into()));

    // Verify it's gone.
    let result = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String(String::new().into()));
}

#[test]
fn auto_creates_inline_style_component() {
    let (mut dom, elem, mut session) = setup();
    // No InlineStyle component initially.
    assert!(dom.world().get::<&InlineStyle>(elem).is_err());

    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("display".into()),
                JsValue::String("none".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();

    // InlineStyle component should now exist.
    assert!(dom.world().get::<&InlineStyle>(elem).is_ok());
}

/// Copilot R7 regression: `sync_to_attribute` must route through
/// `EcsDom::set_attribute` so `rev_version` fires.  Without the
/// bump, LiveCollection / layout / mutation-observer caches keyed
/// on `inclusive_descendants_version` stay stale across
/// `el.style.*` mutations.
#[test]
fn set_property_bumps_subtree_version() {
    let (mut dom, elem, mut session) = setup();
    let before = dom.inclusive_descendants_version(elem);
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("red".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let after = dom.inclusive_descendants_version(elem);
    assert!(
        after > before,
        "subtree version must bump on style write (before={before}, after={after})"
    );
}

/// CRIT-1 regression: setProperty must round-trip through
/// `attrs("style")` so the cascade observes the change.
#[test]
fn set_property_syncs_attrs_style() {
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("red".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let attrs = dom.world().get::<&Attributes>(elem).unwrap();
    assert_eq!(attrs.get("style").unwrap(), "color: #ff0000");
}

/// CRIT-1 regression: removeProperty must update `attrs("style")`.
#[test]
fn remove_property_syncs_attrs_style() {
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("red".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("display".into()),
                JsValue::String("block".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    StyleRemoveProperty
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let attrs = dom.world().get::<&Attributes>(elem).unwrap();
    assert_eq!(attrs.get("style").unwrap(), "display: block");
}

/// IMP-3: ASCII-lowercase normalisation for non-custom property names.
#[test]
fn property_name_lowercased() {
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("Color".into()),
                JsValue::String("red".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();

    // Stored under "color" (lowercase), canonical hex form.
    let result = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String("#ff0000".into()));

    // Mixed-case lookup also lowercases.
    let result = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("CoLoR".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String("#ff0000".into()));
}

/// IMP-3: custom properties (`--*`) preserve case (CSS Variables L1 §2).
#[test]
fn custom_property_case_preserved() {
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("--MyVar".into()),
                JsValue::String("42".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let result = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("--MyVar".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String("42".into()));

    // Different case = different property.
    let result = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("--myvar".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String(String::new().into()));
}

#[test]
fn length_and_item() {
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("red".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("display".into()),
                JsValue::String("block".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let len = StyleLength
        .invoke(elem, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(len, JsValue::Number(2.0));

    let item0 = StyleItem
        .invoke(elem, &[JsValue::Number(0.0)], &mut session, &mut dom)
        .unwrap();
    assert_eq!(item0, JsValue::String("color".into()));

    let item_oob = StyleItem
        .invoke(elem, &[JsValue::Number(99.0)], &mut session, &mut dom)
        .unwrap();
    assert_eq!(item_oob, JsValue::String(String::new().into()));
}

/// Codex #335 R6 F19: `item(unsigned long index)` applies WebIDL
/// ToUint32, so a non-finite argument maps to index 0 (not out-of-range).
/// This exercises the engine-independent handler directly — the VM host
/// pre-coerces (`to_uint32`), so only the handler-level coercion catches
/// `NaN`/`Infinity` for callers (boa) that forward the raw number.
#[test]
fn style_item_webidl_coerces_non_finite_index() {
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("red".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();

    // ToUint32(NaN) == 0 → first property.
    let nan = StyleItem
        .invoke(elem, &[JsValue::Number(f64::NAN)], &mut session, &mut dom)
        .unwrap();
    assert_eq!(nan, JsValue::String("color".into()));

    // ToUint32(+Infinity) == 0 → first property.
    let inf = StyleItem
        .invoke(
            elem,
            &[JsValue::Number(f64::INFINITY)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(inf, JsValue::String("color".into()));
}

#[test]
fn css_text_round_trip() {
    let (mut dom, elem, mut session) = setup();
    StyleCssTextSet
        .invoke(
            elem,
            &[JsValue::String("color: red; display: block".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    // `parse_inline_style` parses `color: red` into
    // `CssValue::Color(...)` which `CssValue::to_css_string` then
    // serializes via the color's `Display` impl (hex form).  The
    // round-trip therefore produces `#ff0000` rather than the input
    // `red` keyword — accepted divergence for PR-A; lossless
    // colour-keyword round-trip is paired with the CSSOM serializer
    // work in PR-B.
    let result = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("color".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let JsValue::String(s) = result else {
        panic!("expected string")
    };
    assert!(
        !s.is_empty(),
        "color round-trip should produce a non-empty value"
    );

    // `display: block` is a keyword — exact round-trip.
    let display = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("display".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(display, JsValue::String("block".into()));

    // cssText getter serializes back.
    let text = StyleCssTextGet
        .invoke(elem, &[], &mut session, &mut dom)
        .unwrap();
    let JsValue::String(text_s) = text else {
        panic!("expected string")
    };
    assert!(text_s.to_scalar().contains("display: block"));
}

/// A later pending shorthand wins over earlier expanded members.
#[test]
fn later_whole_shorthand_var_wins_over_earlier_expanded_longhands() {
    let (mut dom, elem, mut session) = setup();
    StyleCssTextSet
        .invoke(
            elem,
            &[JsValue::String(
                "background: initial; background: var(--bg)".into(),
            )],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let value = StyleGetPropertyValue
        .invoke(
            elem,
            &[JsValue::String("background".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(value, JsValue::String("var(--bg)".into()));
}

/// IMP-8: cssText="garbage" clears the block (all-or-nothing semantics).
#[test]
fn css_text_invalid_clears() {
    let (mut dom, elem, mut session) = setup();
    StyleSetProperty
        .invoke(
            elem,
            &[
                JsValue::String("color".into()),
                JsValue::String("red".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    StyleCssTextSet
        .invoke(
            elem,
            &[JsValue::String("garbage }}}".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let len = StyleLength
        .invoke(elem, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(len, JsValue::Number(0.0));
}

#[test]
fn flex_setter_and_inline_block_agree_on_members_and_priority() {
    for use_setter in [false, true] {
        let (mut dom, elem, mut session) = setup();
        dom.set_attribute(elem, "style", "flex:10px 2 3 !important; width:5px");
        if use_setter {
            dom.set_attribute(elem, "style", "width:5px");
            StyleSetProperty
                .invoke(
                    elem,
                    &["flex", "10px 2 3", "important"].map(|v| JsValue::String(v.into())),
                    &mut session,
                    &mut dom,
                )
                .unwrap();
        }
        for (name, text) in [
            ("flex-grow", "2"),
            ("flex-shrink", "3"),
            ("flex-basis", "10px"),
            ("width", "5px"),
        ] {
            let args = [JsValue::String(name.into())];
            assert_eq!(
                StyleGetPropertyValue
                    .invoke(elem, &args, &mut session, &mut dom)
                    .unwrap(),
                JsValue::String(text.into())
            );
            let priority = if name == "width" { "" } else { "important" };
            assert_eq!(
                StyleGetPropertyPriority
                    .invoke(elem, &args, &mut session, &mut dom)
                    .unwrap(),
                JsValue::String(priority.into())
            );
        }
    }
}

#[test]
fn inline_boundary_names_survive_attribute_reparse() {
    let (mut dom, elem, mut session) = setup();
    let names = [
        "--a+b",
        r"--a\+b",
        "--x;color",
        "--a:b",
        "--a b",
        "--1",
        "--é",
        "--A+B",
    ];
    for (index, name) in names.iter().enumerate() {
        let args = [
            JsValue::String((*name).into()),
            JsValue::String(index.to_string().into()),
            JsValue::String("important".into()),
        ];
        StyleSetProperty
            .invoke(elem, &args, &mut session, &mut dom)
            .unwrap();
    }
    let text = dom
        .world()
        .get::<&Attributes>(elem)
        .unwrap()
        .get("style")
        .unwrap()
        .to_scalar()
        .into_owned();
    assert!(
        text.contains(r"--a\+b: 0") && text.contains(r"--a\\\+b: 1"),
        "{text}"
    );
    let other = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.set_attribute(other, "style", &text);
    for (index, name) in names.iter().enumerate() {
        let key = StyleItem
            .invoke(
                other,
                &[JsValue::Number(f64::from(u32::try_from(index).unwrap()))],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(key, JsValue::String((*name).into()));
        let args = [key];
        assert_eq!(
            StyleGetPropertyValue
                .invoke(other, &args, &mut session, &mut dom)
                .unwrap(),
            JsValue::String(index.to_string().into())
        );
        assert_eq!(
            StyleGetPropertyPriority
                .invoke(other, &args, &mut session, &mut dom)
                .unwrap(),
            JsValue::String("important".into())
        );
    }
    assert_eq!(inline_property_value(&dom, other, "color"), "");
    assert_eq!(
        dom.world().get::<&InlineStyle>(other).unwrap().css_text(),
        text
    );
}

#[test]
fn inline_boundary_eof_before_next_declaration() {
    for value in [
        "\"a",
        "'a\\",
        "a/* open",
        "f([\"x",
        "url(foo",
        "abc\\",
        "var(--p, f(1",
    ] {
        let (mut dom, elem, mut session) = setup();
        dom.set_attribute(elem, "style", format!(r"--a\+b:{value}"));
        StyleSetProperty
            .invoke(
                elem,
                &[
                    JsValue::String("width".into()),
                    JsValue::String("1px".into()),
                ],
                &mut session,
                &mut dom,
            )
            .unwrap();
        let attrs = dom.world().get::<&Attributes>(elem).unwrap();
        let text = attrs.get("style").unwrap().to_scalar();
        let parsed = elidex_css::parse_inline_style(&text, Some(inline_style_registry()));
        assert_eq!(parsed.get("width"), Some("1px"), "{text}");
        assert!(parsed.get("--a+b").is_some(), "{text}");
        assert_eq!(parsed.css_text(), text);
    }
}

#[test]
fn inline_boundary_setter_closes_tokens_before_priority() {
    let (mut dom, elem, mut session) = setup();
    dom.set_attribute(elem, "style", r"--a\2b b: old");
    for (name, value, closed) in [
        ("--a+b", "\"open", "\"open\""),
        ("width", "var(--p, 1px", "var(--p, 1px)"),
    ] {
        let args = [
            JsValue::String(name.into()),
            JsValue::String(value.into()),
            JsValue::String("important".into()),
        ];
        StyleSetProperty
            .invoke(elem, &args, &mut session, &mut dom)
            .unwrap();
        assert_eq!(inline_property_value(&dom, elem, name), value);
        let attrs = dom.world().get::<&Attributes>(elem).unwrap();
        let text = attrs.get("style").unwrap().to_scalar();
        let parsed = elidex_css::parse_inline_style(&text, Some(inline_style_registry()));
        assert_eq!(parsed.get(name), Some(closed), "{text}");
        assert!(parsed.is_important(name), "{text}");
    }
    assert_eq!(dom.world().get::<&InlineStyle>(elem).unwrap().len(), 2);
    let key = [JsValue::String("--a+b".into())];
    assert_eq!(
        StyleRemoveProperty
            .invoke(elem, &key, &mut session, &mut dom)
            .unwrap(),
        JsValue::String("\"open".into())
    );
    assert_eq!(inline_property_value(&dom, elem, "--a+b"), "");
}

#[test]
fn multicol_3c3_set_property_survives_attribute_reload() {
    let calc = "calc(12pt + 1px)";
    for (property, value, fields) in [
        (
            "columns",
            "calc(12pt + 1px) 2",
            &[("column-width", calc), ("column-count", "2")][..],
        ),
        (
            "column-width",
            calc,
            &[("column-width", calc), ("column-count", "")],
        ),
        (
            "column-rule",
            "solid calc(12pt + 1px)",
            &[
                ("column-rule-width", calc),
                ("column-rule-style", "solid"),
                ("column-rule-color", "currentcolor"),
            ],
        ),
        (
            "column-rule-width",
            calc,
            &[("column-rule-width", calc), ("column-rule-style", "")],
        ),
    ] {
        let (mut dom, elem, mut session) = setup();
        let args = [
            JsValue::String(property.into()),
            JsValue::String(value.into()),
            JsValue::String("important".into()),
        ];
        StyleSetProperty
            .invoke(elem, &args, &mut session, &mut dom)
            .unwrap();
        let text = dom
            .world()
            .get::<&Attributes>(elem)
            .unwrap()
            .get("style")
            .unwrap()
            .to_scalar()
            .into_owned();
        let other = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.set_attribute(other, "style", &text);
        for &(name, expected) in fields {
            let key = [JsValue::String(name.into())];
            let read = StyleGetPropertyValue
                .invoke(other, &key, &mut session, &mut dom)
                .unwrap();
            assert_eq!(read, JsValue::String(expected.into()), "{text}");
            assert_eq!(
                StyleGetPropertyPriority
                    .invoke(other, &key, &mut session, &mut dom)
                    .unwrap(),
                JsValue::String(if expected.is_empty() { "" } else { "important" }.into())
            );
        }
    }
}
