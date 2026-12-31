//! The controls that a form owns (HTML §4.10.2, §4.10.18.3).

use super::*;
use elidex_ecs::{Namespace, ShadowRootMode};

fn add(dom: &mut EcsDom, parent: Entity, tag: &str, attrs: &[(&str, &str)]) -> Entity {
    let mut attributes = Attributes::default();
    for (name, value) in attrs {
        attributes.set(*name, *value);
    }
    let element = dom.create_element_ownerless_fixture(tag, attributes);
    assert!(dom.append_child(parent, element));
    element
}

#[test]
fn the_controls_are_in_tree_order_and_each_is_there_once() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let before = add(&mut dom, doc, "input", &[("form", "f")]);
    let form = add(&mut dom, doc, "form", &[("id", "f")]);
    let plain = add(&mut dom, form, "input", &[]);
    let named = add(&mut dom, form, "input", &[("form", "f")]);
    let elsewhere = add(&mut dom, form, "input", &[("form", "g")]);
    let after = add(&mut dom, doc, "select", &[("form", "f")]);
    let other = add(&mut dom, doc, "form", &[("id", "g")]);
    assert_eq!(
        form_owned_controls(&dom, form),
        [before, plain, named, after]
    );
    assert_eq!(form_owned_controls(&dom, other), [elsewhere]);
}

#[test]
fn the_element_decides_whether_a_control_is_listed_and_resettable() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let form = add(&mut dom, doc, "form", &[]);
    for (tag, listed, resettable) in [
        ("button", true, false),
        ("fieldset", true, false),
        ("input", true, true),
        ("object", true, false),
        ("output", true, true),
        ("select", true, true),
        ("textarea", true, true),
        ("meter", false, false),
        ("progress", false, false),
        ("label", false, false),
        ("img", false, false),
        ("option", false, false),
    ] {
        let element = add(&mut dom, form, tag, &[]);
        assert_eq!(
            form_owned_controls(&dom, form).contains(&element),
            listed,
            "{tag}"
        );
        assert_eq!(is_resettable(&dom, element), resettable, "{tag}");
    }
    for kind in ["submit", "reset", "button", "image", "hidden"] {
        let input = add(&mut dom, form, "input", &[("type", kind)]);
        assert!(is_resettable(&dom, input), "{kind}");
    }
    let foreign = add(&mut dom, form, "input", &[]);
    dom.world_mut().insert_one(foreign, Namespace::Svg).unwrap();
    assert!(!form_owned_controls(&dom, form).contains(&foreign));
    assert!(!is_resettable(&dom, foreign));
}

/// Fill the tree of `root` with forms, and with controls inside and outside of them
/// for each kind of `form` attribute. Gives the forms.
fn fill(dom: &mut EcsDom, root: Entity) -> Vec<Entity> {
    let top = add(dom, root, "div", &[]);
    let _ = add(dom, top, "p", &[("id", "not-a-form")]);
    let mut parents = vec![top];
    for id in [
        Some("one"),
        Some("two"),
        Some("one"),
        Some("not-a-form"),
        Some(""),
        None,
    ] {
        let attrs: Vec<_> = id.map(|id| ("id", id)).into_iter().collect();
        parents.push(add(dom, top, "form", &attrs));
    }
    let nested = add(dom, parents[1], "form", &[("id", "nested")]);
    parents.push(nested);
    for parent in parents.clone() {
        let deeper = add(dom, parent, "div", &[]);
        let _ = add(dom, deeper, "input", &[]);
        for named in ["one", "two", "nested", "not-a-form", "nobody", ""] {
            let _ = add(dom, deeper, "input", &[("form", named)]);
        }
    }
    parents.split_off(1)
}

fn assert_agrees(dom: &EcsDom, forms: &[Entity], case: &str) {
    for (index, &form) in forms.iter().enumerate() {
        let mut owned = Vec::new();
        dom.traverse_descendants(dom.find_tree_root(form), |node| {
            if is_listed(dom, node) && resolve_form_owner(dom, node) == Some(form) {
                owned.push(node);
            }
            true
        });
        assert_eq!(
            form_owned_controls(dom, form),
            owned,
            "{case}, form {index}"
        );
    }
}

#[test]
fn the_listing_agrees_with_the_owner_of_each_control() {
    // The controls of the forms "one", "two", "one", "not-a-form", "", none and
    // "nested", by the kind of their association: 8 places name each ID, and each
    // form has one control without the attribute.
    let connected = [8 + 1, 8 + 1, 1, 1, 1, 1, 8 + 1];
    // Without the attribute's effect: the 7 controls of its own.
    let detached = [7; 7];

    let count = |dom: &EcsDom, forms: &[Entity]| -> Vec<usize> {
        forms
            .iter()
            .map(|&form| form_owned_controls(dom, form).len())
            .collect()
    };

    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let in_document = fill(&mut dom, doc);
    let host = add(&mut dom, doc, "div", &[]);
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let in_shadow = fill(&mut dom, shadow);
    let loose = dom.create_element_ownerless_fixture("div", Attributes::default());
    let in_loose = fill(&mut dom, loose);
    let loose_host = add(&mut dom, loose, "div", &[]);
    let loose_shadow = dom.attach_shadow(loose_host, ShadowRootMode::Open).unwrap();
    let in_loose_shadow = fill(&mut dom, loose_shadow);

    for (case, forms, expected) in [
        ("document", &in_document, connected),
        ("shadow tree", &in_shadow, connected),
        ("not connected", &in_loose, detached),
        ("shadow tree, not connected", &in_loose_shadow, detached),
    ] {
        assert_agrees(&dom, forms, case);
        assert_eq!(count(&dom, forms), expected, "{case}");
    }
}

#[test]
fn a_control_in_a_shadow_tree_below_the_form_is_not_in_the_listing() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let form = add(&mut dom, doc, "form", &[("id", "f")]);
    let host = add(&mut dom, form, "div", &[]);
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let _ = add(&mut dom, shadow, "input", &[]);
    let _ = add(&mut dom, shadow, "input", &[("form", "f")]);
    assert!(form_owned_controls(&dom, form).is_empty());
}

/// 2,000 levels, in a tree that is not connected.
#[test]
fn a_control_far_below_the_form_is_found() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut parent = form;
    for _ in 0..2_000 {
        parent = add(&mut dom, parent, "div", &[]);
    }
    let control = add(&mut dom, parent, "input", &[]);
    assert_eq!(form_owned_controls(&dom, form), [control]);
}
