//! Prove the ownership edges of a teardown phase before changing its topology.
use super::EcsDom;
use crate::components::{
    AssociatedInertTemplateDocument, InertTemplateDocument, ShadowHost, ShadowRoot, TemplateHost,
    TreeRelation,
};
use hecs::Entity;
use std::collections::HashSet;

pub(super) struct ReclaimNode {
    pub(super) entity: Entity,
    pub(super) parent_tree: Option<Entity>,
    pub(super) id_root: Entity,
}

impl EcsDom {
    /// Snapshot the exposed children for a compound writer. A damaged endpoint
    /// rejects the phase even when the exposed prefix happens to be empty.
    pub fn admit_child_list(&mut self, parent: Entity) -> Option<Vec<Entity>> {
        let mut children = Vec::new();
        if self
            .walk_structural_children(parent, parent, |child| {
                if !self.is_shadow_root(child) {
                    children.push(child);
                }
            })
            .is_err()
        {
            self.invalidate_world_projections();
            return None;
        }
        Some(children)
    }

    /// Latest version changed inside a dispatcher. Read-only callbacks preserve it.
    #[must_use]
    pub fn last_dispatch_edit(&self) -> u64 {
        self.last_dispatch_edit
    }

    /// Recheck a pending list after a dispatcher has modified tree inputs.
    pub fn admit_pending_children(&mut self, parent: Entity, expected: &[Entity]) -> bool {
        let Some(current) = self.admit_child_list(parent) else {
            return false;
        };
        if current == expected {
            return true;
        }
        self.invalidate_world_projections();
        false
    }

    /// Confirm the next observable removal still belongs to this ordered input.
    pub fn admit_removal_front(
        &mut self,
        parent: Entity,
        child: Entity,
        next: Option<Entity>,
    ) -> bool {
        // A reciprocal walk from the first boundary cannot enter a sibling
        // cycle. Check hidden shadow roots too, including after a callback.
        let mut previous = None;
        for expected in [Some(child), next] {
            loop {
                let current = previous.map_or_else(
                    || self.get_first_child(parent),
                    |node| self.get_next_sibling(node),
                );
                if !self.verified_gap(parent, previous, current) {
                    self.invalidate_world_projections();
                    return false;
                }
                previous = current;
                if current.is_none_or(|node| !self.is_shadow_root(node)) {
                    if current != expected {
                        self.invalidate_world_projections();
                        return false;
                    }
                    break;
                }
            }
        }
        true
    }

    /// Admit the recorded source of a compound DOM mutation.
    pub fn admit_move_source(&mut self, node: Entity) -> bool {
        if self.verified_unlink(node)
            && self
                .get_parent(node)
                .is_none_or(|p| self.verified_version_path(p))
        {
            return true;
        }
        self.invalidate_world_projections();
        false
    }

    pub(super) fn admit_hierarchy(&mut self, node: Entity, parent: Entity) -> bool {
        // DOM §4.2.3. Ordinary fragments expand instead of becoming a child.
        let Ok(entry) = self.world.entity(node) else {
            return false;
        };
        if !entry.has::<TreeRelation>() {
            return false;
        }
        if let Some(shadow) = entry.get::<&ShadowRoot>() {
            if shadow.host != parent {
                return false;
            }
        } else if entry.has::<crate::dom::id_index::IdIndex>() {
            // Exactly Document and DocumentFragment carry a root table.
            return false;
        }
        self.admit_cycle_check(node, parent)
    }

    pub(super) fn admit_ancestry(&mut self, node: Entity, parent: Entity) -> bool {
        if self.world.get::<&TreeRelation>(node).is_err() {
            return false;
        }
        self.admit_cycle_check(node, parent)
    }

    fn admit_cycle_check(&mut self, node: Entity, parent: Entity) -> bool {
        if let Some(cycle) = self.host_including_ancestry(node, parent) {
            return !cycle;
        }
        self.invalidate_world_projections();
        false
    }

    pub(super) fn admit_gap(&mut self, parent: Entity, reference: Option<Entity>) -> bool {
        let previous =
            reference.map_or_else(|| self.get_last_child(parent), |r| self.get_prev_sibling(r));
        if self.verified_gap(parent, previous, reference) {
            return true;
        }
        self.invalidate_world_projections();
        false
    }

    pub(super) fn verified_unlink(&self, node: Entity) -> bool {
        let (parent, prev, next) = self.read_rel(node, |rel| {
            (rel.parent(), rel.prev_sibling(), rel.next_sibling())
        });
        let Some(parent) = parent else {
            return prev.is_none() && next.is_none();
        };
        parent != node
            && (prev.is_none() || prev != next)
            && self.verified_gap(parent, prev, Some(node))
            && self.verified_gap(parent, Some(node), next)
            && (self.get_first_child(parent) == Some(node)) == prev.is_none()
            && (self.get_last_child(parent) == Some(node)) == next.is_none()
    }

    /// Check the path used by a surviving version walk once on entry.
    fn verified_version_path(&self, start: Entity) -> bool {
        self.verified_version_root(start).is_some()
    }

    fn verified_version_root(&self, start: Entity) -> Option<Entity> {
        let mut boundary = None;
        let mut seen = HashSet::new();
        let mut current = Some(start);
        while let Some(node) = current {
            #[cfg(test)]
            crate::dom::id_index::VERIFIED_VISITS.with(|n| n.set(n.get() + 1));
            if !seen.insert(node) || !self.verified_unlink(node) {
                return None;
            }
            let parent = self.get_parent(node);
            if let Ok(shadow) = self.world.get::<&crate::components::ShadowRoot>(node) {
                if !self.reciprocal_shadow_links(shadow.host, node)
                    || parent.is_some_and(|p| p != shadow.host)
                {
                    return None;
                }
                boundary.get_or_insert(node);
                current = Some(shadow.host);
            } else {
                if parent.is_none() {
                    boundary.get_or_insert(node);
                }
                current = parent;
            }
        }
        boundary
    }

    pub(super) fn verified_ownership(&self, node: Entity) -> bool {
        if let Ok(host) = self.world.get::<&ShadowHost>(node) {
            if !self.reciprocal_shadow_links(node, host.shadow_root())
                || self
                    .get_parent(host.shadow_root())
                    .is_some_and(|p| p != node)
                || !self.verified_unlink(host.shadow_root())
            {
                return false;
            }
        }
        if let Ok(shadow) = self.world.get::<&crate::components::ShadowRoot>(node) {
            let host = shadow.host;
            if !self.reciprocal_shadow_links(host, node)
                || self.get_parent(node).is_some_and(|p| p != host)
            {
                return false;
            }
        }
        if let Some(fragment) = self.template_contents_fragment(node) {
            if !self.is_document_fragment(fragment)
                || self.get_parent(fragment).is_some()
                || !self
                    .world
                    .get::<&TemplateHost>(fragment)
                    .is_ok_and(|host| host.0 == node)
            {
                return false;
            }
        }
        if let Ok(host) = self.world.get::<&TemplateHost>(node) {
            if self.template_contents_fragment(host.0) != Some(node) {
                return false;
            }
        }
        if let Some(inert) = self.linked_inert_template_document(node) {
            if !self.is_live_document(node)
                || !self.is_inert_template_document(inert)
                || !self
                    .world
                    .get::<&InertTemplateDocument>(inert)
                    .is_ok_and(|owner| owner.0 == node)
            {
                return false;
            }
        }
        if let Ok(owner) = self.world.get::<&InertTemplateDocument>(node) {
            if owner.0 == node
                || !self.is_live_document(owner.0)
                || !self
                    .world
                    .get::<&AssociatedInertTemplateDocument>(owner.0)
                    .is_ok_and(|link| link.0 == node)
            {
                return false;
            }
        }
        true
    }

    pub(super) fn verified_single_target(&self, node: Entity) -> bool {
        if !self.verified_version_path(node)
            || !self.verified_ownership(node)
            || self.world.get::<&TemplateHost>(node).is_ok()
        {
            return false;
        }
        let mut children_owned = true;
        if self.read_rel(node, |_| true)
            && self
                .walk_structural_children(node, node, |c| {
                    children_owned &= self.verified_ownership(c);
                })
                .is_err()
        {
            return false;
        }
        children_owned
            && self
                .linked_inert_template_document(node)
                .is_none_or(|inert| {
                    self.verified_version_path(inert)
                        && self.verified_ownership(inert)
                        && self.walk_structural_children(inert, inert, |_| {}).is_ok()
                })
    }

    pub(super) fn verified_subtree(&self, root: Entity) -> Option<Vec<ReclaimNode>> {
        let outer = self.verified_version_root(root)?;
        let mut nodes = Vec::new();
        let parent_tree = self
            .get_parent(root)
            .and_then(|p| self.slot_tree_root(p).ok().flatten());
        let mut stack = vec![(root, parent_tree, outer)];
        let mut seen = HashSet::new();
        while let Some((node, parent_tree, id_root)) = stack.pop() {
            if !seen.insert(node) || !self.verified_unlink(node) || !self.verified_ownership(node) {
                return None;
            }
            let tree = if self.is_shadow_root(node) {
                Some(node)
            } else {
                parent_tree
            };
            let child_root = if tree == Some(node) { node } else { id_root };
            self.walk_structural_children(node, node, |child| {
                stack.push((child, tree, child_root));
            })
            .ok()?;
            if let Some(sr) = self
                .get_shadow_root(node)
                .filter(|&r| self.get_parent(r).is_none())
            {
                stack.push((sr, None, sr));
            }
            for target in [
                self.template_contents_fragment(node),
                self.linked_inert_template_document(node),
            ]
            .into_iter()
            .flatten()
            {
                stack.push((target, None, target));
            }
            nodes.push(ReclaimNode {
                entity: node,
                parent_tree,
                id_root,
            });
        }
        Some(nodes)
    }
}
