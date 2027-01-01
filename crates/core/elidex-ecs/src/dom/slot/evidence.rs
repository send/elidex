//! Live direct assignment shared by readers after exclusive preparation.
use super::{EcsDom, ManualNodes, SlotProjection, StructuralStop};
use crate::dom::tree::SiblingIndex;
use crate::Entity;
use std::collections::HashSet;
use std::sync::Arc;

#[cfg(any(test, feature = "fixtures"))]
thread_local! {
    static ROOT_INSPECTIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static RECOVERY_SWEEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static INSTALLATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static SHARED_DERIVATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct PendingProjection;

struct PreparedProjection {
    host: Entity,
    version: Option<u64>,
    projection: Result<Arc<SlotProjection>, StructuralStop>,
    sources: HashSet<Entity>,
}

#[derive(Default)]
struct ProjectionDependents(HashSet<Entity>);

impl EcsDom {
    /// A disputed edge cannot establish which document or subscriber survived.
    pub(in crate::dom) fn invalidate_world_projections(&mut self) {
        self.rebuild_named_slots();
        self.invalidate_recovery_reads();
    }

    // A revision can advance between a physical edit and its slot steps.
    // Those steps still need the old counts and first slots (DOM §4.2.2.4).
    pub(in crate::dom) fn invalidate_recovery_reads(&mut self) {
        #[cfg(any(test, feature = "fixtures"))]
        RECOVERY_SWEEPS.with(|count| count.set(count.get() + 1));
        self.discard_named_snapshots();
        self.sibling_index = SiblingIndex::WalkOnly;
        self.projection_recovery_pending = true;
        self.rebuild_ids();
        self.versions.authored = self.versions.authored.saturating_add(1);
        self.versions.descendants = self.versions.descendants.wrapping_add(1);
        let stamp = self.versions.descendants;
        let nodes: Vec<_> = self.world.iter().map(|e| e.entity()).collect();
        for node in nodes {
            self.set_descendant_version(node, stamp);
            let _ = self.world.remove_one::<PreparedProjection>(node);
            let _ = self.world.remove_one::<ProjectionDependents>(node);
            self.discard_slot_routes(node);
            if self.is_shadow_root(node) {
                self.world
                    .insert_one(node, PendingProjection)
                    .expect("live root");
            }
        }
    }

    pub(in crate::dom) fn mark_projection_dirty(&mut self, root: Entity) {
        if self.is_shadow_root(root) {
            if self.version_propagation_suppressed {
                if let Some(host) = self
                    .shadow_host(root)
                    .filter(|&h| self.reciprocal_shadow_links(h, root))
                {
                    self.defer_teardown_version(host);
                }
            }
            if let Ok(mut prepared) = self.world.get::<&mut PreparedProjection>(root) {
                prepared.version = None;
            }
            self.world
                .insert_one(root, PendingProjection)
                .expect("live root");
        }
    }

    pub(in crate::dom) fn restamp_slot_projection(
        &mut self,
        host: Entity,
        root: Entity,
        new_version: u64,
        require_complete: bool,
    ) {
        if let Ok(mut prepared) = self.world.get::<&mut PreparedProjection>(root) {
            if self.reciprocal_shadow_links(host, root)
                && self.stamp_is_current(host, &prepared)
                && (!require_complete || prepared.projection.as_ref().is_ok_and(|p| p.complete))
            {
                prepared.version = Some(new_version);
                return;
            }
        }
        self.mark_projection_dirty(root);
    }

    fn stamp_is_current(&self, host: Entity, prepared: &PreparedProjection) -> bool {
        prepared.host == host && Some(self.inclusive_descendants_version(host)) == prepared.version
    }

    pub(super) fn prepared_inverse(
        &self,
        host: Entity,
        root: Entity,
        node: Entity,
    ) -> Option<super::named::AssignmentLookup> {
        let prepared = self.world.get::<&PreparedProjection>(root).ok()?;
        self.stamp_is_current(host, &prepared).then(|| {
            super::named::AssignmentLookup::Named(
                prepared
                    .projection
                    .as_ref()
                    .ok()
                    .and_then(|p| p.slot_for(node)),
            )
        })
    }

    pub(super) fn shared_root_projection(
        &self,
        root: Entity,
    ) -> Result<Arc<SlotProjection>, StructuralStop> {
        let host = self
            .shadow_host(root)
            .ok_or(StructuralStop::InvalidRedirect(root))?;
        if !self.reciprocal_shadow_links(host, root) {
            return Err(StructuralStop::InvalidRedirect(root));
        }
        if let Ok(prepared) = self.world.get::<&PreparedProjection>(root) {
            if self.stamp_is_current(host, &prepared) {
                return prepared.projection.clone();
            }
        }
        #[cfg(any(test, feature = "fixtures"))]
        SHARED_DERIVATIONS.with(|count| count.set(count.get() + 1));
        self.projection_for_root(root).map(Arc::new)
    }

    pub(super) fn read_direct_projection<T>(
        &self,
        root: Entity,
        read: impl FnOnce(&SlotProjection) -> T,
    ) -> Result<T, StructuralStop> {
        self.shared_root_projection(root).map(|view| read(&view))
    }

    /// Remove installed evidence and its subscriptions for a cold reader fixture.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn retire_root_projection_fixture(&mut self, root: Entity) {
        self.retire_root_projection(root);
    }

    pub(in crate::dom) fn retire_root_projection(&mut self, root: Entity) {
        let Ok(old) = self.world.remove_one::<PreparedProjection>(root) else {
            return;
        };
        for source in old.sources {
            let empty = self
                .world
                .get::<&mut ProjectionDependents>(source)
                .is_ok_and(|mut deps| {
                    deps.0.remove(&root);
                    deps.0.is_empty()
                });
            if empty {
                let _ = self.world.remove_one::<ProjectionDependents>(source);
            }
        }
    }

    pub(in crate::dom) fn can_preserve_pseudo_projection(
        &self,
        node: Entity,
        parent: Entity,
    ) -> bool {
        self.world.get::<&crate::PseudoElementMarker>(node).is_ok()
            && self.is_leaf_text(node)
            && self.world.get::<&ProjectionDependents>(node).is_err()
            && self.world.get::<&ProjectionDependents>(parent).is_err()
    }

    pub(super) fn is_leaf_text(&self, node: Entity) -> bool {
        self.node_kind(node) == Some(crate::NodeKind::Text)
            && self.read_rel(node, |r| {
                r.first_child().is_none() && r.last_child().is_none()
            })
    }

    pub(in crate::dom) fn invalidate_projection_source(&mut self, source: Entity) {
        let roots: Vec<_> = self
            .world
            .get::<&ProjectionDependents>(source)
            .map(|deps| deps.0.iter().copied().collect())
            .unwrap_or_default();
        for root in roots {
            self.rev_version(root);
            self.mark_projection_dirty(root);
        }
    }

    pub(super) fn prepare_root_projection(&mut self, root: Entity) {
        #[cfg(any(test, feature = "fixtures"))]
        ROOT_INSPECTIONS.with(|c| c.set(c.get() + 1));
        let _ = self.world.remove_one::<PendingProjection>(root);
        let Some(host) = self.shadow_host(root) else {
            return;
        };
        if !self.reciprocal_shadow_links(host, root) {
            self.retire_root_projection(root);
            return;
        }
        if self
            .world
            .get::<&PreparedProjection>(root)
            .is_ok_and(|p| self.stamp_is_current(host, &p))
        {
            return;
        }
        let projection = self.projection_for_root(root);
        self.install_root_projection(host, root, projection);
    }

    pub(super) fn writer_projection(
        &mut self,
        root: Entity,
    ) -> Result<Arc<SlotProjection>, StructuralStop> {
        self.prepare_root_projection(root);
        self.world
            .get::<&PreparedProjection>(root)
            .map_err(|_| StructuralStop::InvalidRedirect(root))?
            .projection
            .clone()
    }

    fn install_root_projection(
        &mut self,
        host: Entity,
        root: Entity,
        projection: Result<SlotProjection, StructuralStop>,
    ) {
        self.retire_root_projection(root);
        let mut sources = HashSet::new();
        if let Ok(verified) = &projection {
            for slot in verified.buckets.keys() {
                if let Ok(intent) = self.world.get::<&ManualNodes>(*slot) {
                    for &candidate in &intent.0 {
                        if self.contains(candidate) {
                            sources.insert(candidate);
                            sources
                                .extend(self.get_parent(candidate).filter(|&p| self.contains(p)));
                        }
                    }
                }
            }
        }
        for &source in &sources {
            if let Ok(mut deps) = self.world.get::<&mut ProjectionDependents>(source) {
                deps.0.insert(root);
                continue;
            }
            self.world
                .insert_one(source, ProjectionDependents(HashSet::from([root])))
                .expect("live source");
        }
        #[cfg(any(test, feature = "fixtures"))]
        INSTALLATIONS.with(|count| count.set(count.get() + 1));
        let version = Some(self.inclusive_descendants_version(host));
        self.world
            .insert_one(
                root,
                PreparedProjection {
                    host,
                    version,
                    projection: projection.map(Arc::new),
                    sources,
                },
            )
            .expect("live root");
    }

    /// Damage or repair a single incoming sibling edge through the fixture writer.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn set_slot_predecessor_fixture(&mut self, node: Entity, predecessor: Option<Entity>) {
        self.edit_slot_topology_fixture(node, |world| {
            world
                .get::<&mut crate::components::TreeRelation>(node)
                .unwrap()
                .set_fixture_prev_sibling(predecessor);
        });
    }

    /// Bracket a deliberately malformed topology edit with invalidation of its old and new inputs.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn edit_slot_topology_fixture(
        &mut self,
        node: Entity,
        edit: impl FnOnce(&mut hecs::World),
    ) {
        self.invalidate_fixture_input(node);
        self.apply_topology_edit(edit);
        self.invalidate_fixture_input(node);
    }

    /// With no declared source even a previously prepared route can have
    /// changed trees. Discard old proofs before a component can disappear.
    #[cfg(test)]
    pub(in crate::dom) fn topology_fixture<T>(
        &mut self,
        edit: impl FnOnce(&mut hecs::World) -> T,
    ) -> T {
        let roots: Vec<_> = self
            .world
            .query::<(Entity, &PreparedProjection)>()
            .iter()
            .map(|(root, _)| root)
            .collect();
        for root in roots {
            self.retire_root_projection(root);
            self.mark_projection_dirty(root);
        }
        let nodes: Vec<_> = self.world.iter().map(|entry| entry.entity()).collect();
        for node in nodes {
            self.discard_slot_routes(node);
        }
        self.apply_topology_edit(edit)
    }

    #[cfg(any(test, feature = "fixtures"))]
    fn apply_topology_edit<T>(&mut self, edit: impl FnOnce(&mut hecs::World) -> T) -> T {
        self.sibling_index = SiblingIndex::WalkOnly;
        self.advance_link_revision();
        let result = edit(&mut self.world);
        self.rebuild_ids();
        self.rebuild_named_slots();
        result
    }

    #[cfg(any(test, feature = "fixtures"))]
    pub(in crate::dom) fn invalidate_fixture_input(&mut self, node: Entity) {
        self.invalidate_slot_routes(node);
        for source in [Some(node), self.get_parent(node)].into_iter().flatten() {
            self.invalidate_projection_source(source);
            if let Some(root) = self.get_shadow_root(source) {
                self.mark_projection_dirty(root);
            }
            if let Ok(Some(root)) = self.slot_tree_root(source) {
                self.mark_projection_dirty(root);
            }
        }
        self.rev_version(node);
    }

    /// Count exceptional world invalidations separately from local reader work.
    #[cfg(any(test, feature = "fixtures"))]
    #[must_use]
    pub fn projection_recovery_sweeps_fixture(&self) -> usize {
        RECOVERY_SWEEPS.with(std::cell::Cell::get)
    }

    /// Fixture counts of exclusive installations and temporary shared derivations.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn slot_reader_work_fixture(&self) -> [usize; 2] {
        [
            INSTALLATIONS.with(std::cell::Cell::get),
            SHARED_DERIVATIONS.with(std::cell::Cell::get),
        ]
    }

    /// Attachments inspected by exclusive preparation on this thread.
    #[cfg(any(test, feature = "fixtures"))]
    #[must_use]
    pub fn slot_root_inspections_fixture(&self) -> usize {
        ROOT_INSPECTIONS.with(std::cell::Cell::get)
    }

    /// Prepare attachments before handing the DOM to shared rendering readers.
    pub fn prepare_slot_projections(&mut self) {
        self.prepare_pending_routes();
        let roots: Vec<_> = self
            .world
            .query::<(Entity, &PendingProjection)>()
            .iter()
            .map(|(root, _)| root)
            .collect();
        for root in roots {
            self.prepare_root_projection(root);
        }
        if self.projection_recovery_pending {
            self.projection_recovery_pending = !self
                .world
                .query::<(Entity, &crate::ShadowRoot)>()
                .iter()
                .all(|(root, _)| {
                    self.world.get::<&PreparedProjection>(root).is_ok_and(|p| {
                        self.stamp_is_current(p.host, &p)
                            && p.projection
                                .as_ref()
                                .is_ok_and(|view| view.discovery_stop.is_none())
                    })
                });
        }
        if self.sibling_index == SiblingIndex::WalkOnly && !self.version_propagation_suppressed {
            self.forget_all_positions();
            if self.sibling_lists_valid() {
                self.sibling_index = SiblingIndex::Endpoints;
            }
        }
    }

    /// Read one slot bucket in a style walk's shadow scope after any intervening edits.
    pub fn scoped_slot_members(
        &mut self,
        root: Entity,
        slot: Entity,
    ) -> Option<(Vec<Entity>, Result<(), StructuralStop>)> {
        if !self.is_slot_element(slot) {
            return None;
        }
        self.prepare_root_projection(root);
        self.read_direct_projection(root, |projection| projection.copy_members(self, slot))
            .unwrap_or_else(|stop| Some((vec![], Err(stop))))
    }
}
