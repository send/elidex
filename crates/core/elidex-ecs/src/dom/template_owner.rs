//! The inert template contents owner document (WHATWG HTML §4.12.3 *The
//! template element*, `#the-template-element`): the one rule that computes a
//! template's contents' node document, the predicate that reads its marker,
//! and its lifetime hook.
//!
//! The *associated inert template document* of a Document D is a Document
//! entity I linked from D by [`AssociatedInertTemplateDocument`] and marked
//! [`InertTemplateDocument`], which identifies D in return. Destruction
//! retires the pair before either generation can be reused.

use hecs::Entity;

use super::{EcsDom, NewNodeOwner};
use crate::components::{
    AssociatedInertTemplateDocument, InertTemplateDocument, NodeKind, TemplateContents,
};

impl EcsDom {
    /// HTML §4.12.3 establishing steps 1–3: give `template` its associated
    /// **template contents** `DocumentFragment`, returning the fragment entity.
    ///
    /// Spawns a fresh detached [`NodeKind::DocumentFragment`] and forward-links
    /// it via a template contents component on `template`. Every
    /// `<template>`-element creation site (both parser tiers, `createElement`,
    /// and the clone post-pass) routes through this single helper so the
    /// fragment / linkage / owner-document semantics stay identical across
    /// tiers (the One-issue-one-way cross-tier consistency anchor) — only the
    /// *redirect plumbing* (strict `template_content_targets` map vs tolerant
    /// `template_contents` recursion) differs.
    ///
    /// `owner_doc` carries the template's node document. Step 1 maps it through
    /// [`Self::appropriate_template_contents_owner_document`] here, the one
    /// place a contents' node document is computed; step 2 creates the fragment
    /// with that node document and host; step 3 links it. A `None` owner (a
    /// documentless context, an orphan clone) gives an orphan fragment. The
    /// parser tiers and `createElement` pass
    /// [`node_document_for_new_nodes(template)`](Self::node_document_for_new_nodes),
    /// the clone post-pass the document its copy was made with.
    pub fn attach_template_contents(
        &mut self,
        template: Entity,
        owner_doc: NewNodeOwner,
    ) -> Entity {
        assert!(
            self.is_template_element(template),
            "contents require a live template"
        );
        if let Some(fragment) = self.template_contents_fragment(template) {
            return fragment;
        }
        let owner = owner_doc.document().map_or(owner_doc, |document| {
            let inert = self.appropriate_template_contents_owner_document(document);
            self.node_document_for_new_nodes(inert)
        });
        let fragment = self.create_document_fragment_with_owner(owner);
        let _ = self
            .world
            .insert_one(template, TemplateContents { fragment });
        self.world
            .insert_one(fragment, crate::components::TemplateHost(template))
            .expect("fresh contents fragment");
        fragment
    }

    /// The content `DocumentFragment` linked to `template` by
    /// [`attach_template_contents`](Self::attach_template_contents), or `None`
    /// if `template` is not a `<template>` element with associated content.
    #[must_use]
    pub fn template_contents_fragment(&self, template: Entity) -> Option<Entity> {
        self.world
            .get::<&TemplateContents>(template)
            .ok()
            .map(|t| t.fragment)
    }

    /// WHATWG HTML §4.12.3 *appropriate template contents owner document*
    /// (`#appropriate-template-contents-owner-document`), steps 1–2, of the
    /// Document `document`.
    ///
    /// Step 1: if `document` is not a Document created by this algorithm
    /// (without the inert document marker), it gets its *associated inert
    /// template document*, created on first use: step 1.1.1 creates a new
    /// Document (browsing context null) and marks it, step 1.1.3 links it from
    /// `document`; step 1.2 sets `document` to it. Step 1.1.2 ("if document is
    /// an HTML document, mark newDocument as an HTML document also") holds by
    /// construction: every elidex Document is an HTML document (no XML
    /// Document kind exists), so the new one is too, with no flag to set. A
    /// future XML Document kind (`#11-domparser-xml-real-parsing`) makes it a
    /// copy of that flag. Step 2: return `document`.
    ///
    /// Idempotent over the pair: `f(D) = f(I) = I`, so a caller may pass either.
    /// Step 1.1.1 creates the new Document "given document's relevant realm";
    /// elidex has one realm per `EcsDom`.
    pub fn appropriate_template_contents_owner_document(&mut self, document: Entity) -> Entity {
        debug_assert!(
            self.is_live_document(document),
            "appropriate_template_contents_owner_document: `document` must be a live Document"
        );
        if self.is_inert_template_document(document) {
            return document;
        }
        if let Ok(link) = self.world.get::<&AssociatedInertTemplateDocument>(document) {
            let inert = link.0;
            debug_assert!(
                self.is_live_document(inert)
                    && self.world.get::<&InertTemplateDocument>(inert).is_ok(),
                "the associated inert template document is a live marked Document \
                 (destroyed only with its document)"
            );
            return inert;
        }
        let inert = self.create_document_node();
        let _ = self
            .world
            .insert_one(inert, InertTemplateDocument(document));
        let _ = self
            .world
            .insert_one(document, AssociatedInertTemplateDocument(inert));
        inert
    }

    /// Whether `document` is a Document "created by" HTML §4.12.3's
    /// *appropriate template contents owner document* algorithm (step 1.1.1),
    /// i.e. an inert template document.
    #[must_use]
    pub fn is_inert_template_document(&self, document: Entity) -> bool {
        matches!(self.node_kind(document), Some(NodeKind::Document))
            && self.world.get::<&InertTemplateDocument>(document).is_ok()
    }

    pub(super) fn release_inert_association(&mut self, entity: Entity, inert: Option<Entity>) {
        if let Some(inert) = inert {
            let _ = self.world.remove_one::<InertTemplateDocument>(inert);
        }
        if let Ok(InertTemplateDocument(owner)) =
            self.world.remove_one::<InertTemplateDocument>(entity)
        {
            let _ = self
                .world
                .remove_one::<AssociatedInertTemplateDocument>(owner);
            self.rev_version(owner);
            self.invalidate_projection_source(owner);
        }
    }

    /// The lifetime hook of [`Self::destroy_entity`]: the inert template
    /// document linked from `entity`, which is destroyed with it. No spec
    /// counterpart (the spec's lifetime is garbage collection).
    pub(super) fn linked_inert_template_document(&self, entity: Entity) -> Option<Entity> {
        self.world
            .get::<&AssociatedInertTemplateDocument>(entity)
            .ok()
            .map(|link| link.0)
    }
}
