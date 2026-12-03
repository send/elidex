//! Live direct assignment shared by readers after exclusive preparation.
use super::{EcsDom, ManualNodes, SlotProjection, StructuralStop};
use crate::Entity;
use std::collections::HashSet;
use std::sync::Arc;

#[cfg(any(test, feature = "fixtures"))]
thread_local! {
    static INSTALLATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static SHARED_DERIVATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct PreparedProjection {
    host: Entity,
    version: Option<u64>,
    projection: Result<Arc<SlotProjection>, StructuralStop>,
    sources: HashSet<Entity>,
}

#[derive(Default)]
struct ProjectionDependents(HashSet<Entity>);

impl EcsDom {
    pub(in crate::dom) fn restamp_slot_projection(
        &self,
        host: Entity,
        new_version: u64,
        require_complete: bool,
    ) {
        let Some(root) = self.get_shadow_root(host) else {
            return;
        };
        if let Ok(mut prepared) = self.world.get::<&mut PreparedProjection>(root) {
            if self.projection_is_current(host, root, &prepared)
                && (!require_complete || prepared.projection.as_ref().is_ok_and(|p| p.complete))
            {
                prepared.version = Some(new_version);
            }
        }
    }

    fn projection_is_current(
        &self,
        host: Entity,
        root: Entity,
        prepared: &PreparedProjection,
    ) -> bool {
        prepared.host == host
            && self.reciprocal_shadow_links(host, root)
            && Some(self.inclusive_descendants_version(host)) == prepared.version
    }

    pub(super) fn read_direct_projection<T>(
        &self,
        root: Entity,
        read: impl FnOnce(&SlotProjection) -> T,
    ) -> Result<T, StructuralStop> {
        let host = self
            .shadow_host(root)
            .ok_or(StructuralStop::InvalidRedirect(root))?;
        if let Ok(prepared) = self.world.get::<&PreparedProjection>(root) {
            if self.projection_is_current(host, root, &prepared) {
                return prepared
                    .projection
                    .as_deref()
                    .map(read)
                    .map_err(|stop| *stop);
            }
        }
        #[cfg(any(test, feature = "fixtures"))]
        SHARED_DERIVATIONS.with(|count| count.set(count.get() + 1));
        self.projection_for_root(root)
            .map(|projection| read(&projection))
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
            && self.node_kind(node) == Some(crate::NodeKind::Text)
            && self.read_rel(node, |r| r.first_child.is_none() && r.last_child.is_none())
            && self.world.get::<&ProjectionDependents>(node).is_err()
            && self.world.get::<&ProjectionDependents>(parent).is_err()
    }

    pub(in crate::dom) fn invalidate_projection_source(&mut self, source: Entity) {
        if let Ok(deps) = self.world.get::<&ProjectionDependents>(source) {
            for &root in &deps.0 {
                if let Ok(mut prepared) = self.world.get::<&mut PreparedProjection>(root) {
                    prepared.version = None;
                }
            }
        }
    }

    pub(super) fn prepare_root_projection(&mut self, root: Entity) {
        let Some(host) = self.shadow_host(root) else {
            return;
        };
        if self
            .world
            .get::<&PreparedProjection>(root)
            .is_ok_and(|p| self.projection_is_current(host, root, &p))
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
                            sources.extend(self.get_parent(candidate));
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

    /// Bracket a deliberately malformed topology edit with invalidation of its old and new inputs.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn edit_slot_topology_fixture(
        &mut self,
        node: Entity,
        edit: impl FnOnce(&mut hecs::World),
    ) {
        self.invalidate_fixture_input(node);
        edit(&mut self.world);
        self.invalidate_fixture_input(node);
    }

    #[cfg(any(test, feature = "fixtures"))]
    fn invalidate_fixture_input(&mut self, node: Entity) {
        self.invalidate_slot_routes(node);
        for source in [Some(node), self.get_parent(node)].into_iter().flatten() {
            self.invalidate_projection_source(source);
            if let Some(root) = self.get_shadow_root(source) {
                self.retire_root_projection(root);
            }
            if let Ok(Some(root)) = self.slot_tree_root(source) {
                self.retire_root_projection(root);
            }
        }
        self.rev_version(node);
    }

    /// Fixture counts of exclusive installations and temporary shared derivations.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn slot_reader_work_fixture(&self) -> [usize; 2] {
        [
            INSTALLATIONS.with(std::cell::Cell::get),
            SHARED_DERIVATIONS.with(std::cell::Cell::get),
        ]
    }

    /// Prepare attachments before handing the DOM to shared rendering readers.
    pub fn prepare_slot_projections(&mut self) {
        self.prepare_pending_routes();
        let roots: Vec<_> = self
            .world
            .query::<(Entity, &crate::ShadowRoot)>()
            .iter()
            .map(|(root, _)| root)
            .collect();
        for root in roots {
            self.prepare_root_projection(root);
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

    /// Read HTML slot assignment with exclusive access, publishing live evidence on demand.
    pub fn assigned_nodes_exclusive(&mut self, slot: Entity, flatten: bool) -> Vec<Entity> {
        if flatten {
            self.prepare_slot_route(slot);
            if let Ok(Some(root)) = self.slot_tree_root(slot) {
                self.prepare_root_projection(root);
            }
        }
        self.assigned_nodes(slot, flatten)
    }
}
