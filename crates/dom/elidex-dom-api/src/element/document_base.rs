//! Base URL maintenance for `<base>` elements.
//!
//! Owns 2-layer ECS state per WHATWG HTML §2.4.3 (Document base
//! URLs) + §4.2.3 (The base element), and the writer of a Document's
//! [`AboutBaseUrl`] (HTML §3.1.1), which the fallback base URL reads:
//!
//! - **Layer 1**: per-element [`BaseFrozenUrl`] component on each
//!   `<base>` (frozen URL invariant per HTML §4.2.3 "set the frozen
//!   base URL" algorithm).
//! - **Layer 2**: per-document [`DocumentBaseUrl`] derived cache
//!   (HTML §2.4.3 first `<base>` rule).
//!
//! [`BaseUrlMaintainer`] is the [`MutationEvent`] consumer that
//! maintains both layers, composed by `elidex_js::vm::consumer_dispatcher::ConsumerDispatcher`.

use elidex_ecs::{
    about_blank_url, AboutBaseUrl, BaseFrozenUrl, DocumentBaseUrl, DocumentCspList, EcsDom,
    EncodingParsedUrl, Entity, MutationEvent, NodeKind, UrlEnvironment,
};
use elidex_plugin::CspList;
use url::Url;

use crate::subtree_walk::walk_inclusive;

/// Compute the frozen base URL per WHATWG HTML §4.2.3 "set the
/// frozen base URL" algorithm:
///
/// 1. Let urlRecord be the result of encoding-parsing `href` in `environment`,
///    which holds the fallback base URL and the document's encoding.
/// 2. Step 3 — if any of three disjuncts holds, set the frozen base
///    URL to the fallback and return:
///    - 3.1: urlRecord is failure (parse error)
///    - 3.2: urlRecord's scheme is `data` or `javascript`
///    - 3.3: `Is base allowed for Document?` returns "Blocked"
/// 3. Otherwise set the frozen base URL to urlRecord and return.
///
/// Without `policies`, the CSP list of the document, every base is allowed.
#[must_use]
fn compute_frozen_url(href: &str, environment: &UrlEnvironment, policies: Option<&CspList>) -> Url {
    let form = if url::Url::parse(href).is_ok() {
        "absolute"
    } else {
        "relative"
    };
    elidex_plugin::tally::count("base", form);
    environment
        .parse(href)
        .ok()
        .map(EncodingParsedUrl::into_url)
        .filter(|url| !matches!(url.scheme(), "data" | "javascript"))
        .filter(|url| policies.is_none_or(|policies| policies.allows_base(url)))
        .unwrap_or_else(|| environment.base().clone())
}

/// On the `<base>` element whose [`BaseFrozenUrl`] is the value of
/// [`finish_parsed_document`]. Every other write of a frozen base URL takes it away.
struct BaseFrozenAtParse;

/// The frozen base URL of a `<base>` element of `doc` with this `href` (HTML §4.2.3).
fn frozen_url(
    dom: &EcsDom,
    doc: Option<Entity>,
    href: &elidex_plugin::DomString,
    fallback: &Url,
) -> Url {
    let policies = doc.and_then(|doc| dom.world().get::<&DocumentCspList>(doc).ok());
    let encoding = doc.map_or_else(Default::default, |doc| dom.document_encoding(doc));
    let environment = UrlEnvironment::new(fallback.clone(), encoding);
    let policies = policies.as_ref().map(|p| &p.0);
    compute_frozen_url(&href.to_scalar(), &environment, policies)
}

/// Freeze the base URL of `base`, whose node document is `doc` and whose `href` is
/// `href`, against `fallback`, at a time other than the parse.
fn freeze_base(
    dom: &mut EcsDom,
    doc: Option<Entity>,
    base: Entity,
    href: &elidex_plugin::DomString,
    fallback: &Url,
) {
    let frozen = frozen_url(dom, doc, href, fallback);
    let _ = dom.world_mut().insert_one(base, BaseFrozenUrl(frozen));
    let _ = dom.world_mut().remove_one::<BaseFrozenAtParse>(base);
}

/// The fallback base URL of `doc` (HTML §2.4.3): its [`AboutBaseUrl`], or
/// [`about_blank_url`] for a Document without one.
#[must_use]
pub(crate) fn fallback_base_url(dom: &EcsDom, doc: Entity) -> Url {
    dom.world()
        .get::<&AboutBaseUrl>(doc)
        .map_or_else(|_| about_blank_url(), |c| c.0.clone())
}

/// Reader for `document.baseURI`, `<a>.href` resolution, and
/// `node.baseURI`.  Returns the cached [`DocumentBaseUrl`] (O(1) hit)
/// — populated eagerly at [`EcsDom::create_document_root`] and
/// maintained by [`BaseUrlMaintainer`].
///
/// Returns the fallback base URL (`fallback_base_url`) of a `doc` that carries
/// no [`DocumentBaseUrl`], such as a clone of a Document.
#[must_use]
pub fn document_base_url(dom: &EcsDom, doc: Entity) -> Url {
    dom.world()
        .get::<&DocumentBaseUrl>(doc)
        .map_or_else(|_| fallback_base_url(dom, doc), |c| c.0.clone())
}

/// The API base URL of a Window whose associated Document is `doc`, whose URL
/// is `document_url` (HTML §7.2.2.6), and the base URL that such a Document
/// hands to a frame it makes (HTML §7.4.2.2 *navigate* step 6.4).
///
/// It is the document base URL, except that a Document without an
/// [`AboutBaseUrl`] gives `document_url` where that is an `about:` URL: the
/// fallback of such a Document is `about:blank` rather than its URL, and a
/// relative `<base href>` is frozen against that fallback.
#[must_use]
pub fn api_base_url(dom: &EcsDom, doc: Entity, document_url: &Url) -> Url {
    let base = document_base_url(dom, doc);
    if base.scheme() != "about" || dom.world().get::<&AboutBaseUrl>(doc).is_ok() {
        base
    } else {
        document_url.clone()
    }
}

/// What *encoding-parse a URL* (HTML §2.4.2) takes from a Window whose associated
/// Document is `doc`, whose URL is `document_url`: [`api_base_url`] and the encoding of
/// the Document.
#[must_use]
pub fn url_environment(dom: &EcsDom, doc: Entity, document_url: &Url) -> UrlEnvironment {
    let base = api_base_url(dom, doc, document_url);
    UrlEnvironment::new(base, dom.document_encoding(doc))
}

/// The document base URL of `node`'s node document (HTML §2.4.3);
/// [`about_blank_url`] for a node without one.
#[must_use]
pub(crate) fn node_document_base_url(dom: &EcsDom, node: Entity) -> Url {
    dom.node_document(node)
        .map_or_else(about_blank_url, |doc| document_base_url(dom, doc))
}

/// Walk a subtree of `doc` and attach [`BaseFrozenUrl`] to each `<base>`
/// element with an `href` attribute, except to one that has it where `keep`.
/// Returns `true` iff the subtree has such a `<base>` — caller uses this to skip the
/// downstream `recompute_document_base` when the subtree contained
/// no `<base>` (the common case for typical pages).
///
/// The contents of a `<template>` are a tree of their own (HTML §4.12.3), which
/// this walk does not enter. A child of the `<template>` element itself is in the
/// document's tree like any other.
fn attach_frozen_urls_in_subtree(
    dom: &mut EcsDom,
    doc: Option<Entity>,
    root: Entity,
    fallback: &Url,
    keep: bool,
) -> bool {
    let mut targets: Vec<(Entity, elidex_plugin::DomString)> = Vec::new();
    walk_inclusive(dom, root, |node| {
        if dom.is_base_element(node) {
            if let Some(href) = dom.get_attribute(node, "href") {
                targets.push((node, href));
            }
        }
    });
    let any = !targets.is_empty();
    for (node, href) in targets {
        if keep && dom.world().get::<&BaseFrozenUrl>(node).is_ok() {
            continue;
        }
        freeze_base(dom, doc, node, &href, fallback);
    }
    any
}

/// The step after the parse of `doc`, which every parse of a page's document goes
/// through once, before a script of it is prepared or a resource is fetched: give it
/// its about base URL (HTML §3.1.1), enforce the policies of its `<meta>` elements
/// (HTML §4.2.5) and freeze its first `<base>` element with an `href` attribute
/// (HTML §4.2.3 *set the frozen base URL*) against the about base URL, or against
/// `document_url`, the URL of `doc`, without one.
///
/// The tree order stands for the time at which the parser inserts an element: the
/// `<base>` is checked against the policies before it, and the later ones apply to
/// what is frozen afterwards.
///
/// The later `<base>` elements are not frozen here: the document base URL does not
/// read them (HTML §2.4.3). Without a `<base href>` and an about base URL no base URL
/// is written.
pub fn finish_parsed_document(
    dom: &mut EcsDom,
    doc: Entity,
    about_base_url: Option<Url>,
    document_url: &Url,
) {
    let first = dom.first_base_with_href(doc);
    debug_assert!(
        first.is_none_or(|base| dom.world().get::<&BaseFrozenUrl>(base).is_err()),
        "the first <base> is frozen once, against this fallback"
    );
    let fallback = about_base_url.as_ref().unwrap_or(document_url).clone();
    if let Some(url) = about_base_url {
        let _ = dom.world_mut().insert_one(doc, AboutBaseUrl(url));
        derive_document_base(dom, doc, None, &fallback);
    }
    let head = dom
        .first_child_with_tag(doc, "html")
        .and_then(|html| dom.first_child_with_tag(html, "head"));
    let head_children = head.map_or_else(Vec::new, |head| dom.children(head));
    // The child of the head that is the `<base>` or holds it. One that is not in the
    // head comes after it.
    let holder = std::iter::successors(first, |&node| dom.get_parent(node))
        .take(dom.world().len() as usize)
        .find(|&node| dom.get_parent(node) == head);
    let before = head_children
        .iter()
        .position(|&child| Some(child) == holder)
        .unwrap_or(head_children.len());
    let (before, after) = head_children.split_at(before);
    add_meta_policies(dom, doc, before);
    if let Some(first) = first {
        let href = dom.get_attribute(first, "href").unwrap_or_default();
        let frozen = frozen_url(dom, Some(doc), &href, &fallback);
        let value = (BaseFrozenUrl(frozen), BaseFrozenAtParse);
        let _ = dom.world_mut().insert(first, value);
        derive_document_base(dom, doc, Some(first), &fallback);
    }
    add_meta_policies(dom, doc, after);
}

/// Add the policy of each `<meta>` element in the content security policy state
/// among `head_children` to the CSP list of `doc` (HTML §4.2.5).
fn add_meta_policies(dom: &EcsDom, doc: Entity, head_children: &[Entity]) {
    let Ok(mut policies) = dom.world().get::<&mut DocumentCspList>(doc) else {
        return;
    };
    for &meta in head_children {
        let is_policy = dom.matches_element_name(meta, elidex_ecs::ElementNameQuery::Html("meta"))
            && dom.with_attribute(meta, "http-equiv", |state| {
                state.is_some_and(|state| {
                    state
                        .to_scalar()
                        .eq_ignore_ascii_case("content-security-policy")
                })
            });
        if let Some(content) = is_policy
            .then(|| dom.get_attribute(meta, "content"))
            .flatten()
        {
            policies.0.add_meta_policy(&content.to_scalar());
        }
    }
}

/// Freeze the `<base>` element of `doc` that has the value of [`finish_parsed_document`]
/// again, against [`fallback_base_url`], unless it is `first`.
///
/// That value belongs to its element for as long as it is the first one. Every other
/// element has the value that this one gets here, so none of them is written.
fn end_parse_value(dom: &mut EcsDom, doc: Entity, first: Option<Entity>) {
    let former = dom
        .world()
        .query::<(Entity, &BaseFrozenAtParse)>()
        .iter()
        .map(|(entity, _)| entity)
        .find(|&entity| Some(entity) != first && dom.node_document(entity) == Some(doc));
    let Some(former) = former else {
        return;
    };
    if let Some(href) = dom.get_attribute(former, "href") {
        let fallback = fallback_base_url(dom, doc);
        freeze_base(dom, Some(doc), former, &href, &fallback);
    }
}

/// A mutation of `doc` may have changed which `<base href>` is the first one:
/// take the value of the parse from one that no longer is, and derive the
/// [`DocumentBaseUrl`].
fn recompute_document_base(dom: &mut EcsDom, doc: Entity, fallback: &Url) {
    let first = dom.first_base_with_href(doc);
    end_parse_value(dom, doc, first);
    derive_document_base(dom, doc, first, fallback);
}

/// Write the [`DocumentBaseUrl`] of `doc` (WHATWG HTML §2.4.3): the frozen URL of
/// `first`, its first `<base>` element with an `href` attribute, or `fallback`
/// without one. Does not write a value that is there.
///
/// `fallback` is the fallback base URL. The live-page [`BaseUrlMaintainer`] arms
/// pass [`fallback_base_url`]; the inert-`DOMParser` path passes the CALLER
/// document's URL (HTML §8.5.1 step 3 — the new Document's URL is the caller's),
/// so a `<base>`-less parsed document resolves relative URLs against the calling
/// page, not `about:blank`.
fn derive_document_base(dom: &mut EcsDom, doc: Entity, first: Option<Entity>, fallback: &Url) {
    let new_url = match first {
        Some(base) => dom
            .world()
            .get::<&BaseFrozenUrl>(base)
            .ok()
            .map_or_else(|| fallback.clone(), |c| c.0.clone()),
        None => fallback.clone(),
    };
    let unchanged = dom
        .world()
        .get::<&DocumentBaseUrl>(doc)
        .is_ok_and(|c| c.0 == new_url);
    if unchanged {
        return;
    }
    let _ = dom.world_mut().insert_one(doc, DocumentBaseUrl(new_url));
}

/// Initialize the 2-layer base URL state for an ARBITRARY document
/// entity `doc` from its current subtree — the document-scoped
/// primitive shared by the bind path ([`BaseUrlMaintainer::
/// initialize_from_tree`], which calls this with the bound `document`)
/// and any out-of-band tree population that bypasses the live
/// [`MutationEvent`] dispatcher (e.g. an inert `DOMParser` document
/// built with the dispatcher suppressed — HTML §8.5.1).
///
/// Attaches [`BaseFrozenUrl`] to every `<base href>` reachable from
/// `doc` that has none (resolving each relative `href` against `fallback`) and derives
/// `doc`'s [`DocumentBaseUrl`] from the first such element in tree order
/// (HTML §2.4.3), or from `fallback` itself when the document has no
/// `<base href>`. The bind path passes `fallback_base_url`; the
/// inert-`DOMParser` path passes the
/// CALLER document's URL (HTML §8.5.1 step 3 — the new Document's URL is
/// the caller's). Sharing one finalizer keeps the eager-init path and
/// the live-mutation path in agreement (one-issue-one-way: a single
/// base-url finalizer, not a per-call-site reimplementation).
/// Idempotent — re-running on an already-initialized subtree is a no-op
/// (each `<base href>` already carries [`BaseFrozenUrl`];
/// [`DocumentBaseUrl`] is not written again).
pub fn initialize_base_url_for_document(dom: &mut EcsDom, doc: Entity, fallback: &Url) {
    let _ = attach_frozen_urls_in_subtree(dom, Some(doc), doc, fallback, true);
    let first = dom.first_base_with_href(doc);
    derive_document_base(dom, doc, first, fallback);
}

/// Returns `true` iff `entity`'s tree root is a **`Document`** — i.e.
/// `entity` lives in some document's light tree (the bound page
/// document OR a `DOMParser`-created document), not inside a shadow
/// tree and not in a detached fragment.  Used by the
/// [`BaseUrlMaintainer`] arms to short-circuit mutations that cannot
/// legitimately change any document's base URL:
///
///   * **shadow-tree-internal** mutations — per WHATWG HTML §2.4.3 a
///     `<base>` inside a shadow tree must not affect the host
///     document's base URL; `find_tree_root` (non-composed) returns the
///     `ShadowRoot`, not a `Document`, so this filters them out.
///   * **detached-fragment** mutations (a `<base>` inside a
///     `createDocumentFragment()` / `<template>` content / unattached
///     subtree) — there is no document whose base URL to maintain, and
///     a stray recompute must not reach any document's base.
///
/// Keyed on "is the tree root a `Document`" rather than "is the tree
/// root THE page `document_root`" so a `DOMParser` document — a second
/// live light-tree `Document` in the same `EcsDom` — keeps its OWN base
/// URL maintained as `<base>` elements are inserted / mutated / removed
/// after `parseFromString`; the arms then route by the mutation's node
/// document (`EcsDom::node_document`, HTML §4.2.3 *set the frozen base URL*
/// step 1), so each document maintains its own base (Codex R5).
///
/// Mutations in a shadow tree are dispatched here.  Without this guard
/// the maintainer would (a) walk the shadow subtree in `attach_frozen_urls_in_subtree`, (b) attach
/// `BaseFrozenUrl` to shadow-internal `<base>` elements (which then
/// silently leak resolved URLs through `<base>.href` getter for
/// those receivers), and (c) burn cycles in a `recompute` that
/// `children_iter` would harmlessly skip — all wasted work for a
/// codepath that cannot legitimately change a document base URL.
fn in_document_light_tree(dom: &EcsDom, entity: Entity) -> bool {
    matches!(
        dom.node_kind(dom.find_tree_root(entity)),
        Some(NodeKind::Document)
    )
}

/// [`MutationEvent`] consumer maintaining the 2-layer base URL state.
///
/// Plain unit struct (no state) — all state lives in the
/// [`BaseFrozenUrl`] and [`DocumentBaseUrl`] ECS components on
/// entities. Composed as a typed field of
/// `elidex_js::vm::consumer_dispatcher::ConsumerDispatcher`.
pub struct BaseUrlMaintainer;

impl BaseUrlMaintainer {
    /// Initialize the 2-layer base URL state from the current DOM
    /// tree.  Required when the tree was populated BEFORE the
    /// dispatcher was installed (e.g. parser-created `<base href>`
    /// prior to first `Vm::bind`): pre-bind nodes never went through
    /// [`MutationEvent::Insert`] dispatch, so [`BaseFrozenUrl`] was
    /// not attached, except to the one that [`finish_parsed_document`] froze, which
    /// keeps its value.  The fallback is `fallback_base_url`.  Without this
    /// initialization a document whose first `<base>` the parse did not freeze
    /// answers with the fallback until a subsequent mutation fires, and removing
    /// a `<base>` without a [`BaseFrozenUrl`] does not trigger recompute.
    ///
    /// Idempotent: re-running on an already-initialized tree is a
    /// no-op (each `<base href>` already has [`BaseFrozenUrl`], and
    /// [`DocumentBaseUrl`] is not written again).  Keyed on the bound `document` (not
    /// `document_root()`), matching the Insert / AttributeChange / Remove
    /// arms.  Invoked by `ConsumerDispatcher::initialize_consumers` from the
    /// bind path.
    pub fn initialize_from_tree(&mut self, dom: &mut EcsDom, document: Entity) {
        if !dom.contains(document) {
            return;
        }
        // Delegate to the document-scoped primitive so the bind path and
        // the out-of-band population path (inert `DOMParser` document)
        // share ONE base-url finalizer (one-issue-one-way).
        let fallback = fallback_base_url(dom, document);
        initialize_base_url_for_document(dom, document, &fallback);
    }

    /// Single-method dispatch entry invoked by
    /// `elidex_js::vm::consumer_dispatcher::ConsumerDispatcher`.  Maintains both layers in
    /// response to Insert / Remove / AttributeChange events.
    pub fn handle(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        match *event {
            MutationEvent::Insert { node, .. } => {
                // Shadow-tree carve-out: skip work for mutations
                // landing inside a shadow tree — see [`in_document_light_tree`].
                if !in_document_light_tree(dom, node) {
                    return;
                }
                // HTML §4.2.3 *set the frozen base URL* step 1: "Let document
                // be element's node document" (`None` → no document to
                // maintain).
                let doc = dom.node_document(node);
                let fallback = doc.map_or_else(about_blank_url, |doc| fallback_base_url(dom, doc));
                let attached = attach_frozen_urls_in_subtree(dom, doc, node, &fallback, false);
                // Short-circuit: inserting a subtree with no
                // qualifying `<base href>` cannot change which
                // `<base href>` is first-in-tree-order (HTML §2.4.3
                // step 1 — "first base element ... that has an href
                // attribute, in tree order").  Inserting non-`<base>`
                // nodes adds nothing to the candidate set, so the
                // current first-base remains first regardless of
                // insertion position.  Holds even when the document
                // already has other `<base href>` elements.
                if !attached {
                    return;
                }
                if let Some(doc) = doc {
                    recompute_document_base(dom, doc, &fallback);
                }
            }
            MutationEvent::Remove {
                parent,
                descendants,
                ..
            } => {
                // Shadow-tree carve-out: skip when the removal
                // happened inside a shadow tree.  `parent` is the
                // former parent (still alive); its tree root tells
                // us where the mutation was.  See
                // [`in_document_light_tree`].
                if !in_document_light_tree(dom, parent) {
                    return;
                }
                // ECS hygiene + precise recompute trigger: track
                // whether any removed `<base>` actually carried
                // [`BaseFrozenUrl`] (the marker for "had a valid
                // href" — set by `attach_frozen_urls_in_subtree`).
                // Detach the component from any such removed entity
                // so it doesn't linger on the orphan.
                let mut removed_a_qualifying_base = false;
                for &n in descendants {
                    if !dom.is_base_element(n) {
                        continue;
                    }
                    let _ = dom.world_mut().remove_one::<BaseFrozenAtParse>(n);
                    if dom.world_mut().remove_one::<BaseFrozenUrl>(n).is_ok() {
                        removed_a_qualifying_base = true;
                    }
                }
                // Short-circuit: removing nodes that include no
                // qualifying `<base href>` cannot change the first-
                // in-tree-order selection (symmetric to the Insert
                // arm's reasoning).  `<base>` elements without href,
                // and any other removed nodes, are filtered out by
                // the `BaseFrozenUrl` presence check above.
                if !removed_a_qualifying_base {
                    return;
                }
                // Route through `parent`'s node document: `node` has
                // already been detached, and `parent` (a Document is its
                // own node document) is in the document the removed
                // subtree belonged to.
                if let Some(doc) = dom.node_document(parent) {
                    let fallback = fallback_base_url(dom, doc);
                    recompute_document_base(dom, doc, &fallback);
                }
            }
            MutationEvent::AttributeChange { node, name, .. } => {
                // HTML §4.2.3 freezes again when the `href` changes.
                if name != "href" {
                    return;
                }
                // Shadow-tree carve-out FIRST (cheapest check, and
                // applies regardless of element kind): a `<base>`
                // inside a shadow tree must not affect the document
                // base URL.  See [`in_document_light_tree`].
                if !in_document_light_tree(dom, node) {
                    return;
                }
                if !dom.is_base_element(node) {
                    return;
                }
                // HTML §4.2.3 *set the frozen base URL* step 1: "Let document
                // be element's node document" (`None` → no document to
                // maintain).
                let doc = dom.node_document(node);
                let fallback = doc.map_or_else(about_blank_url, |doc| fallback_base_url(dom, doc));
                if let Some(href) = dom.get_attribute(node, "href") {
                    freeze_base(dom, doc, node, &href, &fallback);
                } else {
                    let _ = dom.world_mut().remove_one::<BaseFrozenUrl>(node);
                    let _ = dom.world_mut().remove_one::<BaseFrozenAtParse>(node);
                }
                if let Some(doc) = doc {
                    recompute_document_base(dom, doc, &fallback);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment(base: Url) -> UrlEnvironment {
        UrlEnvironment::new(base, elidex_ecs::DocumentEncoding::default())
    }

    #[test]
    fn compute_frozen_url_returns_parsed_url_when_valid() {
        let url = compute_frozen_url(
            "https://example.com/page",
            &environment(about_blank_url()),
            None,
        );
        assert_eq!(url.as_str(), "https://example.com/page");
    }

    #[test]
    fn compute_frozen_url_returns_fallback_on_data_scheme() {
        let url = compute_frozen_url(
            "data:text/plain,hello",
            &environment(about_blank_url()),
            None,
        );
        assert_eq!(url, about_blank_url());
    }

    #[test]
    fn compute_frozen_url_returns_fallback_on_javascript_scheme() {
        let url = compute_frozen_url("javascript:alert(1)", &environment(about_blank_url()), None);
        assert_eq!(url, about_blank_url());
    }

    #[test]
    fn compute_frozen_url_resolves_relative_against_fallback() {
        let base = Url::parse("https://example.com/page/").unwrap();
        let url = compute_frozen_url("sub/path", &environment(base), None);
        assert_eq!(url.as_str(), "https://example.com/page/sub/path");
    }

    #[test]
    fn a_parse_without_a_base_writes_nothing() {
        use elidex_ecs::{Attributes, EcsDom};
        let page = Url::parse("https://page.example/dir/page").unwrap();
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(doc);
        let base = dom.create_element_with_owner("base", Attributes::default(), owner);
        assert!(dom.append_child(doc, base));
        finish_parsed_document(&mut dom, doc, None, &page);
        assert_eq!(document_base_url(&dom, doc), about_blank_url());

        assert!(dom.set_attribute(base, "href", "b/").did_set);
        finish_parsed_document(&mut dom, doc, None, &page);
        let frozen = Url::parse("https://page.example/dir/b/").unwrap();
        assert_eq!(document_base_url(&dom, doc), frozen);
        BaseUrlMaintainer.initialize_from_tree(&mut dom, doc);
        assert_eq!(document_base_url(&dom, doc), frozen);
    }

    #[test]
    fn a_bind_writes_no_frozen_url_that_is_there() {
        use elidex_ecs::{Attributes, EcsDom};
        let page = Url::parse("https://page.example/dir/page").unwrap();
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(doc);
        let [first, second] = ["b/", "c/"].map(|href| {
            let mut attributes = Attributes::default();
            attributes.set("href", href);
            let base = dom.create_element_with_owner("base", attributes, owner);
            assert!(dom.append_child(doc, base));
            base
        });
        finish_parsed_document(&mut dom, doc, None, &page);
        let written = BaseFrozenUrl(Url::parse("https://written.example/").unwrap());
        dom.world_mut().insert_one(second, written.clone()).unwrap();
        for _ in 0..2 {
            BaseUrlMaintainer.initialize_from_tree(&mut dom, doc);
            let url_of = |base| dom.world().get::<&BaseFrozenUrl>(base).unwrap().0.clone();
            assert_eq!(url_of(first), page.join("b/").unwrap());
            assert_eq!(url_of(second), written.0);
        }
    }

    /// Another first `<base>` takes the value of the parse from the one before, and no
    /// change of the tree writes a third one.
    #[test]
    fn a_new_first_base_writes_only_the_former_one() {
        use elidex_ecs::{Attributes, EcsDom};
        let page = Url::parse("https://page.example/dir/page").unwrap();
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(doc);
        let make = |dom: &mut EcsDom, href: &str| {
            let mut attributes = Attributes::default();
            attributes.set("href", href);
            dom.create_element_with_owner("base", attributes, owner)
        };
        let insert_event = |node, index| MutationEvent::Insert {
            node,
            parent: doc,
            index,
            was_connected: false,
        };
        let [first, second] = ["b/", "c/"].map(|href| {
            let base = make(&mut dom, href);
            assert!(dom.append_child(doc, base));
            base
        });
        finish_parsed_document(&mut dom, doc, None, &page);
        let written = Url::parse("https://written.example/").unwrap();
        let value = BaseFrozenUrl(written.clone());
        dom.world_mut().insert_one(second, value).unwrap();
        let url_of =
            |dom: &EcsDom, base| dom.world().get::<&BaseFrozenUrl>(base).unwrap().0.clone();

        let last = make(&mut dom, "d/");
        assert!(dom.append_child(doc, last));
        BaseUrlMaintainer.handle(&insert_event(last, 2), &mut dom);
        assert_eq!(url_of(&dom, first), page.join("b/").unwrap());
        assert_eq!(url_of(&dom, second), written);

        let new_first = make(&mut dom, "https://first.example/");
        assert!(dom.insert_before(doc, new_first, first));
        BaseUrlMaintainer.handle(&insert_event(new_first, 0), &mut dom);
        assert_eq!(url_of(&dom, first), about_blank_url());
        assert_eq!(url_of(&dom, second), written);
        assert_eq!(
            document_base_url(&dom, doc).as_str(),
            "https://first.example/"
        );
    }

    #[test]
    fn a_cloned_document_keeps_its_about_base_url() {
        use elidex_ecs::EcsDom;
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let base = Url::parse("https://creator.example/dir/page").unwrap();
        finish_parsed_document(&mut dom, doc, Some(base.clone()), &about_blank_url());
        assert_eq!(document_base_url(&dom, doc), base);

        let copy = dom
            .clone_node_shallow(doc, dom.node_document_for_new_nodes(doc))
            .expect("a Document clones");
        assert_eq!(document_base_url(&dom, copy), base);
    }

    #[test]
    fn api_base_url_gives_the_document_url_only_without_an_about_base_url() {
        use elidex_ecs::{Attributes, EcsDom};
        let document_url = Url::parse("https://page.example/dir/page").unwrap();
        let blank_base = |dom: &mut EcsDom, doc: Entity| {
            let owner = dom.node_document_for_new_nodes(doc);
            let base = dom.create_element_with_owner("base", Attributes::default(), owner);
            assert!(dom.set_attribute(base, "href", "about:blank").did_set);
            assert!(dom.append_child(doc, base));
        };

        let mut dom = EcsDom::new();
        let about = dom.create_document_root();
        blank_base(&mut dom, about);
        let creator = Url::parse("https://creator.example/").unwrap();
        finish_parsed_document(&mut dom, about, Some(creator), &about_blank_url());
        assert_eq!(api_base_url(&dom, about, &document_url), about_blank_url());

        let loaded = dom.create_document_node();
        blank_base(&mut dom, loaded);
        initialize_base_url_for_document(&mut dom, loaded, &about_blank_url());
        assert_eq!(api_base_url(&dom, loaded, &document_url), document_url);
    }

    #[test]
    fn recompute_walks_from_doc_param_not_cached_root() {
        // Regression for R3: `recompute_document_base(dom, doc)` must
        // walk from `doc` itself, NOT from `dom.document_root()`.
        // Old formulation would pick up a `<base href>` reachable from
        // the cached root and write its URL onto `doc` even when `doc`
        // is a different / detached subtree — write/walk mismatch.
        use elidex_ecs::{Attributes, EcsDom};
        let mut dom = EcsDom::new();
        let doc_root = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        assert!(dom.append_child(doc_root, body));

        // Attach a `<base href>` reachable from the cached root.  The
        // `BaseFrozenUrl` is hand-attached because no dispatcher is
        // installed in this raw-ECS test fixture.
        let base = dom.create_element_ownerless_fixture("base", Attributes::default());
        assert!(
            dom.set_attribute(base, "href", "https://outer.example/")
                .did_set
        );
        assert!(dom.append_child(body, base));
        let outer = Url::parse("https://outer.example/").unwrap();
        dom.world_mut()
            .insert_one(base, BaseFrozenUrl(outer.clone()))
            .expect("attach BaseFrozenUrl on test base element");

        // A separate, detached "would-be document" entity with NO base
        // in its (empty) subtree.
        let alt_doc = dom.create_element_ownerless_fixture("html", Attributes::default());

        // Walk must originate at `alt_doc` — empty subtree → fallback.
        recompute_document_base(&mut dom, alt_doc, &about_blank_url());
        let recorded = dom
            .world()
            .get::<&DocumentBaseUrl>(alt_doc)
            .expect("recompute writes DocumentBaseUrl to its `doc` param")
            .0
            .clone();
        assert_eq!(
            recorded,
            about_blank_url(),
            "recompute_document_base must walk from its `doc` param \
             (alt_doc here), not from dom.document_root() — otherwise \
             outer.example would leak in via the cached-root walk",
        );

        // Sanity: recomputing for `doc_root` (which IS the cached root)
        // still picks up `<base href>` correctly.
        recompute_document_base(&mut dom, doc_root, &about_blank_url());
        let doc_root_url = dom
            .world()
            .get::<&DocumentBaseUrl>(doc_root)
            .expect("recompute writes DocumentBaseUrl to doc_root")
            .0
            .clone();
        assert_eq!(doc_root_url, outer);
    }

    #[test]
    fn remove_arm_routes_to_owning_document_not_page_root() {
        // Codex R5 follow-on (adversarial completeness check): the Remove arm
        // anchors on `parent`, which IS a `Document` when a second live
        // document's (e.g. a `DOMParser` document) `documentElement`-level
        // subtree is removed. `EcsDom::owner_document` returns `None` for a
        // `Document` receiver, so an `.or_else(document_root)` fallback
        // mis-routed the recompute to the PAGE root — leaving the second
        // document's `DocumentBaseUrl` stale. `EcsDom::node_document` resolves a
        // `Document` anchor to itself, so the recompute lands on the right
        // document and the page base is untouched.
        use elidex_ecs::{Attributes, EcsDom};
        let mut dom = EcsDom::new();
        let page = dom.create_document_root();

        // A second live Document with a `<base href>` (mirrors a DOMParser doc).
        let doc = dom.create_document_node();
        let html = dom.create_element_ownerless_fixture("html", Attributes::default());
        assert!(dom.append_child(doc, html));
        let base = dom.create_element_ownerless_fixture("base", Attributes::default());
        assert!(
            dom.set_attribute(base, "href", "https://throwaway.example/x/")
                .did_set
        );
        assert!(dom.append_child(html, base));
        initialize_base_url_for_document(&mut dom, doc, &about_blank_url());
        initialize_base_url_for_document(&mut dom, page, &about_blank_url());
        let page_base_before = document_base_url(&dom, page);
        assert_eq!(
            document_base_url(&dom, doc).as_str(),
            "https://throwaway.example/x/"
        );

        // Remove the `documentElement` subtree: the former `parent` is `doc`
        // itself (a `Document`). Detach first (fire-before-despawn), then fire.
        let descendants = [html, base];
        assert!(dom.remove_child(doc, html));
        BaseUrlMaintainer.handle(
            &MutationEvent::Remove {
                node: html,
                parent: doc,
                removed_index: 0,
                descendants: &descendants,
                was_connected: true,
            },
            &mut dom,
        );

        // `doc` recomputed to the fallback (its only `<base>` is gone) — i.e.
        // the recompute routed to `doc`, NOT to the page root (which would
        // strand `doc` at the stale throwaway URL).
        assert_eq!(
            document_base_url(&dom, doc),
            about_blank_url(),
            "Remove arm must route the recompute to the owning Document, not document_root",
        );
        // The page base must be untouched by a second document's removal.
        assert_eq!(
            document_base_url(&dom, page),
            page_base_before,
            "removing a second document's subtree must not clobber the page base",
        );
    }

    /// The CSP list with the document root and the step after the parse, for a page
    /// at `https://page.example/dir/page` with these children of the head, each a tag
    /// name and its attributes. Returns the document and the children.
    fn finished(
        dom: &mut EcsDom,
        head_children: &[(&str, &[(&str, &str)])],
    ) -> (Entity, Vec<Entity>) {
        use elidex_ecs::Attributes;
        let page = Url::parse("https://page.example/dir/page").unwrap();
        let doc = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(doc);
        let origin = elidex_plugin::SecurityOrigin::from_url(&page);
        dom.world_mut()
            .insert_one(doc, DocumentCspList(CspList::new(origin)))
            .unwrap();
        let mut add = |parent, tag: &str, attributes| {
            let element = dom.create_element_with_owner(tag, attributes, owner);
            assert!(dom.append_child(parent, element));
            element
        };
        let html = add(doc, "html", Attributes::default());
        let head = add(html, "head", Attributes::default());
        let children = head_children
            .iter()
            .map(|(tag, pairs)| {
                let mut attributes = Attributes::default();
                for (name, value) in *pairs {
                    attributes.set(*name, *value);
                }
                add(head, tag, attributes)
            })
            .collect();
        finish_parsed_document(dom, doc, None, &page);
        (doc, children)
    }

    const CSP: (&str, &str) = ("http-equiv", "Content-Security-Policy");

    #[test]
    fn the_first_base_is_checked_against_the_policies_before_it() {
        const NONE: (&str, &[(&str, &str)]) = ("meta", &[CSP, ("content", "base-uri 'none'")]);
        const BASE: (&str, &[(&str, &str)]) = ("base", &[("href", "https://b.example/")]);
        for (children, expected) in [
            ([NONE, BASE], "https://page.example/dir/page"),
            ([BASE, NONE], "https://b.example/"),
        ] {
            let mut dom = EcsDom::new();
            let (doc, elements) = finished(&mut dom, &children);
            assert_eq!(document_base_url(&dom, doc).as_str(), expected);

            // A later write is checked against both.
            let base = elements.into_iter().find(|&e| dom.is_base_element(e));
            let base = base.unwrap();
            assert!(
                dom.set_attribute(base, "href", "https://c.example/")
                    .did_set
            );
            BaseUrlMaintainer.handle(
                &MutationEvent::AttributeChange {
                    node: base,
                    name: &"href".into(),
                    old_value: None,
                    new_value: Some(&"https://c.example/".into()),
                },
                &mut dom,
            );
            let frozen = dom.world().get::<&BaseFrozenUrl>(base).unwrap().0.clone();
            assert_eq!(frozen, about_blank_url());
        }
    }

    #[test]
    fn a_refused_first_base_is_still_the_first_one() {
        let mut dom = EcsDom::new();
        let (doc, _) = finished(
            &mut dom,
            &[
                ("meta", &[CSP, ("content", "base-uri https://b.example")]),
                ("base", &[("href", "https://a.example/")]),
                ("base", &[("href", "https://b.example/")]),
            ],
        );
        let page = "https://page.example/dir/page";
        assert_eq!(document_base_url(&dom, doc).as_str(), page);
        BaseUrlMaintainer.initialize_from_tree(&mut dom, doc);
        assert_eq!(document_base_url(&dom, doc).as_str(), page);
    }

    #[test]
    fn only_a_meta_in_the_policy_state_with_content_adds_a_policy() {
        let none = ("content", "base-uri 'none'");
        for attributes in [
            &[CSP][..],
            &[CSP, ("content", "")],
            &[("http-equiv", "refresh"), none],
            &[("name", "content-security-policy"), none],
        ] {
            let mut dom = EcsDom::new();
            let base: (&str, &[_]) = ("base", &[("href", "/b/")]);
            let (doc, _) = finished(&mut dom, &[("meta", attributes), base]);
            assert_eq!(
                document_base_url(&dom, doc).as_str(),
                "https://page.example/b/",
                "{attributes:?}"
            );
        }
    }
}
