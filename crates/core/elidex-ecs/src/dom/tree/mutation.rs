//! Relinking tree mutations for [`EcsDom`] plus their `MutationEvent` fire
//! sites: `append_child` / `remove_child` / `insert_before` / `replace_child`,
//! the low-level `link_node` / `detach` primitives, and the centralized
//! insert/remove dispatch helpers.

use std::collections::HashMap;

use super::super::mutation_event::MutationEvent;
use super::super::{DispatcherSlot, EcsDom};
use super::position::Position;
use crate::components::TreeRelation;
use crate::ElementState;
use hecs::Entity;

/// Observable portions of a fragment insertion, including an interrupted batch.
#[derive(Default)]
pub struct FragmentInsertion {
    pub removed: Vec<Entity>,
    pub inserted: Vec<Entity>,
    pub complete: bool,
}

impl EcsDom {
    // ---- Tree mutation ----

    /// Fixture: make the `nth` [`append_child`](Self::append_child) call after
    /// this one panic (`nth == 1` is the very next call; `0` disarms).
    ///
    /// For raising a panic inside a build from outside it: nothing outside a
    /// parse runs inside it (the mutation dispatcher is taken for the window,
    /// and no markup should panic the builder), so unwind cells arm this and
    /// let the build's own append fire it. The panic is raised at the very top
    /// of `append_child`, before any check or mutation, so the unwind starts
    /// from a consistent tree; the countdown is left at 0 (disarmed) once it
    /// has fired, so later appends in the same cell do not panic. Used by the
    /// strict fragment build's unwind cell
    /// (`fragment_build_unwind_keeps_the_callers_document`).
    #[cfg(any(test, feature = "fixtures"))]
    pub fn arm_append_panic_fixture(&mut self, nth: u32) {
        self.append_panic_countdown = nth;
    }

    /// Observe the next verified physical unlink before slot steps or dispatch.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn observe_next_unlink_fixture(
        &mut self,
        observe: impl FnOnce(&Self, Entity) + Send + Sync + 'static,
    ) {
        self.after_physical_unlink = Some(Box::new(observe));
    }

    /// Append `child` as the last child of `parent`.
    ///
    /// `child` is first adopted into `parent`'s node document (DOM §4.2.3
    /// *insert* step 7.1; see [`Self::adopt`]): removed from its parent, if
    /// any, then re-homed when the documents differ.
    /// Returns `false` if:
    /// - `parent == child` (self-append),
    /// - either entity has been destroyed,
    /// - `child` is an ancestor of `parent` (would create a cycle).
    #[must_use = "returns false if the operation failed"]
    pub fn append_child(&mut self, parent: Entity, child: Entity) -> bool {
        #[cfg(any(test, feature = "fixtures"))]
        if self.append_panic_countdown > 0 {
            self.append_panic_countdown -= 1;
            assert!(
                self.append_panic_countdown != 0,
                "append-panic fixture fired (EcsDom::arm_append_panic_fixture)"
            );
        }
        self.insert_children_before(parent, &[child], None)
    }

    /// DOM §4.2.3 insert: run insertion steps for each node, then the
    /// destination's children-changed steps once for the complete insertion.
    pub fn insert_children_before(
        &mut self,
        parent: Entity,
        children: &[Entity],
        reference: Option<Entity>,
    ) -> bool {
        if !self.valid_child_batch(parent, children, reference) {
            return false;
        }
        self.link_child_batch(parent, children, reference, false) == children.len()
    }

    /// DOM §4.2.3 insert steps 4 and 7: remove the entire source list before
    /// the first destination insertion. Return the nodes for the two records.
    pub fn insert_fragment_children(
        &mut self,
        parent: Entity,
        fragment: Entity,
        reference: Option<Entity>,
    ) -> Option<Vec<Entity>> {
        let batch = self.insert_fragment_phases(parent, fragment, reference);
        (batch.complete && !batch.inserted.is_empty()).then_some(batch.inserted)
    }

    /// Preserve earlier structural steps on the first rejected phase.
    pub fn insert_fragment_phases(
        &mut self,
        parent: Entity,
        fragment: Entity,
        reference: Option<Entity>,
    ) -> FragmentInsertion {
        let mut batch = FragmentInsertion::default();
        if !self.is_document_fragment(fragment) || !self.admit_ancestry(fragment, parent) {
            return batch;
        }
        let Some(children) = self.admit_child_list(fragment) else {
            return batch;
        };
        if !self.valid_child_batch(parent, &children, reference)
            || !self.admit_gap(parent, reference)
        {
            return batch;
        }
        let initial_prev =
            reference.map_or_else(|| self.get_last_child(parent), |r| self.get_prev_sibling(r));
        for (i, &node) in children.iter().enumerate() {
            if !self.admit_removal_front(fragment, node, children.get(i + 1).copied()) {
                return batch;
            }
            if !self.verified_gap(parent, initial_prev, reference) {
                self.invalidate_world_projections();
                return batch;
            }
            let dispatch = self.last_dispatch_edit();
            if !self.remove_child(fragment, node) {
                return batch;
            }
            batch.removed.push(node);
            if dispatch != self.last_dispatch_edit() {
                if !self.admit_pending_children(fragment, &children[i + 1..]) {
                    return batch;
                }
                if batch
                    .removed
                    .iter()
                    .any(|&n| !self.contains(n) || self.get_parent(n).is_some())
                    || !self.verified_gap(parent, initial_prev, reference)
                {
                    self.invalidate_world_projections();
                    return batch;
                }
            }
        }
        if self.get_first_child(fragment).is_some()
            || !self.verified_gap(parent, initial_prev, reference)
        {
            self.invalidate_world_projections();
            return batch;
        }
        let linked = self.link_child_batch(parent, &children, reference, true);
        batch.inserted.extend_from_slice(&children[..linked]);
        batch.complete = linked == children.len();
        batch
    }

    fn valid_child_batch(
        &mut self,
        parent: Entity,
        children: &[Entity],
        reference: Option<Entity>,
    ) -> bool {
        if !self.contains(parent) || reference.is_some_and(|r| self.get_parent(r) != Some(parent)) {
            return false;
        }
        let mut seen = std::collections::HashSet::new();
        if children.iter().any(|&node| {
            !self.contains(node)
                || Some(node) == reference
                || !self.admit_hierarchy(node, parent)
                || (children.len() > 1 && !seen.insert(node))
        }) {
            return false;
        }
        true
    }

    fn link_child_batch(
        &mut self,
        parent: Entity,
        children: &[Entity],
        reference: Option<Entity>,
        detached: bool,
    ) -> usize {
        let linked = self.link_children(parent, children, reference, detached);
        self.finish_insertion(parent, &children[..linked]);
        linked
    }

    fn finish_insertion(&mut self, parent: Entity, roots: &[Entity]) {
        #[cfg(any(test, feature = "fixtures"))]
        if !roots.is_empty() && !matches!(self.dispatcher, DispatcherSlot::Installed(_)) {
            self.record_mutation("InsertionFinished", None, Some(parent));
        }
        if !roots.is_empty() && matches!(self.dispatcher, DispatcherSlot::Installed(_)) {
            self.dispatch_event(&MutationEvent::InsertionFinished { parent, roots });
        }
    }

    fn link_children(
        &mut self,
        parent: Entity,
        children: &[Entity],
        reference: Option<Entity>,
        detached: bool,
    ) -> usize {
        let mut has_real_child = false;
        // Preserve the dispatch re-entry check even while the dispatcher is taken.
        let fire_insert =
            matches!(self.dispatcher, DispatcherSlot::Installed(_)) || self.dispatch_depth != 0;
        let mut next_index = None;
        let mut dispatch = self.last_dispatch_edit();
        for (i, &child) in children.iter().enumerate() {
            if detached && self.get_parent(child).is_some() {
                self.invalidate_world_projections();
                return i;
            }
            let was_connected = fire_insert && self.is_connected(child);
            // Moving a sibling from before the insertion point can shift its index.
            if self.get_parent(child) == Some(parent) {
                next_index = None;
            }

            if !self.admit_gap(parent, reference)
                || !self.adopt_for_insert(child, parent)
                || !self.admit_gap(parent, reference)
                || self.get_parent(child).is_some()
                || !self.admit_hierarchy(child, parent)
            {
                return i;
            }
            let previous = match reference {
                Some(r) => self.read_rel(r, TreeRelation::prev_sibling),
                None => self.read_rel(parent, TreeRelation::last_child),
            };
            if dispatch != self.last_dispatch_edit() {
                next_index = None;
                dispatch = self.last_dispatch_edit();
            }
            // A light child takes the reference's old position (DOM §4.2.3).
            let position = next_index.map(Position::known).or_else(|| {
                let r = reference?;
                if fire_insert
                    && self.positions_trusted()
                    && !self.is_shadow_root(r)
                    && !self.is_shadow_root(child)
                {
                    self.measured_position(r)
                } else {
                    None
                }
            });
            self.link_node(parent, child, previous, reference, position);
            self.update_iframe_connections(child, true);
            if fire_insert {
                if let Some(index) = position
                    .map(|p| p.index)
                    .or_else(|| self.index_in_parent(child))
                {
                    next_index = Some(index + usize::from(!self.is_shadow_root(child)));
                    self.fire_after_insert(child, parent, index, was_connected);
                }
            }
            #[cfg(any(test, feature = "fixtures"))]
            if !fire_insert && !self.is_shadow_root(child) {
                self.record_mutation("Insert", Some(child), Some(parent));
            }
            if self
                .world
                .get::<&crate::PseudoElementMarker>(child)
                .is_err()
                && !self.is_shadow_root(child)
            {
                has_real_child = true;
            }
        }
        if has_real_child {
            self.evaluate_summary_slots(parent);
        }
        children.len()
    }

    /// Observe DOM §4.2.3 move's slot phases without invoking insertion or
    /// removal subscribers. This entry stays in the ECS fixtures until
    /// #11-dom-atomic-move integrates the other moving steps.
    #[cfg(test)]
    pub(in crate::dom) fn move_for_slot_steps(
        &mut self,
        node: Entity,
        parent: Entity,
        reference: Option<Entity>,
        mut observe: impl FnMut(&Self),
    ) -> bool {
        let Some(old_parent) = self.get_parent(node) else {
            return false;
        };
        if !self.contains(parent)
            || self.is_shadow_root(node)
            || self.find_tree_root(old_parent) != self.find_tree_root(parent)
            || !self.admit_hierarchy(node, parent)
            || reference.is_some_and(|r| self.get_parent(r) != Some(parent))
        {
            return false;
        }
        let reference = if reference == Some(node) {
            self.get_next_sibling(node)
        } else {
            reference
        };
        if !self.admit_move_source(node) || !self.admit_gap(parent, reference) {
            return false;
        }
        self.detach(node, None);
        self.slot_children_changed(old_parent, node);
        observe(self);
        let previous = match reference {
            Some(next) => self.get_prev_sibling(next),
            None => self.get_last_child(parent),
        };
        self.link_node(parent, node, previous, reference, None);
        self.slot_children_changed(parent, node);
        observe(self);
        true
    }

    /// Remove the given nodes in reverse order, observing each removal just before
    /// detachment so its individual childList record captures the current siblings.
    pub fn remove_children_reversed(
        &mut self,
        nodes: &[Entity],
        mut observe: impl FnMut(&Self, Entity),
    ) {
        // Each parent has its own cursor. For nodes supplied in tree order, the
        // backward walks for a parent cover disjoint runs of siblings.
        let mut cursors = HashMap::new();
        for &node in nodes.iter().rev() {
            let Some(parent) = self.get_parent(node) else {
                continue;
            };
            let index = cursors
                .remove(&parent)
                .and_then(|(previous, following_index)| {
                    self.index_walking_back(previous, following_index, node)
                        .map(Position::known)
                })
                .or_else(|| self.measured_position(node));
            if let Some(i) = index {
                cursors.insert(parent, (self.get_prev_sibling(node), i.index));
            }
            if !self.admit_move_source(node) {
                return;
            }
            observe(self, node);
            let dispatch = self.last_dispatch_edit();
            self.remove_child_at(parent, node, index);
            if dispatch != self.last_dispatch_edit() {
                cursors.clear();
            }
        }
    }

    fn index_walking_back(
        &self,
        mut previous: Option<Entity>,
        mut following_index: usize,
        node: Entity,
    ) -> Option<usize> {
        for _ in 0..self.world.len() {
            let sibling = previous?;
            following_index =
                following_index.checked_sub(usize::from(!self.is_shadow_root(sibling)))?;
            if sibling == node {
                return Some(following_index);
            }
            previous = self.get_prev_sibling(sibling);
        }
        None
    }

    /// Remove `child` from `parent`.
    ///
    /// Returns `false` if either entity is destroyed or `child` is not a
    /// child of `parent`.
    #[must_use = "returns false if the operation failed"]
    pub fn remove_child(&mut self, parent: Entity, child: Entity) -> bool {
        if !self.all_exist(&[parent, child]) {
            return false;
        }
        if !self.is_child_of(child, parent) {
            return false;
        }
        if !self.admit_move_source(child) {
            return false;
        }
        self.remove_child_at(parent, child, self.measured_position(child));
        true
    }

    fn remove_child_at(&mut self, parent: Entity, child: Entity, removed_index: Option<Position>) {
        // Capture connectedness before detach for `MutationEvent::Remove`.
        // DOM §4.2.3 “remove” steps 11–12 and 14.1 use `isParentConnected`.
        let was_connected = self.is_connected(child);
        self.detach(child, removed_index);
        self.update_iframe_connections(child, false);
        if let Some(idx) = removed_index {
            self.fire_after_remove(child, parent, idx.index, was_connected);
        } else if was_connected {
            // A corrupt sibling chain has no index, but focus still needs resetting.
            self.clear_focus_if_disconnected();
        }
        self.slot_children_changed(parent, child);
    }

    /// Insert `new_child` before `ref_child` under `parent`, adopting it into
    /// `parent`'s node document first (DOM §4.2.3 *insert* step 7.1).
    ///
    /// Returns `false` if any entity is destroyed, `ref_child` is not a child
    /// of `parent`, `new_child == parent`, `new_child == ref_child`, or
    /// `new_child` is an ancestor of `parent` (would create a cycle).
    #[must_use = "returns false if the operation failed"]
    pub fn insert_before(&mut self, parent: Entity, new_child: Entity, ref_child: Entity) -> bool {
        self.insert_children_before(parent, &[new_child], Some(ref_child))
    }

    /// Replace `old_child` with `new_child` under `parent`.
    ///
    /// `new_child` is adopted into `parent`'s node document (DOM §4.2.3
    /// *replace* step 6) before `old_child` is detached from the tree (step
    /// 7). Returns `false` if any entity
    /// is destroyed, `old_child` is not a child of `parent`, or `new_child`
    /// is an ancestor of `parent` (would create a cycle).
    ///
    /// Validation is performed **before** detaching `new_child`, so the tree
    /// is never left in a corrupted state on failure.
    #[must_use = "returns false if the operation failed"]
    pub fn replace_child(&mut self, parent: Entity, new_child: Entity, old_child: Entity) -> bool {
        self.replace_child_phases(parent, new_child, old_child).1
    }

    /// Return whether removal of the outgoing node and insertion of the incoming
    /// node completed, in that order.
    pub fn replace_child_phases(
        &mut self,
        parent: Entity,
        new_child: Entity,
        old_child: Entity,
    ) -> (bool, bool) {
        if new_child == parent || new_child == old_child {
            return (false, false);
        }
        if !self.all_exist(&[parent, new_child, old_child]) {
            return (false, false);
        }
        if !self.admit_hierarchy(new_child, parent) {
            return (false, false);
        }

        // Verify old_child is a child of parent BEFORE detaching new_child.
        if !self.is_child_of(old_child, parent) {
            return (false, false);
        }

        // Pre-mutation connectedness for both subjects. `old_child` is
        // connected via `parent` (which is unaffected by the
        // forthcoming removal of `new_child` in `adopt_for_insert` — per the
        // `is_ancestor(new_child, parent)` rejection above, `new_child`
        // cannot be on `old_child`'s ancestor chain).
        let new_child_was_connected = self.is_connected(new_child);
        let old_child_was_connected = self.is_connected(old_child);
        // DOM §4.2.3 *replace* step 6: adopt `new_child` into parent's node
        // document — its removal from the current position (fires
        // after_remove, *adopt* step 2 "If node's parent is non-null, then
        // remove node"), then the walk — before step 7 removes `old_child`.
        if !self.admit_move_source(old_child) || !self.adopt_for_insert(new_child, parent) {
            return (false, false);
        }
        if self.get_parent(old_child) != Some(parent) || !self.admit_move_source(old_child) {
            return (false, false);
        }

        // Capture old_child's index AFTER detach so that — when new_child was
        // an earlier sibling of old_child in the same parent — the index
        // reflects old_child's actual position at the moment of removal
        // (the WHATWG DOM *remove* algorithm's live-range pre-remove steps, which
        // use node's index).
        let old_index = self.measured_position(old_child);
        let dispatch = self.last_dispatch_edit();

        // Re-read old_child's siblings AFTER detach (they may have changed
        // if new_child was an adjacent sibling).
        let (old_prev, old_next) =
            self.read_rel(old_child, |rel| (rel.prev_sibling(), rel.next_sibling()));

        // Copilot R20: fully detach `old_child` from parent's sibling chain
        // BEFORE firing the after_remove hook + linking the replacement.
        // The mutation-hook post-detach invariant promises that, at fire
        // time, `parent.children[removed_index]` is the first follower of
        // the removed node — earlier impl linked `new_child` into that
        // slot first, so `LiveRangeRegistry` / `MutationBridge` consumers
        // (NodeIterator pre-remove steps especially) would pick the
        // replacement as the follower instead of `old_child`'s real next
        // sibling.
        self.detach(old_child, old_index);
        self.update_iframe_connections(old_child, false);

        if let Some(idx) = old_index {
            self.fire_after_remove(old_child, parent, idx.index, old_child_was_connected);
        } else if old_child_was_connected {
            // cyclic sibling chain → fire_after_remove skipped;
            // run the §2.1.4 focused-area reset directly (see `remove_child`).
            self.clear_focus_if_disconnected();
        }

        self.slot_children_changed(parent, old_child);
        // Now link `new_child` into the slot `old_child` used to occupy.
        if !self.verified_gap(parent, old_prev, old_next) || self.get_parent(new_child).is_some() {
            self.invalidate_world_projections();
            return (true, false);
        }
        if !self.admit_hierarchy(new_child, parent) {
            return (true, false);
        }
        let position = if dispatch == self.last_dispatch_edit() {
            old_index
        } else {
            None
        };
        self.link_node(parent, new_child, old_prev, old_next, position);
        self.update_iframe_connections(new_child, true);

        if let Some(idx) = position
            .map(|p| p.index)
            .or_else(|| self.index_in_parent(new_child))
        {
            self.fire_after_insert(new_child, parent, idx, new_child_was_connected);
        }

        self.slot_children_changed(parent, new_child);
        self.finish_insertion(parent, &[new_child]);
        (true, true)
    }

    /// Check both incoming links at one physical sibling boundary.
    pub(super) fn verified_gap(
        &self,
        parent: Entity,
        prev: Option<Entity>,
        next: Option<Entity>,
    ) -> bool {
        let forward = prev.map_or_else(
            || self.read_rel(parent, |r| r.first_child() == next),
            |p| {
                self.read_rel(p, |r| {
                    r.parent() == Some(parent) && r.next_sibling() == next
                })
            },
        );
        let backward = next.map_or_else(
            || self.read_rel(parent, |r| r.last_child() == prev),
            |n| {
                self.read_rel(n, |r| {
                    r.parent() == Some(parent) && r.prev_sibling() == prev
                })
            },
        );
        forward && backward && (prev.is_none() || prev != next)
    }

    fn publish_link_version(
        &mut self,
        parent: Entity,
        node: Entity,
        verified_pseudo: bool,
    ) -> Option<Entity> {
        self.invalidate_slot_routes(node);
        // Batch insertion skips dispatch when no dispatcher is installed.
        if self.versions.tracks_children && !verified_pseudo && !self.is_shadow_root(node) {
            self.record_children_change(parent);
        }
        if verified_pseudo {
            self.advance_descendants_version(
                parent,
                crate::dom::ProjectionChange::VerifiedPseudoEdit,
            )
        } else {
            let root =
                self.advance_descendants_version(parent, crate::dom::ProjectionChange::Invalidate);
            self.invalidate_projection_source(parent);
            self.invalidate_projection_source(node);
            root
        }
    }

    /// Place `node` into `parent`'s child list between `prev` and `next`.
    ///
    /// Updates all affected sibling pointers and parent's first/last child.
    pub(super) fn link_node(
        &mut self,
        parent: Entity,
        node: Entity,
        prev: Option<Entity>,
        next: Option<Entity>,
        position: Option<Position>,
    ) {
        debug_assert!(
            self.node_kind(node).is_some(),
            "link_node: invariant violated — a tree child must carry a NodeKind (spawn nodes via the creators / spawn_node(kind, ..))"
        );
        let pseudo = self.can_preserve_pseudo_projection(node, parent)
            && self.verified_gap(parent, prev, next);
        let slots = self.before_slot_link(parent, node, true);
        self.connect_links(parent, node, prev, next, position);
        let root = self.publish_link_version(
            parent,
            node,
            pseudo
                && self.verified_gap(parent, prev, Some(node))
                && self.verified_gap(parent, Some(node), next),
        );
        if let Some(root) = root {
            self.update_subtree_ids(root, node, true);
        }
        self.slot_link_changed(parent, node, true, slots);
    }

    /// Detach an entity from its parent and siblings.
    pub(super) fn detach(&mut self, entity: Entity, position: Option<Position>) {
        self.detach_from_tree(entity, position, None);
    }
    pub(super) fn detach_from_tree(
        &mut self,
        entity: Entity,
        position: Option<Position>,
        teardown_root: Option<Entity>,
    ) {
        let (parent, prev, next) = self.read_rel(entity, |rel| {
            (rel.parent(), rel.prev_sibling(), rel.next_sibling())
        });
        let Some(parent) = parent else { return };
        let incoming = self.verified_gap(parent, prev, Some(entity));
        let outgoing = self.verified_gap(parent, Some(entity), next);
        let pseudo = incoming && outgoing && self.can_preserve_pseudo_projection(entity, parent);
        let slots = self.before_slot_link(parent, entity, false);
        let shadow_root = self.disconnect_links(parent, entity, prev, next, position);
        if shadow_root {
            // Its children's flat parent changed at this physical boundary.
            self.rev_version(entity);
        }
        let root = self.publish_link_version(
            parent,
            entity,
            pseudo && self.verified_gap(parent, prev, next),
        );
        if let Some(root) = root.or(teardown_root) {
            self.update_subtree_ids(root, entity, false);
        }
        self.slot_link_changed(parent, entity, false, slots);
    }

    /// Centralized `MutationEvent::Insert` fire site for tree mutations.
    ///
    /// No event is fired when `node` is itself a shadow root: attaching one
    /// to its host is not an insertion (DOM §4.8). Mutations inside a shadow
    /// tree, directly under the root included, fire like any other; DOM
    /// §4.2.3 *insert* does not depend on the kind of tree. A consumer that
    /// concerns one kind of tree filters by tree root itself.
    ///
    /// `was_connected` is the connectedness of `node` BEFORE this
    /// mutation began (captured by callers via [`Self::is_connected`]
    /// prior to any implicit detach). The custom element consumer ignores
    /// this snapshot on insertion. DOM §4.2.3 “insert” step 7.7.1.2 checks
    /// the custom element after insertion, even on a within-tree move.
    fn fire_after_insert(
        &mut self,
        node: Entity,
        parent: Entity,
        index: usize,
        was_connected: bool,
    ) {
        if self.is_shadow_root(node) {
            return;
        }
        let event = MutationEvent::Insert {
            node,
            parent,
            index,
            was_connected,
        };
        self.dispatch_event(&event);
    }

    /// Centralized `MutationEvent::Remove` fire site for tree mutations.
    /// Suppression rules match [`Self::fire_after_insert`].
    ///
    /// `was_connected` is the connectedness of `node` BEFORE detach
    /// (captured by callers via [`Self::is_connected`] prior to
    /// `self.detach(node)`). DOM §4.2.3 “remove” steps 11–12 and 14.1 use
    /// the parent’s connectedness when enqueueing `disconnectedCallback`.
    pub(super) fn fire_after_remove(
        &mut self,
        node: Entity,
        parent: Entity,
        removed_index: usize,
        was_connected: bool,
    ) {
        // WHATWG HTML §2.1.4 "removing steps for the HTML Standard" step 2:
        // when the document's focused area leaves the tree, reset it to the
        // viewport — clear `ElementState::FOCUS`. The spec is explicit it
        // "does not perform the unfocusing steps, focusing steps, or focus
        // update steps, and thus no blur or change events are fired" (focusout
        // / focusin too, as those only fire via the steps that don't run) — so
        // this is a silent component mutation (the event-dispatching focusing
        // steps stay engine-bound in the shell). Run it before the
        // shadow-root return below, and via the SHADOW-INCLUSIVE `is_connected` (not the light-tree
        // `descendants` snapshot), so focus held inside a removed host's shadow
        // tree, or in the tree of a removed shadow root, is still reset.
        // Only the removal of a previously-connected node can disconnect the
        // (connected-by-construction) holder, so gate on `was_connected`.
        //
        // This INTENTIONALLY also clears focus on a same-document *move*
        // (`append_child` / `insert_before` / `replace_child` of an already-
        // parented node): DOM `insert` adopts the node, and `adopt` removes it
        // from its old parent before the re-insert (DOM §"adopt" step 2), so
        // these removing steps run on the transient detach. Only `Node.moveBefore()`'s
        // separate *moving steps* preserve the focused area (HTML §2.1.4 defines
        // them distinctly), and elidex does not implement `moveBefore`; focus
        // loss across a plain reparent matches browsers (it is exactly what
        // `moveBefore` was added to avoid). Pinned by the `move_clears_focus`
        // dom-api test. (Codex S2 R6/R9 flagged this as a bug twice — it is not.)
        if was_connected {
            self.clear_focus_if_disconnected();
        }
        if self.is_shadow_root(node) {
            return;
        }
        // PR186 R2 #3: snapshot the light-tree inclusive-descendant
        // set BEFORE the caller orphans children / despawns the
        // subtree (the `destroy_entity` path clears descendant parent
        // links after this fire). The dispatcher consumer uses this
        // snapshot to collapse Range boundaries on any inclusive
        // descendant per WHATWG DOM §4.2.3 remove algorithm —
        // `is_ancestor_or_self` walking up from the boundary container
        // would miss orphaned descendants whose parent link is about
        // to be cleared.
        let descendants = self.collect_inclusive_descendants(node);
        let event = MutationEvent::Remove {
            node,
            parent,
            removed_index,
            descendants: &descendants,
            was_connected,
        };
        self.dispatch_event(&event);
    }

    /// Clear [`ElementState::FOCUS`] if its (single) holder is no longer
    /// connected (WHATWG HTML §2.1.4 removing steps step 2 — focused-area reset
    /// on removal, *silent*: no events). Single-focus ⇒ at most one holder; the
    /// `is_connected` check is **shadow-inclusive** (it walks the shadow-
    /// including ancestor chain), so this uniformly covers light-tree removal,
    /// a removed shadow host whose shadow tree held focus, and the tree of a
    /// removed shadow root.
    /// Despawn-based removal needs no hook (hecs drops the component with the
    /// entity); this covers detach-without-despawn — including
    /// [`EcsDom::destroy_entity`]'s no-dispatcher path, which orphans (does not
    /// despawn) descendants and skips [`Self::fire_after_remove`], so it calls
    /// this directly.
    pub(super) fn clear_focus_if_disconnected(&mut self) {
        let holder = self
            .world
            .query::<(Entity, &ElementState)>()
            .iter()
            .find(|(_, state)| state.contains(ElementState::FOCUS))
            .map(|(e, _)| e);
        let Some(holder) = holder else { return };
        if self.is_connected(holder) {
            return;
        }
        let cleared = match self.world.get::<&ElementState>(holder) {
            Ok(state) => {
                let mut next = *state;
                next.remove(ElementState::FOCUS);
                Some(next)
            }
            Err(_) => None,
        };
        if let Some(next) = cleared {
            let _ = self.world.insert_one(holder, next);
        }
    }

    /// Light-tree inclusive-descendant walker — collects `node` plus
    /// every descendant reachable via [`Self::children_iter`] (which
    /// suppresses shadow roots). Used by [`Self::fire_after_remove`]
    /// to snapshot the subtree pre-orphan so `MutationDispatcher`
    /// consumers can apply boundary adjustments without depending on
    /// intact parent links.
    fn collect_inclusive_descendants(&self, node: Entity) -> Vec<Entity> {
        let mut out = Vec::new();
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            out.push(n);
            for child in self.children_iter(n) {
                stack.push(child);
            }
        }
        out
    }
}
