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
    let key = DomString::from_units(vec![0xd800]);
    assert_eq!(dom.remove_attribute(a, "id"), Some(key.clone()));
    assert_eq!(checked_first(&dom, doc, key), None);
    assert_eq!(dom.set_attribute(a, "id", "new").old_value, None);
    assert_eq!(checked_first(&dom, doc, "new"), Some(a));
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

#[test]
fn fragment_before_reference_and_duplicate_removal() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let fragment = dom.create_document_fragment_ownerless_fixture();
    let first = elem(&mut dom, "span");
    let last = elem(&mut dom, "span");
    dom.set_attribute(first, "xml:id", "qualified");
    for node in [first, last] {
        dom.set_attribute(node, "id", "same");
    }
    assert!(dom.append_child(doc, last));
    assert!(dom.append_child(fragment, first));
    assert_eq!(
        dom.insert_fragment_children(doc, fragment, Some(last)),
        Some(vec![first])
    );
    assert_eq!(checked_first(&dom, doc, "qualified"), None);
    assert_eq!(checked_first(&dom, doc, "same"), Some(first));
    assert!(dom.remove_child(doc, first));
    assert_eq!(checked_first(&dom, doc, "same"), Some(last));
    assert!(dom.insert_before(doc, first, last));
    assert_eq!(checked_first(&dom, doc, "same"), Some(first));
}

#[test]
fn shallow_and_deep_copies_in_another_document() {
    let mut dom = EcsDom::new();
    let a = dom.create_document_root();
    let b = dom.create_document_node();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");
    dom.set_attribute(parent, "id", "parent");
    dom.set_attribute(child, "id", "child");
    assert!(dom.append_child(a, parent));
    assert!(dom.append_child(parent, child));
    let owner = dom.node_document_for_new_nodes(b);
    let shallow = dom.clone_node_shallow(parent, owner).unwrap();
    assert!(dom.append_child(b, shallow));
    assert_eq!(checked_first(&dom, b, "parent"), Some(shallow));
    assert_eq!(checked_first(&dom, b, "child"), None);
    let deep = dom.clone_subtree(parent, &mut Vec::new(), owner).unwrap();
    assert!(dom.replace_child(b, deep, shallow));
    let copy = dom.get_first_child(deep).unwrap();
    assert_ne!(child, copy);
    dom.set_attribute(child, "id", "original");
    assert_eq!(checked_first(&dom, b, "parent"), Some(deep));
    assert_eq!(checked_first(&dom, b, "child"), Some(copy));
    assert_eq!(checked_first(&dom, b, "original"), None);
    assert_eq!(checked_first(&dom, a, "child"), None);
    assert_eq!(checked_first(&dom, a, "original"), Some(child));
}

struct Transfer {
    documents: [Entity; 2],
    subtree: Entity,
    grandchild: Entity,
    contents: Entity,
    inside: Entity,
    phases: std::sync::Arc<std::sync::Mutex<Vec<Option<Entity>>>>,
}

impl Transfer {
    fn verify(&self, dom: &EcsDom, attached: Option<Entity>) {
        for doc in self.documents {
            assert_eq!(
                checked_first(dom, doc, "unique"),
                (attached == Some(doc)).then_some(self.grandchild)
            );
            assert_eq!(checked_first(dom, doc, "inside"), None);
        }
        assert_eq!(
            checked_first(dom, self.subtree, "unique"),
            Some(self.grandchild)
        );
        assert_eq!(checked_first(dom, self.subtree, "inside"), None);
        assert_eq!(
            checked_first(dom, self.contents, "inside"),
            Some(self.inside)
        );
        assert_eq!(checked_first(dom, self.contents, "unique"), None);
    }
}

impl MutationDispatcher for Transfer {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        let attached = match *event {
            MutationEvent::Remove { node, .. } if node == self.subtree => None,
            MutationEvent::Insert { node, parent, .. } if node == self.subtree => Some(parent),
            _ => return,
        };
        self.verify(dom, attached);
        self.phases.lock().unwrap().push(attached);
    }
}

#[test]
fn transfer_subtree_and_template_between_documents() {
    use std::sync::{Arc, Mutex};
    let mut dom = EcsDom::new();
    let a = dom.create_document_root();
    let b = dom.create_document_node();
    let subtree = elem(&mut dom, "div");
    let branch = elem(&mut dom, "section");
    let grandchild = elem(&mut dom, "i");
    let template = elem(&mut dom, "template");
    let inside = elem(&mut dom, "p");
    let contents = dom.attach_template_contents(template, dom.node_document_for_new_nodes(a));
    dom.set_attribute(grandchild, "id", "unique");
    dom.set_attribute(inside, "id", "inside");
    for (parent, node) in [
        (a, subtree),
        (subtree, branch),
        (branch, grandchild),
        (subtree, template),
        (contents, inside),
    ] {
        assert!(dom.append_child(parent, node));
    }
    let phases = Arc::new(Mutex::new(Vec::new()));
    let probe = || Transfer {
        documents: [a, b],
        subtree,
        grandchild,
        contents,
        inside,
        phases: Arc::clone(&phases),
    };
    probe().verify(&dom, Some(a));
    dom.set_mutation_dispatcher(Box::new(probe()));
    assert!(dom.append_child(b, subtree));
    probe().verify(&dom, Some(b));
    assert!(dom.remove_child(b, subtree));
    probe().verify(&dom, None);
    assert!(dom.append_child(a, subtree));
    probe().verify(&dom, Some(a));
    assert_eq!(*phases.lock().unwrap(), [None, Some(b), None, Some(a)]);
}
