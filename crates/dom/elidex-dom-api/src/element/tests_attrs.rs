use super::*;
use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::JsValue;
use elidex_script_session::{DomApiErrorKind, DomApiHandler, SessionCore};

use crate::test_util::setup;

// -----------------------------------------------------------------------
// hasAttribute tests
// -----------------------------------------------------------------------

#[test]
fn has_attribute_true() {
    let (mut dom, parent, _, mut session) = setup();
    {
        let mut attrs = dom.world_mut().get::<&mut Attributes>(parent).unwrap();
        attrs.set("id", "test");
    }
    let result = HasAttribute
        .invoke(
            parent,
            &[JsValue::String("id".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Bool(true));
}

#[test]
fn has_attribute_false() {
    let (mut dom, parent, _, mut session) = setup();
    let result = HasAttribute
        .invoke(
            parent,
            &[JsValue::String("id".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Bool(false));
}

// -----------------------------------------------------------------------
// toggleAttribute tests
// -----------------------------------------------------------------------

#[test]
fn toggle_attribute_adds_when_absent() {
    let (mut dom, parent, _, mut session) = setup();
    let result = ToggleAttribute
        .invoke(
            parent,
            &[JsValue::String("hidden".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Bool(true));
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert_eq!(attrs.get("hidden"), Some(&"".into()));
}

#[test]
fn toggle_attribute_removes_when_present() {
    let (mut dom, parent, _, mut session) = setup();
    {
        let mut attrs = dom.world_mut().get::<&mut Attributes>(parent).unwrap();
        attrs.set("hidden", "");
    }
    let result = ToggleAttribute
        .invoke(
            parent,
            &[JsValue::String("hidden".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Bool(false));
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert!(!attrs.contains("hidden"));
}

#[test]
fn toggle_attribute_force_true() {
    let (mut dom, parent, _, mut session) = setup();
    let result = ToggleAttribute
        .invoke(
            parent,
            &[JsValue::String("hidden".into()), JsValue::Bool(true)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Bool(true));
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert!(attrs.contains("hidden"));
}

#[test]
fn toggle_attribute_force_false() {
    let (mut dom, parent, _, mut session) = setup();
    {
        let mut attrs = dom.world_mut().get::<&mut Attributes>(parent).unwrap();
        attrs.set("hidden", "");
    }
    let result = ToggleAttribute
        .invoke(
            parent,
            &[JsValue::String("hidden".into()), JsValue::Bool(false)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Bool(false));
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert!(!attrs.contains("hidden"));
}

#[test]
fn toggle_attribute_rejects_invalid_name() {
    let (mut dom, parent, _, mut session) = setup();
    let err = ToggleAttribute
        .invoke(
            parent,
            &[JsValue::String(String::new().into())],
            &mut session,
            &mut dom,
        )
        .unwrap_err();
    assert_eq!(err.kind, DomApiErrorKind::InvalidCharacterError);
}

// -----------------------------------------------------------------------
// getAttributeNames tests
// -----------------------------------------------------------------------

#[test]
fn get_attribute_names() {
    let (mut dom, parent, _, mut session) = setup();
    {
        let mut attrs = dom.world_mut().get::<&mut Attributes>(parent).unwrap();
        attrs.set("id", "x");
        attrs.set("class", "y");
    }
    let result = GetAttributeNames
        .invoke(parent, &[], &mut session, &mut dom)
        .unwrap();
    if let JsValue::String(s) = result {
        let s = s.to_scalar();
        let names: Vec<&str> = s.split('\0').collect();
        assert!(names.contains(&"id"));
        assert!(names.contains(&"class"));
    } else {
        panic!("expected string");
    }
}

#[test]
fn get_attribute_names_empty() {
    let (mut dom, parent, _, mut session) = setup();
    let result = GetAttributeNames
        .invoke(parent, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String(String::new().into()));
}

// -----------------------------------------------------------------------
// className getter/setter tests
// -----------------------------------------------------------------------

#[test]
fn classname_get_set() {
    let (mut dom, parent, _, mut session) = setup();
    // Initially empty.
    let result = GetClassName
        .invoke(parent, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String(String::new().into()));

    // Set.
    SetClassName
        .invoke(
            parent,
            &[JsValue::String("foo bar".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetClassName
        .invoke(parent, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String("foo bar".into()));
}

// -----------------------------------------------------------------------
// id getter/setter tests
// -----------------------------------------------------------------------

#[test]
fn id_get_set() {
    let (mut dom, parent, _, mut session) = setup();
    let result = GetId.invoke(parent, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String(String::new().into()));

    SetId
        .invoke(
            parent,
            &[JsValue::String("main".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetId.invoke(parent, &[], &mut session, &mut dom).unwrap();
    assert_eq!(result, JsValue::String("main".into()));
}

// -----------------------------------------------------------------------
// data_attr_to_camel / camel_to_data_attr tests
// -----------------------------------------------------------------------

#[test]
fn data_attr_to_camel_basic() {
    assert_eq!(data_attr_to_camel(&"data-foo-bar".into()), "fooBar");
    assert_eq!(data_attr_to_camel(&"data-x".into()), "x");
    assert_eq!(data_attr_to_camel(&"data-foo-bar-baz".into()), "fooBarBaz");
}

#[test]
fn camel_to_data_attr_basic() {
    assert_eq!(camel_to_data_attr(&"fooBar".into()), "data-foo-bar");
    assert_eq!(camel_to_data_attr(&"x".into()), "data-x");
    assert_eq!(camel_to_data_attr(&"fooBarBaz".into()), "data-foo-bar-baz");
}

#[test]
fn data_attr_roundtrip() {
    let camel = data_attr_to_camel(&"data-my-value".into());
    let attr = camel_to_data_attr(&camel);
    assert_eq!(attr, "data-my-value");
}

// -----------------------------------------------------------------------
// dataset tests
// -----------------------------------------------------------------------

#[test]
fn dataset_set_and_get() {
    let (mut dom, parent, _, mut session) = setup();
    DatasetSet
        .invoke(
            parent,
            &[
                JsValue::String("fooBar".into()),
                JsValue::String("42".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = DatasetGet
        .invoke(
            parent,
            &[JsValue::String("fooBar".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::String("42".into()));

    // Verify it's stored as data-foo-bar.
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert_eq!(attrs.get("data-foo-bar"), Some(&"42".into()));
}

#[test]
fn dataset_get_missing() {
    let (mut dom, parent, _, mut session) = setup();
    let result = DatasetGet
        .invoke(
            parent,
            &[JsValue::String("missing".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Undefined);
}

#[test]
fn dataset_delete() {
    let (mut dom, parent, _, mut session) = setup();
    {
        let mut attrs = dom.world_mut().get::<&mut Attributes>(parent).unwrap();
        attrs.set("data-foo-bar", "val");
    }
    DatasetDelete
        .invoke(
            parent,
            &[JsValue::String("fooBar".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert!(!attrs.contains("data-foo-bar"));
}

#[test]
fn dataset_keys() {
    let (mut dom, parent, _, mut session) = setup();
    {
        let mut attrs = dom.world_mut().get::<&mut Attributes>(parent).unwrap();
        attrs.set("data-x", "1");
        attrs.set("data-foo-bar", "2");
        attrs.set("class", "ignore");
    }
    let result = DatasetKeys
        .invoke(parent, &[], &mut session, &mut dom)
        .unwrap();
    if let JsValue::String(s) = result {
        let s = s.to_scalar();
        let keys: Vec<&str> = s.split_terminator('\0').collect();
        assert_eq!(keys.len(), 2);
        assert!(keys.contains(&"x"));
        assert!(keys.contains(&"fooBar"));
    } else {
        panic!("expected string");
    }
}

#[test]
fn dataset_keys_excludes_uppercase_remainder() {
    // HTML §3.2.6.6 get-name-value-pairs step 2: a `data-*` attribute whose
    // remainder contains an ASCII upper alpha (reachable via setAttributeNS /
    // foreign content) is NOT a DOMStringMap pair, so it is absent from keys().
    let (mut dom, parent, _, mut session) = setup();
    {
        let mut attrs = dom.world_mut().get::<&mut Attributes>(parent).unwrap();
        attrs.set("data-foo-bar", "1");
        attrs.set("data-fooBar", "2"); // uppercase remainder → excluded
    }
    let result = DatasetKeys
        .invoke(parent, &[], &mut session, &mut dom)
        .unwrap();
    let JsValue::String(s) = result else {
        panic!("expected string");
    };
    let s = s.to_scalar();
    let keys: Vec<&str> = s.split_terminator('\0').collect();
    assert_eq!(keys, vec!["fooBar"]);
    let alias = [JsValue::String("foo-bar".into())];
    assert_eq!(
        DatasetGet
            .invoke(parent, &alias, &mut session, &mut dom)
            .unwrap(),
        JsValue::Undefined
    );
    DatasetDelete
        .invoke(parent, &alias, &mut session, &mut dom)
        .unwrap();
    assert_eq!(
        DatasetGet
            .invoke(
                parent,
                &[JsValue::String("fooBar".into())],
                &mut session,
                &mut dom
            )
            .unwrap(),
        JsValue::String("1".into())
    );
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert_eq!(attrs.get("data-fooBar"), Some(&"2".into()));
}

#[test]
fn dataset_set_rejects_dash_lower_with_syntax_error() {
    // HTML §3.2.6.6 setter step 1: a `-` followed by an ASCII lower alpha
    // has no round-tripping `data-*` form → SyntaxError.
    let (mut dom, parent, _, mut session) = setup();
    let err = DatasetSet
        .invoke(
            parent,
            &[
                JsValue::String("foo-bar".into()),
                JsValue::String("x".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap_err();
    assert_eq!(err.kind, DomApiErrorKind::SyntaxError);
    // Nothing was written.
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert!(!attrs.contains("data-foo-bar"));
}

#[test]
fn dataset_set_dash_digit_is_allowed() {
    // Step 1 only rejects `-` + ASCII *lower alpha*; `-` + digit is fine and
    // round-trips (data_attr_to_camel keeps a `-` not followed by lowercase).
    let (mut dom, parent, _, mut session) = setup();
    DatasetSet
        .invoke(
            parent,
            &[JsValue::String("a-1".into()), JsValue::String("v".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert_eq!(attrs.get("data-a-1"), Some(&"v".into()));
}

#[test]
fn dataset_set_rejects_invalid_attribute_char() {
    // HTML §3.2.6.6 setter step 4: the derived `data-*` name must be a valid
    // attribute local name (DOM §1.4) — an embedded space / `=` / `>` throws
    // InvalidCharacterError.
    let (mut dom, parent, _, mut session) = setup();
    for bad in ["a b", "a=b", "a>b", "a/b"] {
        let err = DatasetSet
            .invoke(
                parent,
                &[JsValue::String(bad.into()), JsValue::String("x".into())],
                &mut session,
                &mut dom,
            )
            .unwrap_err();
        assert_eq!(
            err.kind,
            DomApiErrorKind::InvalidCharacterError,
            "expected InvalidCharacterError for dataset[{bad:?}]"
        );
    }
}

#[test]
fn dataset_set_non_ascii_whitespace_key_is_stored() {
    // Step 4 forbids only *ASCII* whitespace (DOM §1.4); a key with non-ASCII
    // whitespace (NBSP) is a valid attribute local name and is stored, not
    // rejected. Regression for the Codex P2 on the step-4 validator reuse.
    let (mut dom, parent, _, mut session) = setup();
    DatasetSet
        .invoke(
            parent,
            &[
                JsValue::String("a\u{00A0}b".into()),
                JsValue::String("v".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert_eq!(attrs.get("data-a\u{00A0}b"), Some(&"v".into()));
}

#[test]
fn dataset_set_uppercase_key_round_trips() {
    // A camelCase key with an uppercase letter is valid (step 2 folds it to
    // `-` + lowercase); it stores `data-foo-bar` and re-enumerates as `fooBar`.
    let (mut dom, parent, _, mut session) = setup();
    DatasetSet
        .invoke(
            parent,
            &[
                JsValue::String("fooBar".into()),
                JsValue::String("v".into()),
            ],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let attrs = dom.world().get::<&Attributes>(parent).unwrap();
    assert_eq!(attrs.get("data-foo-bar"), Some(&"v".into()));
}

#[test]
fn toggle_attribute_rev_version() {
    let (mut dom, parent, _child, mut session) = setup();
    let v1 = dom.inclusive_descendants_version(parent);
    ToggleAttribute
        .invoke(
            parent,
            &[JsValue::String("hidden".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let v2 = dom.inclusive_descendants_version(parent);
    assert_ne!(v1, v2);
}

#[test]
fn set_class_name_rev_version() {
    let (mut dom, parent, _child, mut session) = setup();
    let v1 = dom.inclusive_descendants_version(parent);
    SetClassName
        .invoke(
            parent,
            &[JsValue::String("foo".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let v2 = dom.inclusive_descendants_version(parent);
    assert_ne!(v1, v2);
}

#[test]
fn set_id_rev_version() {
    let (mut dom, parent, _child, mut session) = setup();
    let v1 = dom.inclusive_descendants_version(parent);
    SetId
        .invoke(
            parent,
            &[JsValue::String("myid".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let v2 = dom.inclusive_descendants_version(parent);
    assert_ne!(v1, v2);
}

#[test]
fn dataset_set_rev_version() {
    let (mut dom, parent, _child, mut session) = setup();
    let v1 = dom.inclusive_descendants_version(parent);
    DatasetSet
        .invoke(
            parent,
            &[JsValue::String("foo".into()), JsValue::String("bar".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let v2 = dom.inclusive_descendants_version(parent);
    assert_ne!(v1, v2);
}

#[test]
fn dataset_delete_rev_version() {
    let (mut dom, parent, _child, mut session) = setup();
    {
        let mut attrs = dom.world_mut().get::<&mut Attributes>(parent).unwrap();
        attrs.set("data-foo", "bar");
    }
    let v1 = dom.inclusive_descendants_version(parent);
    DatasetDelete
        .invoke(
            parent,
            &[JsValue::String("foo".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let v2 = dom.inclusive_descendants_version(parent);
    assert_ne!(v1, v2);
}

#[test]
fn data_attr_to_camel_non_lowercase() {
    // Dash followed by non-lowercase should preserve dash + char.
    assert_eq!(data_attr_to_camel(&"data-foo-Bar".into()), "foo-Bar");
    assert_eq!(data_attr_to_camel(&"data-foo-1".into()), "foo-1");
    assert_eq!(data_attr_to_camel(&"data-foo-bar".into()), "fooBar");
    // Trailing dash should be preserved.
    assert_eq!(data_attr_to_camel(&"data-foo-".into()), "foo-");
}

// -----------------------------------------------------------------------
// InlineStyle cache invalidation on attribute mutation (Codex #335 R5 F15)
// -----------------------------------------------------------------------

/// Seed a `style` attribute plus a hydrated `InlineStyle` cache, mimicking
/// a prior `el.style.*` read that materialized the component.
fn seed_hydrated_style(dom: &mut EcsDom, entity: Entity, css_decl: (&str, &str)) {
    {
        let mut attrs = dom.world_mut().get::<&mut Attributes>(entity).unwrap();
        attrs.set("style", format!("{}: {}", css_decl.0, css_decl.1));
    }
    let mut style = elidex_ecs::InlineStyle::default();
    style.set(css_decl.0, css_decl.1);
    dom.world_mut().insert_one(entity, style).unwrap();
    assert!(
        dom.world().get::<&elidex_ecs::InlineStyle>(entity).is_ok(),
        "precondition: InlineStyle cache present"
    );
}

/// Codex #335 R5 F15: the `RemoveAttribute` handler must route through the
/// `EcsDom::remove_attribute` chokepoint so removing the `style` attribute
/// invalidates the lazily-hydrated `InlineStyle` cache — otherwise a prior
/// read leaves a stale component that resurrects the removed declaration.
/// This pins the engine-independent handler (the path boa's generic
/// `removeAttribute` and the VM's reflected-attribute removals share).
#[test]
fn remove_attribute_style_invalidates_inline_style_cache() {
    let (mut dom, parent, _, mut session) = setup();
    seed_hydrated_style(&mut dom, parent, ("color", "red"));
    RemoveAttribute
        .invoke(
            parent,
            &[JsValue::String("style".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert!(
        dom.world()
            .get::<&Attributes>(parent)
            .map_or(true, |a| !a.contains("style")),
        "style attribute should be removed"
    );
    assert!(
        dom.world().get::<&elidex_ecs::InlineStyle>(parent).is_err(),
        "stale InlineStyle cache survived removeAttribute('style')"
    );
}

/// Codex #335 R6 F21: when the receiver is not a live Element,
/// `EcsDom::set_attribute` returns `false`; `toggleAttribute` must surface
/// that as an error rather than claim a phantom add (mirrors
/// `SetAttribute`'s `NotFoundError`).
#[test]
fn toggle_attribute_on_non_element_errors() {
    let mut dom = EcsDom::new();
    // A Document node is a non-Element receiver: `set_attribute` returns
    // `false` for it, so the add branch must error.
    let doc = dom.create_document_root();
    let mut session = SessionCore::new();
    let result = ToggleAttribute.invoke(
        doc,
        &[JsValue::String("hidden".into())],
        &mut session,
        &mut dom,
    );
    assert!(result.is_err());
    assert!(dom.world().get::<&Attributes>(doc).is_err());
}

/// Codex #335 R10 F32: `removeAttribute` on a stale/non-Element receiver
/// must error, uniform with the rest of the Element attribute surface —
/// `EcsDom::remove_attribute` silently short-circuits on such a receiver,
/// so the up-front liveness guard surfaces the error. (A live Element with
/// the attribute merely absent stays a correct no-op — not covered here.)
#[test]
fn remove_attribute_on_non_element_errors() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut session = SessionCore::new();
    let result =
        RemoveAttribute.invoke(doc, &[JsValue::String("id".into())], &mut session, &mut dom);
    assert!(result.is_err());
}

/// Codex #335 R9 F29: `toggleAttribute(name, false)` (forced removal) on a
/// stale/non-Element receiver must also error — the `has` probe collapses
/// to false and the forced-removal branch reaches no chokepoint, so the
/// up-front receiver-liveness guard is what surfaces the error.
#[test]
fn toggle_attribute_force_false_on_non_element_errors() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut session = SessionCore::new();
    let result = ToggleAttribute.invoke(
        doc,
        &[JsValue::String("hidden".into()), JsValue::Bool(false)],
        &mut session,
        &mut dom,
    );
    assert!(result.is_err());
}

/// F15 audit: `toggleAttribute('style')` (removal branch) shares the same
/// chokepoint-bypass class and must also invalidate the cache.
#[test]
fn toggle_attribute_style_off_invalidates_inline_style_cache() {
    let (mut dom, parent, _, mut session) = setup();
    seed_hydrated_style(&mut dom, parent, ("color", "red"));
    let result = ToggleAttribute
        .invoke(
            parent,
            &[JsValue::String("style".into()), JsValue::Bool(false)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Bool(false));
    assert!(
        dom.world().get::<&elidex_ecs::InlineStyle>(parent).is_err(),
        "stale InlineStyle cache survived toggleAttribute('style', false)"
    );
}

// -----------------------------------------------------------------------
// chokepoint routing: className / id / dataset setters dispatch
// MutationEvent::AttributeChange (slot
// #11-attr-handler-chokepoint-mutationevent) — these handlers previously
// wrote `Attributes` directly + bumped `rev_version`, bypassing the
// `EcsDom::set_attribute` chokepoint, so MutationObserver consumers never
// saw className/id/dataset writes.
// -----------------------------------------------------------------------

#[test]
fn classname_id_dataset_setters_dispatch_mutation_event() {
    use crate::test_util::AttrChangeCounter;

    let (mut dom, el, _, mut session) = setup();
    let hook = AttrChangeCounter::default();
    let count = hook.count.clone();
    dom.set_mutation_dispatcher(Box::new(hook));

    SetClassName
        .invoke(el, &[JsValue::String("a".into())], &mut session, &mut dom)
        .unwrap();
    SetId
        .invoke(el, &[JsValue::String("x".into())], &mut session, &mut dom)
        .unwrap();
    DatasetSet
        .invoke(
            el,
            &[JsValue::String("foo".into()), JsValue::String("v".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(
        *count.lock().unwrap(),
        3,
        "className/id/dataset.set must each route through the chokepoint and dispatch one AttributeChange"
    );

    // dataset.delete of a present key fires one record; an absent key fires
    // none (the chokepoint's removal gating, inherited by routing).
    DatasetDelete
        .invoke(el, &[JsValue::String("foo".into())], &mut session, &mut dom)
        .unwrap();
    DatasetDelete
        .invoke(
            el,
            &[JsValue::String("missing".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(
        *count.lock().unwrap(),
        4,
        "present dataset.delete fires one record; absent dataset.delete fires none"
    );
}

#[test]
fn attribute_key_dataset_round_trip() {
    use elidex_plugin::DomString;
    let (mut dom, el, _, mut session) = setup();
    let keys = |dom: &mut EcsDom, session: &mut SessionCore| {
        let JsValue::String(list) = DatasetKeys.invoke(el, &[], session, dom).unwrap() else {
            panic!()
        };
        decode_dataset_keys(&list).collect::<Vec<_>>()
    };
    assert!(keys(&mut dom, &mut session).is_empty());
    dom.set_attribute(el, "data-", "empty");
    assert_eq!(keys(&mut dom, &mut session), [DomString::default()]);
    let mut expected = vec![DomString::default()];
    for unit in [0xd800, 0xfffd] {
        let suffix = |s: &str| DomString::from_units(s.encode_utf16().chain([unit]).collect());
        for (attr, key) in [("data-x--foo", "x-Foo"), ("data-x-foo", "xFoo")] {
            dom.set_attribute(el, &suffix(attr), expected.len().to_string());
            expected.push(suffix(key));
        }
    }
    assert_eq!(keys(&mut dom, &mut session), expected);
    dom.remove_attribute(el, "data-");
    expected.remove(0);
    let actual = keys(&mut dom, &mut session);
    assert_eq!(actual, expected);
    for (i, key) in actual.into_iter().enumerate() {
        let value = DatasetGet
            .invoke(el, &[JsValue::String(key)], &mut session, &mut dom)
            .unwrap();
        assert_eq!(value, JsValue::String((i + 1).to_string().into()));
    }
    dom.set_attribute(el, "data-", "last");
    expected.push(DomString::default());
    assert_eq!(keys(&mut dom, &mut session), expected);
}

#[test]
fn attribute_key_cache_and_removal_by_name() {
    use elidex_ecs::{AttrData, AttrEntityCache};
    use elidex_plugin::DomString;
    use elidex_script_session::JsObjectRef;
    let (mut dom, el, _, mut session) = setup();
    let key = |prefix, suffix| JsValue::String(DomString::from_units(vec![prefix, suffix]));
    let high = key(0x61, 0xd800);
    let upper = key(0x41, 0xd800);
    let replacement = key(0x61, 0xfffd);
    let set = |dom: &mut EcsDom, session: &mut SessionCore, name: &JsValue, value: &str| {
        SetAttribute
            .invoke(
                el,
                &[name.clone(), JsValue::String(value.into())],
                session,
                dom,
            )
            .unwrap();
    };
    let node = |dom: &mut EcsDom, session: &mut SessionCore, name: &JsValue| {
        crate::GetAttributeNode
            .invoke(el, std::slice::from_ref(name), session, dom)
            .unwrap()
    };
    set(&mut dom, &mut session, &high, "before");
    set(&mut dom, &mut session, &replacement, "sibling");
    let h = node(&mut dom, &mut session, &high);
    let r = node(&mut dom, &mut session, &replacement);
    assert_ne!(h, r);
    assert_eq!(node(&mut dom, &mut session, &upper), h);
    set(&mut dom, &mut session, &upper, "after");
    // Inspect the cached entities before another lookup can refresh their values.
    for (attr, expected) in [(&h, "after"), (&r, "sibling")] {
        let JsValue::ObjectRef(id) = attr else {
            panic!()
        };
        let (entity, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(*id))
            .unwrap();
        assert_eq!(
            dom.world().get::<&AttrData>(entity).unwrap().value,
            expected
        );
    }
    assert_eq!(node(&mut dom, &mut session, &high), h);
    RemoveAttribute
        .invoke(el, &[upper], &mut session, &mut dom)
        .unwrap();
    assert_eq!(node(&mut dom, &mut session, &high), JsValue::Null);
    assert_eq!(
        dom.world()
            .get::<&AttrEntityCache>(el)
            .unwrap()
            .entries
            .len(),
        1
    );
    assert_eq!(node(&mut dom, &mut session, &replacement), r);
    assert_eq!(dom.get_attribute(el, "a\u{fffd}"), Some("sibling".into()));
}

#[test]
fn attribute_key_foreign_removals_and_dataset_exclusion() {
    use elidex_ecs::{Namespace, NewNodeOwner};
    use elidex_plugin::DomString;
    for ns in [Namespace::Svg, Namespace::MathMl] {
        let (mut dom, _, _, mut session) = setup();
        let el = dom.create_element_ns(
            "x",
            ns,
            Attributes::default(),
            NewNodeOwner::ownerless_fixture(),
        );
        let mut call = |handler: &dyn DomApiHandler, args: &[JsValue]| {
            handler.invoke(el, args, &mut session, &mut dom).unwrap()
        };
        let [upper, lower] =
            [0x41, 0x61].map(|prefix| JsValue::String(DomString::from_units(vec![prefix, 0xd800])));
        let sibling = JsValue::String("lower".into());
        call(&SetAttribute, &[lower.clone(), sibling.clone()]);
        let retained = call(&crate::GetAttributeNode, std::slice::from_ref(&lower));
        for by_node in [false, true] {
            call(
                &SetAttribute,
                &[upper.clone(), JsValue::String("upper".into())],
            );
            let selected = call(&crate::GetAttributeNode, std::slice::from_ref(&upper));
            assert_ne!(selected, retained);
            if by_node {
                call(&crate::RemoveAttributeNode, &[selected]);
            } else {
                call(&RemoveAttribute, std::slice::from_ref(&upper));
            }
            assert_eq!(
                call(&GetAttribute, std::slice::from_ref(&upper)),
                JsValue::Null
            );
            assert_eq!(call(&GetAttribute, std::slice::from_ref(&lower)), sibling);
            assert_eq!(
                call(&crate::GetAttributeNode, std::slice::from_ref(&lower)),
                retained
            );
        }
        let name = JsValue::String("data-X".into());
        let value = JsValue::String("visible".into());
        call(&SetAttribute, &[name.clone(), value.clone()]);
        assert_eq!(call(&GetAttribute, &[name]), value);
        assert_eq!(call(&DatasetKeys, &[]), JsValue::String("".into()));
        assert_eq!(dom.get_attribute(el, "data-X"), Some("visible".into()));
        assert!(!dom.has_attribute(el, "data-x"));
    }
}
