//! DOM §4.5 adoption and node-document propagation.

use std::collections::HashMap;

use super::super::mutation_event::{AdoptedContents, MutationEvent};
use super::{EcsDom, TemplateContentsWalk};
use crate::components::{AttrEntityCache, ShadowRoot};
use crate::NodeKind;
use hecs::Entity;

impl EcsDom {
    /// WHATWG DOM §4.5 *adopt* (`#concept-node-adopt`) `node` into `document`.
    ///
    /// Step 1: oldDocument = `node`'s node document. Step 2: if `node` has a
    /// parent, remove it (firing [`MutationEvent::Remove`] on the old parent).
    /// Step 3, when `document` is not oldDocument, for each
    /// shadow-including inclusive descendant: 3.1 its node document becomes
    /// `document`; 3.3.1 so does that of each of its attributes (the Attr
    /// entities materialized in its [`AttrEntityCache`]); 3.4 the adopting
    /// steps — a `<template>`'s contents are adopted into the *appropriate
    /// template contents owner document* of `document` (HTML §4.12.3 template
    /// *adopting steps* 1–2: the walk visits them,
    /// [`TemplateContentsWalk::Include`], each fragment a nested adopt with
    /// its own pair, or skipped when its documents already agree). Steps 3.2
    /// and 3.3.2 (custom element registries) are not modelled; for 3.3.3
    /// (`adoptedCallback`) the walk fires one [`MutationEvent::Adopt`]
    /// carrying the root's pair and the contents segments, which the
    /// custom-element consumer turns into the reactions.
    ///
    /// A node without a node document (oldDocument `None`, no spec
    /// counterpart) is re-homed silently. A destroyed `node` or a `document`
    /// that is not a live Document is a no-op.
    ///
    /// `node` must be a Node and not a Document: every caller has already
    /// rejected a Document (DOM *ensure pre-insert validity* step 4 before an
    /// insertion; `adoptNode`'s step-1 `NotSupportedError` is its caller's),
    /// and only Nodes carry a node document (a Window / Worker entity is never
    /// stamped), so this is a debug assertion, not a check.
    pub fn adopt(&mut self, node: Entity, document: Entity) -> bool {
        if !self.contains(node) || !self.is_live_document(document) {
            return false;
        }
        debug_assert!(
            self.node_kind(node)
                .is_some_and(|kind| kind.is_node() && kind != NodeKind::Document),
            "adopt: only a non-Document Node can be adopted (callers reject the rest first)"
        );
        self.adopt_into(node, Some(document))
    }

    /// *Adopt* inside the primitives (DOM §4.2.3 *insert* step 7.1, *replace*
    /// step 6): the target is parent's node document through
    /// [`Self::node_document_for_new_nodes`] (the HTML §13.4 fragment-parse
    /// root redirects to the context's document). The removal always runs;
    /// the walk runs only when the target is `Some` and differs from the
    /// child's node document, so a parent without a node document leaves the
    /// child's stamp as it is.
    pub(super) fn adopt_for_insert(&mut self, child: Entity, parent: Entity) -> bool {
        let target = self.node_document_for_new_nodes(parent).document();
        self.adopt_into(child, target)
    }

    /// *Adopt* steps 1–3 shared by [`Self::adopt`] and the primitives: read
    /// oldDocument, remove `node`, then walk iff `target` is `Some` and differs, and
    /// fire [`MutationEvent::Adopt`] iff the root's pair is `Some` — after
    /// the walk and before returning to the primitive, so before its link
    /// and [`MutationEvent::Insert`].
    ///
    /// `target` is a live Document when `Some`, so comparing the raw stamp is
    /// the same test as comparing `node_document` (a dead stamp differs too);
    /// removal does not touch the stamp. The root's pair is
    /// `(node_document(node), document)`: a node without a live node document
    /// is re-homed silently (no event; every segment under it is `None`).
    fn adopt_into(&mut self, node: Entity, target: Option<Entity>) -> bool {
        let rehome = target.is_some() && self.get_associated_document(node) != target;
        if rehome && self.read_rel(node, |_| true) && self.verified_subtree(node).is_none() {
            self.invalidate_world_projections();
            return false;
        }
        if !self.admit_move_source(node) {
            return false;
        }
        if let Some(parent) = self.get_parent(node) {
            if !self.remove_child(parent, node) {
                return false;
            }
            if self.get_parent(node).is_some()
                || !self.contains(node)
                || (rehome && self.verified_subtree(node).is_none())
            {
                self.invalidate_world_projections();
                return false;
            }
        }
        let Some(document) = target else {
            return true;
        };
        if self.get_associated_document(node) == Some(document) {
            return true;
        }
        let documents = self.node_document(node).map(|old| (old, document));
        let contents = self.adopt_walk(node, document, documents.is_some());
        if documents.is_some() {
            self.dispatch_event(&MutationEvent::Adopt {
                node,
                documents,
                contents: &contents,
            });
        }
        true
    }

    /// *Adopt* step 3 (3.1, 3.3.1, 3.4): stamp `root`, every
    /// shadow-including descendant and every template's contents, and the
    /// Attr entities each visited element has materialized. Uncapped in depth
    /// and breadth. Returns the contents segments in walk order.
    ///
    /// Each contents fragment the walk reaches is the root of a nested
    /// *adopt* (HTML §4.12.3 template *adopting steps* 1–2): its `old` is its
    /// own node document, read here before the walk writes it, and `new` is
    /// the *appropriate template contents owner document* of `document`
    /// ([`Self::appropriate_template_contents_owner_document`], created on
    /// first use; computed once per walk, and only by a walk that reaches a
    /// contents fragment). Every node whose innermost contents fragment is
    /// live is stamped with that `new`; the root's own segment (the root, its
    /// shadow-including descendants outside contents) keeps `document`, even
    /// when the root is itself a contents fragment (`X.adoptNode(tpl.content)`
    /// adopts it into X). The fragment is **skipped** — no stamp on it or on
    /// any node whose innermost contents fragment is skipped, no Attr
    /// re-home, no segment — when `old == new` (the nested adopt's step 3
    /// guard) or its template's innermost contents fragment is skipped.
    /// Otherwise it records a segment whose pair is `None` when `old` is
    /// `None` or the template lies in a `None` segment (`root_pair` false
    /// for the root's own segment).
    ///
    /// A node's innermost segment is carried down the walk: the walk visits a
    /// node after its parent (a shadow root after its host, a contents
    /// fragment right after its template), so each node reads its parent's
    /// segment, with no capped ancestor climb.
    fn adopt_walk(
        &mut self,
        root: Entity,
        document: Entity,
        root_pair: bool,
    ) -> Vec<AdoptedContents> {
        #[cfg(any(test, feature = "fixtures"))]
        {
            self.adopt_walks += 1;
        }
        let mut nodes: Vec<Entity> = Vec::new();
        self.for_each_uncapped_shadow_inclusive(root, TemplateContentsWalk::Include, &mut |e| {
            nodes.push(e);
        });
        // The contents fragments the walk reaches, each with its template.
        // The root is excluded: it is never a contents segment, so no
        // fragment overwrites it. This guards against a contents cycle
        // (`tpl.content.appendChild(tpl)`), which the pre-insert validator
        // accepts today: the template contents' host is not modelled
        // (`#11-template-contents-host-link`), so
        // `is_host_including_ancestor_or_self` does not climb from a contents
        // fragment to its template. Without the guard, adopting such a
        // fragment would record the root as its own template's segment.
        let templates: HashMap<Entity, Entity> = nodes
            .iter()
            .filter_map(|&n| {
                self.template_contents_fragment(n)
                    .filter(|&f| f != root)
                    .map(|f| (f, n))
            })
            .collect();
        // No template reached: every node is in the root's segment, so stamp
        // them all with no segment bookkeeping (an empty `collect` does not
        // allocate).
        if templates.is_empty() {
            for node in nodes {
                self.stamp_node_and_attrs(node, document);
            }
            return Vec::new();
        }
        // HTML §4.12.3 template *adopting steps* 1: the contents' document.
        let contents_document = self.appropriate_template_contents_owner_document(document);
        let root_segment = Segment::Live {
            pair: root_pair,
            document,
        };
        let mut segment_of: HashMap<Entity, Segment> = HashMap::with_capacity(nodes.len());
        let mut contents: Vec<AdoptedContents> = Vec::new();
        for node in nodes {
            let segment = if node == root {
                root_segment
            } else if let Some(&template) = templates.get(&node) {
                let template_segment = segment_of.get(&template).copied();
                let old = self.node_document(node);
                match template_segment {
                    Some(Segment::Live { pair, .. }) if old != Some(contents_document) => {
                        let documents = old.filter(|_| pair).map(|old| (old, contents_document));
                        contents.push(AdoptedContents {
                            fragment: node,
                            documents,
                        });
                        Segment::Live {
                            pair: documents.is_some(),
                            document: contents_document,
                        }
                    }
                    _ => Segment::Skipped,
                }
            } else {
                self.walk_parent(node)
                    .and_then(|parent| segment_of.get(&parent).copied())
                    .unwrap_or(root_segment)
            };
            segment_of.insert(node, segment);
            if let Segment::Live { document, .. } = segment {
                self.stamp_node_and_attrs(node, document);
            }
        }
        contents
    }

    /// The node the adopt walk reached `node` from: its parent, or a shadow
    /// root's host.
    fn walk_parent(&self, node: Entity) -> Option<Entity> {
        self.get_parent(node)
            .or_else(|| self.world.get::<&ShadowRoot>(node).ok().map(|sr| sr.host))
    }

    /// Stamp `node` and the Attr entities it has materialized with
    /// `document` (*adopt* steps 3.1 and 3.3.1).
    fn stamp_node_and_attrs(&mut self, node: Entity, document: Entity) {
        if self.get_associated_document(node) != Some(document) {
            self.release_images(node);
        }
        let _ = self.set_associated_document(node, document);
        let attrs: Vec<Entity> = self
            .world
            .get::<&AttrEntityCache>(node)
            .map(|cache| cache.entries.values().copied().collect())
            .unwrap_or_default();
        for attr in attrs {
            let _ = self.set_associated_document(attr, document);
        }
    }

    /// How many times the *adopt* walk has run on this DOM (C0b's walk
    /// counter): a link whose child already carries the target document does
    /// not walk. Test-only, like the fixture creators.
    #[cfg(any(test, feature = "fixtures"))]
    #[must_use]
    pub fn adopt_walk_count(&self) -> u64 {
        self.adopt_walks
    }
}

/// A node's innermost adopt segment, as the walk sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Segment {
    /// The root's segment or a recorded one: `pair` is whether its pair is
    /// `Some`, `document` the document its nodes are stamped with (the
    /// root's: the adopt's target; a contents segment's: the target's inert
    /// template document).
    Live { pair: bool, document: Entity },
    /// A skipped contents fragment: its nodes are left as they are.
    Skipped,
}
