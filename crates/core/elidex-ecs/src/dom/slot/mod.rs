//! Direct slot membership and its DOM publication (DOM §§4.2.2.3–4).
mod evidence;
mod flatten;
mod mutation;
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

    /// Current direct assignment (DOM §4.2.2.3). A closed root is hidden only
    /// for the open-filtered API.
    #[must_use]
    pub fn current_assigned_slot(&self, node: Entity, open: bool) -> Option<Entity> {
        let (author_node, mut node) = (node, node);
        let mut host = self.get_parent(node)?;
        while self.is_anonymous_table_part(host) {
            node = host;
            host = self.get_parent(node)?;
        }
        if node != author_node && !self.shares_assignment(author_node, node) {
            return None;
        }
        let root = self.get_shadow_root(host)?;
        if open
            && self.world.get::<&crate::ShadowRoot>(root).ok()?.mode
                == crate::ShadowRootMode::Closed
        {
            return None;
        }
        self.read_direct_projection(root, |projection| projection.slot_for(node))
            .ok()
            .flatten()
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

    /// HTML §4.12.4 assignedNodes (stored or recursively flattened).
    #[must_use]
    pub fn assigned_nodes(&self, slot: Entity, flatten: bool) -> Vec<Entity> {
        if !flatten {
            return self
                .world
                .get::<&SlotAssignment>(slot)
                .map(|s| s.assigned_nodes.clone())
                .unwrap_or_default();
        }
        let mut leaves = Vec::new();
        let _ = self.visit_flattened_slot(slot, |node, _| leaves.push(node));
        self.author_slottables(leaves)
    }

    pub(super) fn is_anonymous_table_part(&self, node: Entity) -> bool {
        self.world.get::<&crate::AnonymousTableMarker>(node).is_ok()
    }

    /// `nodes` with each anonymous table wrapper replaced by the author's nodes in it.
    /// Table fixup writes its wrappers into the light tree until
    /// `#11-render-constructs-in-dom-tree` (BX-4) takes them out; the assignment that
    /// scripts read and that `slotchange` compares names author nodes only.
    ///
    /// A wrapper stands in the slot of the first node it holds. A node of another slot
    /// that shares the row is in neither list until BX-4: it is not assigned to this one.
    fn author_slottables(&self, nodes: Vec<Entity>) -> Vec<Entity> {
        if !nodes.iter().any(|&node| self.is_anonymous_table_part(node)) {
            return nodes;
        }
        let mut found = Vec::new();
        for outer in nodes {
            if !self.is_anonymous_table_part(outer) {
                found.push(outer);
                continue;
            }
            let mut stack = vec![outer];
            while let Some(node) = stack.pop() {
                if self.is_anonymous_table_part(node) {
                    stack.extend(self.children(node).into_iter().rev());
                } else if self.is_slottable(node) && self.shares_assignment(node, outer) {
                    found.push(node);
                }
            }
        }
        found
    }

    /// Whether `node`, inside the anonymous wrapper `outer`, asks for the slot that
    /// `outer` took over from the first node it wrapped.
    fn shares_assignment(&self, node: Entity, outer: Entity) -> bool {
        let Some(root) = self.get_parent(outer).and_then(|p| self.get_shadow_root(p)) else {
            return true;
        };
        let manual = self
            .world
            .get::<&crate::ShadowRoot>(root)
            .is_ok_and(|root| root.slot_assignment == SlotAssignmentMode::Manual);
        if manual {
            let slot = |node| self.world.get::<&ManualSlot>(node).ok().map(|s| s.0);
            slot(node) == slot(outer)
        } else {
            self.get_attribute(node, "slot").unwrap_or_default()
                == self.get_attribute(outer, "slot").unwrap_or_default()
        }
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
        self.specialized_flat_parent(child, parent)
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

    /// CSS Shadow 1 §4.1: follow verified flat edges to this world's primary document.
    /// A local edge can survive below suppressed fallback without reaching that document.
    #[must_use]
    pub fn in_document_flat_tree(&mut self, mut node: Entity) -> bool {
        let Some(document) = self.document_root() else {
            return false;
        };
        let mut seen = HashSet::new();
        while node != document {
            if !seen.insert(node) {
                return false;
            }
            let Some(parent) = self.prepare_flat_tree_parent(node) else {
                return false;
            };
            node = parent;
        }
        true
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
