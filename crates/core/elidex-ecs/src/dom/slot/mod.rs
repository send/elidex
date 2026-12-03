//! Direct slot membership and its DOM publication (DOM §§4.2.2.3–4).
mod mutation;
mod projection;

use super::{EcsDom, StructuralStop};
use crate::{Entity, NodeKind, PseudoElementMarker, SlotAssignError, SlotAssignmentMode};
pub use mutation::SummarySlots;
pub use projection::{ComposedTraversal, SlotProjection};
use std::collections::{HashMap, HashSet};

/// HTML §4.12.4: ordered manual intent is independent of present eligibility.
#[derive(Default)]
struct ManualNodes(Vec<Entity>);
struct ManualSlot(Entity);
struct AssignedSlotHistory(Entity);

struct SlotAssignment {
    assigned_nodes: Vec<Entity>,
}

#[cfg(any(test, feature = "fixtures"))]
thread_local! {
    #[cfg(test)]
    pub(in crate::dom) static MANUAL_SOURCE_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    #[cfg(test)]
    pub(in crate::dom) static ANCESTRY_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static BUCKET_WRITES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static NAME_LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl EcsDom {
    /// Fixture counters for physical edges, slot-name lookups, and stored-list writes.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn slot_work_fixture(&self) -> [usize; 3] {
        [
            super::tree::STRUCTURAL_EDGE_STEPS.with(std::cell::Cell::get),
            NAME_LOOKUPS.with(std::cell::Cell::get),
            BUCKET_WRITES.with(std::cell::Cell::get),
        ]
    }

    /// Whether this element implements the HTML slot interface.
    #[must_use]
    pub fn is_slot_element(&self, node: Entity) -> bool {
        self.is_html_namespace(node)
            && self.with_tag_name(node, |tag| {
                tag.is_some_and(|tag| tag.eq_ignore_ascii_case("slot"))
            })
    }

    fn is_slottable(&self, node: Entity) -> bool {
        matches!(
            self.node_kind(node),
            Some(NodeKind::Element | NodeKind::Text | NodeKind::CdataSection)
        ) && self.world.get::<&PseudoElementMarker>(node).is_err()
    }

    /// HTML §4.12.4 assign: update ordered intent, then publish for the receiver's tree.
    pub fn slot_assign(
        &mut self,
        slot: Entity,
        nodes: Vec<Entity>,
    ) -> Result<Vec<Entity>, SlotAssignError> {
        if !self.is_slot_element(slot) {
            return Err(SlotAssignError::NotASlot);
        }
        if nodes.iter().any(|&node| !self.is_slottable(node)) {
            return Err(SlotAssignError::InvalidNodeKind);
        }
        self.set_manual_inputs([(slot, nodes)]);
        let changes = self.publish_slot_tree(slot);
        if let Some(trace) = &mut self.slot_change_trace {
            trace.extend_from_slice(&changes);
        }
        Ok(changes)
    }

    fn set_manual_inputs(&mut self, inputs: impl IntoIterator<Item = (Entity, Vec<Entity>)>) {
        let mut changed_slots = HashSet::new();
        for (slot, nodes) in inputs {
            self.set_manual_input(slot, nodes, &mut changed_slots);
        }
        let hosts: HashSet<_> = changed_slots
            .into_iter()
            .filter_map(|slot| {
                let root = self.slot_tree_root(slot).ok()??;
                self.checked_shadow_host(root).ok()?
            })
            .collect();
        for host in hosts {
            self.rev_version(host);
        }
    }

    fn set_manual_input(
        &mut self,
        slot: Entity,
        nodes: Vec<Entity>,
        changed_slots: &mut HashSet<Entity>,
    ) {
        let old = self
            .world
            .remove_one::<ManualNodes>(slot)
            .unwrap_or_default();
        for &node in &old.0 {
            let _ = self.world.remove_one::<ManualSlot>(node);
        }
        let mut seen = HashSet::new();
        let mut previous_slots = HashSet::new();
        let mut manual = Vec::new();
        for node in nodes {
            if !seen.insert(node) {
                continue;
            }
            if let Ok(previous) = self.world.remove_one::<ManualSlot>(node) {
                previous_slots.insert(previous.0);
            }
            self.world
                .insert_one(node, ManualSlot(slot))
                .expect("validated slottable");
            manual.push(node);
        }
        if old.0 != manual {
            changed_slots.insert(slot);
        }
        for previous in previous_slots {
            changed_slots.insert(previous);
            if let Ok(mut old) = self.world.get::<&mut ManualNodes>(previous) {
                old.0.retain(|candidate| {
                    #[cfg(test)]
                    MANUAL_SOURCE_VISITS.with(|count| count.set(count.get() + 1));
                    !seen.contains(candidate)
                });
            }
        }
        self.world
            .insert_one(slot, ManualNodes(manual))
            .expect("validated slot");
    }

    /// Historical assigned slot written by DOM §4.2.2.4 step 4 (event input).
    #[must_use]
    pub fn historical_assigned_slot(&self, node: Entity) -> Option<Entity> {
        self.world
            .get::<&AssignedSlotHistory>(node)
            .ok()
            .map(|s| s.0)
            .filter(|&s| self.contains(s))
    }

    /// Current direct assignment (DOM §4.2.2.3). A closed root is hidden only
    /// for the open-filtered API.
    #[must_use]
    pub fn current_assigned_slot(&self, node: Entity, open: bool) -> Option<Entity> {
        let host = self.get_parent(node)?;
        let root = self.get_shadow_root(host)?;
        if open
            && self.world.get::<&crate::ShadowRoot>(root).ok()?.mode
                == crate::ShadowRootMode::Closed
        {
            return None;
        }
        self.slot_projection(host).ok()?.slot_for(node)
    }

    pub(super) fn direct_slot_children(
        &self,
        slot: Entity,
    ) -> (Vec<Entity>, Result<(), StructuralStop>) {
        let root = match self.slot_tree_root(slot) {
            Ok(Some(root)) => root,
            Ok(None) => return (vec![], Ok(())),
            Err(err) => return (vec![], Err(err)),
        };
        match self.projection_for_root(root) {
            Ok(mut projection) => projection.take_bucket(slot),
            Err(err) => (vec![], Err(err)),
        }
    }

    /// HTML §4.12.4 assignedNodes. Recursive slot expansion belongs to
    /// #11-shadow-slot-flatten; the live direct input already differs from the
    /// stored list when manual intent reactivates after insertion.
    #[must_use]
    pub fn assigned_nodes(&self, slot: Entity, flatten: bool) -> Vec<Entity> {
        if !flatten {
            return self
                .world
                .get::<&SlotAssignment>(slot)
                .map(|s| s.assigned_nodes.clone())
                .unwrap_or_default();
        }
        if !matches!(self.slot_tree_root(slot), Ok(Some(_))) {
            return vec![];
        }
        let (direct, complete) = self.direct_slot_children(slot);
        if direct.is_empty() && complete.is_ok() {
            let (mut fallback, _) = self.checked_structural_children(slot);
            fallback.retain(|&node| self.is_slottable(node));
            return fallback;
        }
        direct
    }

    /// Direct composed children with an uncapped verified prefix and first stop.
    pub fn checked_composed_children(
        &self,
        owner: Entity,
    ) -> (Vec<Entity>, Result<(), StructuralStop>) {
        if self.is_slot_element(owner) {
            let (nodes, status) = self.direct_slot_children(owner);
            if !nodes.is_empty() || status.is_err() {
                return (nodes, status);
            }
        }
        self.checked_structural_children(owner)
    }

    /// Inverse of a verified composed child edge (CSS Shadow 1 §4.1).
    #[must_use]
    pub fn flat_tree_parent(&self, child: Entity) -> Option<Entity> {
        let parent = self.get_parent(child)?;
        if self.is_shadow_root(child) {
            return None;
        }
        if self.world.get::<&crate::ShadowHost>(parent).is_ok()
            && self.world.get::<&PseudoElementMarker>(child).is_err()
        {
            return self.current_assigned_slot(child, false);
        }
        let owner = if self.is_shadow_root(parent) {
            self.checked_shadow_host(parent).ok()??
        } else {
            parent
        };
        self.checked_composed_children(owner)
            .0
            .contains(&child)
            .then_some(owner)
    }

    fn slot_tree_root(&self, start: Entity) -> Result<Option<Entity>, StructuralStop> {
        let root = self.assignment_tree_root(start)?;
        Ok(self.is_shadow_root(root).then_some(root))
    }

    fn assignment_tree_root(&self, start: Entity) -> Result<Entity, StructuralStop> {
        self.trace_assignment_root(start, None)
    }

    fn trace_assignment_root(
        &self,
        start: Entity,
        mut cache: Option<&mut HashMap<Entity, Result<Entity, StructuralStop>>>,
    ) -> Result<Entity, StructuralStop> {
        let mut current = start;
        let mut path = indexmap::IndexSet::new();
        let result = loop {
            if let Some(result) = cache.as_deref().and_then(|roots| roots.get(&current)) {
                break *result;
            }
            if !path.insert(current) {
                // Each cycle member would first repeat itself when used as
                // the starting point. Earlier nodes enter at 'current'.
                if let Some(roots) = cache.as_deref_mut() {
                    let entry = path.get_index_of(&current).expect("repeated path member");
                    for &member in path.iter().skip(entry) {
                        roots.insert(member, Err(StructuralStop::Repeated(member)));
                    }
                }
                break Err(StructuralStop::Repeated(current));
            }
            if self.is_shadow_root(current) {
                break Ok(current);
            }
            #[cfg(test)]
            ANCESTRY_READS.with(|n| n.set(n.get() + 1));
            match self.read_rel(current, |r| Some(r.parent)) {
                Some(Some(parent)) => current = parent,
                Some(None) => break Ok(current),
                None => break Err(StructuralStop::MissingRelation(current)),
            }
        };
        if let Some(roots) = cache {
            for entity in path {
                roots.entry(entity).or_insert(result);
            }
        }
        result
    }
}
