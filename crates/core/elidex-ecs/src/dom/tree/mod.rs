//! Tree mutation and navigation methods for [`EcsDom`].
//!
//! Split into cohesive submodules:
//! - [`mutation`] — relinking mutations (`append_child` / `insert_before` /
//!   `replace_child` / `remove_child`) and their
//!   `MutationEvent` fire sites.
//! - [`adoption`] — DOM §4.5 adoption and node-document propagation.
//! - [`teardown`] — subtree destruction / despawn (`destroy_entity` /
//!   `despawn_subtree`) and the HTML §13.4 fragment-build frame.
//! - [`navigation`] — parent / child / sibling accessors, element-filtered and
//!   shadow-exposed navigation, tag helpers, and the children iterators.
//! - [`walkers`] — shadow-inclusive descendant / ancestor walks, connectedness,
//!   tree-order comparison, and tree-root resolution.
//!
//! This module hosts the low-level `TreeRelation` plumbing shared by its
//! submodules and sibling `dom` modules such as `tree_clone` (hence
//! `pub(super)`, which from here resolves to the `dom` module).

mod admission;
mod adoption;
mod membership;
pub(super) use membership::CheckedPrefix;
mod mutation;
pub use mutation::FragmentInsertion;
mod navigation;
#[cfg(test)]
thread_local! {
    static RELATION_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
pub use navigation::StructuralStop;
#[cfg(test)]
pub(super) use navigation::SIBLING_VISITS;
#[cfg(any(test, feature = "fixtures"))]
pub(super) use navigation::STRUCTURAL_EDGE_STEPS;
mod teardown;
#[cfg(test)]
pub(super) use teardown::TeardownWindow;
mod walkers;

pub use walkers::TemplateContentsWalk;

use super::EcsDom;
use crate::components::TreeRelation;
use hecs::Entity;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SiblingIndex {
    Endpoints,
    WalkOnly,
}

impl EcsDom {
    // ---- Internal helpers ----

    /// Returns `true` if all given entities exist in this DOM world.
    pub(super) fn all_exist(&self, entities: &[Entity]) -> bool {
        entities.iter().all(|e| self.world.contains(*e))
    }

    /// Check if `ancestor` is an ancestor of `descendant` by walking up the tree.
    ///
    /// A valid parent chain visits each live entity at most once.
    pub(super) fn is_ancestor(&self, ancestor: Entity, descendant: Entity) -> bool {
        std::iter::successors(Some(descendant), |&node| self.get_parent(node))
            .take(self.world.len() as usize)
            .any(|node| node == ancestor)
    }

    /// Returns `true` if `child`'s parent is `parent`.
    pub(super) fn is_child_of(&self, child: Entity, parent: Entity) -> bool {
        self.world
            .get::<&TreeRelation>(child)
            .is_ok_and(|rel| rel.parent == Some(parent))
    }

    /// Read a field from an entity's `TreeRelation` component.
    pub(super) fn read_rel<R>(&self, entity: Entity, f: impl FnOnce(&TreeRelation) -> R) -> R
    where
        R: Default,
    {
        #[cfg(test)]
        RELATION_READS.set(RELATION_READS.get() + 1);
        self.world
            .get::<&TreeRelation>(entity)
            .ok()
            .map(|rel| f(&rel))
            .unwrap_or_default()
    }

    pub(super) fn set_descendant_version(&mut self, entity: Entity, version: u64) {
        if let Ok(mut rel) = self.world.get::<&mut TreeRelation>(entity) {
            rel.inclusive_descendants_version = version;
        }
    }

    /// Change physical links, invalidating every previously checked prefix.
    pub(super) fn update_rel(&mut self, entity: Entity, f: impl FnOnce(&mut TreeRelation)) {
        self.advance_link_revision();
        if let Ok(mut rel) = self.world.get::<&mut TreeRelation>(entity) {
            f(&mut rel);
        }
    }

    /// Clear parent and sibling links on an entity, preserving its own
    /// `first_child` / `last_child` (children stay with the node).
    pub(super) fn clear_rel(&mut self, entity: Entity) {
        self.update_rel(entity, |rel| {
            rel.parent = None;
            rel.prev_sibling = None;
            rel.next_sibling = None;
        });
    }
}
