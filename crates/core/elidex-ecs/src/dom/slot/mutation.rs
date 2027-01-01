//! DOM §§4.2.2.1–4, 4.2.3: direct-list publication at mutation boundaries.
use super::{AssignedSlotHistory, EcsDom, ManualNodes, ManualSlot, SlotAssignment, SlotProjection};
use crate::{Entity, PseudoElementMarker, ShadowRoot, SlotAssignmentMode};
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
        self.publish_projection(self.subtree_slot_projection(root))
    }

    // Discover inclusive slots with empty buckets, without assigning host children.
    fn subtree_slot_projection(&self, root: Entity) -> SlotProjection {
        let mut projection = SlotProjection::default();
        self.discover_slots(root, root, false).seed(&mut projection);
        projection
    }

    /// Hard teardown severs a shadow attachment without unlinking each slot.
    pub(in crate::dom) fn clear_shadow_assignments(&mut self, root: Entity) {
        let projection = self.subtree_slot_projection(root);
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
            if let Ok(Some(root)) = self.slot_tree_root(node) {
                self.refresh_named_slots(root);
            }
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

    pub(super) fn uses_named_assignment(&self, root: Entity) -> bool {
        self.world
            .get::<&ShadowRoot>(root)
            .is_ok_and(|r| r.slot_assignment == SlotAssignmentMode::Named)
    }

    pub(in crate::dom) fn slot_link_changed(
        &mut self,
        parent: Entity,
        child: Entity,
        insert: bool,
    ) {
        if self.world.get::<&PseudoElementMarker>(child).is_ok() || self.is_shadow_root(child) {
            if self.is_shadow_root(child) {
                self.refresh_named_slots(child);
            } else if !self.is_leaf_text(child) {
                // A marked fixture subtree can still contain real slots.
                if let Ok(Some(root)) = self.slot_tree_root(parent) {
                    self.refresh_named_slots(root);
                }
            }
            #[cfg(any(test, feature = "fixtures"))]
            self.observe_slot_unlink(child, insert);
            return;
        }
        let has_roots = self.world.query::<&ShadowRoot>().iter().next().is_some();
        // Earlier steps (including the historical slot) can already read
        // the new tree. Discover before publishing, without reordering signals.
        let enclosing = if has_roots && insert {
            self.slot_tree_root(parent).ok().flatten()
        } else {
            None
        };
        let mut publish_tree = enclosing.is_some();
        let mut detached = None;
        if has_roots && (!insert || enclosing.is_some_and(|r| self.uses_named_assignment(r))) {
            let slots = self.subtree_slot_projection(child);
            publish_tree = !slots.buckets.is_empty() || slots.discovery_stop.is_some();
            if publish_tree {
                if let Some(root) = enclosing.or_else(|| self.slot_tree_root(parent).ok().flatten())
                {
                    self.refresh_named_slots(root);
                }
            }
            if !insert && !slots.buckets.is_empty() {
                detached = Some(slots);
            }
        }
        #[cfg(any(test, feature = "fixtures"))]
        self.observe_slot_unlink(child, insert);
        if !insert {
            if let Some(slot) = self.historical_assigned_slot(child) {
                let changes = self.publish_one_slot(slot);
                self.note_slot_changes(changes);
            }
        }
        if !has_roots {
            return;
        }
        if insert {
            // DOM §4.2.3 insert step 7.4 applies only to named assignment.
            if self
                .get_shadow_root(parent)
                .is_some_and(|root| self.uses_named_assignment(root))
            {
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
            // DOM §4.2.3 insert 7.6. Manual assignment can change even
            // without a newly introduced slot.
            if publish_tree {
                let changes = self.publish_slot_tree(parent);
                self.note_slot_changes(changes);
            }
        } else if let Some(detached) = detached {
            // DOM remove step 10 / move step 16. Publish the old tree first.
            let changes = self.publish_slot_tree(parent);
            self.note_slot_changes(changes);
            let changes = self.publish_projection(detached);
            self.note_slot_changes(changes);
        }
    }

    #[cfg(any(test, feature = "fixtures"))]
    fn observe_slot_unlink(&mut self, child: Entity, insert: bool) {
        if !insert {
            if let Some(observe) = self.after_physical_unlink.take() {
                observe(self, child);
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
        let discovered = self.discover_slots(host, root, false);
        [slots.primary, slots.secondary]
            .into_iter()
            .all(|s| discovered.order.contains(&s))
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

    pub(super) fn note_slot_changes(&mut self, changes: Vec<Entity>) {
        #[cfg(any(test, feature = "fixtures"))]
        if let Some(trace) = &mut self.slot_change_trace {
            trace.extend_from_slice(&changes);
        }
        for slot in changes {
            self.signal_slots.insert(slot);
        }
    }

    /// Whether DOM §4.2.2.5 has signaled a slot since the last snapshot.
    #[must_use]
    pub fn has_signal_slots(&self) -> bool {
        !self.signal_slots.is_empty()
    }

    /// DOM §4.3 notify mutation observers, steps 4–5, before callbacks.
    pub fn take_signal_slots(&mut self) -> Vec<Entity> {
        self.signal_slots.drain(..).collect()
    }

    /// Capture publications inside an operation, including repeated signals.
    #[cfg(any(test, feature = "fixtures"))]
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
