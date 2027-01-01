//! Tree navigation accessors for [`EcsDom`]: parent / child / sibling getters,
//! element-filtered and shadow-exposed navigation, tag helpers, and the
//! children iterators.

use super::position::Position;
use crate::dom::tree::SiblingIndex;
use std::collections::HashSet;

use super::super::{ChildrenIter, ChildrenIterRev, EcsDom};
use crate::components::{ShadowRoot, TagType, TreeRelation};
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
        admit: impl FnMut(Entity),
    ) -> Result<(), PrefixFailure> {
        self.check_list::<false>(owner, parent, admit)
    }

    fn check_list<const RECOVERY: bool>(
        &self,
        owner: Entity,
        parent: Entity,
        mut admit: impl FnMut(Entity),
    ) -> Result<(), PrefixFailure> {
        use StructuralStop::{InconsistentLink, MissingRelation};
        let (mut next, last) = self
            .read_rel(parent, |r| Some((r.first_child(), r.last_child())))
            .ok_or(MissingRelation(parent))?;
        let mut previous = None;
        #[cfg(debug_assertions)]
        let mut bookmark = self.bookmark(parent);
        let mut admitted = 0;
        let (mut exposed, mut elements) = (0, 0);
        while let Some(child) = next {
            #[cfg(any(test, feature = "fixtures"))]
            STRUCTURAL_EDGE_STEPS.with(|steps| steps.set(steps.get() + 1));
            if child == owner || child == parent || last.is_none() || previous == last {
                return Err(InconsistentLink(child).into());
            }
            let (actual_parent, predecessor, successor) = self
                .read_rel(child, |r| {
                    Some((r.parent(), r.prev_sibling(), r.next_sibling()))
                })
                .ok_or(MissingRelation(child))?;
            if actual_parent != Some(parent) || predecessor != previous {
                return Err(PrefixFailure::Backlink { child, admitted });
            }
            if RECOVERY || cfg!(debug_assertions) {
                #[cfg(debug_assertions)]
                if let Some((node, index)) = bookmark {
                    if node == child {
                        debug_assert_eq!(exposed, index);
                        bookmark = None;
                    }
                }
                exposed += usize::from(!self.is_shadow_root(child));
                elements += usize::from(self.is_element(child));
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
        debug_assert!(bookmark.is_none());
        if RECOVERY {
            if self.exposed_child_count(parent) != exposed
                || self.child_element_count(parent) != elements
            {
                return Err(InconsistentLink(parent).into());
            }
        } else if self.sibling_index == SiblingIndex::Endpoints {
            debug_assert_eq!(self.exposed_child_count(parent), exposed);
            debug_assert_eq!(self.child_element_count(parent), elements);
        }
        Ok(())
    }

    // Projection recovery may succeed without inspecting a single light
    // child. Only a complete check in both directions restores trust.
    pub(in crate::dom) fn sibling_lists_valid(&self) -> bool {
        let mut reached = HashSet::new();
        for (parent, _) in &mut self.world.query::<(Entity, &TreeRelation)>() {
            let mut unique = true;
            if self
                .check_list::<true>(parent, parent, |child| {
                    unique &= reached.insert(child);
                })
                .is_err()
                || !unique
            {
                return false;
            }
        }
        for (node, rel) in &mut self.world.query::<(Entity, &TreeRelation)>() {
            if rel.parent().is_some() != reached.contains(&node)
                || (rel.parent().is_none()
                    && (rel.prev_sibling().is_some() || rel.next_sibling().is_some()))
            {
                return false;
            }
        }
        for (host, link) in &mut self
            .world
            .query::<(Entity, &crate::components::ShadowHost)>()
        {
            if !self.reciprocal_shadow_links(host, link.shadow_root())
                || self.get_parent(link.shadow_root()) != Some(host)
                || !reached.contains(&link.shadow_root())
            {
                return false;
            }
        }
        self.world
            .query::<(Entity, &ShadowRoot)>()
            .iter()
            .all(|(root, link)| self.reciprocal_shadow_links(link.host, root))
    }

    // ---- Tree navigation ----

    /// Number of direct children in DOM order, excluding internal shadow
    /// roots, as for [`Self::children`]. A missing node has none.
    #[must_use]
    pub fn exposed_child_count(&self, parent: Entity) -> usize {
        self.read_rel(parent, crate::components::TreeRelation::exposed_count)
    }

    /// DOM §4.2.6, #dom-parentnode-childelementcount. A missing parent has no children.
    #[must_use]
    pub fn child_element_count(&self, parent: Entity) -> usize {
        self.read_rel(parent, |rel| rel.child_element_count as usize)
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
        self.read_rel(entity, TreeRelation::parent)
    }

    /// Returns the first child of `entity`, or `None` if it has no children or does not exist.
    #[must_use]
    pub fn get_first_child(&self, entity: Entity) -> Option<Entity> {
        self.read_rel(entity, TreeRelation::first_child)
    }

    /// Returns the last child of `entity`, or `None` if it has no children or does not exist.
    #[must_use]
    pub fn get_last_child(&self, entity: Entity) -> Option<Entity> {
        self.read_rel(entity, TreeRelation::last_child)
    }

    /// Returns the next sibling of `entity`, or `None` if it is the last sibling or does not exist.
    #[must_use]
    pub fn get_next_sibling(&self, entity: Entity) -> Option<Entity> {
        self.read_rel(entity, TreeRelation::next_sibling)
    }

    /// Returns the previous sibling of `entity`, or `None` if it is the first sibling or does not exist.
    #[must_use]
    pub fn get_prev_sibling(&self, entity: Entity) -> Option<Entity> {
        #[cfg(test)]
        SIBLING_VISITS.with(|n| n.set(n.get() + 1));
        self.read_rel(entity, TreeRelation::prev_sibling)
    }

    /// Returns the **exposed** (light-tree) index of `entity` in its
    /// parent's child list, or `None` if `entity` has no parent OR the
    /// predecessor chain is cyclic. Only the root named by the parent's
    /// `ShadowHost` is hidden. Without reentry, the root stays last
    /// between its physical attachment and registration on the host.
    #[must_use]
    pub fn index_in_parent(&self, entity: Entity) -> Option<usize> {
        self.position::<false>(entity).map(|p| p.index)
    }

    pub(super) fn measured_position(&self, entity: Entity) -> Option<Position> {
        self.position::<true>(entity)
    }

    fn position<const EDIT: bool>(&self, entity: Entity) -> Option<Position> {
        // Count actual relation reads, including validation, instead of
        // charging get_prev_sibling again for the same reads.
        #[cfg(test)]
        let before = (super::RELATION_READS.get(), SIBLING_VISITS.get());
        let index = self.exposed_index::<EDIT>(entity);
        #[cfg(test)]
        SIBLING_VISITS.set(before.1 + (super::RELATION_READS.get() - before.0));
        index
    }

    fn exposed_index<const EDIT: bool>(&self, entity: Entity) -> Option<Position> {
        let (parent, prev, next) =
            self.read_rel(entity, |r| (r.parent(), r.prev_sibling(), r.next_sibling()));
        let parent = parent?;
        let Some(prev) = prev else {
            return Some(Position::known(0));
        };
        let shadow_root = self.get_shadow_root(parent);
        let mut remaining = self.world.len();
        let mut current = Some(prev);
        if current == shadow_root {
            remaining = remaining.checked_sub(1)?;
            current = self.get_prev_sibling(prev);
            if current.is_none() {
                return Some(Position::known(0));
            }
        }
        // DOM §1.1: only a light tail can use the exposed count here.
        if self.positions_trusted()
            && (next.is_none() || next == shadow_root)
            && !self.is_shadow_root(entity)
        {
            let count = self.exposed_child_count(parent);
            // Two ends + four gap reads cost six after the count; walk up to six predecessors.
            if count > 7 && self.verified_tail(parent, entity, prev, next) {
                return Some(Position::known(count - 1));
            }
        }
        let bookmark = if EDIT && next.is_some() && next != shadow_root {
            self.bookmark(parent)
        } else {
            None
        };
        if let Some((node, index)) = bookmark {
            if node == entity {
                return Some(Position::known(index));
            }
        }
        let mut index = 0usize;
        let mut walked = 0;
        while let Some(prev) = current {
            walked += 1;
            remaining = remaining.checked_sub(1)?;
            if Some(prev) != shadow_root {
                index += 1;
                if let Some((node, base)) = bookmark {
                    if node == prev {
                        return Some(Position {
                            index: base + index,
                            walked,
                        });
                    }
                }
            }
            current = self.get_prev_sibling(prev);
        }
        Some(Position { index, walked })
    }

    fn verified_tail(
        &self,
        parent: Entity,
        entity: Entity,
        prev: Entity,
        next: Option<Entity>,
    ) -> bool {
        self.first_exposed_child(parent) != Some(entity)
            && self.last_exposed_child(parent) == Some(entity)
            && self.verified_gap(parent, Some(prev), Some(entity))
            && self.verified_gap(parent, Some(entity), next)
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
        self.element_endpoint::<false>(parent)
    }

    /// Return the last child of `parent` that is an element.
    #[must_use]
    pub fn last_element_child(&self, parent: Entity) -> Option<Entity> {
        self.element_endpoint::<true>(parent)
    }

    fn element_endpoint<const LAST: bool>(&self, parent: Entity) -> Option<Entity> {
        let (mut child, min_skip) = self.read_rel(parent, TreeRelation::element_scan_start::<LAST>);
        let mut skipped = 0;
        while let Some(c) = child {
            if self.is_element(c) {
                if skipped >= min_skip {
                    self.read_rel(parent, |rel| rel.remember_element_end::<LAST>(c));
                }
                return Some(c);
            }
            skipped += 1;
            child = if LAST {
                self.get_prev_sibling(c)
            } else {
                self.get_next_sibling(c)
            };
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

    /// Collect every direct tree child in order (WHATWG DOM §1.1 Trees).
    /// Skip internal shadow roots. On a corrupt sibling cycle, return each
    /// child once, stopping the list before the first repeat. The allocation-free
    /// forward and reverse iterators instead bound physical steps by `world.len()`.
    #[must_use]
    pub fn children(&self, parent: Entity) -> Vec<Entity> {
        let mut result = Vec::new();
        let mut current = self.read_rel(parent, TreeRelation::first_child);
        // Termination: `mark` moves to the current child at each power of two
        // steps, so once a gap is longer than a malformed sibling cycle the walk
        // comes back to `mark`. A well-formed list needs no set.
        let (mut mark, mut steps) = (None, 0_usize);
        while let Some(entity) = current {
            if mark == Some(entity) {
                let mut seen = HashSet::new();
                let distinct = result.iter().take_while(|&&e| seen.insert(e)).count();
                result.truncate(distinct);
                break;
            }
            steps += 1;
            if steps.is_power_of_two() {
                mark = Some(entity);
            }
            if self.world.get::<&ShadowRoot>(entity).is_err() {
                result.push(entity);
            }
            current = self.read_rel(entity, TreeRelation::next_sibling);
        }
        result
    }

    /// Iterate over all direct tree children in order (WHATWG DOM §1.1 Trees),
    /// skipping internal shadow roots without allocating. For corrupt chains
    /// elidex limits the walk to `world.len()` physical links.
    #[must_use]
    pub fn children_iter(&self, parent: Entity) -> ChildrenIter<'_> {
        let next = self.read_rel(parent, TreeRelation::first_child);
        ChildrenIter {
            dom: self,
            next,
            remaining: self.world.len() as usize,
        }
    }

    /// Iterate over all direct tree children in reverse order (WHATWG DOM §1.1
    /// Trees), skipping internal shadow roots without allocating. For corrupt
    /// chains elidex limits the walk to `world.len()` physical links.
    #[must_use]
    pub fn children_iter_rev(&self, parent: Entity) -> ChildrenIterRev<'_> {
        let next = self.read_rel(parent, TreeRelation::last_child);
        ChildrenIterRev {
            dom: self,
            next,
            remaining: self.world.len() as usize,
        }
    }

    /// Find all element entities with the given tag name.
    ///
    /// Comparison is **case-sensitive**. Callers should pass lowercase tag names
    /// to match the parser's normalized output.
    ///
    /// **Complexity:** O(n) full scan over all entities with a `TagType`
    /// component, so only tests may use it.
    #[cfg(any(test, feature = "fixtures"))]
    #[must_use]
    pub fn query_by_tag(&self, tag: &str) -> Vec<Entity> {
        self.world
            .query::<(Entity, &TagType)>()
            .iter()
            .filter(|(_, t)| t.0 == tag)
            .map(|(entity, _)| entity)
            .collect()
    }
}
