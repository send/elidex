//! Upward routing proof shared by slots with a common ancestry suffix.
use super::{EcsDom, Entity, StructuralStop};
use indexmap::IndexMap;
use std::collections::HashSet;

type Outcome = Result<Entity, StructuralStop>;

pub(super) struct SlotRoute {
    pub(super) direct: Option<super::direct::ReadPosition>,
    parent: Option<Entity>,
    outcome: Outcome,
}

#[derive(Default)]
struct RouteChildren(HashSet<Entity>);

struct PendingRoute;

#[cfg(test)]
thread_local! {
    static REGISTERED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static REMOVED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static INVALIDATED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl EcsDom {
    pub(super) fn discard_slot_routes(&mut self, node: Entity) {
        let _ = self.world.remove_one::<SlotRoute>(node);
        let _ = self.world.remove_one::<RouteChildren>(node);
        self.enroll_slot_route(node);
    }

    pub(in crate::dom) fn enroll_slot_route(&mut self, slot: Entity) {
        if self.is_slot_element(slot) {
            self.world.insert_one(slot, PendingRoute).expect("new slot");
        }
    }

    pub(super) fn prepared_route(&self, node: Entity) -> Option<Outcome> {
        self.world
            .get::<&SlotRoute>(node)
            .ok()
            .map(|route| route.outcome)
    }

    pub(super) fn prepare_pending_routes(&mut self) {
        let slots: Vec<_> = self
            .world
            .query::<(Entity, &PendingRoute)>()
            .iter()
            .map(|(slot, _)| slot)
            .collect();
        for slot in slots {
            self.prepare_slot_route(slot);
        }
    }

    pub(super) fn trace_slot_route(
        &self,
        start: Entity,
    ) -> (Outcome, IndexMap<Entity, Option<Entity>>) {
        self.trace_slot_route_with(start, |_| None)
    }

    pub(super) fn trace_slot_route_with(
        &self,
        start: Entity,
        suffix: impl Fn(Entity) -> Option<Entity>,
    ) -> (Outcome, IndexMap<Entity, Option<Entity>>) {
        let mut path = IndexMap::new();
        let mut current = start;
        let result = loop {
            if let Some(root) = suffix(current) {
                break Ok(root);
            }
            if let Some(answer) = self.prepared_route(current) {
                break answer;
            }
            if path.contains_key(&current) {
                break Err(StructuralStop::Repeated(current));
            }
            #[cfg(test)]
            super::ANCESTRY_READS.with(|count| count.set(count.get() + 1));
            let parent = if self.is_shadow_root(current) {
                Ok(None)
            } else {
                self.read_rel(current, |relation| Some(relation.parent()))
                    .ok_or(StructuralStop::MissingRelation(current))
            };
            path.insert(current, parent.ok().flatten());
            match parent {
                Ok(Some(next)) => current = next,
                Ok(None) => break Ok(current),
                Err(stop) => break Err(stop),
            }
        };
        (result, path)
    }

    pub(super) fn prepare_slot_route(&mut self, slot: Entity) {
        let (result, path) = self.trace_slot_route(slot);
        let cycle = match result {
            Err(StructuralStop::Repeated(entry)) => path.get_index_of(&entry),
            _ => None,
        };
        for (index, (node, parent)) in path.into_iter().enumerate() {
            if !self.contains(node) {
                continue;
            }
            let outcome = if cycle.is_some_and(|start| index >= start) {
                Err(StructuralStop::Repeated(node))
            } else {
                result
            };
            self.world
                .insert_one(
                    node,
                    SlotRoute {
                        parent,
                        outcome,
                        direct: None,
                    },
                )
                .expect("live route node");
            let _ = self.world.remove_one::<PendingRoute>(node);
            if let Some(parent) = parent.filter(|&parent| self.contains(parent)) {
                #[cfg(test)]
                REGISTERED.with(|c| c.set(c.get() + 1));
                if let Ok(mut children) = self.world.get::<&mut RouteChildren>(parent) {
                    children.0.insert(node);
                    continue;
                }
                self.world
                    .insert_one(parent, RouteChildren(HashSet::from([node])))
                    .expect("live route parent");
            }
        }
        let _ = self.world.remove_one::<PendingRoute>(slot);
    }

    pub(in crate::dom) fn invalidate_slot_routes(&mut self, node: Entity) {
        if self.world.get::<&SlotRoute>(node).is_err() {
            return;
        }
        let mut pending = vec![node];
        while let Some(current) = pending.pop() {
            let Ok(route) = self.world.remove_one::<SlotRoute>(current) else {
                continue;
            };
            #[cfg(test)]
            INVALIDATED.with(|c| c.set(c.get() + 1));
            if let Some(parent) = route.parent {
                #[cfg(test)]
                REMOVED.with(|c| c.set(c.get() + 1));
                let empty =
                    self.world
                        .get::<&mut RouteChildren>(parent)
                        .is_ok_and(|mut children| {
                            children.0.remove(&current);
                            children.0.is_empty()
                        });
                if empty {
                    let _ = self.world.remove_one::<RouteChildren>(parent);
                }
            }
            if let Ok(children) = self.world.remove_one::<RouteChildren>(current) {
                pending.extend(children.0);
            }
            self.enroll_slot_route(current);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dom::TreeRelation;
    use crate::Attributes;

    #[test]
    fn independently_started_slot_routes_share_suffixes_after_moves() {
        for n in [16, 32] {
            let mut dom = EcsDom::new();
            let mut chain = |tag| -> Vec<_> {
                let nodes: Vec<_> = (0..n)
                    .map(|_| dom.create_element_ownerless_fixture(tag, Attributes::default()))
                    .collect();
                for pair in nodes.windows(2) {
                    assert!(dom.append_child(pair[0], pair[1]));
                }
                nodes
            };
            let slots = chain("slot");
            let wrappers = chain("div");
            let counts = || {
                [
                    REGISTERED.with(std::cell::Cell::get),
                    REMOVED.with(std::cell::Cell::get),
                    INVALIDATED.with(std::cell::Cell::get),
                ]
            };
            for phase in 0..3 {
                let baseline = counts();
                match phase {
                    1 => assert!(dom.append_child(wrappers[n - 1], slots[0])),
                    2 => assert!(dom.remove_child(wrappers[n - 1], slots[0])),
                    _ => {}
                }
                let before = super::super::ANCESTRY_READS.with(std::cell::Cell::get);
                for slot in slots.iter().rev() {
                    dom.prepare_slot_route(*slot);
                }
                let warmed = super::super::ANCESTRY_READS.with(std::cell::Cell::get);
                assert!(warmed - before <= n * 2);
                let after_prepare = counts();
                for i in 0..3 {
                    assert!(after_prepare[i] - baseline[i] <= 2 * n);
                }
                let expected = if phase == 1 { wrappers[0] } else { slots[0] };
                for &slot in &slots {
                    assert_eq!(dom.trace_slot_route(slot).0, Ok(expected));
                }
                assert_eq!(
                    super::super::ANCESTRY_READS.with(std::cell::Cell::get),
                    warmed
                );
                assert_eq!(counts(), after_prepare);
                let edges = dom
                    .world
                    .query::<&SlotRoute>()
                    .iter()
                    .filter(|r| r.parent.is_some())
                    .count();
                let inverse: usize = dom
                    .world
                    .query::<&RouteChildren>()
                    .iter()
                    .map(|c| c.0.len())
                    .sum();
                assert_eq!(edges, inverse);
                assert!(edges < n * 2);
            }
            dom.despawn_subtree(slots[0]);
            for subscribers in &mut dom.world.query::<&RouteChildren>() {
                assert!(subscribers.0.iter().all(|&node| dom.contains(node)));
            }
        }
    }

    #[test]
    fn cycle_stop_depends_on_the_route_entry() {
        let mut dom = EcsDom::new();
        let [a, b, tail] = std::array::from_fn(|_| {
            dom.create_element_ownerless_fixture("slot", Attributes::default())
        });
        for (node, parent) in [(a, b), (b, a), (tail, b)] {
            dom.edit_slot_topology_fixture(node, |world| {
                world
                    .get::<&mut TreeRelation>(node)
                    .unwrap()
                    .set_fixture_parent(Some(parent));
            });
        }
        for (node, entry) in [(tail, b), (a, a), (b, b)] {
            dom.prepare_slot_route(node);
            assert_eq!(
                dom.prepared_route(node),
                Some(Err(StructuralStop::Repeated(entry)))
            );
        }
        dom.edit_slot_topology_fixture(a, |world| {
            world
                .get::<&mut TreeRelation>(a)
                .unwrap()
                .set_fixture_parent(None);
        });
        for node in [a, b, tail] {
            dom.prepare_slot_route(node);
            assert_eq!(dom.prepared_route(node), Some(Ok(a)));
        }
    }
}
