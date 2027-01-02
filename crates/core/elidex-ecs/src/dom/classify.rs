//! Node-classification queries for [`EcsDom`] — "what kind of node is this?".
//!
//! Extracted from `dom/mod.rs` when it was over the 1000-line review
//! convention (CLAUDE.md "1000-line debt = touch-time split").  The seam is
//! the read-only brand / kind / namespace / tag-name predicates that answer a
//! classification question about a single entity:
//!
//! - kind: [`EcsDom::node_kind`], [`EcsDom::is_element`],
//!   [`EcsDom::is_document_fragment`], [`EcsDom::is_document_type`]
//! - namespace: [`EcsDom::namespace_of`], [`EcsDom::is_html_namespace`]
//! - exact names: [`EcsDom::matches_element_name`], [`EcsDom::html_name_among`]
//! - HTML tag-name predicates: [`EcsDom::is_base_element`],
//!   [`EcsDom::is_template_element`]
//! - the `<base>` that counts: [`EcsDom::first_base_with_href`]
//!
//! Boundary: node factories (`create_*`), tree/attribute mutation, and
//! queries that merely *use* a classification (e.g. `is_contenteditable`,
//! `resolve_attribute_qname`) stay in the parent module. Shadow root navigation lives
//! in `tree/navigation.rs`.

use elidex_plugin::DomString;
use hecs::Entity;

use super::EcsDom;
use crate::components::{Namespace, NodeKind};

/// Which parts of an element name to compare (DOM §4.9).
/// All variants compare the local name exactly, without case folding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElementNameQuery<'a> {
    /// An HTML element with this local name.
    Html(&'a str),
    /// An SVG element with this local name.
    Svg(&'a str),
    /// A MathML element with this local name.
    MathMl(&'a str),
    /// Exact namespace URI and local name, independent of prefix.
    /// Borrow existing DOM strings here. For a known namespace and a
    /// string literal, use the corresponding namespace variant directly.
    /// None denotes the null namespace, never a wildcard.
    Expanded(Option<&'a DomString>, &'a DomString),
    /// The local spelling alone, in any namespace.
    Local(&'a str),
}

/// Per-expanded-name occurrence counts. Repeated names use borrowed
/// lookups. Only a first occurrence needs an owned local name.
#[derive(Default)]
pub struct ElementNameCounts(
    std::collections::HashMap<Namespace, std::collections::HashMap<String, usize>>,
);

impl ElementNameCounts {
    /// Record one occurrence and return its one-based position.
    pub fn advance(&mut self, dom: &EcsDom, node: Entity) -> Option<usize> {
        dom.classify_known_element(node, |ns, local| {
            let names = self.0.entry(ns).or_default();
            if let Some(n) = names.get_mut(local) {
                *n += 1;
                *n
            } else {
                names.insert(local.to_owned(), 1);
                1
            }
        })
    }

    /// Look up the number seen without inserting a key.
    #[must_use]
    pub fn count(&self, dom: &EcsDom, node: Entity) -> Option<usize> {
        dom.classify_known_element(node, |ns, local| self.0.get(&ns)?.get(local).copied())
            .flatten()
    }
}

/// Borrowed spelling for DOM output. A parser string needs no transcoding
/// until the consumer actually emits UTF-16.
#[derive(Clone, Copy, Debug)]
pub enum NameUnits<'a> {
    /// Scalar spelling.
    Scalar(&'a str),
    /// DOM spelling, including possible unpaired surrogates.
    Dom(&'a DomString),
}

impl<'a> NameUnits<'a> {
    /// Only scalar names can match a parser keyword.
    #[must_use]
    pub fn as_scalar(self) -> Option<&'a str> {
        match self {
            Self::Scalar(s) => Some(s),
            Self::Dom(s) => s.as_scalar(),
        }
    }

    /// Append the exact code units without a temporary string.
    pub fn append_to(self, out: &mut Vec<u16>) {
        match self {
            Self::Scalar(s) => out.extend(s.encode_utf16()),
            Self::Dom(s) => out.extend(s.units()),
        }
    }
}

/// Namespace category and exact URI for a borrowed name.
#[derive(Clone, Copy, Debug)]
pub enum NamespaceRef<'a> {
    /// One of the HTML parser's namespaces.
    Known(Namespace),
    /// An arbitrary URI or the null namespace.
    Other(Option<&'a DomString>),
}

/// DOM §4.9. Prefixes play no part in element type comparisons.
#[derive(Clone, Copy, Debug)]
pub struct ExpandedNameRef<'a> {
    /// Namespace of the element.
    pub namespace: NamespaceRef<'a>,
    /// Local name, with original case.
    pub local: NameUnits<'a>,
}

impl<'a> ExpandedNameRef<'a> {
    /// The null namespace has no URI.
    #[must_use]
    pub fn uri(self) -> Option<NameUnits<'a>> {
        match self.namespace {
            NamespaceRef::Known(ns) => Some(NameUnits::Scalar(ns.uri())),
            NamespaceRef::Other(uri) => uri.map(NameUnits::Dom),
        }
    }

    /// HTML-only serialization and classification keywords.
    #[must_use]
    pub fn html_local(self) -> Option<&'a str> {
        match self.namespace {
            NamespaceRef::Known(Namespace::Html) => self.local.as_scalar(),
            _ => None,
        }
    }

    /// Selectors 4 §13.4. The element sibling iterator already checked
    /// the node kind. Different namespaces need no spelling comparison.
    #[must_use]
    #[inline]
    pub fn matches_element_sibling(self, dom: &EcsDom, sibling: Entity) -> bool {
        let Ok(node) = dom.world.entity(sibling) else {
            return false;
        };
        let ns = stored_namespace(node);
        let same_namespace = match self.namespace {
            NamespaceRef::Known(expected) => ns == expected,
            NamespaceRef::Other(uri) => uri.is_some_and(|s| s == ns.uri()),
        };
        same_namespace
            && node
                .get::<&crate::TagType>()
                .is_some_and(|tag| self.local.as_scalar() == Some(tag.0.as_str()))
    }
}

fn node_name(name: ExpandedNameRef<'_>) -> DomString {
    let html = matches!(name.namespace, NamespaceRef::Known(Namespace::Html));
    match name.local {
        NameUnits::Scalar(s) if html => s.to_ascii_uppercase().into(),
        NameUnits::Scalar(s) => s.into(),
        NameUnits::Dom(s) if html => DomString::from_units(
            s.units()
                .map(|u| if (97..=122).contains(&u) { u - 32 } else { u })
                .collect(),
        ),
        NameUnits::Dom(s) => s.clone(),
    }
}

#[inline]
fn stored_namespace(node: hecs::EntityRef<'_>) -> Namespace {
    node.get::<&Namespace>().map_or(Namespace::Html, |ns| *ns)
}

impl EcsDom {
    /// Borrow the exact name for serialization or type comparison.
    pub fn with_expanded_name<R>(
        &self,
        entity: Entity,
        read: impl FnOnce(ExpandedNameRef<'_>) -> R,
    ) -> Option<R> {
        let node = self.world.entity(entity).ok()?;
        let tag = node.get::<&crate::TagType>()?;
        if *node.get::<&NodeKind>()? != NodeKind::Element {
            return None;
        }
        Some(read(ExpandedNameRef {
            namespace: NamespaceRef::Known(stored_namespace(node)),
            local: NameUnits::Scalar(&tag.0),
        }))
    }

    /// Classify a scalar parser name in a known namespace. Other names
    /// have no such classification. Use with_expanded_name for output.
    pub fn classify_known_element<R>(
        &self,
        entity: Entity,
        read: impl FnOnce(Namespace, &str) -> R,
    ) -> Option<R> {
        self.with_expanded_name(entity, |name| match name.namespace {
            NamespaceRef::Known(ns) => name.local.as_scalar().map(|local| read(ns, local)),
            NamespaceRef::Other(_) => None,
        })
        .flatten()
    }

    /// Candidate lookup only. The selector matcher checks actual membership.
    pub fn with_selector_index_name(&self, entity: Entity, visit: impl FnOnce(&str)) {
        if let Ok(tag) = self.world.get::<&crate::TagType>(entity) {
            visit(&tag.0);
        }
    }

    /// DOM §§4.4 and 4.9. HTML documents uppercase only HTML element names.
    #[must_use]
    pub fn element_node_name(&self, node: Entity) -> Option<DomString> {
        self.with_expanded_name(node, node_name)
    }

    /// The name to print for an element. For measurement.
    #[must_use]
    pub fn get_tag_name(&self, entity: Entity) -> Option<String> {
        let name = self.element_node_name(entity)?;
        Some(name.to_scalar().to_ascii_lowercase())
    }

    /// The number of elements. For measurement.
    #[must_use]
    pub fn elements(&self) -> usize {
        self.world.query::<&crate::TagType>().iter().count()
    }

    /// Compare element types by expanded name (Selectors 4 §13.4).
    #[must_use]
    pub fn same_expanded_name(&self, a: Entity, b: Entity) -> bool {
        self.with_expanded_name(a, |name| {
            self.is_element(b) && name.matches_element_sibling(self, b)
        }) == Some(true)
    }

    /// Match an element by name. Non-elements never match, even though
    /// [`Self::namespace_of`] defaults to HTML for an absent component.
    #[must_use]
    #[inline]
    pub fn matches_element_name(&self, entity: Entity, query: ElementNameQuery<'_>) -> bool {
        // The name first: a walk asks about many nodes, and few have it.
        let Ok(node) = self.world.entity(entity) else {
            return false;
        };
        let Some(component) = node.get::<&crate::TagType>() else {
            return false;
        };
        let matches_local = {
            let tag = component.0.as_str();
            match query {
                ElementNameQuery::Html(local)
                | ElementNameQuery::Svg(local)
                | ElementNameQuery::MathMl(local)
                | ElementNameQuery::Local(local) => tag == local,
                ElementNameQuery::Expanded(_, local) => local == tag,
            }
        };
        // Only element creation and element cloning attach the tag component.
        matches_local
            && match query {
                ElementNameQuery::Html(_) => stored_namespace(node) == Namespace::Html,
                ElementNameQuery::Svg(_) => stored_namespace(node) == Namespace::Svg,
                ElementNameQuery::MathMl(_) => stored_namespace(node) == Namespace::MathMl,
                ElementNameQuery::Expanded(uri, _) => {
                    uri.is_some_and(|uri| uri == stored_namespace(node).uri())
                }
                ElementNameQuery::Local(_) => true,
            }
    }

    /// The one of `names` that is the exact local name of `entity`, if that is an
    /// HTML element. For a question with more than one answer. It reads the name once,
    /// and the namespace only of an element that has one of the names.
    #[must_use]
    pub fn html_name_among<'a>(&self, entity: Entity, names: &[&'a str]) -> Option<&'a str> {
        let name = {
            let tag = self.world.get::<&crate::TagType>(entity).ok()?;
            names.iter().copied().find(|&name| name == tag.0)?
        };
        self.is_html_namespace(entity).then_some(name)
    }

    /// HTML tag-name predicate: returns `true` iff `entity` is an
    /// `<base>` element (HTML §4.2.3).  Used by event consumers (e.g.
    /// `BaseUrlMaintainer` in `elidex-dom-api`) to filter
    /// `MutationEvent::AttributeChange` events to `<base>.href`
    /// writes only.
    ///
    /// Small HTML-spec knowledge kept in elidex-ecs, following the
    /// `shadow.rs` tag-whitelist precedent (`VALID_SHADOW_HOST_TAGS` and
    /// `is_valid_shadow_host`) per the layering mandate (small HTML
    /// predicates in elidex-ecs are OK; large algorithms hoist to
    /// elidex-dom-api).
    #[must_use]
    pub fn is_base_element(&self, entity: Entity) -> bool {
        // WHATWG HTML §4.2.3 restricts `<base>` to the HTML namespace, so
        // a foreign `<base>` (SVG / MathML) is not the document base.
        self.matches_element_name(entity, ElementNameQuery::Html("base"))
    }

    /// The first `<base>` element of `document` with an `href` attribute, in tree order
    /// (HTML §2.4.3 *document base URL* step 1).
    ///
    /// The contents of a `<template>` are a tree of their own; a child of the
    /// `<template>` element itself counts.
    #[must_use]
    pub fn first_base_with_href(&self, document: Entity) -> Option<Entity> {
        self.light_tree_steps(document).find_map(|step| match step {
            super::LightTreeStep::Enter(node)
                if self.is_base_element(node) && self.has_attribute(node, "href") =>
            {
                Some(node)
            }
            _ => None,
        })
    }

    /// HTML tag-name predicate: returns `true` iff `entity` is a
    /// `<template>` element (HTML §4.12.3). Its parsed content is in the template
    /// contents fragment, which no walk of the document reaches; a node appended to
    /// the element itself is a child of it like any other.
    #[must_use]
    pub fn is_template_element(&self, entity: Entity) -> bool {
        self.matches_element_name(entity, ElementNameQuery::Html("template"))
    }

    /// The [`Namespace`] of an element entity.
    ///
    /// Returns the element's explicit [`Namespace`] component if present,
    /// otherwise [`Namespace::Html`] — the default-by-absence sentinel
    /// (most elements are HTML, so the component marks only the foreign
    /// exception).  For non-element entities the value is meaningless;
    /// callers gate on [`is_element`](Self::is_element) first, as
    /// [`Self::is_html_namespace`](Self::is_html_namespace) does.
    #[must_use]
    pub fn namespace_of(&self, entity: Entity) -> Namespace {
        self.world
            .entity(entity)
            .map_or(Namespace::Html, stored_namespace)
    }

    /// Returns `true` if the entity is an element node (its `NodeKind` is `Element`).
    #[must_use]
    pub fn is_element(&self, entity: Entity) -> bool {
        matches!(self.node_kind(entity), Some(NodeKind::Element))
    }

    /// Returns the `NodeKind` of an entity, if it has one.
    #[must_use]
    pub fn node_kind(&self, entity: Entity) -> Option<NodeKind> {
        self.world.get::<&NodeKind>(entity).ok().map(|k| *k)
    }

    /// Returns `true` if the entity is a `DocumentFragment` node — and is **not**
    /// a [`ShadowRoot`](crate::ShadowRoot).
    ///
    /// The canonical brand-check for the kind whose children are *expanded* into
    /// the tree by the WHATWG DOM §4.2.3 "insert" algorithm (step 1) rather than
    /// the node itself being linked (mirrors [`is_element`](Self::is_element)).
    ///
    /// **ShadowRoot exclusion**: a shadow root is spawned with
    /// [`NodeKind::DocumentFragment`] (it
    /// inherits the `DocumentFragment` interface per DOM), but it is **not** an
    /// expandable fragment — it must never be moved/expanded into a tree (it
    /// violates the ShadowRoot non-move invariant + §4.2.3 host-including-ancestor
    /// handling). Excluding it here keeps every shared apply-layer entry point
    /// (`apply_*` / `DomApiHandler`, not just the VM `node_proto` frontend guard)
    /// from treating a shadow root as a fragment.
    #[must_use]
    pub fn is_document_fragment(&self, entity: Entity) -> bool {
        matches!(self.node_kind(entity), Some(NodeKind::DocumentFragment))
            && !self.is_shadow_root(entity)
    }

    /// Whether `entity` is a `DocumentType` node (reads its [`NodeKind`]).
    #[must_use]
    pub fn is_document_type(&self, entity: Entity) -> bool {
        matches!(self.node_kind(entity), Some(NodeKind::DocumentType))
    }

    /// Whether `entity` is an element in the HTML namespace.
    ///
    /// `true` iff `entity` is an element AND its [`namespace_of`] is
    /// [`Namespace::Html`] (the default-by-absence case — most elements
    /// carry no [`Namespace`] component). Foreign (SVG / MathML) elements
    /// created via [`create_element_ns`](Self::create_element_ns) return
    /// `false`; non-elements return `false` (defensive).
    ///
    /// The canonical HTML-namespace gate for predicates that the HTML
    /// spec restricts to HTML elements (e.g. [`is_base_element`](Self::is_base_element),
    /// HTML §4.2.3).
    ///
    /// [`namespace_of`]: Self::namespace_of
    #[must_use]
    pub fn is_html_namespace(&self, entity: Entity) -> bool {
        self.is_element(entity) && self.namespace_of(entity) == Namespace::Html
    }
}

#[cfg(test)]
mod projection_tests {
    use super::{node_name, DomString, ExpandedNameRef, NameUnits, Namespace, NamespaceRef};

    #[test]
    fn exact_output_keeps_unpaired_units_and_null_namespace_distinct() {
        let uri = DomString::from_units(vec![0xd800]);
        let local = DomString::from_units(vec![97, 0xdc00]);
        let name = ExpandedNameRef {
            namespace: NamespaceRef::Other(Some(&uri)),
            local: NameUnits::Dom(&local),
        };
        let mut out = Vec::new();
        name.uri().unwrap().append_to(&mut out);
        name.local.append_to(&mut out);
        assert_eq!(out, [0xd800, 97, 0xdc00]);
        assert_eq!(node_name(name), local);
        assert!(ExpandedNameRef {
            namespace: NamespaceRef::Other(None),
            ..name
        }
        .uri()
        .is_none());
        let html = ExpandedNameRef {
            namespace: NamespaceRef::Known(Namespace::Html),
            ..name
        };
        assert_eq!(node_name(html), DomString::from_units(vec![65, 0xdc00]));
    }
}
