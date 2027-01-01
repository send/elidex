//! Direct slot membership and its DOM publication (DOM §§4.2.2.3–4).
mod direct;
mod evidence;
mod flatten;
mod mutation;
mod named;
#[cfg(test)]
pub(in crate::dom) use named::DIRECT_LOOKUPS;
mod projection;
mod route;

use super::{EcsDom, StructuralStop};
use crate::{Entity, NodeKind, PseudoElementMarker, SlotAssignError, SlotAssignmentMode};
pub use flatten::{SlotExpansion, SlotOrigin};
pub use mutation::SummarySlots;
use projection::SlotProjection;
use std::collections::HashSet;

/// HTML §4.12.4: ordered manual intent is independent of present eligibility.
#[derive(Default)]
struct ManualNodes(Vec<Entity>);
struct ManualSlot(Entity);
struct DeferredTeardownVersion;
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
    #[cfg(all(test, not(debug_assertions)))]
    pub(in crate::dom) fn assert_redirect_rejected(&self, root: Entity) {
        assert!(
            matches!(self.shared_root_projection(root), Err(StructuralStop::InvalidRedirect(node)) if node == root)
        );
    }

    /// Fixture counters for physical edges, name lookups during discovery and projection
    /// construction (excluding direct inverse reads), and stored-list writes.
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
        self.matches_element_name(node, crate::ElementNameQuery::Html("slot"))
    }

    fn is_slottable(&self, node: Entity) -> bool {
        matches!(
            self.node_kind(node),
            Some(NodeKind::Element | NodeKind::Text | NodeKind::CdataSection)
        ) && self.world.get::<&PseudoElementMarker>(node).is_err()
    }

    /// HTML §4.12.4 assign: update ordered intent, then publish for the receiver's tree.
    pub fn slot_assign(&mut self, slot: Entity, nodes: Vec<Entity>) -> Result<(), SlotAssignError> {
        if !self.is_slot_element(slot) {
            return Err(SlotAssignError::NotASlot);
        }
        if nodes.iter().any(|&node| !self.is_slottable(node)) {
            return Err(SlotAssignError::InvalidNodeKind);
        }
        self.set_manual_inputs([(slot, nodes)]);
        let changes = self.publish_slot_tree(slot);
        self.note_slot_changes(changes);
        Ok(())
    }

    fn set_manual_inputs(&mut self, inputs: impl IntoIterator<Item = (Entity, Vec<Entity>)>) {
        let mut changed_slots = HashSet::new();
        for (slot, nodes) in inputs {
            self.set_manual_input(slot, nodes, &mut changed_slots);
        }
        if self.projection_recovery_pending && !changed_slots.is_empty() {
            self.invalidate_world_projections();
            return;
        }
        let roots: HashSet<_> = changed_slots
            .into_iter()
            .filter_map(|slot| self.slot_tree_root(slot).ok().flatten())
            .collect();
        for root in roots {
            if let Ok(Some(host)) = self.checked_shadow_host(root) {
                self.advance_slot_host_version(host);
            }
        }
    }

    fn advance_slot_host_version(&mut self, host: Entity) {
        if self.version_propagation_suppressed {
            if let Some(root) = self.get_shadow_root(host) {
                self.mark_projection_dirty(root);
            }
        }
        self.rev_version(host);
    }

    pub(in crate::dom) fn defer_teardown_version(&mut self, owner: Entity) {
        let _ = self.world.insert_one(owner, DeferredTeardownVersion);
    }

    pub(in crate::dom) fn finish_slot_teardown(&mut self) {
        // Despawn drops doomed nodes' markers. Each surviving target is walked once.
        let owners: Vec<_> = self
            .world
            .query::<(Entity, &DeferredTeardownVersion)>()
            .iter()
            .map(|(owner, _)| owner)
            .collect();
        for owner in owners {
            let _ = self.world.remove_one::<DeferredTeardownVersion>(owner);
            self.rev_version(owner);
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

    /// DOM §4.2.2.3. Retain a projection only when direct lookup is unavailable.
    #[must_use]
    pub fn prepare_assigned_slot(&mut self, node: Entity, open: bool) -> Option<Entity> {
        let root = self.assignment_root(node, open)?;
        if let named::AssignmentLookup::Named(answer) = self.named_assignment(root, node) {
            return answer;
        }
        self.writer_projection(root).ok()?.slot_for(node)
    }

    /// Current direct assignment (DOM §4.2.2.3). A closed root is hidden only
    /// for the open-filtered API.
    #[must_use]
    pub fn current_assigned_slot(&self, node: Entity, open: bool) -> Option<Entity> {
        let root = self.assignment_root(node, open)?;
        if let named::AssignmentLookup::Named(answer) = self.named_assignment(root, node) {
            return answer;
        }
        self.read_direct_projection(root, |projection| projection.slot_for(node))
            .ok()
            .flatten()
    }

    fn assignment_root(&self, node: Entity, open: bool) -> Option<Entity> {
        let host = self.get_parent(node)?;
        let root = self.get_shadow_root(host)?;
        if open
            && self.world.get::<&crate::ShadowRoot>(root).ok()?.mode
                == crate::ShadowRootMode::Closed
        {
            return None;
        }
        Some(root)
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
        self.read_direct_projection(root, |projection| {
            projection
                .copy_members(self, slot)
                .unwrap_or_else(|| (vec![], Err(StructuralStop::InconsistentLink(slot))))
        })
        .unwrap_or_else(|stop| (vec![], Err(stop)))
    }

    /// HTML §4.12.4 assignedNodes (direct or recursively flattened).
    #[must_use]
    pub fn assigned_nodes(&self, slot: Entity, flatten: bool) -> Vec<Entity> {
        if !flatten {
            if let Some(nodes) = self.with_prepared_members(slot, <[Entity]>::to_vec) {
                return nodes;
            }
            if let Ok(Some(root)) = self.slot_tree_root(slot) {
                if self.uses_named_assignment(root) {
                    return self.named_members(slot, root);
                }
            }
            return self
                .world
                .get::<&SlotAssignment>(slot)
                .map(|s| s.assigned_nodes.clone())
                .unwrap_or_default();
        }
        let mut leaves = Vec::new();
        let _ = self.visit_flattened_slot(slot, |node, _| leaves.push(node));
        leaves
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

    fn ordinary_inverse(&self, parent: Entity, child: Entity) -> bool {
        !self.is_shadow_root(child)
            && !self.is_shadow_root(parent)
            && self.world.get::<&crate::ShadowHost>(parent).is_err()
            && !self.is_slot_element(parent)
            && self.world.get::<&PseudoElementMarker>(child).is_err()
    }

    /// Read the composed parent and retain verified ordinary sibling membership for subsequent readers.
    #[must_use]
    pub fn prepare_flat_tree_parent(&mut self, child: Entity) -> Option<Entity> {
        let parent = self.get_parent(child)?;
        if self.ordinary_inverse(parent, child) {
            self.prepare_checked_prefix(parent);
            return self
                .checked_prefix(parent)?
                .membership(child)
                .0
                .then_some(parent);
        }
        // A slot-free insertion can leave the attachment pending. Prepare
        // the inverse assignment or fallback before the shared read.
        if let Some(root) = self.get_shadow_root(parent) {
            self.prepare_root_projection(root);
        } else if self.is_slot_element(parent) {
            if let Ok(Some(root)) = self.slot_tree_root(parent) {
                self.prepare_root_projection(root);
            }
        }
        self.specialized_flat_parent(child, parent)
    }

    /// CSS Shadow 1 §4.1. Only for a child already reached by following
    /// composed edges in this snapshot. This does **not** check membership:
    /// the forward traversal already did so. Use [`Self::flat_tree_parent`]
    /// for arbitrary nodes. Rechecking every sibling prefix for every run
    /// would make alternating text and blocks quadratic.
    #[must_use]
    pub fn parent_of_reached_child(&self, child: Entity) -> Option<Entity> {
        let parent = self.get_parent(child)?;
        if self.world.get::<&crate::ShadowHost>(parent).is_ok()
            && self.world.get::<&PseudoElementMarker>(child).is_err()
        {
            return self.current_assigned_slot(child, false);
        }
        Some(self.shadow_host(parent).unwrap_or(parent))
    }

    /// Inverse of a verified composed child edge (CSS Shadow 1 §4.1).
    #[must_use]
    pub fn flat_tree_parent(&self, child: Entity) -> Option<Entity> {
        let parent = self.get_parent(child)?;
        if self.ordinary_inverse(parent, child) {
            if let Some(prefix) = self.checked_prefix(parent) {
                return prefix.membership(child).0.then_some(parent);
            }
            let mut admitted = false;
            let _ = self.walk_structural_children(parent, parent, |candidate| {
                admitted |= candidate == child;
            });
            return admitted.then_some(parent);
        }
        self.specialized_flat_parent(child, parent)
    }

    fn specialized_flat_parent(&self, child: Entity, parent: Entity) -> Option<Entity> {
        if self.is_shadow_root(child) {
            return None;
        }
        let owner = self.parent_of_reached_child(child)?;
        if self.is_shadow_root(parent) {
            self.checked_shadow_host(parent).ok()??;
        } else if owner != parent {
            // current_assigned_slot already verified this edge.
            return Some(owner);
        }
        self.checked_composed_children(owner)
            .0
            .contains(&child)
            .then_some(owner)
    }

    /// CSS Shadow 1 §4.1: follow verified flat edges to this world's primary document.
    /// A local edge can survive below suppressed fallback without reaching that document.
    #[must_use]
    pub fn in_document_flat_tree(&mut self, mut node: Entity) -> bool {
        let mut seen = HashSet::new();
        while seen.insert(node) {
            let Some(parent) = self.prepare_flat_tree_parent(node) else {
                return self.is_document_root(node);
            };
            node = parent;
        }
        false
    }

    pub(in crate::dom) fn slot_tree_root(
        &self,
        start: Entity,
    ) -> Result<Option<Entity>, StructuralStop> {
        let root = self
            .prepared_route(start)
            .unwrap_or_else(|| self.assignment_tree_root(start))?;
        Ok(self.is_shadow_root(root).then_some(root))
    }

    fn assignment_tree_root(&self, start: Entity) -> Result<Entity, StructuralStop> {
        self.trace_slot_route(start).0
    }
}
