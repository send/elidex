//! DOM §§4.2.2.1–4, 4.2.3: direct-list publication at mutation boundaries.
use super::{AssignedSlotHistory, EcsDom, ManualNodes, ManualSlot, SlotAssignment, SlotProjection};
use crate::{Attributes, Entity, PseudoElementMarker, ShadowRoot, SlotAssignmentMode};
use elidex_plugin::DomString;

/// HTML §15.5.5: declared slots for the first summary and remaining light children.
#[derive(Clone, Copy)]
pub struct SummarySlots {
    pub primary: Entity,
    pub secondary: Entity,
}

#[cfg(any(test, feature = "fixtures"))]
#[derive(Default)]
struct SummaryEvaluations(usize);

impl EcsDom {
    /// Fixture count of UA assignment evaluations of this host.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn summary_evaluations_fixture(&self, host: Entity) -> usize {
        self.world
            .get::<&SummaryEvaluations>(host)
            .map_or(0, |count| count.0)
    }

    fn publish_bucket(&mut self, slot: Entity, nodes: Vec<Entity>, changed: &mut Vec<Entity>) {
        let nodes = self.author_slottables(nodes);
        if self
            .world
            .get::<&SlotAssignment>(slot)
            .map_or(!nodes.is_empty(), |old| old.assigned_nodes != nodes)
        {
            changed.push(slot);
        }
        for &node in &nodes {
            let _ = self.world.insert_one(node, AssignedSlotHistory(slot));
        }
        #[cfg(any(test, feature = "fixtures"))]
        super::BUCKET_WRITES.with(|n| n.set(n.get() + 1));
        let _ = self.world.insert_one(
            slot,
            SlotAssignment {
                assigned_nodes: nodes,
            },
        );
    }

    fn publish_projection(&mut self, projection: SlotProjection) -> Vec<Entity> {
        let mut changed = Vec::new();
        for (slot, (nodes, status)) in projection.buckets {
            if status.is_ok() {
                self.publish_bucket(slot, nodes, &mut changed);
            }
        }
        changed
    }

    pub(super) fn publish_slot_tree(&mut self, node: Entity) -> Vec<Entity> {
        let Ok(root) = self.assignment_tree_root(node) else {
            return vec![];
        };
        if self.is_shadow_root(root) {
            let projection = self.writer_projection(root);
            let mut changed = Vec::new();
            if let Ok(projection) = &projection {
                for (&slot, (nodes, status)) in &projection.buckets {
                    if status.is_ok() {
                        self.publish_bucket(slot, nodes.clone(), &mut changed);
                    }
                }
            }
            return changed;
        }
        self.publish_projection(self.detached_slot_projection(root))
    }

    fn detached_slot_projection(&self, root: Entity) -> SlotProjection {
        let mut projection = SlotProjection::default();
        self.discover_slots(root, root, true, &mut projection);
        projection
    }

    /// Hard teardown severs a shadow attachment without unlinking each slot.
    pub(in crate::dom) fn clear_shadow_assignments(&mut self, root: Entity) {
        let projection = self.detached_slot_projection(root);
        let changes = self.publish_projection(projection);
        self.note_slot_changes(changes);
    }

    fn publish_one_slot(&mut self, slot: Entity) -> Vec<Entity> {
        let nodes = match self.slot_tree_root(slot) {
            Ok(Some(root)) => self.writer_projection(root).ok().and_then(|projection| {
                projection
                    .copy_members(self, slot)
                    .and_then(|(nodes, status)| status.ok().map(|()| nodes))
            }),
            Ok(None) => Some(Vec::new()),
            Err(_) => None,
        };
        let mut changed = Vec::new();
        if let Some(nodes) = nodes {
            self.publish_bucket(slot, nodes, &mut changed);
        }
        changed
    }

    /// DOM §4.2.2.4: find a slot for this child, then assign its slottables.
    fn assign_slot_for_child(&mut self, host: Entity, child: Entity) -> Vec<Entity> {
        let Some(root) = self.get_shadow_root(host) else {
            return vec![];
        };
        let projection = self.writer_projection(root);
        let mut changed = Vec::new();
        if let Ok(evidence) = &projection {
            if let Some(slot) = evidence.slot_for(child) {
                if let Some((members, Ok(()))) = evidence.members(self, slot) {
                    self.publish_bucket(slot, members.to_vec(), &mut changed);
                }
            }
        }
        changed
    }

    pub(in crate::dom) fn slot_attribute_changed(
        &mut self,
        node: Entity,
        name: &DomString,
        old: Option<&DomString>,
        new: Option<&DomString>,
    ) {
        if old.filter(|v| !v.is_empty()) == new.filter(|v| !v.is_empty()) {
            return;
        }
        // DOM §§4.2.2.1–2. Attribute names at this chokepoint have null namespace.
        // The non-null writer belongs to #11-attribute-namespace-model.
        if name == "name" && self.is_slot_element(node) {
            let changes = self.publish_slot_tree(node);
            self.note_slot_changes(changes);
        } else if name == "slot" && self.is_slottable(node) {
            if let Some(old_slot) = self.historical_assigned_slot(node) {
                let changes = self.publish_one_slot(old_slot);
                self.note_slot_changes(changes);
            }
            if let Some(host) = self.get_parent(node) {
                let changes = self.assign_slot_for_child(host, node);
                self.note_slot_changes(changes);
            }
        }
    }

    pub(in crate::dom) fn slot_link_changed(
        &mut self,
        parent: Entity,
        child: Entity,
        insert: bool,
    ) {
        if self.world.get::<&PseudoElementMarker>(child).is_ok() || self.is_shadow_root(child) {
            return;
        }
        if !insert {
            if let Some(slot) = self.historical_assigned_slot(child) {
                let changes = self.publish_one_slot(slot);
                self.note_slot_changes(changes);
            }
        }
        if self.world.query::<&ShadowRoot>().iter().next().is_none() {
            return;
        }
        if insert {
            // DOM §4.2.3 insert step 7.4 applies only to named assignment.
            if self.get_shadow_root(parent).is_some_and(|root| {
                self.world
                    .get::<&ShadowRoot>(root)
                    .is_ok_and(|r| r.slot_assignment == SlotAssignmentMode::Named)
            }) {
                let changes = self.assign_slot_for_child(parent, child);
                self.note_slot_changes(changes);
            }
        }
        if self.is_slot_element(parent)
            && self.slot_tree_root(parent).is_ok_and(|root| {
                root.is_some_and(|root| matches!(self.checked_shadow_host(root), Ok(Some(_))))
            })
            && self.assigned_nodes(parent, false).is_empty()
        {
            self.note_slot_changes(vec![parent]);
        }
        if insert {
            if matches!(self.slot_tree_root(parent), Ok(Some(_))) {
                let changes = self.publish_slot_tree(parent);
                self.note_slot_changes(changes);
            }
        } else {
            // DOM remove step 10 / move step 16: only an inclusive slot
            // descendant triggers tree assignment. Reuse the discovered
            // slots when publishing the detached tree after the old tree.
            let detached = self.detached_slot_projection(child);
            if !detached.buckets.is_empty() {
                let changes = self.publish_slot_tree(parent);
                self.note_slot_changes(changes);
                let changes = self.publish_projection(detached);
                self.note_slot_changes(changes);
            }
        }
    }

    pub(in crate::dom) fn slot_children_changed(&mut self, parent: Entity, child: Entity) {
        if self.world.get::<&PseudoElementMarker>(child).is_ok() || self.is_shadow_root(child) {
            return;
        }
        self.evaluate_summary_slots(parent);
    }

    /// Install the UA's declared first-summary assignment (HTML §15.5.5).
    pub fn set_summary_slots(&mut self, host: Entity, slots: SummarySlots) -> bool {
        if self.summary_slot_root(host, slots).is_none() {
            return false;
        }
        if self.world.insert_one(host, slots).is_err() {
            return false;
        }
        self.evaluate_summary_slots(host);
        true
    }

    fn summary_slot_root(&self, host: Entity, slots: SummarySlots) -> Option<Entity> {
        let root = self.checked_shadow_root(host).ok()??;
        if slots.primary == slots.secondary
            || self.world.get::<&ShadowRoot>(root).ok()?.slot_assignment
                != SlotAssignmentMode::Manual
        {
            return None;
        }
        let mut discovered = SlotProjection::default();
        self.discover_slots(host, root, true, &mut discovered);
        [slots.primary, slots.secondary]
            .into_iter()
            .all(|s| discovered.buckets.contains_key(&s))
            .then_some(root)
    }

    pub(in crate::dom) fn evaluate_summary_slots(&mut self, host: Entity) {
        let Some(slots) = self.world.get::<&SummarySlots>(host).ok().map(|s| *s) else {
            return;
        };
        #[cfg(any(test, feature = "fixtures"))]
        {
            let count = self.summary_evaluations_fixture(host);
            self.world
                .insert_one(host, SummaryEvaluations(count + 1))
                .expect("declared host");
        }
        let Some(root) = self.summary_slot_root(host, slots) else {
            return;
        };
        let mut primary = vec![];
        let mut secondary = vec![];
        let completion = self.walk_attached_host(host, root, |child| {
            if self.is_slottable(child) {
                if primary.is_empty()
                    && self.is_html_namespace(child)
                    && self.has_tag(child, "summary")
                {
                    primary.push(child);
                } else {
                    secondary.push(child);
                }
            }
        });
        if completion != Ok(Ok(())) {
            return;
        }
        self.set_manual_inputs([(slots.primary, primary), (slots.secondary, secondary)]);
        let changed = self.publish_slot_tree(root);
        self.note_slot_changes(changed);
    }

    /// Create an HTML element directly before `anchor`, at the place `anchor` has in
    /// the flat tree: among the same siblings, in the node document of their parent,
    /// and assigned to the same slot, by name (DOM §4.2.2.3 *find a slot*) or by
    /// manual intent (HTML §4.12.4 *assign*). `None` if `anchor` has no parent.
    pub fn create_element_in_place_before(&mut self, tag: &str, anchor: Entity) -> Option<Entity> {
        let parent = self.get_parent(anchor)?;
        let mut attributes = Attributes::default();
        if let Some(name) = self.get_attribute(anchor, "slot") {
            attributes.set("slot", name);
        }
        let owner = self.node_document_for_new_nodes(parent);
        let element = self.create_element_with_owner(tag, attributes, owner);
        if !self.insert_before(parent, element, anchor) {
            let _ = self.destroy_entity(element);
            return None;
        }
        let slot = self.world.get::<&ManualSlot>(anchor).ok().map(|s| s.0);
        if let Some(slot) = slot {
            let mut nodes = self
                .world
                .get::<&ManualNodes>(slot)
                .map_or_else(|_| Vec::new(), |nodes| nodes.0.clone());
            if let Some(index) = nodes.iter().position(|&node| node == anchor) {
                nodes.insert(index, element);
                self.set_manual_inputs([(slot, nodes)]);
            }
        }
        Some(element)
    }

    /// Publish the assignment of the slots of `parent` again after anonymous table
    /// wrappers were written among its children; for a `parent` that is itself such a
    /// wrapper, of the host it stands in. The lists name the same author nodes as before
    /// (see `author_slottables`), so no change is reported.
    pub fn republish_slots_after_table_fixup(&mut self, parent: Entity) {
        let mut host = parent;
        while self.is_anonymous_table_part(host) {
            let Some(outer) = self.get_parent(host) else {
                return;
            };
            host = outer;
        }
        if let Some(root) = self.get_shadow_root(host) {
            let _ = self.publish_slot_tree(root);
        }
    }

    fn note_slot_changes(&mut self, changes: Vec<Entity>) {
        if let Some(trace) = &mut self.slot_change_trace {
            trace.extend(changes);
        }
    }

    /// Capture ordered signal identities produced synchronously inside one DOM operation.
    /// No native notifications are retained across operations (VM P4 owns scheduling).
    pub fn with_slot_changes<R>(&mut self, op: impl FnOnce(&mut Self) -> R) -> (R, Vec<Entity>) {
        let outer = self.slot_change_trace.replace(Vec::new());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| op(self)));
        let changes = std::mem::replace(&mut self.slot_change_trace, outer).unwrap_or_default();
        if let Some(parent) = &mut self.slot_change_trace {
            parent.extend_from_slice(&changes);
        }
        match result {
            Ok(r) => (r, changes),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }

    pub(in crate::dom) fn forget_manual_links(&mut self, node: Entity) {
        if let Ok(owner) = self.world.remove_one::<ManualSlot>(node) {
            if let Ok(mut members) = self.world.get::<&mut ManualNodes>(owner.0) {
                members.0.retain(|&n| n != node);
            }
            if let Ok(Some(root)) = self.slot_tree_root(owner.0) {
                if let Some(host) = self.shadow_host(root) {
                    self.advance_slot_host_version(host);
                }
            }
        }
        if let Ok(manual) = self.world.remove_one::<ManualNodes>(node) {
            for child in manual.0 {
                let _ = self.world.remove_one::<ManualSlot>(child);
            }
        }
    }
}
