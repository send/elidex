//! Live DOM collections (`HTMLCollection`, `NodeList`).
//!
//! A `LiveCollection` lazily evaluates against the current DOM tree state,
//! caching results until the subtree version changes. This mirrors the
//! WHATWG DOM specification's live collection semantics.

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
/// `cached_version` is a scope and version rather than a `u64` sentinel: a sentinel
/// value (e.g. `u64::MAX`) could legally collide with a real subtree version
/// since `EcsDom::rev_version` increments via `wrapping_add(1)`, so a
/// collection created at exact wraparound would false-hit the cache check
/// and silently surface an empty snapshot. `None` is structurally distinct.
#[derive(Debug)]
pub struct LiveCollection {
    root: Option<Entity>,
    filter: CollectionFilter,
    kind: CollectionKind,
    cached_version: Option<(Entity, u64)>,
    cached_snapshot: Vec<Entity>,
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
        self.snapshot(dom).iter().copied().find(|&element| {
            dom.with_attribute(element, "id", matches)
                || (dom.is_html_namespace(element) && dom.with_attribute(element, "name", matches))
        })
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
            // `CollectionFilter::Snapshot` early return in
            // `refresh_if_stale`; this field is observably unused
            // here. `None` matches the structural "no refresh has
            // run" state.
            cached_version: None,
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
        self.refresh_if_stale(dom);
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
        self.refresh_if_stale(dom);
        self.cached_snapshot.get(index).copied()
    }

    /// Return the full snapshot slice.
    pub fn snapshot(&mut self, dom: &EcsDom) -> &[Entity] {
        self.refresh_if_stale(dom);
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

    fn refresh_if_stale(&mut self, dom: &EcsDom) {
        // Snapshot collections are frozen — `cached_snapshot` was
        // populated by `new_snapshot` and never re-walks.
        if matches!(self.filter, CollectionFilter::Snapshot) {
            return;
        }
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
        let current_version = (scope, dom.inclusive_descendants_version(scope));
        if self.cached_version != Some(current_version) {
            self.refresh(dom);
            self.cached_version = Some(current_version);
        }
    }

    /// Refresh the cached snapshot in place, reusing both the
    /// `Vec`'s capacity and the underlying allocation.
    ///
    /// `populate_into` writes directly into `self.cached_snapshot`
    /// after `clear()`. Walkers may allocate temporary traversal storage.
    fn refresh(&mut self, dom: &EcsDom) {
        let LiveCollection {
            filter,
            root,
            cached_snapshot,
            ..
        } = self;
        cached_snapshot.clear();
        Self::populate_into(filter, *root, dom, cached_snapshot);
    }

    fn populate_into(
        filter: &CollectionFilter,
        root: Option<Entity>,
        dom: &EcsDom,
        out: &mut Vec<Entity>,
    ) {
        // Snapshot is never refreshed (see `refresh_if_stale`), so
        // `populate_into` never receives one. Every other variant
        // needs `root` to walk from.
        let Some(root) = root else {
            return;
        };
        match filter {
            CollectionFilter::Snapshot => {
                unreachable!("Snapshot is populated at construction; never re-walks")
            }
            CollectionFilter::Labels => elidex_form_core::labels_for_control(dom, root, out),
            CollectionFilter::ChildNodes => collect_direct_children(dom, root, out, true),
            CollectionFilter::ElementChildren => collect_direct_children(dom, root, out, false),
            // ByClassNames with empty vec always returns empty.
            CollectionFilter::ByClassNames(names) if names.is_empty() => {}
            CollectionFilter::Options | CollectionFilter::DatalistOptions => {
                populate_options(root, dom, out);
            }
            CollectionFilter::SelectedOptions => populate_selected_options(root, dom, out),
            CollectionFilter::DirectChildrenByTagName(tags) => {
                populate_direct_children_with_tags(root, dom, tags, out);
            }
            CollectionFilter::TableRows => {
                crate::element::table_mutation::populate_table_rows(root, dom, out);
            }
            f => {
                let mut stack = dom.child_list_uncapped(root);
                stack.reverse();
                while let Some(entity) = stack.pop() {
                    if matches_filter(entity, f, dom) {
                        out.push(entity);
                    }
                    stack.extend(dom.child_list_uncapped(entity).into_iter().rev());
                }
            }
        }
    }
}

/// HTML list of options, step 3. Carry optgroup ancestry through intervening elements.
fn populate_options(root: Entity, dom: &EcsDom, out: &mut Vec<Entity>) {
    let select_rules = dom.has_tag(root, "select") && dom.is_html_namespace(root);
    let mut stack: Vec<_> = dom
        .child_list_uncapped(root)
        .into_iter()
        .rev()
        .map(|e| (e, false))
        .collect();
    while let Some((node, mut in_group)) = stack.pop() {
        if dom.is_html_namespace(node) {
            let prune = dom.with_tag_name(node, |tag| match tag {
                Some("option") => {
                    out.push(node);
                    select_rules
                }
                Some("select" | "hr" | "datalist" | "selectedcontent") => select_rules,
                Some("optgroup") if select_rules => std::mem::replace(&mut in_group, true),
                _ => false,
            });
            if prune {
                continue;
            }
        }
        stack.extend(
            dom.child_list_uncapped(node)
                .into_iter()
                .rev()
                .map(|e| (e, in_group)),
        );
    }
}

/// Populate `out` for selectedOptions (HTML §4.10.7, The select element).
/// HTML filters by live selectedness. The attribute scan and fallback here
/// can incorrectly include an option after `selectedIndex = -1`, when the
/// collection should be empty (`#11-select-value-split-sot`).
fn populate_selected_options(root: Entity, dom: &EcsDom, out: &mut Vec<Entity>) {
    let mut options: Vec<Entity> = Vec::new();
    populate_options(root, dom, &mut options);
    let any_explicit = options.iter().any(|opt| {
        dom.world()
            .get::<&Attributes>(*opt)
            .is_ok_and(|a| a.contains("selected"))
    });
    if any_explicit {
        for opt in &options {
            if dom
                .world()
                .get::<&Attributes>(*opt)
                .is_ok_and(|a| a.contains("selected"))
            {
                out.push(*opt);
            }
        }
        return;
    }
    // HTML §4.10.7, selectedness setting algorithm: step 1 excludes multiple
    // selects. Step 6 selects the first enabled option when none is selected
    // and display size is 1. HTML parses "0" as 0. It becomes 1
    // here, incorrectly enabling the fallback (#11-form-numeric-attr-html-integer-parsing).
    let multiple = dom
        .world()
        .get::<&Attributes>(root)
        .is_ok_and(|a| a.contains("multiple"));
    if multiple {
        return;
    }
    let display_size = dom
        .world()
        .get::<&Attributes>(root)
        .ok()
        .and_then(|a| {
            a.get("size")
                .and_then(|s| elidex_plugin::html_integer::parse_html_u32(&s.to_scalar()))
        })
        .filter(|&n| n > 0)
        .unwrap_or(1);
    if display_size > 1 {
        return;
    }
    for opt in &options {
        if !crate::element::is_option_disabled(dom, *opt) {
            out.push(*opt);
            return;
        }
    }
}

/// `DirectChildrenByTagName` walker — direct children of `root`
/// whose tag matches any of `tags` (ASCII-case-insensitive).  Empty
/// `tags` yields nothing (matching the empty `ByClassNames` semantic).
fn populate_direct_children_with_tags(
    root: Entity,
    dom: &EcsDom,
    tags: &[String],
    out: &mut Vec<Entity>,
) {
    if tags.is_empty() {
        return;
    }
    for child in dom.child_list_uncapped(root) {
        let Ok(tt) = dom.world().get::<&TagType>(child) else {
            continue;
        };
        let child_tag = tt.0.as_str();
        if tags.iter().any(|t| child_tag.eq_ignore_ascii_case(t)) {
            out.push(child);
        }
    }
}

/// Collect direct children of `parent`. If `include_text` is true, text nodes
/// are included; otherwise only element nodes are returned.
/// Shadow root entities are excluded (`EcsDom::children_iter` already excludes them).
fn collect_direct_children(
    dom: &EcsDom,
    parent: Entity,
    out: &mut Vec<Entity>,
    include_text: bool,
) {
    for child in dom.child_list_uncapped(parent) {
        if include_text || dom.is_element(child) {
            out.push(child);
        }
    }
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
        // SelectedOptions / ChildNodes / ElementChildren / Snapshot
        // are dispatched in `populate_into` directly — SelectedOptions
        // because its engine fallback (#11-select-value-split-sot) needs to
        // see the whole option list, the rest because they walk the
        // direct-child / cached-snapshot fast path.  The `false`
        // return makes the per-entity matcher path a no-op for these,
        // matching the populate-time short-circuit.
        // T2c `DirectChildrenByTagName` / `TableRows` are also
        // direct-walk filters that bypass the descendant-traversal
        // matcher path.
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
mod tests_wide;
