//! Parent-owned membership of the prefix admitted by the physical edge verifier.
use super::{EcsDom, StructuralStop};
use hecs::Entity;
use std::collections::HashSet;

pub(in crate::dom) struct CheckedPrefix {
    revision: u64,
    children: HashSet<Entity>,
    stop: Result<(), StructuralStop>,
}

impl CheckedPrefix {
    pub(in crate::dom) fn membership(&self, child: Entity) -> (bool, Result<(), StructuralStop>) {
        #[cfg(any(test, feature = "fixtures"))]
        PROBES.with(|n| n.set(n.get() + 1));
        (self.children.contains(&child), self.stop)
    }
}

#[cfg(any(test, feature = "fixtures"))]
thread_local! {
    static BUILDS: std::cell::RefCell<std::collections::HashMap<Entity, usize>> = std::cell::RefCell::default();
    static COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// Count each ID copied into either the verifier's cycle set or the retained prefix.
#[cfg(any(test, feature = "fixtures"))]
pub(super) fn count_id_copy() {
    COPIES.with(|n| n.set(n.get() + 1));
}

impl EcsDom {
    // All production relation installations (ordinary nodes, documents, shadow roots
    // and shallow clones) and both destruction paths pass these boundaries.
    pub(in crate::dom) fn spawn_with_link_revision(
        &mut self,
        bundle: impl hecs::DynamicBundle,
    ) -> Entity {
        if bundle.has::<crate::components::TreeRelation>() {
            self.advance_link_revision();
        }
        self.world.spawn(bundle)
    }

    pub(in crate::dom) fn despawn_with_link_revision(&mut self, entity: Entity) {
        self.advance_link_revision();
        let _ = self.world.despawn(entity);
    }

    pub(in crate::dom) fn advance_link_revision(&mut self) {
        self.link_revision = self.link_revision.wrapping_add(1);
        if self.link_revision == 0 {
            self.clear_checked_prefixes();
        }
    }

    fn clear_checked_prefixes(&mut self) {
        let parents: Vec<_> = self
            .world
            .query::<(Entity, &CheckedPrefix)>()
            .iter()
            .map(|(parent, _)| parent)
            .collect();
        for parent in parents {
            let _ = self.world.remove_one::<CheckedPrefix>(parent);
        }
    }

    /// Discard only checked physical membership for cold-read measurement.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn clear_checked_membership_fixture(&mut self) {
        self.clear_checked_prefixes();
    }

    /// Snapshot builds for this parent, total sequential ID copies and indexed lookups on this thread.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn checked_membership_work_fixture(&self, parent: Entity) -> [usize; 3] {
        [
            BUILDS.with(|m| m.borrow().get(&parent).copied().unwrap_or(0)),
            COPIES.with(std::cell::Cell::get),
            PROBES.with(std::cell::Cell::get),
        ]
    }

    pub(in crate::dom) fn build_checked_prefix(&self, parent: Entity) -> CheckedPrefix {
        #[cfg(any(test, feature = "fixtures"))]
        BUILDS.with(|m| *m.borrow_mut().entry(parent).or_default() += 1);
        let mut children = HashSet::new();
        let stop = self.walk_structural_children(parent, parent, |child| {
            #[cfg(any(test, feature = "fixtures"))]
            count_id_copy();
            children.insert(child);
        });
        CheckedPrefix {
            revision: self.link_revision,
            children,
            stop,
        }
    }

    pub(in crate::dom) fn checked_prefix(
        &self,
        parent: Entity,
    ) -> Option<hecs::Ref<'_, CheckedPrefix>> {
        self.world
            .get::<&CheckedPrefix>(parent)
            .ok()
            .filter(|prefix| prefix.revision == self.link_revision)
    }

    pub(in crate::dom) fn prepare_checked_prefix(&mut self, parent: Entity) {
        if self.checked_prefix(parent).is_none() {
            let prefix = self.build_checked_prefix(parent);
            let _ = self.world.insert_one(parent, prefix);
        }
    }
}
