//! Physical tree edits. Keep the sibling links, exposed count and shadow
//! association behind the same write boundary.
use crate::EcsDom;
use hecs::Entity;

/// Tree structure relationships linking entities into a DOM tree.
///
/// Private links ensure tree mutations go through [`EcsDom`]
/// methods, which enforce invariants (no cycles, consistent sibling links).
///
/// **Warning:** `Clone` is intended for internal snapshotting only. Inserting a
/// cloned `TreeRelation` as a component on a different entity will break tree
/// invariants. Always use [`EcsDom`] mutation methods instead.
///
/// [`EcsDom`]: crate::EcsDom
#[derive(Debug, Default)]
pub(crate) struct TreeRelation {
    parent: Option<Entity>,
    first_child: Option<Entity>,
    last_child: Option<Entity>,
    // hecs uses u32 entity IDs. A parent takes one ID itself, so even
    // a world with every other ID as a direct child fits both counters.
    /// Direct children exposed by childNodes, excluding internal shadow roots.
    exposed_child_count: u32,
    /// Direct element children for ParentNode.children and childElementCount.
    pub(crate) child_element_count: u32,
    next_sibling: Option<Entity>,
    prev_sibling: Option<Entity>,
    /// Monotonically increasing version counter for live collection cache invalidation.
    /// Bumped on any mutation (child add/remove, attribute change) that affects
    /// the subtree rooted at this entity. Propagated to ancestors via `rev_version()`.
    pub(crate) inclusive_descendants_version: u64,
    // These are only hints derived from sibling order. Concurrent readers
    // of the same tree find and publish the same endpoint in each direction.
    element_ends: once_cell::race::OnceBox<element_ends::ElementEnds>,
}

mod element_ends;

#[derive(Clone, Copy)]
enum ChildCountChange {
    Link { exposed: bool },
    Detach { exposed: bool },
    Clear,
}

impl crate::EcsDom {
    // Commit the count in the same edit as the physical links, before
    // publishing a version or notifying a reader.
    fn change_child_count(&mut self, parent: Entity, change: ChildCountChange) {
        if let Ok(mut rel) = self.world().get::<&mut TreeRelation>(parent) {
            match change {
                ChildCountChange::Link { exposed } => rel.exposed_child_count += u32::from(exposed),
                ChildCountChange::Detach { exposed } => {
                    rel.exposed_child_count -= u32::from(exposed);
                }
                ChildCountChange::Clear => rel.exposed_child_count = 0,
            }
        }
    }
}

impl TreeRelation {
    pub(crate) fn parent(&self) -> Option<Entity> {
        self.parent
    }
    #[cfg(test)]
    pub(crate) fn set_fixture_parent(&mut self, value: Option<Entity>) {
        self.parent = value;
    }
    pub(crate) fn prev_sibling(&self) -> Option<Entity> {
        self.prev_sibling
    }
    #[cfg(any(test, feature = "fixtures"))]
    pub(crate) fn set_fixture_prev_sibling(&mut self, value: Option<Entity>) {
        self.prev_sibling = value;
    }
    pub(crate) fn next_sibling(&self) -> Option<Entity> {
        self.next_sibling
    }
    #[cfg(test)]
    pub(crate) fn set_fixture_next_sibling(&mut self, value: Option<Entity>) {
        self.next_sibling = value;
    }
    pub(crate) fn first_child(&self) -> Option<Entity> {
        self.first_child
    }
    #[cfg(test)]
    pub(crate) fn set_fixture_first_child(&mut self, value: Option<Entity>) {
        self.first_child = value;
    }
    pub(crate) fn last_child(&self) -> Option<Entity> {
        self.last_child
    }
    #[cfg(test)]
    pub(crate) fn set_fixture_last_child(&mut self, value: Option<Entity>) {
        self.last_child = value;
    }

    pub(crate) fn exposed_count(&self) -> usize {
        self.exposed_child_count as usize
    }

    #[cfg(test)]
    pub(crate) fn set_fixture_count(&mut self, count: u32) {
        self.exposed_child_count = count;
    }
}

impl Clone for TreeRelation {
    fn clone(&self) -> Self {
        Self {
            parent: self.parent,
            first_child: self.first_child,
            last_child: self.last_child,
            exposed_child_count: self.exposed_child_count,
            child_element_count: self.child_element_count,
            next_sibling: self.next_sibling,
            prev_sibling: self.prev_sibling,
            inclusive_descendants_version: self.inclusive_descendants_version,
            element_ends: once_cell::race::OnceBox::default(),
        }
    }
}

/// Marker: this element hosts a shadow root.
///
/// Attached to elements that have had `attachShadow()` called on them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShadowHost {
    /// The shadow root entity.
    shadow_root: Entity,
}

impl ShadowHost {
    pub(crate) fn shadow_root(self) -> Entity {
        self.shadow_root
    }
}

impl EcsDom {
    /// Change physical links, invalidating every previously checked prefix.
    fn update_rel(&mut self, entity: Entity, f: impl FnOnce(&mut TreeRelation)) {
        self.advance_link_revision();
        if let Ok(mut rel) = self.world.get::<&mut TreeRelation>(entity) {
            f(&mut rel);
        }
    }

    /// Clear parent and sibling links on an entity, preserving its own
    /// `first_child` / `last_child` (children stay with the node).
    fn clear_rel(&mut self, entity: Entity) {
        self.update_rel(entity, |rel| {
            rel.parent = None;
            rel.prev_sibling = None;
            rel.next_sibling = None;
        });
    }

    pub(super) fn connect_links(
        &mut self,
        parent: Entity,
        node: Entity,
        prev: Option<Entity>,
        next: Option<Entity>,
        position: Option<super::position::Position>,
    ) {
        let allocated = self.forget_position(parent);
        self.update_rel(node, |rel| {
            rel.parent = Some(parent);
            rel.prev_sibling = prev;
            rel.next_sibling = next;
        });

        if let Some(prev_entity) = prev {
            self.update_rel(prev_entity, |rel| rel.next_sibling = Some(node));
        }
        if let Some(next_entity) = next {
            self.update_rel(next_entity, |rel| rel.prev_sibling = Some(node));
        }
        // A shadow root is a DocumentFragment. Elements need only one kind check.
        let element = self.is_element(node);
        let exposed = element || !self.is_shadow_root(node);
        self.update_rel(parent, |rel| {
            if prev.is_none() {
                rel.first_child = Some(node);
            }
            if next.is_none() {
                rel.last_child = Some(node);
            }
            if element {
                rel.child_element_count += 1;
                rel.update_element_ends(None);
            }
        });
        self.change_child_count(parent, ChildCountChange::Link { exposed });
        if let Some(position) = position.filter(|_| exposed) {
            self.remember_position(parent, node, position, allocated);
        }
    }

    /// Return whether the detached node was an internal shadow root.
    pub(super) fn disconnect_links(
        &mut self,
        parent: Entity,
        entity: Entity,
        prev: Option<Entity>,
        next: Option<Entity>,
        position: Option<super::position::Position>,
    ) -> bool {
        let allocated = self.forget_position(parent);
        if let Some(prev_entity) = prev {
            self.update_rel(prev_entity, |rel| rel.next_sibling = next);
        }

        if let Some(next_entity) = next {
            self.update_rel(next_entity, |rel| rel.prev_sibling = prev);
        }

        let element = self.is_element(entity);
        let shadow_root = !element && self.is_shadow_root(entity);
        self.update_rel(parent, |rel| {
            if !shadow_root {
                rel.child_element_count -= u32::from(element);
            }
            rel.update_element_ends(Some((entity, prev, next)));
            if rel.first_child == Some(entity) {
                rel.first_child = next;
            }
            if rel.last_child == Some(entity) {
                rel.last_child = prev;
            }
        });
        self.change_child_count(
            parent,
            ChildCountChange::Detach {
                exposed: !shadow_root,
            },
        );
        self.clear_rel(entity);
        if let (Some(position), Some(mut following)) = (position.filter(|_| !shadow_root), next) {
            if Some(following) == self.get_shadow_root(parent) {
                let Some(after) = self.get_next_sibling(following) else {
                    return shadow_root;
                };
                following = after;
            }
            self.remember_position(parent, following, position, allocated);
        }
        shadow_root
    }

    pub(super) fn orphan_children_before_despawn(&mut self, entity: Entity) {
        self.forget_position(entity);
        self.invalidate_slot_routes(entity);
        self.invalidate_projection_source(entity);
        let first_child = self.read_rel(entity, |rel| rel.first_child);
        let mut child = first_child;
        while let Some(c) = child {
            let next = self.get_next_sibling(c);
            self.invalidate_slot_routes(c);
            self.invalidate_projection_source(c);
            self.clear_rel(c);
            child = next;
        }

        if first_child.is_some() {
            // A despawn callback can read both a new list and a saved snapshot.
            self.update_rel(entity, |rel| {
                rel.first_child = None;
                rel.last_child = None;
                rel.child_element_count = 0;
                rel.update_element_ends(None);
            });
            self.clear_ids(entity);
            self.change_child_count(entity, ChildCountChange::Clear);
            self.rev_version(entity);
        }
    }

    /// Registration follows attachment. Link edits already account for
    /// the hidden root, so registration alone never updates the count.
    pub(in crate::dom) fn set_shadow_link(&mut self, host: Entity, root: Option<Entity>) -> bool {
        // A nested registration can finish during the outer append.
        // Replacing its redirect does not physically move the inner root.
        if let Some(old) = self.get_shadow_root(host).filter(|&old| Some(old) != root) {
            self.forget_named_slots(old);
        }
        self.forget_position(host);
        match root {
            Some(shadow_root) => self
                .world
                .insert_one(host, ShadowHost { shadow_root })
                .is_ok(),
            None => self.world.remove_one::<ShadowHost>(host).is_ok(),
        }
    }
}
