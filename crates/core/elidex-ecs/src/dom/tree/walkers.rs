//! Subtree and ancestor walkers for [`EcsDom`]: shadow-inclusive descendant
//! traversal, connectedness, document-order descent, tree-order comparison,
//! inclusive-ancestor checks, and tree-root resolution.

use std::collections::HashSet;

use super::super::{CloneScope, EcsDom, MAX_ANCESTOR_DEPTH};
use crate::components::{Attributes, NodeKind, ShadowRoot};
use elidex_plugin::DomString;
use hecs::Entity;

/// Entry and exit of a node in a light-tree walk (DOM §1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightTreeStep {
    /// Before visiting children.
    Enter(Entity),
    /// After visiting children.
    Leave(Entity),
}

/// Whether [`EcsDom::for_each_uncapped_shadow_inclusive`] enters a
/// `<template>`'s content fragment.
///
/// WHATWG HTML §4.12.3 The template element: the *template contents* are a
/// `DocumentFragment` that is not a descendant of the template (held only by
/// the `TemplateContents` component, never a light child), so tree-order and
/// shadow-including-tree-order walks do not reach it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateContentsWalk {
    /// Also visit each template's content fragment and its subtree. Used by
    /// structural walks that must reach every entity a subtree owns:
    /// teardown ([`EcsDom::despawn_subtree`], else the contents orphan) and
    /// re-home ([`EcsDom::adopt`]'s walk, DOM §4.5 *adopt* step 3.4: the
    /// template's adopting steps move the contents with the template).
    ///
    /// Order: WHATWG DOM §4.8 Interface ShadowRoot (*shadow-including tree
    /// order*, `#concept-shadow-including-tree-order`) for the tree; DOM §4.5
    /// *adopt* step 3.4 and HTML §4.12.3 template *adopting steps* 2 for where
    /// the contents sit (right after the template).
    Include,
    /// Visit the shadow-including tree only, as the spec's tree order does.
    Exclude,
}

impl EcsDom {
    /// Pre-order shadow-including descendant walk (WHATWG DOM §4.8
    /// Interface ShadowRoot, "shadow-including descendant"). Visits `root`, then every
    /// light-tree child via [`Self::children_iter`] (skips internal
    /// `ShadowRoot` entities), then — for elements that host a
    /// shadow root — recurses into the shadow root's own light-tree
    /// subtree via [`Self::get_shadow_root`].
    ///
    /// Iterative DFS with an explicit `Vec<(Entity, depth)>` work-list
    /// — matches the explicit-stack pattern used by `nodes_equal` /
    /// `clone_children_recursive` / `despawn_subtree` so a malicious
    /// deep DOM cannot blow Rust's call stack from inside synchronous
    /// mutation chokepoints (`set_attribute` / `append_child`) via the
    /// `CustomElementReactionConsumer::handle_insert` dispatch path.
    /// The per-frame depth value still caps at [`MAX_ANCESTOR_DEPTH`]
    /// to bound the work-list (corrupt parent chains can't generate
    /// infinite children chains downstream, but the cap defends the
    /// heap budget against pathological inputs).
    ///
    /// Used by Custom Elements `customElements.upgrade(root)` (HTML
    /// §4.13.4 `upgrade(root)` step 1), by `CustomElementReactionConsumer` for the
    /// `Connected` / `Disconnected` per-subtree fan-out, and by
    /// `descendants_shadow_inclusive` in `elidex_dom_api` (which is
    /// now a thin re-export).
    pub fn for_each_shadow_inclusive_descendant<F>(&self, root: Entity, visit: &mut F)
    where
        F: FnMut(Entity),
    {
        let mut stack: Vec<(Entity, usize)> = vec![(root, 0)];
        while let Some((node, depth)) = stack.pop() {
            if depth > MAX_ANCESTOR_DEPTH {
                continue;
            }
            visit(node);
            // Push in REVERSE source order so `pop()` returns siblings
            // in source order; push shadow children FIRST (they sit
            // deeper in the stack and therefore visit AFTER the light
            // children) to preserve the original recursive visit
            // order: light-tree DFS then shadow-tree DFS.
            if let Some(sr) = self.get_shadow_root(node) {
                let shadow_children: Vec<Entity> = self.children_iter(sr).collect();
                for child in shadow_children.into_iter().rev() {
                    stack.push((child, depth + 1));
                }
            }
            let children: Vec<Entity> = self.children_iter(node).collect();
            for child in children.into_iter().rev() {
                stack.push((child, depth + 1));
            }
        }
    }

    /// Visit `root` and every shadow-including descendant exactly once, in
    /// shadow-including tree order, with no `MAX_ANCESTOR_DEPTH` cap in either
    /// dimension.
    ///
    /// WHATWG DOM §4.8 Interface ShadowRoot: *shadow-including tree order* is
    /// "shadow-including preorder, depth-first traversal", so a host's shadow
    /// tree is visited right after the host and before its light children
    /// (the shadow-root entity itself is visited too). With
    /// [`TemplateContentsWalk::Include`], each template's content fragment is
    /// visited right after the template (DOM §4.5 *adopt* step 3.4 runs the
    /// template's adopting steps, whose step 2 adopts the contents, HTML
    /// §4.12.3, inside the per-descendant loop), before the template's
    /// shadow tree and light children; the contents are outside tree order.
    ///
    /// The complete-subtree walk shared by [`Self::despawn_subtree`]
    /// (teardown), [`Self::adopt`]'s walk (re-home), the custom-element
    /// consumer's `Adopt` arm (`elidex-custom-elements`, which observes the
    /// contents' position), the event-handler bind pass
    /// (`elidex-script-session`) and `elidex-form`'s clone form-state sweep
    /// (`apply_clone_form_state`, `crates/dom/elidex-form/src/clone.rs`;
    /// order-insensitive — it only collects marked entities). Breadth uses the uncapped
    /// [`Self::children`], depth an explicit work-list; a `visited`
    /// set replaces the caps as the corruption/cycle termination guard (each
    /// entity is enumerated once, however malformed the links).
    pub fn for_each_uncapped_shadow_inclusive<F: FnMut(Entity)>(
        &self,
        root: Entity,
        template_contents: TemplateContentsWalk,
        visit: &mut F,
    ) {
        let mut visited = HashSet::new();
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            if !visited.insert(node) {
                continue;
            }
            visit(node);
            // Light children in reverse, so `pop()` returns them in order.
            for child in self.children(node).into_iter().rev() {
                stack.push(child);
            }
            // The shadow-root entity is attached out-of-band (not a light
            // child). Pushed after the light children, so popped before
            // them: the shadow tree comes right after the host.
            if let Some(sr) = self.get_shadow_root(node) {
                stack.push(sr);
            }
            // Pushed last, so popped next: the content fragment (and its
            // subtree) is visited right after the template (DOM §4.5
            // *adopt* step 3.4; HTML §4.12.3 adopting steps 2).
            if template_contents == TemplateContentsWalk::Include {
                if let Some(fragment) = self.template_contents_fragment(node) {
                    stack.push(fragment);
                }
            }
        }
    }

    /// Visit the nodes a "clone a node" call created, in creation order
    /// (WHATWG DOM §4.4 "clone a node": step 2 the node, step 5 its light
    /// children each in full, step 6.7 its shadow root's children).
    ///
    /// - [`CloneScope::Subtree`]: `root`, its light-child subtrees, then its
    ///   shadow-child subtrees, recursively (the shadow-root entity itself is
    ///   not visited).
    /// - [`CloneScope::SelfOnly`]: `root`; then, if it hosts a shadow root `sr`,
    ///   `sr` and then `sr`'s shadow-inclusive descendants in the order above.
    ///   The root's light children are never visited.
    /// - Template contents are not entered under either scope (a `<template>`
    ///   clone's content fragment is outside tree order, `TemplateContentsWalk`
    ///   above): an interim carried by this walk's shape, folded into slot
    ///   `#11-document-null-registry-adopt-reset` (RC-2a plan §3).
    ///
    /// This is creation order, not DOM §4.8 "shadow-including tree order" (which
    /// visits a host's shadow tree before its light children).
    ///
    /// Iterative with an explicit work-list (no Rust recursion); breadth uses the
    /// [`Self::children`]. Termination: a `visited` set
    /// enumerates each entity once, however malformed the links. There is no
    /// `MAX_ANCESTOR_DEPTH` cap because the cloner (`clone_children_recursive`
    /// in `tree_clone.rs`) copies with no depth cap, so a capped walk would leave
    /// clone elements deeper than the cap without the custom-element and form
    /// processing the spec gives them; the work-list is bounded by the clone's
    /// own size.
    // #11-capped-walker-deep-element-processing: the depth-limited `for_each_shadow_inclusive_descendant` and this uncapped walk coexist only until that slot's PR replaces both with one bounding rule.
    pub fn for_each_clone_created<F>(&self, root: Entity, scope: CloneScope, visit: &mut F)
    where
        F: FnMut(Entity),
    {
        let mut visited: HashSet<Entity> = HashSet::new();
        let mut stack: Vec<Entity> = Vec::new();
        visited.insert(root);
        visit(root);
        match scope {
            CloneScope::Subtree => self.push_clone_children(root, &mut stack),
            CloneScope::SelfOnly => {
                if let Some(sr) = self.get_shadow_root(root) {
                    if visited.insert(sr) {
                        visit(sr);
                        // `sr`'s children, as if `sr` were a plain root.
                        self.push_shadow_children(root, &mut stack);
                    }
                }
            }
        }
        while let Some(node) = stack.pop() {
            if !visited.insert(node) {
                continue;
            }
            visit(node);
            self.push_clone_children(node, &mut stack);
        }
    }

    /// Push `node`'s clone-creation successors so `pop()` yields its light
    /// children (in order) before its shadow root's children (in order).
    fn push_clone_children(&self, node: Entity, stack: &mut Vec<Entity>) {
        self.push_shadow_children(node, stack);
        self.push_light_children(node, stack);
    }

    /// Push the children of `node`'s shadow root (if any) so `pop()` yields
    /// them in order.
    fn push_shadow_children(&self, node: Entity, stack: &mut Vec<Entity>) {
        if let Some(sr) = self.get_shadow_root(node) {
            stack.extend(self.children(sr).into_iter().rev());
        }
    }

    /// Push `node`'s light children so `pop()` yields them in order.
    fn push_light_children(&self, node: Entity, stack: &mut Vec<Entity>) {
        stack.extend(self.children(node).into_iter().rev());
    }

    /// Returns `true` if `entity`'s shadow-including root is a
    /// `Document` (WHATWG DOM §4.2.2 Shadow tree, "connected"). A `Document` entity
    /// itself counts as connected — its shadow-including root IS a
    /// Document (self).
    ///
    /// A detached subtree has a non-Document root.
    #[must_use]
    pub fn is_connected(&self, entity: Entity) -> bool {
        let root = self.find_tree_root_composed(entity);
        self.world
            .get::<&NodeKind>(root)
            .is_ok_and(|kind| matches!(*kind, NodeKind::Document))
    }

    /// Compare two entities by tree order (pre-order depth-first traversal).
    ///
    /// Walks ancestor chains to find the lowest common ancestor, then compares
    /// sibling order. Handles the case where one node is an ancestor of the other.
    /// Falls back to entity bits comparison if the nodes are in different trees.
    #[must_use]
    pub fn tree_order_cmp(&self, a: Entity, b: Entity) -> std::cmp::Ordering {
        if a == b {
            return std::cmp::Ordering::Equal;
        }
        // Build ancestor chains (child -> root order).
        let chain_a = self.ancestor_chain(a);
        let chain_b = self.ancestor_chain(b);
        // Find the lowest common ancestor by walking from the root end.
        // chain[last] is the root.
        let mut ia = chain_a.len();
        let mut ib = chain_b.len();
        // If roots differ, nodes are in different trees -- fall back to entity bits.
        if chain_a.last() != chain_b.last() {
            return a.to_bits().cmp(&b.to_bits());
        }
        // Walk from root toward leaves, finding where paths diverge.
        loop {
            if ia == 0 {
                // `a` is an ancestor of `b` -> `a` comes first.
                return std::cmp::Ordering::Less;
            }
            if ib == 0 {
                // `b` is an ancestor of `a` -> `b` comes first.
                return std::cmp::Ordering::Greater;
            }
            ia -= 1;
            ib -= 1;
            if chain_a[ia] != chain_b[ib] {
                // These are siblings under the same parent -- compare sibling order.
                return self.sibling_order(chain_a[ia], chain_b[ib]);
            }
        }
    }

    /// Build the ancestor chain from entity to root (entity first, root last).
    fn ancestor_chain(&self, entity: Entity) -> Vec<Entity> {
        let mut chain = vec![entity];
        let mut current = entity;
        let mut depth = 0;
        while let Some(parent) = self.get_parent(current) {
            chain.push(parent);
            current = parent;
            depth += 1;
            if depth > MAX_ANCESTOR_DEPTH {
                break;
            }
        }
        chain
    }

    /// Returns `Less` if `a` appears before `b`, `Greater` otherwise.
    fn sibling_order(&self, a: Entity, b: Entity) -> std::cmp::Ordering {
        // Bound corrupt cycles without cutting off a valid sibling chain.
        let mut current = a;
        for _ in 0..self.world.len() {
            let Some(next) = self.get_next_sibling(current) else {
                break;
            };
            if next == b {
                return std::cmp::Ordering::Less;
            }
            current = next;
        }
        // `b` was not found after `a`, so `b` must come before `a`.
        std::cmp::Ordering::Greater
    }

    /// Check if `ancestor` is an ancestor of `descendant` (or is `descendant` itself).
    ///
    /// Uses a depth counter to prevent infinite loops on corrupted trees.
    #[must_use]
    pub fn is_ancestor_or_self(&self, ancestor: Entity, descendant: Entity) -> bool {
        self.is_ancestor(ancestor, descendant)
    }

    /// Inclusive light-tree ancestor check: like
    /// [`Self::is_ancestor_or_self`] but stops at the shadow
    /// boundary.  A [`ShadowRoot`] component terminates the walk —
    /// hosts therefore do **not** light-tree-contain their shadow
    /// descendants, matching DOM §1.1 Trees "descendant" semantics.
    /// Queries where the ancestor **is** the shadow root itself
    /// still succeed — `entity == ancestor` is checked before the
    /// boundary test on each iteration.
    ///
    /// Used by `Node.prototype.contains` (DOM §4.4 Interface Node `contains(other)`) so
    /// `host.contains(nodeInShadowTree)` returns `false` in step
    /// with `childNodes`, `firstChild`, and the rest of the
    /// light-tree navigation surface.
    #[must_use]
    pub fn is_light_tree_ancestor_or_self(&self, ancestor: Entity, descendant: Entity) -> bool {
        let mut current = Some(descendant);
        let mut depth = 0;
        while let Some(entity) = current {
            if entity == ancestor {
                return true;
            }
            // Shadow root is not a light-tree child of its host, so
            // the walk stops here even if `ancestor` lies above.
            if self.world.get::<&ShadowRoot>(entity).is_ok() {
                return false;
            }
            depth += 1;
            if depth > MAX_ANCESTOR_DEPTH {
                break;
            }
            current = self.get_parent(entity);
        }
        false
    }

    /// Like `is_ancestor_or_self`, but when the walk reaches a `ShadowRoot`,
    /// it jumps to the host element and continues upward (host-including
    /// inclusive ancestor per WHATWG DOM 4.2.1).
    #[must_use]
    pub fn is_host_including_ancestor_or_self(&self, ancestor: Entity, descendant: Entity) -> bool {
        self.host_including_ancestry(ancestor, descendant)
            .unwrap_or(false)
    }

    pub(super) fn host_including_ancestry(
        &self,
        ancestor: Entity,
        descendant: Entity,
    ) -> Option<bool> {
        if ancestor == descendant {
            return Some(true);
        }
        // An ordinary detached leaf cannot contain a destination through a
        // physical or owned edge. Fresh parser insertions use this path.
        if self.get_parent(ancestor).is_none()
            && self.get_first_child(ancestor).is_none()
            && self.get_last_child(ancestor).is_none()
            && self
                .world
                .get::<&crate::components::ShadowHost>(ancestor)
                .is_err()
            && self.template_contents_fragment(ancestor).is_none()
        {
            return Some(false);
        }
        let mut current = Some(descendant);
        let mut depth = 0;
        let mut deep_path = HashSet::new();
        while let Some(node) = current {
            if node == ancestor {
                return Some(true);
            }
            if depth >= MAX_ANCESTOR_DEPTH && !deep_path.insert(node) {
                return None;
            }
            if !self.verified_unlink(node) {
                return None;
            }
            current = self.get_parent(node);
            if let Ok(root) = self.world.get::<&ShadowRoot>(node) {
                if !self.reciprocal_shadow_links(root.host, node)
                    || current.is_some_and(|p| p != root.host)
                {
                    return None;
                }
                current = Some(root.host);
            } else if let Ok(host) = self.world.get::<&crate::components::TemplateHost>(node) {
                if current.is_some() || self.template_contents_fragment(host.0) != Some(node) {
                    return None;
                }
                current = Some(host.0);
            }
            depth += 1;
        }
        Some(false)
    }

    /// Find the tree root of an entity.
    ///
    /// For nodes inside a shadow tree, the root is the `ShadowRoot` entity
    /// (not the document root). For normal DOM nodes, it's the topmost ancestor.
    /// If `entity` itself is a `ShadowRoot`, returns `entity`.
    #[must_use]
    pub fn find_tree_root(&self, entity: Entity) -> Entity {
        // A valid parent chain has fewer edges than the world has
        // entities. Bound corrupt cycles without truncating deep trees.
        let mut current = entity;
        for _ in 0..self.world.len() {
            if self.world.get::<&ShadowRoot>(current).is_ok() {
                break;
            }
            let Some(parent) = self.get_parent(current) else {
                break;
            };
            current = parent;
        }
        current
    }

    /// Like `find_tree_root`, but when reaching a `ShadowRoot`, jumps to
    /// the host and continues upward (composed tree root).
    /// This is DOM §4.8 *shadow-including root* (`#concept-shadow-including-root`).
    #[must_use]
    pub fn find_tree_root_composed(&self, entity: Entity) -> Entity {
        let mut current = entity;
        // As in find_tree_root, the world bounds a corrupt cycle without
        // cutting off a valid parent chain, including its shadow hosts.
        for _ in 0..self.world.len() {
            if let Some(parent) = self.get_parent(current) {
                #[cfg(feature = "fixtures")]
                super::super::ANCESTOR_STEPS.with(|count| count.set(count.get() + 1));
                current = parent;
            } else if let Ok(sr) = self.world.get::<&ShadowRoot>(current) {
                current = sr.host;
            } else {
                break;
            }
        }
        current
    }

    /// Visit the inclusive subtree in tree order (DOM §1.1, §4.2.2).
    /// Only the starting root may itself be a shadow root. The cursor follows
    /// parent links on exit and reads no further edges after a caller stops.
    pub fn light_tree_steps(&self, root: Entity) -> impl Iterator<Item = LightTreeStep> + '_ {
        use LightTreeStep::{Enter, Leave};
        let mut previous = None;
        // Each node accounts for two steps at most, including hidden roots.
        // Charge skipped siblings too, so a corrupt hidden cycle also stops.
        let mut remaining = 2 * u64::from(self.world.len());
        std::iter::from_fn(move || {
            remaining = remaining.checked_sub(1)?;
            let (mut next, parent) = match previous {
                None => {
                    if !self.contains(root) {
                        return None;
                    }
                    previous = Some(Enter(root));
                    return previous;
                }
                Some(Enter(node)) => (self.get_first_child(node), Some(node)),
                Some(Leave(node)) if node == root => return None,
                Some(Leave(node)) => self.read_rel(node, |r| (r.next_sibling(), r.parent())),
            };
            while let Some(child) = next {
                // A fixture can redirect the ascent outside this subtree.
                #[cfg(any(test, feature = "fixtures"))]
                if matches!(self.sibling_index, super::SiblingIndex::WalkOnly)
                    && self.get_parent(child) != parent
                {
                    return None;
                }
                if !self.is_shadow_root(child) {
                    previous = Some(Enter(child));
                    return previous;
                }
                remaining = remaining.checked_sub(1)?;
                next = self.get_next_sibling(child);
            }
            previous = parent.map(Leave);
            previous
        })
        .fuse()
    }

    /// Visit descendants in pre-order, excluding the root. Stop on `false`.
    pub fn traverse_descendants(&self, root: Entity, mut visitor: impl FnMut(Entity) -> bool) {
        for step in self.light_tree_steps(root).skip(1) {
            if let LightTreeStep::Enter(node) = step {
                if !visitor(node) {
                    break;
                }
            }
        }
    }

    /// Find the first descendant of `root` whose `id` attribute equals
    /// `id`.  Searches in document order (pre-order DFS) and returns on
    /// first match — WHATWG DOM §4.2.4.
    #[must_use]
    pub fn find_by_id(&self, root: Entity, id: impl Into<DomString>) -> Option<Entity> {
        let id = id.into();
        if !id.is_empty() {
            use crate::dom::id_index::{Candidates, IdIndex};
            if let Ok(table) = self.world.get::<&IdIndex>(root) {
                match table.for_lookup(self, root).candidates(&id)? {
                    Candidates::One(node) => return Some(*node),
                    Candidates::Many(_) => {}
                }
            }
        }
        let mut result = None;
        self.traverse_descendants(root, |entity| {
            #[cfg(test)]
            crate::dom::id_index::LOOKUP_VISITS.with(|n| n.set(n.get() + 1));
            if let Ok(attrs) = self.world().get::<&Attributes>(entity) {
                if attrs.get("id") == Some(&id) {
                    result = Some(entity);
                    return false;
                }
            }
            true
        });
        result
    }
}
