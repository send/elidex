//! DOM §§4.2.4 and 4.9. Compare ID lookup to an independent, forward light-tree walk.
use super::*;
use crate::dom::{MutationDispatcher, MutationEvent};
use elidex_plugin::DomString;

pub(super) fn checked_first(
    dom: &EcsDom,
    root: Entity,
    id: impl Into<DomString>,
) -> Option<Entity> {
    let id = id.into();
    let mut next = dom.get_first_child(root);
    let mut resume = Vec::new();
    let mut expected = None;
    while let Some(node) = next {
        next = dom.get_next_sibling(node);
        if !dom.is_shadow_root(node) {
            if dom
                .world()
                .get::<&Attributes>(node)
                .is_ok_and(|attrs| attrs.get("id") == Some(&id))
            {
                expected = Some(node);
                break;
            }
            if let Some(child) = dom.get_first_child(node) {
                resume.extend(next);
                next = Some(child);
            }
        }
        if next.is_none() {
            next = resume.pop();
        }
    }
    let version = dom.inclusive_descendants_version(root);
    assert_eq!(
        dom.find_by_id(root, id.clone()),
        expected,
        "{root:?} {id:?}"
    );
    assert_eq!(dom.inclusive_descendants_version(root), version);
    expected
}

fn check(dom: &EcsDom, root: Entity) {
    for key in ["", "x", "y", "missing", "�"] {
        checked_first(dom, root, key);
    }
    checked_first(dom, root, DomString::from_units(vec![0xd800]));
}

struct CheckRoots([Entity; 3]);

impl MutationDispatcher for CheckRoots {
    fn dispatch(&mut self, _: &MutationEvent<'_>, dom: &mut EcsDom) {
        for root in self.0 {
            check(dom, root);
        }
    }
}

#[test]
fn id_lookup_during_mutations_and_between_move_steps() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let fragment = dom.create_document_fragment_ownerless_fixture();
    let host = elem(&mut dom, "div");
    assert!(dom.append_child(doc, host));
    let shadow = dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
    let roots = [doc, fragment, shadow];
    dom.set_mutation_dispatcher(Box::new(CheckRoots(roots)));
    let [a, b, c] = ["x", "x", "y"].map(|value| {
        let mut attrs = Attributes::default();
        attrs.set("id", value);
        dom.create_element_ownerless_fixture("span", attrs)
    });
    assert!(dom.insert_children_before(fragment, &[a, b], None));
    assert!(dom.append_child(shadow, c));
    assert_eq!(
        dom.insert_fragment_children(host, fragment, None),
        Some(vec![a, b])
    );
    assert_eq!(dom.insert_fragment_children(host, fragment, None), None);
    assert_eq!(checked_first(&dom, fragment, "x"), None);
    assert_eq!(checked_first(&dom, doc, "x"), Some(a));
    assert!(dom.move_for_slot_steps(b, host, Some(a), |tree| check(tree, doc)));
    assert_eq!(checked_first(&dom, doc, "x"), Some(b));
    assert!(!dom.move_for_slot_steps(a, shadow, None, |_| panic!("different roots")));
    check(&dom, doc);
    assert!(dom.set_attribute_without_dispatch(b, "id", ""));
    assert_eq!(checked_first(&dom, doc, ""), Some(b));
    assert_eq!(checked_first(&dom, doc, "x"), Some(a));
    let _ = dom.set_attribute(a, "id", DomString::from_units(vec![0xd800]));
    check(&dom, doc);
    let _ = dom.remove_attribute(a, "id");
    assert!(dom.append_child(shadow, b));
    for root in roots {
        check(&dom, root);
    }
}

#[test]
fn id_lookup_after_clone_and_host_destruction() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let host = elem(&mut dom, "div");
    let _ = dom.set_attribute(host, "id", "x");
    assert!(dom.append_child(doc, host));
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let [light, inner] = ["span", "button"].map(|tag| {
        let node = elem(&mut dom, tag);
        let _ = dom.set_attribute(node, "id", "x");
        node
    });
    assert!(dom.append_child(host, light));
    assert!(dom.append_child(shadow, inner));
    assert_eq!(checked_first(&dom, host, "x"), Some(light));
    let copy = dom
        .clone_subtree(host, &mut Vec::new(), NewNodeOwner::NONE)
        .unwrap();
    let copy_child = checked_first(&dom, copy, "x").unwrap();
    assert_ne!(copy_child, light);
    assert!(dom.append_child(doc, copy));
    assert_eq!(checked_first(&dom, doc, "x"), Some(host));
    assert!(dom.destroy_entity(host));
    assert_eq!(checked_first(&dom, shadow, "x"), Some(inner));
    assert_eq!(checked_first(&dom, doc, "x"), Some(copy));
    assert!(dom.despawn_subtree(copy));
    assert_eq!(checked_first(&dom, doc, "x"), None);
}
