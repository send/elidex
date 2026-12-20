//! Tree navigation accessors for [`EcsDom`]: parent / child / sibling getters,
//! element-filtered and shadow-exposed navigation, tag helpers, and the
//! children iterators.

use std::collections::HashSet;

use super::super::{ChildrenIter, ChildrenIterRev, EcsDom, MAX_ANCESTOR_DEPTH};
use crate::components::{NodeKind, ShadowRoot, TagType};
use hecs::Entity;

#[cfg(any(test, feature = "fixtures"))]
thread_local! {
    pub(in crate::dom) static STRUCTURAL_EDGE_STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    pub(crate) static SIBLING_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Evidence at the first edge that failed verification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StructuralStop {
    MissingRelation(Entity),
    InconsistentLink(Entity),
    Repeated(Entity),
    InvalidRedirect(Entity),
}

impl StructuralStop {
    pub(in crate::dom) fn entity(self) -> Entity {
        match self {
            Self::MissingRelation(node)
            | Self::InconsistentLink(node)
            | Self::Repeated(node)
            | Self::InvalidRedirect(node) => node,
        }
    }
}
// In a verified prefix a first repetition necessarily disagrees with the
// incoming predecessor: the first visit came from a different node (or None).
// Only a broken backlink needs a prefix lookup to distinguish the two stops.
pub(super) enum PrefixFailure {
    Stop(StructuralStop),
    Backlink { child: Entity, admitted: usize },
}

impl PrefixFailure {
    pub(super) fn classify(self, seen: impl FnOnce(Entity, usize) -> bool) -> StructuralStop {
        match self {
            Self::Stop(stop) => stop,
            Self::Backlink { child, admitted } if seen(child, admitted) => {
                StructuralStop::Repeated(child)
            }
            Self::Backlink { child, .. } => StructuralStop::InconsistentLink(child),
        }
    }
}

impl From<StructuralStop> for PrefixFailure {
    fn from(stop: StructuralStop) -> Self {
        Self::Stop(stop)
    }
}
impl EcsDom {
    /// Walk physical edges, including internal roots, in sibling order. An
    /// incoming edge is admitted before testing its outgoing edge. The caller
    /// decides whether to expose a verified physical child.
    pub(in crate::dom) fn walk_structural_children(
        &self,
        owner: Entity,
        parent: Entity,
        admit: impl FnMut(Entity),
    ) -> Result<(), StructuralStop> {
        self.verify_child_prefix(owner, parent, admit)
            .map_err(|error| {
                error.classify(|candidate, admitted| {
                    let first = self.get_first_child(parent);
                    std::iter::successors(first, |&n| self.get_next_sibling(n))
                        .take(admitted)
                        .any(|n| {
                            #[cfg(any(test, feature = "fixtures"))]
                            STRUCTURAL_EDGE_STEPS.with(|steps| steps.set(steps.get() + 1));
                            n == candidate
                        })
                })
            })
    }

    pub(super) fn verify_child_prefix(
        &self,
        owner: Entity,
        parent: Entity,
        mut admit: impl FnMut(Entity),
    ) -> Result<(), PrefixFailure> {
        use StructuralStop::{InconsistentLink, MissingRelation};
        let (mut next, last) = self
            .read_rel(parent, |r| Some((r.first_child, r.last_child)))
            .ok_or(MissingRelation(parent))?;
        let mut previous = None;
        let mut admitted = 0;
        #[cfg(debug_assertions)]
        let mut exposed = 0;
        while let Some(child) = next {
            #[cfg(any(test, feature = "fixtures"))]
            STRUCTURAL_EDGE_STEPS.with(|steps| steps.set(steps.get() + 1));
            if child == owner || child == parent || last.is_none() || previous == last {
                return Err(InconsistentLink(child).into());
            }
            let (actual_parent, predecessor, successor) = self
                .read_rel(child, |r| Some((r.parent, r.prev_sibling, r.next_sibling)))
                .ok_or(MissingRelation(child))?;
            if actual_parent != Some(parent) || predecessor != previous {
                return Err(PrefixFailure::Backlink { child, admitted });
            }
            #[cfg(debug_assertions)]
            {
                exposed += usize::from(!self.is_shadow_root(child));
            }
            admit(child);
            admitted += 1;
            previous = Some(child);
            next = successor;
        }
        if previous != last {
            return Err(InconsistentLink(last.unwrap_or(parent)).into());
        }
        #[cfg(debug_assertions)]
        debug_assert_eq!(self.exposed_child_count(parent), exposed);
        Ok(())
    }

    // ---- Tree navigation ----

    /// Number of direct children in DOM order, excluding internal shadow
    /// roots, as for [`Self::child_list_uncapped`]. A missing node has none.
    #[must_use]
    pub fn exposed_child_count(&self, parent: Entity) -> usize {
        self.read_rel(parent, |rel| rel.exposed_child_count)
    }

    /// First light child. Only the host’s own shadow root can be hidden.
    #[must_use]
    pub fn first_exposed_child(&self, parent: Entity) -> Option<Entity> {
        let first = self.get_first_child(parent)?;
        if self.is_shadow_root(first) {
            self.get_next_sibling(first)
        } else {
            Some(first)
        }
    }

    /// Last light child, skipping the same single internal link as [`Self::first_exposed_child`].
    #[must_use]
    pub fn last_exposed_child(&self, parent: Entity) -> Option<Entity> {
        let last = self.get_last_child(parent)?;
        if self.is_shadow_root(last) {
            self.get_prev_sibling(last)
        } else {
            Some(last)
        }
    }

    /// Returns the parent of `entity`, or `None` if it has no parent or does not exist.
    #[must_use]
    pub fn get_parent(&self, entity: Entity) -> Option<Entity> {
        self.read_rel(entity, |rel| rel.parent)
    }

    /// Returns the first child of `entity`, or `None` if it has no children or does not exist.
    #[must_use]
    pub fn get_first_child(&self, entity: Entity) -> Option<Entity> {
        self.read_rel(entity, |rel| rel.first_child)
    }

    /// Returns the last child of `entity`, or `None` if it has no children or does not exist.
    #[must_use]
    pub fn get_last_child(&self, entity: Entity) -> Option<Entity> {
        self.read_rel(entity, |rel| rel.last_child)
    }

    /// Returns the next sibling of `entity`, or `None` if it is the last sibling or does not exist.
    #[must_use]
    pub fn get_next_sibling(&self, entity: Entity) -> Option<Entity> {
        self.read_rel(entity, |rel| rel.next_sibling)
    }

    /// Returns the previous sibling of `entity`, or `None` if it is the first sibling or does not exist.
    #[must_use]
    pub fn get_prev_sibling(&self, entity: Entity) -> Option<Entity> {
        #[cfg(test)]
        SIBLING_VISITS.with(|n| n.set(n.get() + 1));
        self.read_rel(entity, |rel| rel.prev_sibling)
    }

    /// Returns the **exposed** (light-tree) index of `entity` in its
    /// parent's child list, or `None` if `entity` has no parent OR the
    /// predecessor chain is cyclic. Shadow roots are excluded from the index.
    #[must_use]
    pub fn index_in_parent(&self, entity: Entity) -> Option<usize> {
        self.get_parent(entity)?;
        let mut index = 0usize;
        let mut current = self.get_prev_sibling(entity);
        let mut remaining = self.world.len();
        while let Some(prev) = current {
            remaining = remaining.checked_sub(1)?;
            // Skip shadow-root siblings — they are not exposed as DOM
            // children, so light-tree consumers see the host's
            // remaining children with the lower index.
            if self.world.get::<&ShadowRoot>(prev).is_err() {
                index += 1;
            }
            current = self.get_prev_sibling(prev);
        }
        Some(index)
    }

    /// Returns `true` if `entity` carries a [`ShadowRoot`] component.
    /// Shadow roots are internal to the engine and not exposed as
    /// light-tree children; [`MutationEvent`](super::super::MutationEvent)
    /// fire sites suppress events whose subject is a shadow root.
    /// Public so tree-scoped algorithms (e.g. the HTML fragment parser's
    /// form-pointer ancestor walk) can stop at a shadow boundary rather than
    /// follow [`Self::get_parent`]'s shadow-inclusive `ShadowRoot → host` hop.
    pub fn is_shadow_root(&self, entity: Entity) -> bool {
        self.world.get::<&ShadowRoot>(entity).is_ok()
    }

    /// Return the first child of `parent` that is an element.  Text,
    /// comment, and shadow-root children are skipped.  Uses
    /// [`Self::is_element`] so the brand check matches the canonical
    /// NodeKind-first predicate shared with `child_element_count` and
    /// the ParentNode reader mixin.
    #[must_use]
    pub fn first_element_child(&self, parent: Entity) -> Option<Entity> {
        let mut child = self.get_first_child(parent);
        while let Some(c) = child {
            if self.is_element(c) {
                return Some(c);
            }
            child = self.get_next_sibling(c);
        }
        None
    }

    /// Return the last child of `parent` that is an element.
    #[must_use]
    pub fn last_element_child(&self, parent: Entity) -> Option<Entity> {
        let mut child = self.get_last_child(parent);
        while let Some(c) = child {
            if self.is_element(c) {
                return Some(c);
            }
            child = self.get_prev_sibling(c);
        }
        None
    }

    /// Return the next sibling of `entity` that is an element.
    #[must_use]
    pub fn next_element_sibling(&self, entity: Entity) -> Option<Entity> {
        let mut current = self.get_next_sibling(entity);
        while let Some(sib) = current {
            if self.is_element(sib) {
                return Some(sib);
            }
            current = self.get_next_sibling(sib);
        }
        None
    }

    /// Return the previous sibling of `entity` that is an element.
    #[must_use]
    pub fn prev_element_sibling(&self, entity: Entity) -> Option<Entity> {
        let mut current = self.get_prev_sibling(entity);
        while let Some(sib) = current {
            if self.is_element(sib) {
                return Some(sib);
            }
            current = self.get_prev_sibling(sib);
        }
        None
    }

    /// Return the next sibling of `entity` that is **exposed** as a
    /// DOM child — i.e. does not carry a [`ShadowRoot`] component.
    /// Mirrors the filtering `children_iter` applies, for walks that
    /// start from a specific sibling rather than the parent's first
    /// child.
    #[must_use]
    pub fn next_exposed_sibling(&self, entity: Entity) -> Option<Entity> {
        let mut current = self.get_next_sibling(entity);
        while let Some(sib) = current {
            if self.world.get::<&ShadowRoot>(sib).is_err() {
                return Some(sib);
            }
            current = self.get_next_sibling(sib);
        }
        None
    }

    /// Symmetric partner of [`Self::next_exposed_sibling`] — walks
    /// the prev-sibling chain, skipping shadow-root entities.
    #[must_use]
    pub fn prev_exposed_sibling(&self, entity: Entity) -> Option<Entity> {
        let mut current = self.get_prev_sibling(entity);
        while let Some(sib) = current {
            if self.world.get::<&ShadowRoot>(sib).is_err() {
                return Some(sib);
            }
            current = self.get_prev_sibling(sib);
        }
        None
    }

    /// Return the first direct child of `parent` whose tag name
    /// matches `tag` (ASCII case-insensitive).  Non-element children
    /// are skipped.
    #[must_use]
    pub fn first_child_with_tag(&self, parent: Entity, tag: &str) -> Option<Entity> {
        for child in self.children_iter(parent) {
            if let Ok(tag_comp) = self.world.get::<&TagType>(child) {
                if tag_comp.0.eq_ignore_ascii_case(tag) {
                    return Some(child);
                }
            }
        }
        None
    }

    /// Check if the entity's tag matches `tag`.
    ///
    /// Returns `false` for text nodes and entities without a `TagType` component.
    #[must_use]
    pub fn has_tag(&self, entity: Entity, tag: &str) -> bool {
        self.world.get::<&TagType>(entity).is_ok_and(|t| t.0 == tag)
    }

    /// Returns the tag name of an entity.
    ///
    /// Returns `None` for non-element entities (text / comment /
    /// document / window — anything without a `TagType` component)
    /// AND for any `World::get::<&TagType>` failure (entity
    /// destroyed, hecs borrow conflict).  Callers cannot
    /// distinguish these from a genuinely tagless entity.
    ///
    /// Allocates a fresh `String` for the present-value arm;
    /// prefer [`Self::with_tag_name`] for borrow-only consumers
    /// (equality comparisons, case-insensitive matching,
    /// intern-on-Some) — that path keeps the value as
    /// `Option<&str>` and skips the per-call `String` allocation.
    #[must_use]
    pub fn get_tag_name(&self, entity: Entity) -> Option<String> {
        self.with_tag_name(entity, |t| t.map(String::from))
    }

    /// Borrow the tag name of `entity` and project through `f`.
    ///
    /// `f` is called with `Some(tag)` for elements carrying a
    /// `TagType` component, and `None` for every other case —
    /// non-element nodes (text / comment / document / window) AND
    /// any `World::get::<&TagType>` failure (entity destroyed,
    /// borrow conflict).  Callers cannot distinguish these cases
    /// from `None`.  Zero-allocation sibling of
    /// [`Self::get_tag_name`].
    ///
    /// The closure parameter is `for<'b> FnOnce(Option<&'b str>) -> R`
    /// so the borrowed `&str` cannot escape `f`'s scope: `hecs::World`
    /// supports interior-mutable borrows via `&World`, so leaking the
    /// `&str` past the internal `Ref<'_, TagType>` guard could allow a
    /// later `&mut TagType` borrow to alias it.
    pub fn with_tag_name<R>(
        &self,
        entity: Entity,
        f: impl for<'b> FnOnce(Option<&'b str>) -> R,
    ) -> R {
        match self.world.get::<&TagType>(entity) {
            Ok(tag) => f(Some(&tag.0)),
            Err(_) => f(None),
        }
    }

    /// Collect all direct children of `parent` in order.
    ///
    /// Shadow root entities are excluded from the result -- use
    /// [`get_shadow_root()`](Self::get_shadow_root) to access them.
    ///
    /// Uses a depth counter (capped at `MAX_ANCESTOR_DEPTH`) to prevent
    /// infinite loops on corrupted sibling chains.
    #[must_use]
    pub fn children(&self, parent: Entity) -> Vec<Entity> {
        let mut result = Vec::new();
        let mut current = self.read_rel(parent, |rel| rel.first_child);
        let mut count = 0;
        while let Some(entity) = current {
            count += 1;
            if count > MAX_ANCESTOR_DEPTH {
                break;
            }
            // M1: ShadowRoot entities are internal -- not exposed as children.
            if self.world.get::<&ShadowRoot>(entity).is_err() {
                result.push(entity);
            }
            current = self.read_rel(entity, |rel| rel.next_sibling);
        }
        result
    }

    /// All light-tree children of `parent`, in order, with **no**
    /// `MAX_ANCESTOR_DEPTH` cap on the sibling count — unlike [`Self::children`]
    /// / [`Self::children_iter`], which truncate a very wide child list (their
    /// cap guards a corrupted/cyclic sibling chain). Use this only where
    /// dropping children is a correctness bug, not a safe approximation: e.g.
    /// complete-subtree teardown ([`Self::despawn_subtree`]) and the WHATWG HTML
    /// §13.4 *HTML fragment parsing algorithm* step 7 (return fragment), where a dropped child would be
    /// orphaned as a live, unreachable remnant. A `visited` set still bounds a
    /// malformed/cyclic sibling chain (the walk stops at the first repeat),
    /// preserving the caps' termination guarantee without their silent
    /// truncation. Internal `ShadowRoot` entities are skipped, as in `children`.
    pub fn child_list_uncapped(&self, parent: Entity) -> Vec<Entity> {
        let mut result = Vec::new();
        let mut seen = HashSet::new();
        let mut current = self.read_rel(parent, |rel| rel.first_child);
        while let Some(entity) = current {
            if !seen.insert(entity) {
                break;
            }
            if self.world.get::<&ShadowRoot>(entity).is_err() {
                result.push(entity);
            }
            current = self.read_rel(entity, |rel| rel.next_sibling);
        }
        result
    }

    /// Returns a zero-allocation iterator over direct children of `parent`.
    ///
    /// Yields entities in sibling order. Stops after `MAX_ANCESTOR_DEPTH`
    /// iterations to guard against corrupted sibling chains.
    #[must_use]
    pub fn children_iter(&self, parent: Entity) -> ChildrenIter<'_> {
        let next = self.read_rel(parent, |rel| rel.first_child);
        ChildrenIter {
            dom: self,
            next,
            remaining: MAX_ANCESTOR_DEPTH,
        }
    }

    /// Returns a zero-allocation **reverse** iterator over direct
    /// children of `parent` (last child first, via `prev_sibling`).
    ///
    /// Like [`Self::children_iter`], internal [`ShadowRoot`] entities
    /// are skipped and iteration caps at [`MAX_ANCESTOR_DEPTH`].
    #[must_use]
    pub fn children_iter_rev(&self, parent: Entity) -> ChildrenIterRev<'_> {
        let next = self.read_rel(parent, |rel| rel.last_child);
        ChildrenIterRev {
            dom: self,
            next,
            remaining: MAX_ANCESTOR_DEPTH,
        }
    }

    /// Find all element entities with the given tag name.
    ///
    /// Comparison is **case-sensitive**. Callers should pass lowercase tag names
    /// to match the parser's normalized output.
    ///
    /// **Complexity:** O(n) full scan over all entities with a `TagType`
    /// component. Consider caching results or adding a tag->entity index if
    /// this becomes a hot path (e.g., CSS selector matching).
    #[must_use]
    pub fn query_by_tag(&self, tag: &str) -> Vec<Entity> {
        self.world
            .query::<(Entity, &TagType)>()
            .iter()
            .filter(|(_, t)| t.0 == tag)
            .map(|(entity, _)| entity)
            .collect()
    }

    /// Returns all parentless entities that are valid **tree-walk roots** for
    /// layout / render / hit-testing, sorted by entity ID.
    ///
    /// Excludes detached [`NodeKind::DocumentFragment`] entities: a parentless
    /// fragment with children (a `<template>`'s content fragment per HTML
    /// §4.12.3, or a script-built `createDocumentFragment()` not yet inserted)
    /// is an **inert container**, never an independent layout/render root —
    /// without this guard the render/layout/hit-test root discoveries that call
    /// this method (`elidex-render` `find_roots`/`find_roots_mut`,
    /// `elidex-layout` `find_roots`, `hit_test`, all keyed on parentless +
    /// has-children) would treat it as one and paint its contents. (Style's own
    /// `find_roots` starts from `document_root()`, not this method, so it is
    /// unaffected either way.) A shadow root is never parentless
    /// (`attach_shadow` parents it to its host), so it too is unaffected.
    ///
    /// Also excludes the inert template document (HTML §4.12.3, the
    /// inert template document marker), for the
    /// same reason: a script can give it children
    /// (`tpl.content.ownerDocument.append(…)`), and HTML §4.12.3 creates it with
    /// a null browsing context "so that they aren't in a browsing context and
    /// thus remain inert". The exclusion is a list, so the next kind of
    /// Document without a browsing context is a root by default; the positive
    /// fact (the roots are the Documents that have a browsing context) belongs
    /// to `#11-browsing-context-state-ecs-components`.
    #[must_use]
    pub fn root_entities(&self) -> Vec<Entity> {
        let mut roots: Vec<Entity> = self
            .world
            .query::<Entity>()
            .iter()
            .filter(|&entity| {
                self.get_parent(entity).is_none()
                    && !matches!(self.node_kind(entity), Some(NodeKind::DocumentFragment))
                    && !self.is_inert_template_document(entity)
            })
            .collect();
        roots.sort_by_key(|e| e.to_bits());
        roots
    }
}
