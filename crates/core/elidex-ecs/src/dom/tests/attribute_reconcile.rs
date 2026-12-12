//! Tests for `EcsDom::reconcile_attribute_derived_components` — the
//! attribute-write chokepoint's derived-component reconcile. Covers the
//! `IframeData` re-derive half of slot
//! `#11-derived-component-attr-maintenance`: a generic `setAttribute` on a
//! live `<iframe>` keeps `IframeData` consistent with its content attributes.

use super::*;
use crate::components::IframeData;

/// Build a live `<iframe>` carrying an `IframeData` derived from an initial
/// `src` — the post-parse / post-clone shape the chokepoint reconciles.
fn iframe_with_data(dom: &mut EcsDom) -> Entity {
    let mut attrs = Attributes::default();
    attrs.set("src", "https://a.example/");
    let el = dom.create_element_ownerless_fixture("iframe", attrs);
    let derived = {
        let a = dom.world().get::<&Attributes>(el).unwrap();
        IframeData::from_attributes(&a)
    };
    dom.world_mut().insert_one(el, derived).unwrap();
    el
}

#[test]
fn set_attribute_rederives_iframe_data_src() {
    let mut dom = EcsDom::new();
    let el = iframe_with_data(&mut dom);
    assert_eq!(
        dom.world()
            .get::<&IframeData>(el)
            .unwrap()
            .src
            .as_ref()
            .and_then(elidex_plugin::DomString::as_scalar),
        Some("https://a.example/")
    );
    // Generic setAttribute("src", …) now re-derives IframeData via the
    // chokepoint reconcile seam (was stale before the fix).
    dom.set_attribute(el, "src", "https://b.example/");
    assert_eq!(
        dom.world()
            .get::<&IframeData>(el)
            .unwrap()
            .src
            .as_ref()
            .and_then(elidex_plugin::DomString::as_scalar),
        Some("https://b.example/")
    );
}

#[test]
fn set_attribute_syncs_cached_attr_node_value() {
    use crate::components::{AttrData, AttrEntityCache};
    use std::collections::HashMap;

    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("value", "old");
    let el = dom.create_element_ownerless_fixture("input", attrs);

    // Materialize the `Attr` node as `getAttributeNode("value")` would: an
    // `AttrData` entity + an `AttrEntityCache` mapping on the element.
    let attr_entity = dom.world_mut().spawn((AttrData {
        local_name: "value".to_string(),
        value: "old".into(),
        owner_element: Some(el),
    },));
    let mut cache = AttrEntityCache {
        entries: HashMap::new(),
    };
    cache.entries.insert("value".to_string(), attr_entity);
    dom.world_mut().insert_one(el, cache).unwrap();

    // A chokepoint write (ANY caller — a reflected IDL setter such as
    // `input.value` in default mode, the parser, or the reconciler — not
    // only `Element.setAttribute`) keeps the cached Attr node in sync.
    dom.set_attribute(el, "value", "new");
    assert_eq!(
        dom.world().get::<&AttrData>(attr_entity).unwrap().value,
        "new",
        "the set_attribute chokepoint syncs cached Attr-node values"
    );
}

#[test]
fn remove_attribute_rederives_iframe_data_src_to_none() {
    let mut dom = EcsDom::new();
    let el = iframe_with_data(&mut dom);
    dom.remove_attribute(el, "src");
    assert_eq!(dom.world().get::<&IframeData>(el).unwrap().src, None);
}

#[test]
fn non_src_iframe_attr_write_rederives_whole_struct() {
    let mut dom = EcsDom::new();
    let el = iframe_with_data(&mut dom);
    // A non-src iframe attribute write re-derives the WHOLE struct (not just
    // a single field), so `name` updates while `src` is preserved.
    dom.set_attribute(el, "name", "myframe");
    let ifd = dom.world().get::<&IframeData>(el).unwrap();
    assert_eq!(
        ifd.name
            .as_ref()
            .and_then(elidex_plugin::DomString::as_scalar),
        Some("myframe")
    );
    assert_eq!(
        ifd.src
            .as_ref()
            .and_then(elidex_plugin::DomString::as_scalar),
        Some("https://a.example/"),
        "src must be preserved when an unrelated iframe attr changes"
    );
}

#[test]
fn set_attribute_does_not_attach_iframe_data_to_non_iframe() {
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    // Presence-gated: a non-iframe that receives a `src` write must NOT gain
    // an IframeData component.
    dom.set_attribute(el, "src", "https://a.example/");
    assert!(
        dom.world().get::<&IframeData>(el).is_err(),
        "non-iframe must not gain IframeData from a src write"
    );
}
