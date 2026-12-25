use super::*;

#[test]
fn append_and_children() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child1 = elem(&mut dom, "span");
    let child2 = elem(&mut dom, "p");

    dom.append_child(parent, child1);
    dom.append_child(parent, child2);

    let children = dom.children(parent);
    assert_eq!(children, vec![child1, child2]);
}

#[test]
fn parent_relation() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");

    dom.append_child(parent, child);
    assert_eq!(dom.get_parent(child), Some(parent));
}

#[test]
fn remove_child_from_middle() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    let c = elem(&mut dom, "span");

    dom.append_child(parent, a);
    dom.append_child(parent, b);
    dom.append_child(parent, c);

    dom.remove_child(parent, b);

    let children = dom.children(parent);
    assert_eq!(children, vec![a, c]);
    assert_eq!(dom.get_parent(b), None);
}

#[test]
fn remove_first_child() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");

    dom.append_child(parent, a);
    dom.append_child(parent, b);
    dom.remove_child(parent, a);

    assert_eq!(dom.children(parent), vec![b]);
}

#[test]
fn remove_last_child() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");

    dom.append_child(parent, a);
    dom.append_child(parent, b);
    dom.remove_child(parent, b);

    assert_eq!(dom.children(parent), vec![a]);
}

#[test]
fn remove_only_child() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");

    dom.append_child(parent, child);
    dom.remove_child(parent, child);

    assert!(dom.children(parent).is_empty());
}

#[test]
fn reparenting_detaches_from_old_parent() {
    let mut dom = EcsDom::new();
    let parent_a = elem(&mut dom, "div");
    let parent_b = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");

    dom.append_child(parent_a, child);
    assert_eq!(dom.children(parent_a), vec![child]);

    dom.append_child(parent_b, child);
    assert!(dom.children(parent_a).is_empty());
    assert_eq!(dom.children(parent_b), vec![child]);
}

#[test]
fn self_append_rejected() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    assert!(!dom.append_child(e, e));
    assert!(dom.children(e).is_empty());
    assert_eq!(dom.get_parent(e), None);
}

#[test]
fn remove_non_child_returns_false() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let unrelated = elem(&mut dom, "span");
    assert!(!dom.remove_child(parent, unrelated));
}

#[test]
fn double_append_same_parent() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");

    dom.append_child(parent, child);
    dom.append_child(parent, child);

    assert_eq!(dom.children(parent), vec![child]);
}

#[test]
fn insert_before_first() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");

    dom.append_child(parent, b);
    assert!(dom.insert_before(parent, a, b));

    assert_eq!(dom.children(parent), vec![a, b]);
}

#[test]
fn insert_before_middle() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    let c = elem(&mut dom, "span");

    dom.append_child(parent, a);
    dom.append_child(parent, c);
    assert!(dom.insert_before(parent, b, c));

    assert_eq!(dom.children(parent), vec![a, b, c]);
}

#[test]
fn insert_before_invalid_ref() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let unrelated = elem(&mut dom, "span");

    assert!(!dom.insert_before(parent, a, unrelated));
}

#[test]
fn replace_child_basic() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    let c = elem(&mut dom, "p");

    dom.append_child(parent, a);
    dom.append_child(parent, b);

    assert!(dom.replace_child(parent, c, b));
    assert_eq!(dom.children(parent), vec![a, c]);
    assert_eq!(dom.get_parent(b), None);
}

#[test]
fn replace_only_child() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let old = elem(&mut dom, "span");
    let new = elem(&mut dom, "p");

    dom.append_child(parent, old);
    assert!(dom.replace_child(parent, new, old));

    assert_eq!(dom.children(parent), vec![new]);
}

#[test]
fn replace_child_invalid() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let unrelated = elem(&mut dom, "span");

    assert!(!dom.replace_child(parent, a, unrelated));
}

#[test]
fn replace_child_validates_before_detach() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let existing = elem(&mut dom, "span");
    let new_child = elem(&mut dom, "p");
    let unrelated = elem(&mut dom, "em");

    dom.append_child(parent, existing);
    dom.append_child(parent, new_child);

    assert!(!dom.replace_child(parent, new_child, unrelated));
    assert_eq!(dom.children(parent), vec![existing, new_child]);
}

#[test]
fn sibling_links_consistent() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    let c = elem(&mut dom, "span");

    dom.append_child(parent, a);
    dom.append_child(parent, b);
    dom.append_child(parent, c);

    assert_eq!(dom.get_next_sibling(a), Some(b));
    assert_eq!(dom.get_prev_sibling(a), None);
    assert_eq!(dom.get_prev_sibling(b), Some(a));
    assert_eq!(dom.get_next_sibling(b), Some(c));
    assert_eq!(dom.get_prev_sibling(c), Some(b));
    assert_eq!(dom.get_next_sibling(c), None);
}

#[test]
fn deep_tree() {
    let mut dom = EcsDom::new();
    let mut parent = elem(&mut dom, "div");
    let root = parent;

    for _ in 0..50 {
        let child = elem(&mut dom, "div");
        dom.append_child(parent, child);
        parent = child;
    }

    assert!(dom.children(parent).is_empty());
    assert_eq!(dom.children(root).len(), 1);
}

#[test]
fn for_each_shadow_inclusive_descendant_deep_tree_no_overflow() {
    // Pin the iterative-stack contract: a 5000-deep nesting must
    // not overflow the Rust call stack. Recursion would crash at
    // ~2-3k on a default 8 MiB stack — well below the 10_000-frame
    // MAX_ANCESTOR_DEPTH cap that previously gated the recursive
    // walker. The CE consumer's handle_insert dispatch path
    // synchronously walks shadow-inclusive descendants on every
    // mutation, so an adversarial deep DOM was a reachable
    // stack-overflow vector before this fix.
    let mut dom = EcsDom::new();
    let root = deep_tree_root(&mut dom, 5000);
    let mut visited = 0usize;
    dom.for_each_shadow_inclusive_descendant(root, &mut |_entity| {
        visited += 1;
    });
    // root + 5000 spans
    assert_eq!(visited, 5001);
}

#[test]
fn helper_methods() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    let c = elem(&mut dom, "span");

    dom.append_child(parent, a);
    dom.append_child(parent, b);
    dom.append_child(parent, c);

    assert_eq!(dom.get_parent(a), Some(parent));
    assert_eq!(dom.get_parent(parent), None);
    assert_eq!(dom.get_first_child(parent), Some(a));
    assert_eq!(dom.get_last_child(parent), Some(c));
    assert_eq!(dom.get_first_child(a), None);
    assert_eq!(dom.get_last_child(a), None);
    assert_eq!(dom.get_next_sibling(a), Some(b));
    assert_eq!(dom.get_next_sibling(b), Some(c));
    assert_eq!(dom.get_next_sibling(c), None);
    assert_eq!(dom.get_prev_sibling(a), None);
    assert_eq!(dom.get_prev_sibling(b), Some(a));
    assert_eq!(dom.get_prev_sibling(c), Some(b));
}

#[test]
fn many_siblings() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let mut entities = Vec::new();

    for _ in 0..100 {
        let child = elem(&mut dom, "span");
        dom.append_child(parent, child);
        entities.push(child);
    }

    let children = dom.children(parent);
    assert_eq!(children.len(), 100);
    assert_eq!(children, entities);

    dom.remove_child(parent, entities[50]);
    let children = dom.children(parent);
    assert_eq!(children.len(), 99);
    assert!(!children.contains(&entities[50]));
}

#[test]
fn insert_before_adjacent_prev_sibling() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    let c = elem(&mut dom, "span");

    dom.append_child(parent, a);
    dom.append_child(parent, b);
    dom.append_child(parent, c);

    assert!(dom.insert_before(parent, b, c));
    assert_eq!(dom.children(parent), vec![a, b, c]);
}

#[test]
fn replace_child_adjacent_sibling() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");

    dom.append_child(parent, a);
    dom.append_child(parent, b);

    assert!(dom.replace_child(parent, b, a));
    assert_eq!(dom.children(parent), vec![b]);
    assert_eq!(dom.get_parent(a), None);
}

// --- Circular reference rejection ---

#[test]
fn circular_append_rejected() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let b = elem(&mut dom, "span");

    dom.append_child(a, b);
    assert!(!dom.append_child(b, a));
    assert_eq!(dom.children(a), vec![b]);
    assert!(dom.children(b).is_empty());
}

#[test]
fn circular_deep_rejected() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let b = elem(&mut dom, "div");
    let c = elem(&mut dom, "div");

    dom.append_child(a, b);
    dom.append_child(b, c);
    assert!(!dom.append_child(c, a));
    assert_eq!(dom.children(b), vec![c]);
}

#[test]
fn circular_insert_before_rejected() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let b = elem(&mut dom, "span");
    let c = elem(&mut dom, "p");

    dom.append_child(a, b);
    dom.append_child(a, c);
    assert!(!dom.insert_before(b, a, c));
}

#[test]
fn circular_replace_child_rejected() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let b = elem(&mut dom, "span");
    let c = elem(&mut dom, "p");

    dom.append_child(a, b);
    dom.append_child(b, c);
    assert!(!dom.replace_child(b, a, c));
    assert_eq!(dom.children(b), vec![c]);
}

#[test]
fn exposed_child_count_tracks_links_not_subtree_changes() {
    let mut dom = EcsDom::new();
    let p = elem(&mut dom, "div");
    let other = elem(&mut dom, "div");
    let root = dom.attach_shadow(p, ShadowRootMode::Open).unwrap();
    let fragment = dom.create_document_fragment_ownerless_fixture();
    let a = elem(&mut dom, "a");
    let b = dom.create_text_ownerless_fixture("b");
    let c = dom.create_comment_ownerless_fixture("c");
    let leaf = elem(&mut dom, "span");
    let check = |dom: &EcsDom| {
        for id in [p, other, root, fragment, a] {
            assert_eq!(
                dom.exposed_child_count(id),
                dom.child_list_uncapped(id).len()
            );
            assert_eq!(
                dom.child_element_count(id),
                dom.child_list_uncapped(id)
                    .into_iter()
                    .filter(|&child| dom.is_element(child))
                    .count()
            );
        }
    };
    assert!(dom.append_child(root, leaf));
    assert!(dom.insert_children_before(fragment, &[a, b, c], None));
    check(&dom);
    assert_eq!(
        dom.insert_fragment_children(p, fragment, None),
        Some(vec![a, b, c])
    );
    check(&dom);
    assert_eq!(dom.first_exposed_child(p), Some(a));
    assert_eq!(dom.last_exposed_child(p), Some(c));
    assert!(dom.insert_before(p, c, a));
    assert!(!dom.append_child(a, p));
    assert!(!dom.remove_child(other, b));
    check(&dom);
    assert!(dom.append_child(a, leaf));
    assert!(dom.append_child(other, a));
    check(&dom);
    assert!(dom.replace_child(p, a, c));
    check(&dom);
    assert!(dom.remove_child(p, a));
    assert_eq!(dom.exposed_child_count(a), 1);
    assert!(dom.destroy_entity(b));
    check(&dom);
    assert!(dom.destroy_entity(p));
    check(&dom);
}

#[test]
fn exposed_child_count_rejects_attribute_before_any_edit() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let parent = dom.create_element_with_owner(
        "div",
        Attributes::default(),
        dom.node_document_for_new_nodes(doc),
    );
    let child = dom.create_text_with_owner("b", dom.node_document_for_new_nodes(doc));
    let attr = dom.create_attribute("x", dom.node_document_for_new_nodes(doc));
    assert!(dom.append_child(parent, child));
    let version = dom.inclusive_descendants_version(parent);
    assert!(!dom.insert_before(parent, attr, child));
    assert!(!dom.append_child(parent, attr));
    assert!(!dom.replace_child(parent, attr, child));
    assert_eq!(dom.inclusive_descendants_version(parent), version);
    assert_eq!(dom.exposed_child_count(parent), 1);
    assert_eq!(dom.child_list_uncapped(parent), [child]);
    assert_eq!(dom.get_parent(child), Some(parent));
    assert_eq!(dom.get_parent(attr), None);
}

#[test]
fn exposed_child_count_rejects_foreign_shadow_roots_at_either_end() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = dom.create_text_ownerless_fixture("a");
    let b = dom.create_text_ownerless_fixture("b");
    assert!(dom.insert_children_before(parent, &[a, b], None));
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let host = elem(&mut dom, "div");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        assert!(dom.remove_child(host, root));
        assert!(!dom.append_child(parent, root));
        assert!(!dom.insert_before(parent, root, a));
        assert!(!dom.replace_child(parent, root, b));
        assert_eq!(dom.get_parent(root), None);
    }
    assert_eq!(dom.child_list_uncapped(parent), [a, b]);
    assert_eq!(dom.exposed_child_count(parent), 2);
    assert_eq!(dom.first_exposed_child(parent), Some(a));
    assert_eq!(dom.last_exposed_child(parent), Some(b));
}

#[test]
fn exposed_indices_across_shadow_attachment_and_teardown() {
    use super::mutation_hook::{install_mock, MockEvent};
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let [a, b, c] = ["a", "b", "span"].map(|tag| elem(&mut dom, tag));
    assert!(dom.insert_children_before(host, &[a, b], None));
    let events = install_mock(&mut dom);
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let check = |dom: &EcsDom, expected: &[Entity]| {
        assert_eq!(dom.child_list_uncapped(host), expected);
        assert_eq!(dom.exposed_child_count(host), expected.len());
        for (i, &child) in expected.iter().enumerate() {
            assert_eq!(dom.index_in_parent(child), Some(i));
        }
    };
    check(&dom, &[a, b]);
    assert!(dom.append_child(host, c));
    check(&dom, &[a, b, c]);

    // The removal event captures the exposed index before detaching c.
    events.lock().unwrap().clear();
    assert!(dom.destroy_entity(c));
    assert_eq!(
        *events.lock().unwrap(),
        [MockEvent::Remove {
            node: c,
            parent: host,
            index: 2
        }]
    );
    assert!(dom.destroy_entity(root));
    check(&dom, &[a, b]);
}
