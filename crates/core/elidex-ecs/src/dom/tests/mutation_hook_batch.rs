//! Mutation event order, exposed child indices, and traversal cost for batches.

use super::mutation_hook::{install_mock, MockEvent};
use super::*;

#[test]
fn bulk_shrink_visits_each_sibling_a_bounded_number_of_times() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "select");
    let children: Vec<_> = (0..512).map(|_| elem(&mut dom, "option")).collect();
    assert!(dom.insert_children_before(parent, &children, None));
    let events = install_mock(&mut dom);
    let removed: Vec<_> = children.iter().step_by(2).copied().collect();
    crate::dom::tree::SIBLING_VISITS.with(|n| n.set(0));
    dom.remove_children_reversed(&removed, |_, _| {});
    let visits = crate::dom::tree::SIBLING_VISITS.with(std::cell::Cell::get);
    assert!(visits <= 2 * children.len(), "{visits} sibling visits");
    let events = events.lock().unwrap();
    assert_eq!(events.len(), removed.len());
    for (i, event) in events.iter().rev().enumerate() {
        assert_eq!(
            *event,
            MockEvent::Remove {
                node: removed[i],
                parent,
                index: 2 * i
            }
        );
    }
}

#[test]
fn bulk_shrink_preserves_each_parents_exposed_positions() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let first = elem(&mut dom, "option");
    let nested_parent = elem(&mut dom, "div");
    let nested = elem(&mut dom, "option");
    assert!(dom.insert_children_before(host, &[first, nested_parent], None));
    assert!(dom.append_child(nested_parent, nested));
    let _shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let last = elem(&mut dom, "option");
    assert!(dom.append_child(host, last));
    let events = install_mock(&mut dom);
    dom.remove_children_reversed(&[first, nested, last], |_, _| {});
    assert_eq!(
        *events.lock().unwrap(),
        [
            MockEvent::Remove {
                node: last,
                parent: host,
                index: 2
            },
            MockEvent::Remove {
                node: nested,
                parent: nested_parent,
                index: 0
            },
            MockEvent::Remove {
                node: first,
                parent: host,
                index: 0
            },
        ]
    );
}

#[test]
fn batch_insert_recomputes_position_after_a_same_parent_detach() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let first = elem(&mut dom, "a");
    let reference = elem(&mut dom, "b");
    let fresh = elem(&mut dom, "c");
    assert!(dom.insert_children_before(parent, &[first, reference], None));
    let events = install_mock(&mut dom);
    assert!(dom.insert_children_before(parent, &[fresh, first], Some(reference)));
    let inserts: Vec<_> = events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            MockEvent::Insert { node, index, .. } => Some((*node, *index)),
            _ => None,
        })
        .collect();
    assert_eq!(inserts, [(fresh, 1), (first, 1)]);
}
