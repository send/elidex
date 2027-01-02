//! One remembered light-child position per parent that needed a long walk.
//! A link edit takes the old position before changing any sibling pointer.
use super::{EcsDom, Entity, SiblingIndex};

const MIN_WALK: usize = 16;

#[derive(Clone, Copy)]
pub(super) struct Position {
    pub index: usize,
    pub walked: usize,
}

impl Position {
    pub(super) fn known(index: usize) -> Self {
        Self { index, walked: 0 }
    }
}

struct Bookmark(Option<(Entity, usize)>);

#[cfg(test)]
thread_local! {
    pub(in crate::dom) static LOOKUPS: std::cell::Cell<[usize; 2]> = const { std::cell::Cell::new([0; 2]) };
}

fn counted<T>(result: Result<T, hecs::ComponentError>) -> Option<T> {
    #[cfg(test)]
    {
        let mut counts = LOOKUPS.get();
        counts[usize::from(result.is_err())] += 1;
        LOOKUPS.set(counts);
    }
    result.ok()
}

impl EcsDom {
    pub(super) fn positions_trusted(&self) -> bool {
        self.sibling_index == SiblingIndex::Endpoints
            && !self.version_propagation_suppressed
            && self.dispatch_depth == 0
    }

    pub(super) fn bookmark(&self, parent: Entity) -> Option<(Entity, usize)> {
        if !self.positions_trusted() {
            return None;
        }
        let (node, index) = counted(self.world.get::<&Bookmark>(parent))?.0?;
        (self.get_parent(node) == Some(parent)
            && !self.is_shadow_root(node)
            && index < self.exposed_child_count(parent))
        .then_some((node, index))
    }

    pub(super) fn forget_position(&mut self, parent: Entity) -> bool {
        if let Some(mut entry) = counted(self.world.get::<&mut Bookmark>(parent)) {
            entry.0 = None;
            return true;
        }
        false
    }

    pub(super) fn remember_position(
        &mut self,
        parent: Entity,
        node: Entity,
        position: Position,
        allocated: bool,
    ) {
        if !self.positions_trusted() || (!allocated && position.walked < MIN_WALK) {
            return;
        }
        let value = Some((node, position.index));
        if allocated {
            if let Some(mut entry) = counted(self.world.get::<&mut Bookmark>(parent)) {
                entry.0 = value;
            }
        } else {
            // No outstanding relation borrow: adding the first bookmark can move the parent.
            let _ = self.world.insert_one(parent, Bookmark(value));
        }
    }

    pub(in crate::dom) fn forget_all_positions(&mut self) {
        for entry in self.world.query_mut::<&mut Bookmark>() {
            entry.0 = None;
        }
    }
}

#[cfg(test)]
impl EcsDom {
    pub(in crate::dom) fn has_bookmark(&self, parent: Entity) -> bool {
        self.world.get::<&Bookmark>(parent).is_ok()
    }

    pub(in crate::dom) fn saved_child(&self, parent: Entity) -> Option<Entity> {
        self.world
            .get::<&Bookmark>(parent)
            .ok()
            .and_then(|entry| entry.0.map(|(e, _)| e))
    }
}

#[cfg(test)]
impl EcsDom {
    pub(in crate::dom) fn orphan_for_position_test(&mut self, parent: Entity) {
        self.orphan_children_before_despawn(parent);
    }

    pub(in crate::dom) fn inject_stale_position(&mut self, parent: Entity, old: Entity) {
        self.world.get::<&mut Bookmark>(parent).unwrap().0 = Some((old, 7));
        assert_eq!(self.bookmark(parent), None);
    }
}
