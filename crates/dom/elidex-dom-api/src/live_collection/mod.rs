//! Live DOM collections (`HTMLCollection`, `NodeList`).
//!
//! A `LiveCollection` lazily evaluates against the current DOM tree state,
//! caching results until the subtree version changes. This mirrors the
//! WHATWG DOM specification's live collection semantics.

mod cursor;

use cursor::Cursor;
use elidex_ecs::{Attributes, EcsDom, Entity, TagType};
use elidex_plugin::DomString;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// DOM §4.9.1. Every attribute has an index, but only qualified names
/// unchanged by HTML ASCII lowercasing are supported as named properties.
#[must_use]
pub fn supports_attribute_name(dom: &EcsDom, owner: Entity, name: &DomString) -> bool {
    dom.resolve_attribute_qname(owner, name).as_ref() == name
}

/// Filter criterion for a live collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollectionFilter {
    /// Match elements by tag name (lowercased at creation for HTML documents).
    /// `"*"` matches all elements.
    ByTagName(String),
    /// Match elements that have *all* of the given class names.
    /// An empty vec always produces an empty result (WHATWG spec).
    ByClassNames(Vec<DomString>),
    /// Match elements whose `name` attribute equals the given value.
    ByName(DomString),
    /// Match `<img>` elements.
    Images,
    /// Match `<form>` elements.
    Forms,
    /// Match `<a>` and `<area>` elements that have an `href` attribute.
    Links,
    /// All direct child nodes (including text nodes) — `NodeList` semantics.
    ChildNodes,
    /// All direct child *elements* (excluding text nodes) — `HTMLCollection` semantics.
    ElementChildren,
    /// Static, pre-captured entity list (`querySelectorAll` result).
    /// Per WHATWG DOM §4.2.6, the single non-live `NodeList` case.
    /// The entities themselves live in the collection's internal
    /// snapshot buffer directly — populated at construction by
    /// [`LiveCollection::new_snapshot`] and never refreshed, so no
    /// second buffer holds them.
    Snapshot,
    /// Descendant tag filter shared by the form and fieldset accessors.
    /// HTML §4.10.15 scopes `fieldset.elements` to listed descendants.
    /// HTML §4.10.3 roots `form.elements` at the form's tree root and filters
    /// by form owner. This walk misses controls outside the form and can count
    /// descendants owned elsewhere (`#11-form-elements-cross-tree`,
    /// `#11-form-owner-ecs-component`). It also includes Image Button inputs
    /// in `form.elements` (`#11-form-elements-image-exclusion`).
    FormControls,
    /// HTML §4.10.4. The receiver is the control, but the scope is its entire tree.
    Labels,
    /// HTML §4.10.7: the select element's list of options.
    Options,
    /// HTML §4.10.8: ordinary HTMLCollection, without select's indexed setter.
    DatalistOptions,
    /// HTML §4.10.7: filter the select's list of options by selectedness.
    /// The live collection reflects changes on subsequent length/item access.
    SelectedOptions,
    /// Match *direct* children of the root whose tag matches any of
    /// the given names (ASCII-case-insensitive).  Empty vec yields
    /// an empty result.  Backs `<table>.tBodies`
    /// (`vec!["tbody"]`), section.rows / `<tr>.cells`
    /// (`vec!["tr"]` and `vec!["td","th"]` respectively).  Strings
    /// are owned (`Vec<String>`) to match the `ByClassNames` precedent
    /// — filter is moved into the `LiveCollection`, so `&'static str`
    /// slices won't compile across the dispatch surface.  Per-call
    /// allocation is at filter **construction** (one-time per
    /// `LiveCollection::new`), not on match (hot path).
    DirectChildrenByTagName(Vec<String>),
    /// Match `<table>.rows` per HTML §4.9.1: thead's tr (in tree
    /// order) → table-direct tr / tbody's tr (interleaved in tree
    /// order) → tfoot's tr.  Bespoke walker because the algorithm
    /// requires whole-tree inspection of the root `<table>`.
    TableRows,
}

impl CollectionFilter {
    /// DOM §4.4 #concept-getelementsbyclassname steps 1–3. Split the class
    /// names on ASCII whitespace. An empty list matches nothing.
    /// Otherwise a descendant must have every listed class.
    #[must_use]
    pub fn by_class_names(names: &DomString) -> Self {
        Self::ByClassNames(names.ascii_whitespace_tokens().collect())
    }
}

/// Whether the collection behaves as an `HTMLCollection` or a `NodeList`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionKind {
    HtmlCollection,
    NodeList,
}

/// A lazily-evaluated, cached live collection over a DOM subtree.
///
/// The snapshot is invalidated when the subtree rooted at `root` is mutated
/// (detected via `EcsDom::inclusive_descendants_version`).
///
/// `root` is `None` for `Snapshot` collections — their entity list is
/// frozen at construction so there is no subtree version to track.
///
/// `cached_version` is a scope, its version and, for `selectedOptions`, the selection
/// version of the select, which a changed selectedness moves. It is an
/// `Option` rather than a `u64` sentinel: a sentinel
/// value (e.g. `u64::MAX`) could legally collide with a real subtree version
/// since `EcsDom::rev_version` increments via `wrapping_add(1)`, so a
/// collection created at exact wraparound would false-hit the cache check
/// and silently surface an empty snapshot. `None` is structurally distinct.
#[derive(Debug)]
pub struct LiveCollection {
    root: Option<Entity>,
    filter: CollectionFilter,
    kind: CollectionKind,
    cached_version: Option<(Entity, u64, u64)>,
    cached_snapshot: Vec<Entity>,
    // Some while cached_snapshot is only a prefix of the current version.
    cursor: Option<Cursor>,
}

// ---------------------------------------------------------------------------
// Implementation
// ---------------------------------------------------------------------------

impl LiveCollection {
    /// DOM §4.2.10.2 supported property names, in tree order with id before name.
    pub fn supported_names(&mut self, dom: &EcsDom) -> Vec<DomString> {
        let mut names = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for &element in self.snapshot(dom) {
            let mut append = |value: Option<&DomString>| {
                if let Some(s) = value.filter(|s| !s.is_empty()) {
                    if seen.insert(s.clone()) {
                        names.push(s.clone());
                    }
                }
            };
            dom.with_attribute(element, "id", &mut append);
            if dom.is_html_namespace(element) {
                dom.with_attribute(element, "name", append);
            }
        }
        names
    }

    /// DOM §4.2.10.2 namedItem steps 1–2. Compare DOMString code units exactly.
    pub fn named_item(&mut self, dom: &EcsDom, key: &[u16]) -> Option<Entity> {
        if key.is_empty() {
            return None;
        }
        let matches =
            |value: Option<&DomString>| value.is_some_and(|s| s.units().eq(key.iter().copied()));
        self.refresh_if_stale(dom);
        let named = |&element: &Entity| {
            dom.with_attribute(element, "id", matches)
                || (dom.is_html_namespace(element) && dom.with_attribute(element, "name", matches))
        };
        if let Some(&element) = self.cached_snapshot.iter().find(|e| named(e)) {
            return Some(element);
        }
        while let Some(element) = self.extend_one(dom) {
            if named(&element) {
                return Some(element);
            }
        }
        None
    }

    /// Create a new live collection rooted at `root`.
    ///
    /// `ByTagName` filters are lowercased at creation (WHATWG HTML spec: tag
    /// names are ASCII-lowercased for HTML documents).
    ///
    /// `Snapshot` is **not** a valid filter for `new` — the entity list of
    /// a static collection lives in [`Self::new_snapshot`]'s in-place
    /// buffer (no per-filter Vec), so passing `CollectionFilter::Snapshot`
    /// here would yield a permanently empty collection. All builds panic
    /// to surface the misuse immediately; callers must use
    /// [`Self::new_snapshot`] for static lists.
    #[must_use]
    pub fn new(root: Entity, filter: CollectionFilter, kind: CollectionKind) -> Self {
        assert!(
            !matches!(filter, CollectionFilter::Snapshot),
            "LiveCollection::new called with Snapshot filter — use new_snapshot instead"
        );
        let filter = match filter {
            CollectionFilter::ByTagName(tag) => {
                CollectionFilter::ByTagName(tag.to_ascii_lowercase())
            }
            other => other,
        };
        Self {
            root: Some(root),
            filter,
            kind,
            cached_version: None,
            cursor: None,
            cached_snapshot: Vec::new(),
        }
    }

    /// Create a static (`Snapshot`) collection from a pre-captured entity list.
    ///
    /// Used for `querySelectorAll` results — the entity list is frozen at
    /// construction and never re-walks the DOM. `querySelectorAll` callers
    /// should pass `CollectionKind::NodeList` per WHATWG DOM §4.2.6 ("a
    /// non-live `NodeList`"). The parameter is explicit (not defaulted)
    /// to keep future `HTMLCollection`-shaped snapshot users
    /// (e.g. potential XPath bindings) able to opt in.
    ///
    /// The captured entities are moved into `cached_snapshot` at
    /// construction; subsequent `length` / `item` / `snapshot` calls
    /// read directly from that buffer without a per-access refresh
    /// or a duplicated filter-side copy.
    #[must_use]
    pub fn new_snapshot(entities: Vec<Entity>, kind: CollectionKind) -> Self {
        Self {
            root: None,
            filter: CollectionFilter::Snapshot,
            kind,
            // Refresh bypass for Snapshot is the
            // absent root early return in
            // `refresh_if_stale`; this field is observably unused
            // here. `None` matches the structural "no refresh has
            // run" state.
            cached_version: None,
            cursor: None,
            cached_snapshot: entities,
        }
    }

    // DOM §4.2.6 and §4.4. Only unfiltered direct child lists have
    // counts maintained by the parent. Keep any snapshot at its own version.
    fn direct_child_count(&self, dom: &EcsDom) -> Option<usize> {
        let root = self.root?;
        match self.filter {
            CollectionFilter::ChildNodes => Some(dom.exposed_child_count(root)),
            CollectionFilter::ElementChildren => Some(dom.child_element_count(root)),
            _ => None,
        }
    }

    /// Number of entities in the collection.
    pub fn length(&mut self, dom: &EcsDom) -> usize {
        if let Some(len) = self.direct_child_count(dom) {
            return len;
        }
        self.ensure(dom, usize::MAX);
        self.cached_snapshot.len()
    }

    /// Return the entity at `index`, or `None` if out of bounds.
    pub fn item(&mut self, index: usize, dom: &EcsDom) -> Option<Entity> {
        // DOM §4.2.10.1–2. Read endpoints without materializing the list.
        if let (Some(root), Some(len)) = (self.root, self.direct_child_count(dom)) {
            let elements = matches!(self.filter, CollectionFilter::ElementChildren);
            if index >= len {
                return None;
            }
            if index == 0 {
                return if elements {
                    dom.first_element_child(root)
                } else {
                    dom.first_exposed_child(root)
                };
            }
            if index == len - 1 {
                return if elements {
                    dom.last_element_child(root)
                } else {
                    dom.last_exposed_child(root)
                };
            }
        }
        self.ensure(dom, index);
        self.cached_snapshot.get(index).copied()
    }

    /// Return the full snapshot slice.
    pub fn snapshot(&mut self, dom: &EcsDom) -> &[Entity] {
        self.ensure(dom, usize::MAX);
        &self.cached_snapshot
    }

    /// Bytes of heap storage the snapshot owns. This is the part of
    /// [`Self::retained_bytes`] that a read can change.
    #[must_use]
    pub fn snapshot_bytes(&self) -> usize {
        self.cached_snapshot.capacity() * size_of::<Entity>()
    }

    /// Bytes of heap storage this collection owns: [`Self::snapshot_bytes`]
    /// and the heap storage of its filter. A host that collects garbage
    /// charges this once, and then what a read adds to the snapshot.
    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        let filter = match &self.filter {
            CollectionFilter::ByTagName(tag) => tag.capacity(),
            CollectionFilter::ByClassNames(names) => {
                names.capacity() * size_of::<DomString>()
                    + names.iter().map(DomString::heap_bytes).sum::<usize>()
            }
            CollectionFilter::ByName(name) => name.heap_bytes(),
            CollectionFilter::DirectChildrenByTagName(tags) => {
                tags.capacity() * size_of::<String>()
                    + tags.iter().map(String::capacity).sum::<usize>()
            }
            CollectionFilter::Images
            | CollectionFilter::Forms
            | CollectionFilter::Links
            | CollectionFilter::ChildNodes
            | CollectionFilter::ElementChildren
            | CollectionFilter::Snapshot
            | CollectionFilter::Labels
            | CollectionFilter::FormControls
            | CollectionFilter::Options
            | CollectionFilter::DatalistOptions
            | CollectionFilter::SelectedOptions
            | CollectionFilter::TableRows => 0,
        };
        self.snapshot_bytes() + filter
    }

    /// The filter this collection was created with.
    #[must_use]
    pub fn filter(&self) -> &CollectionFilter {
        &self.filter
    }

    /// The root entity that bounds this collection's walk, or `None`
    /// for `Snapshot` collections (whose entity list is frozen and
    /// has no live root).
    #[must_use]
    pub fn root(&self) -> Option<Entity> {
        self.root
    }

    /// The kind of this collection.
    #[must_use]
    pub fn kind(&self) -> CollectionKind {
        self.kind
    }

    // -- private -------------------------------------------------------------

    #[inline]
    fn refresh_if_stale(&mut self, dom: &EcsDom) {
        // Frozen snapshots have no live root.
        let Some(root) = self.root else {
            return;
        };
        // An associated label can be outside the control subtree. A move
        // can also change roots without changing the numeric version.
        let scope = if matches!(self.filter, CollectionFilter::Labels) {
            dom.find_tree_root(root)
        } else {
            root
        };
        let selection = if matches!(self.filter, CollectionFilter::SelectedOptions) {
            elidex_form_core::selection_version(dom, root)
        } else {
            0
        };
        let current_version = (scope, dom.inclusive_descendants_version(scope), selection);
        // Despawn capture can observe a detached next node before the
        // parent's version advances. Check once on resumption, never per step.
        if self.cached_version != Some(current_version)
            || self
                .cursor
                .as_ref()
                .is_some_and(|cursor| cursor.next_is_detached(dom))
        {
            self.restart(root, dom);
            self.cached_version = Some(current_version);
        }
    }

    fn restart(&mut self, root: Entity, dom: &EcsDom) {
        self.cached_snapshot.clear();
        self.cursor = match &self.filter {
            CollectionFilter::Labels => {
                elidex_form_core::labels_for_control(dom, root, &mut self.cached_snapshot);
                None
            }
            CollectionFilter::ByClassNames(names) if names.is_empty() => None,
            CollectionFilter::DirectChildrenByTagName(tags) if tags.is_empty() => None,
            filter => Some(Cursor::new(root, filter, dom)),
        };
    }

    fn extend_one(&mut self, dom: &EcsDom) -> Option<Entity> {
        let cursor = self.cursor.as_mut()?;
        let Some(entity) = cursor.next_match(self.root?, &self.filter, dom) else {
            self.cursor = None;
            return None;
        };
        self.cached_snapshot.push(entity);
        Some(entity)
    }

    // usize::MAX requests the entire collection without index + 1 overflow.
    #[inline]
    fn ensure(&mut self, dom: &EcsDom, index: usize) {
        self.refresh_if_stale(dom);
        if self.cursor.is_some() {
            self.extend_through(dom, index);
        }
    }

    fn extend_through(&mut self, dom: &EcsDom, index: usize) {
        while self.cached_snapshot.len() <= index {
            if self.extend_one(dom).is_none() {
                break;
            }
        }
    }
}

/// HTML §4.9.1. Row mutation and table.rows share the same ordering.
pub(crate) fn collect_table_rows(table: Entity, dom: &EcsDom) -> Vec<Entity> {
    let mut list = LiveCollection::new(
        table,
        CollectionFilter::TableRows,
        CollectionKind::HtmlCollection,
    );
    list.ensure(dom, usize::MAX);
    list.cached_snapshot
}

// ---------------------------------------------------------------------------
// Filter matching
// ---------------------------------------------------------------------------

/// Check whether `entity` matches the given `filter`.
fn matches_filter(entity: Entity, filter: &CollectionFilter, dom: &EcsDom) -> bool {
    match filter {
        CollectionFilter::ByTagName(tag) => {
            if tag == "*" {
                return dom.is_element(entity);
            }
            // ASCII case-insensitive comparison matches WHATWG DOM
            // §4.2.6.2 ("the qualified name is matched ASCII case-
            // insensitively for HTML documents") and the pre-hoist VM
            // walker's behaviour. The constructor still lowercases
            // `tag`, so only the element side needs the CI compare.
            match dom.world().get::<&TagType>(entity) {
                Ok(tt) => tt.0.eq_ignore_ascii_case(tag),
                Err(_) => false,
            }
        }
        CollectionFilter::ByClassNames(names) => {
            // WHATWG §4.2.6.2 "descendant elements" — non-Element entities
            // that happen to carry `Attributes` (parser fixtures can attach
            // a stray `class` to Text/Comment via direct
            // `EcsDom::set_attribute`) must not surface here.
            if names.is_empty() || !dom.is_element(entity) {
                return false;
            }
            match dom.world().get::<&Attributes>(entity) {
                Ok(attrs) => {
                    let Some(class_str) = attrs.get("class") else {
                        return false;
                    };
                    names
                        .iter()
                        .all(|name| class_str.contains_ascii_token(name))
                }
                Err(_) => false,
            }
        }
        CollectionFilter::ByName(name) => {
            // WHATWG HTML §3.1.7 — `getElementsByName` is a list-of-elements
            // query, mirroring the ByClassNames Element-only guard.
            if !dom.is_element(entity) {
                return false;
            }
            match dom.world().get::<&Attributes>(entity) {
                Ok(attrs) => attrs.get("name") == Some(name),
                Err(_) => false,
            }
        }
        CollectionFilter::Images => matches_tag_ascii_ci(entity, "img", dom),
        CollectionFilter::Forms => matches_tag_ascii_ci(entity, "form", dom),
        CollectionFilter::FormControls => matches_tag_ascii_ci_listed(entity, dom),

        CollectionFilter::Links => {
            let is_link_tag =
                matches_tag_ascii_ci(entity, "a", dom) || matches_tag_ascii_ci(entity, "area", dom);
            if !is_link_tag {
                return false;
            }
            match dom.world().get::<&Attributes>(entity) {
                Ok(attrs) => attrs.get("href").is_some(),
                Err(_) => false,
            }
        }
        // These use the cursor's specialized traversal or a precomputed list.
        CollectionFilter::Labels
        | CollectionFilter::ChildNodes
        | CollectionFilter::ElementChildren
        | CollectionFilter::Snapshot
        | CollectionFilter::Options
        | CollectionFilter::DatalistOptions
        | CollectionFilter::SelectedOptions
        | CollectionFilter::DirectChildrenByTagName(_)
        | CollectionFilter::TableRows => false,
    }
}

/// Approximate the built-in listed elements in HTML §4.10.2 by tag name.
/// This ASCII-insensitive comparison ignores namespace and exact local
/// name (`#11-html-element-type-tests-without-namespace`). Form-associated
/// custom elements are also listed (`#11-element-internals`).
fn matches_tag_ascii_ci_listed(entity: Entity, dom: &EcsDom) -> bool {
    let Ok(tt) = dom.world().get::<&TagType>(entity) else {
        return false;
    };
    let tag = tt.0.as_str();
    [
        "button", "fieldset", "input", "object", "output", "select", "textarea",
    ]
    .iter()
    .any(|listed| tag.eq_ignore_ascii_case(listed))
}

/// Case-insensitive tag-name match (ASCII). Mirrors the WHATWG HTML
/// canonicalisation that `Document.{forms,images,links}` perform — the
/// HTML parser already lowercases tags, but `EcsDom::create_element_with_owner`
/// is also reachable from non-parser paths (e.g. JS `document.createElementNS`),
/// so the matcher tolerates uppercase input rather than relying on the
/// parser's lowercase guarantee.
fn matches_tag_ascii_ci(entity: Entity, tag: &str, dom: &EcsDom) -> bool {
    match dom.world().get::<&TagType>(entity) {
        Ok(tt) => tt.0.eq_ignore_ascii_case(tag),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cursor;
#[cfg(test)]
mod tests_selected_options;
#[cfg(test)]
mod tests_wide;
