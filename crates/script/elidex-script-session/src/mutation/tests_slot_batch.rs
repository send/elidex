//! Observe slot publication synchronously inside real fragment insertion steps.
use super::{
    apply_append_child, apply_insert_before,
    tests::{elem, fragment_of},
};
use elidex_ecs::{
    EcsDom, Entity, MutationDispatcher, MutationEvent, ShadowInit, SlotAssignmentMode, SummarySlots,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

struct InsertionProbe {
    host: Entity,
    second: Entity,
    primary: Entity,
    expected: Vec<Entity>,
    observed: Arc<AtomicBool>,
}

impl MutationDispatcher for InsertionProbe {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        if let MutationEvent::Insert { node, parent, .. } = *event {
            if node == self.second && parent == self.host {
                assert_eq!(dom.get_parent(self.second), Some(self.host));
                assert_eq!(dom.assigned_nodes(self.primary, false), self.expected);
                self.observed.store(true, Ordering::Relaxed);
            }
        }
    }
}

#[test]
fn destination_children_changed_runs_once_after_fragment_insertion_steps() {
    for (batch, before) in [(true, false), (true, true), (false, false)] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = dom
            .attach_shadow_with_init(
                host,
                ShadowInit {
                    slot_assignment: SlotAssignmentMode::Manual,
                    ..Default::default()
                },
            )
            .unwrap();
        let primary = elem(&mut dom, "slot");
        let secondary = elem(&mut dom, "slot");
        assert!(dom.insert_children_before(root, &[primary, secondary], None));
        assert!(dom.set_summary_slots(host, SummarySlots { primary, secondary }));
        let sentinel = elem(&mut dom, "p");
        if before {
            assert!(dom.append_child(host, sentinel));
        }
        let a = elem(&mut dom, "summary");
        let b = elem(&mut dom, "summary");
        let count = dom.summary_evaluations_fixture(host);
        let observed = Arc::new(AtomicBool::new(false));
        dom.set_mutation_dispatcher(Box::new(InsertionProbe {
            host,
            second: b,
            primary,
            expected: if batch { vec![] } else { vec![a] },
            observed: Arc::clone(&observed),
        }));
        if batch {
            let fragment = fragment_of(&mut dom, &[a, b]);
            let records = if before {
                apply_insert_before(&mut dom, host, fragment, sentinel)
            } else {
                apply_append_child(&mut dom, host, fragment)
            };
            assert_eq!(records.len(), 2);
            assert_eq!(records[0].removed_nodes, vec![a, b]);
            assert_eq!(records[1].added_nodes, vec![a, b]);
        } else {
            assert!(dom.append_child(host, a));
            assert!(dom.append_child(host, b));
        }
        assert!(observed.load(Ordering::Relaxed));
        assert_eq!(
            dom.summary_evaluations_fixture(host) - count,
            if batch { 1 } else { 2 }
        );
        assert_eq!(dom.assigned_nodes(primary, false), vec![a]);
        assert_eq!(
            dom.assigned_nodes(secondary, false),
            if before { vec![b, sentinel] } else { vec![b] }
        );
    }
}
