//! Node cloning methods for [`EcsDom`] (WHATWG DOM §4.4 "Interface
//! Node", "clone a node" / "clone a single node").
//!
//! Split from [`super::tree`] to keep both files below the 1000-line
//! convention (cleanup tranche 2).  The cloning surface is a
//! self-contained subgroup of `EcsDom` methods:
//!
//! - [`EcsDom::clone_subtree`] — recursive deep clone (`cloneNode(true)`)
//! - [`EcsDom::clone_node_shallow`] — shallow clone (`cloneNode(false)`)
//!
//! # Per-component clone policy
//!
//! The copy-set below is a *deliberate enumeration*, not an accident
//! of history: every component attachable to a DOM-node entity has an
//! assigned clone policy so a newly added component cannot silently
//! drift out of cloning (the failure mode that once lost `Namespace`).
//!
//! | Policy | Components | Rationale |
//! |---|---|---|
//! | payload copy | `TagType`, `TextContent`, `CommentData`, `DocTypeData`, `Attributes` | per-`NodeKind` payload |
//! | intrinsic copy | `Namespace` | "clone a single node" step 2.4 passes the source namespace to *create an element*; sparse-by-absence, so only foreign elements carry it |
//! | copy (cloning steps) | `AboutBaseUrl` | HTML §3.1.1, the cloning steps for Document nodes: the copy's about base URL is the node's |
//! | copy | `DocumentEncoding`, `DocumentKind`, `DocumentContentType` | DOM §4.4, "clone a single node", Document steps |
//! | partial copy | `ScriptState` | HTML §4.12.1.1 *cloning steps* for script elements: only *already started* is taken over |
//! | derived re-derive | `IframeData` | a pure function of `Attributes` (`IframeData::from_attributes`), so the clone re-derives it from the *cloned* attributes (presence preserved from src) — consistent by construction even if the source component were stale against its attributes (a verbatim copy would otherwise make the inserted clone load a stale URL). The attribute→component direction is now reconciled at the `EcsDom::set_attribute` / mutation-flush seam (`reconcile_attribute_derived_components`), which closed the `IframeData` half of `#11-derived-component-attr-maintenance`; the clone re-derive stays correct independently |
//! | derived copy (src-parity) | `InlineStyle` | lazily materialized from `attrs("style")` via the canonical `elidex_css::parse_inline_style` on first CSSOM access (not at parse); every CSSOM mutator syncs component→attribute (`sync_to_attribute`), so in that direction copying preserves parity without re-running the CSS parser per cloned element. The attribute→component direction reconciles via the `EcsDom::set_attribute` / `remove_attribute` chokepoint, which drops the cached `InlineStyle` on a generic `setAttribute("style", …)` / `removeAttribute("style")` so the next CSSOM read rehydrates from `attrs("style")` (this closed the `InlineStyle` half of slot `#11-derived-component-attr-maintenance`; the `IframeData` row above covers the other half, now also closed at the same chokepoint seam). Copied *together with* `Attributes`; CSSOM read handlers treat an absent `InlineStyle` as an empty declaration block, so the copy is load-bearing for `.style.*` reads on clones |
//! | identity-propagate + state-reset | `CustomElementState` (elidex-custom-elements) | the *is value* slot must propagate but the state always resets to `Undefined`; the type is not nameable from this crate (inverse cargo edge), so the engine-indep clone algorithm in `elidex-dom-api::node_methods::clone` performs it over the src↔dst pairs this module exposes |
//! | non-copy + relink (cloning steps) | `TemplateContents` | HTML §4.12.3 cloning steps: a `<template>` clone gets its own **fresh** content fragment (never the source's — a verbatim copy would alias), populated only when the clone-children flag is set. The shallow cloner deliberately omits `TemplateContents`; the engine-indep `elidex-dom-api::node_methods::clone` post-pass calls `EcsDom::attach_template_contents` on every cloned template (off the src↔dst pairs, like the shadow row) and deep-clones the source fragment's children into it per the pair's own subtree flag (`deep \|\| d != cloned`, D-5 (ii)), not the call's `deep` alone |
//! | non-copy + re-derive + overlay (cloning steps) | `FormControlState` (elidex-form) | DOM §4.4 "clone a node" step 3 runs the *cloning steps* other specs define for the node; HTML §4.10.5 `<input>` / §4.10.11 `<textarea>` define theirs as a live-state copy (input: value / dirty value flag / checkedness / dirty checkedness flag / indeterminateness; textarea: raw value / dirty value flag). Out of the copy-set — the type is not nameable from this crate (inverse cargo edge, like `CustomElementState`) — so `FormControlReconciler`'s `SubtreeCreated` arm (elidex-form), for the cause `Clone`, performs it over the src↔dst pairs this module exposes: it re-runs the canonical single-entity init (`create_form_control_state`, the same path the insert-time reconciler takes, so the clone's attribute-derived fields stay single-sourced), then overlays the propagated fields on top. Its worklist is the transient `ClonedFrom` marker the dom-api cloner attaches off those same pairs (row below), swept across the clone's template-inclusive shadow-inclusive descendants. **Implemented**: it runs from `FormControlReconciler`'s `MutationEvent::SubtreeCreated` arm, dispatched before the cloner entry returns, so a never-inserted detached clone already reads correctly; slot `#11-clone-cloning-steps-event` stays closed. |
//! | transient non-copy (swept in-pass) | `ClonedFrom` (elidex-dom-api) | the clone-provenance marker that drives the row above: the dom-api post-pass attaches it to each `<input>` / `<textarea>` clone (tag-gated, so a large deep clone does not spray one onto every node), recording the src→dst link across the clone, to the `SubtreeCreated` arm, and that arm resolves and removes it within the *same* synchronous clone operation. Scratch provenance, never state, so it must stay out of the copy-set: a src→dst link is a fact about one clone operation, and a nested or subsequent clone of a still-marked entity must not inherit it. Harmless even when a non-consuming caller (dom-api's own clone unit tests) leaves one behind — `source` is a generation-carrying `Entity`, so a stale marker resolves to a `FormControlState` miss rather than a mis-aliased source, and the marker despawns with its entity |
//! | deliberate non-copy | `LabelIndex` (elidex-form-core) | The control and label entities belong to the original tree. The clone builds its own index on the first labels getter. |
//! | deliberate non-copy | `CustomValidityMessage` (elidex-form-core) | No cloning steps (HTML §4.10.5 `<input>`, §4.10.11 `<textarea>`) copy the custom validity error message. |
//! | deliberate non-copy | `DocumentImages`, `ImageRef`, `BackgroundImages` | A clone has no pending work, decoded entries or bindings in the source document. |
//! | deliberate non-copy | `EventListeners`, `HandlerAttrsProcessed` and `PreBindHandlerAttrsProcessed` (elidex-script-session ECS components — a clone is a new origin, unprocessed: it runs the creation-time event-handler attribute processing itself, and a cloned Document has had no first bind, see `clone_subtree`'s Document branch; WHATWG DOM §4.4 Interface Node, *clone a single node* step 2.5 appends the attributes at the clone's own creation), `ElementState`, `FocusValueSnapshot` (elidex-form — the first-focus value and the user-change mark of the *current* focus session are transient interaction state, never copied to a clone), `ScrollState`, `WantedScroll`, `IsModalDialog`, `DialogReturnValue`, `OutputDefaultValue`, `OutputValueOverride`, `ImageData`, `BackgroundOwner`, `LinkStylesheet`, `CollectedStylesheet` (elidex-dom-api — the per-owner parsed-sheet cascade cache + `sheet_version` stamp; a clone must re-derive its own via `collect_document_stylesheets`'s version-compare, never inherit the source's parsed `Arc` / stamp), `InlineFlow`, `InlineBoxPieces`, `InlineFragment`, `InlineFlowLine`, `ColumnFlowSlice`, `InColumn`, `ListItemMarker`, `PseudoElementMarker`, `AnonymousTableMarker`, `SlotAssignment`, `ManualNodes`, `ManualSlot`, `AssignedSlotHistory`, `SummarySlots`, `BaseFrozenUrl`, `BaseFrozenAtParse` (elidex-dom-api), `Canvas2dContext` / `CanvasDirty` (elidex-web-canvas) | no *clone a node* step copies these (DOM §4.4 — the only explicitly gated copy is the clonable shadow root, step 6); interaction / loader / layout-derived state is regenerated by its owning system, identity caches must never alias |
//! | deliberate non-copy | `CreatedBeforeBase` | It tells of the parse that made the source. No parser made the clone. |
//! | deliberate non-copy | `SinceLayout` | what style resolution changed on the source since the last layout; the copy has no style output and no box yet |
//! | deliberate non-copy (Document) | `AssociatedInertTemplateDocument`, `InertTemplateDocument` | DOM §4.4 *clone a single node* step 5's Document branch (5.1–5.3) copies no associated inert template document (HTML §4.12.3): a cloned Document is "not created by" the *appropriate template contents owner document* algorithm and gets its own inert document on first need, and a clone of an inert document is an ordinary Document |
//! | deliberate non-copy (Document) | `UsesDocumentBase` | Only the clone’s own cascade can establish a dependency on its base URL. |
//! | deliberate non-copy (Document) | `TopLevelCreationUrl`, `SrcdocReferrerSource` | a clone of a Document has no browsing context, so it has no top-level creation URL and is not an iframe `srcdoc` document |
//! | deliberate non-copy (Document) | `DocumentCspList` | a clone of a Document is made by no navigation, so no policy container is determined for it |
//! | out-of-domain | `DocumentBaseUrl` | `DocumentBaseUrl` is Document-entity state owned by `BaseUrlMaintainer` |
//! | structural | `TreeRelation` (fresh), `NodeKind` (copy), `AssociatedDocument` (the cloner's `NewNodeOwner` document, threaded via `propagate_doc`), `ShadowRoot` / `ShadowHost` (never copied — the dom-api shadow-honor pass replicates clonable shadow roots per spec step 6) | existing semantics |
//!
//! All clone helpers share the WHATWG §4.4 invariants: the returned
//! root is a fresh orphan (no parent / sibling links into the
//! source), `ShadowRoot` / `ShadowHost` components are not copied,
//! and `EventListeners` — an ECS component owned by
//! `elidex-script-session` — is not copied either: no *clone a node*
//! step copies the listener list (the algorithm only gates shadow
//! replication explicitly, step 6).

use crate::components::{
    AboutBaseUrl, AssociatedDocument, Attributes, CommentData, DocTypeData, IframeData,
    InlineStyle, Namespace, NodeKind, TagType, TextContent, TreeRelation,
};
use crate::{DocumentEncoding, ScriptState};
use hecs::{Entity, EntityBuilder};

use super::{EcsDom, NewNodeOwner};

impl EcsDom {
    // ---- Node cloning (WHATWG DOM §4.4) ----

    /// Recursively clone `src` and its descendants, returning the
    /// new root entity (WHATWG DOM §4.4 "clone a node").
    ///
    /// Every `(source, clone)` entity pair — the root included — is
    /// pushed onto `pairs` (root first, then descendants in traversal
    /// order).  Callers use the mapping for per-pair post-passes that
    /// this crate cannot perform itself: `CustomElementState` identity
    /// propagation, `ClonedFrom` marker attach for the form-control
    /// cloning steps, `<template>` content-fragment replication, and
    /// per-descendant clonable-shadow-root replication (all live in
    /// `elidex-dom-api::node_methods::clone`, see the module-level
    /// clone-policy table).
    ///
    /// Invariants:
    /// - The returned root has default tree links
    ///   (`parent: None`, `prev_sibling: None`, `next_sibling: None`)
    ///   — i.e. the clone is a fresh orphan.
    /// - Descendant tree links mirror the source structure between
    ///   the newly-allocated entities (parent and sibling pointers
    ///   point inside the clone, never into the source subtree).
    /// - `ShadowRoot` / `ShadowHost` components are **not** copied —
    ///   shadow replication is the dom-api shadow-honor pass's job
    ///   (DOM §4.4 clone-a-node step 6).
    /// - `EventListeners` (an ECS component owned by
    ///   `elidex-script-session`) is **not** copied — no clone-a-node
    ///   step copies the listener list.
    ///
    /// Returns `None` when `src` does not exist or is not a node (no
    /// [`NodeKind`]), so a missing source can never alias the original via
    /// the returned handle.  `pairs` is untouched in both cases. A
    /// descendant without a `NodeKind` is not a DOM node and is skipped
    /// (unreachable under the link-time invariant that every tree child
    /// carries a `NodeKind`).
    ///
    /// # WHATWG DOM §4.4 "clone a node" — the clone's node document
    ///
    /// `document` is the spec's *clone a node* "optional document document
    /// (default node's node document)" (`#concept-node-clone`): the caller
    /// passes the clone operation's document as a [`NewNodeOwner`] (from
    /// [`node_document_for_new_nodes`](Self::node_document_for_new_nodes)),
    /// and it is threaded unchanged to every descendant (step 5) — there is
    /// no derive-from-`src` fallback here. The branches:
    ///
    /// - **`src` is a Document** — `document` is ignored: the copy is its own
    ///   node document (a Document's node document is itself), so the copy
    ///   and its descendants are stamped with the copy.
    /// - **otherwise** — the copy and every descendant are stamped with
    ///   `document`; an ownerless `document` (a source without a node
    ///   document) gives an ownerless clone, as for every creator.
    #[must_use = "returns None when src does not exist or is not a node (no NodeKind)"]
    pub fn clone_subtree(
        &mut self,
        src: Entity,
        pairs: &mut Vec<(Entity, Entity)>,
        document: NewNodeOwner,
    ) -> Option<Entity> {
        if !self.contains(src) {
            return None;
        }
        let kind = self.node_kind(src)?;
        let is_document = kind == NodeKind::Document;
        // One scratch builder is shared with the descendant walk so its
        // component buffer is allocated once per deep clone, not once per
        // node.
        let mut builder = EntityBuilder::new();
        let stamp = if is_document {
            None
        } else {
            document.document()
        };
        let root = self.clone_node_shallow_unchecked(src, kind, stamp, &mut builder);
        pairs.push((src, root));
        // A Document copy is its own node document (`node_document` reads it
        // from the kind, no stamp); its descendants are stamped with it.
        let propagate = if is_document { Some(root) } else { stamp };
        self.clone_children_recursive(src, root, propagate, pairs, &mut builder);
        Some(root)
    }

    /// Allocate a new entity carrying the same [`NodeKind`] and core
    /// component data as `src` (attributes for Elements, text/comment
    /// data for CharacterData, doctype fields for DocumentType) with
    /// no descendants and no parent/sibling links.
    ///
    /// Returns `None` when `src` does not exist or is not a node (no
    /// [`NodeKind`]), so a missing source can never alias the original via
    /// the returned handle.  Tree
    /// relations on the clone are left at defaults — the caller
    /// threads the clone into place.  Does **not** copy `ShadowRoot`
    /// or `EventListeners` (see the module-level clone-policy table).
    ///
    /// Use this for `Node.cloneNode(false)` — it avoids the O(size)
    /// cost of cloning the full subtree only to destroy descendants
    /// that `cloneNode(false)` never wanted.
    ///
    /// `document` is *clone a single node*'s "given document" (WHATWG DOM
    /// §4.4, `#clone-a-single-node`): the copy's node document. A Document
    /// source ignores it — the copy is its own node document.
    #[must_use = "returns None when src does not exist or is not a node (no NodeKind)"]
    pub fn clone_node_shallow(&mut self, src: Entity, document: NewNodeOwner) -> Option<Entity> {
        if !self.contains(src) {
            return None;
        }
        // A source without a `NodeKind` is not a DOM node: no clone.
        let kind = self.node_kind(src)?;
        // A Document copy is its own node document (read from its kind).
        let stamp = if kind == NodeKind::Document {
            None
        } else {
            document.document()
        };
        Some(self.clone_node_shallow_unchecked(src, kind, stamp, &mut EntityBuilder::new()))
    }

    /// Unchecked shallow-clone helper: spawns `dst` carrying `src`'s
    /// payload without validating that `src` exists.  Callers must
    /// verify existence first (the public [`clone_node_shallow`]
    /// does exactly that).
    ///
    /// `builder` is caller-supplied scratch space and must be empty on
    /// entry; spawning the built bundle clears it (capacity retained),
    /// so loop callers like [`clone_children_recursive`] amortize the
    /// component-buffer allocation across every node of a deep clone.
    /// `stamp` is the copy's node document, added to the spawn bundle
    /// (validated as a live Document first).
    ///
    /// [`clone_node_shallow`]: Self::clone_node_shallow
    /// [`clone_children_recursive`]: Self::clone_children_recursive
    fn clone_node_shallow_unchecked(
        &mut self,
        src: Entity,
        kind: NodeKind,
        stamp: Option<Entity>,
        builder: &mut EntityBuilder,
    ) -> Entity {
        debug_assert!(
            builder.component_types().next().is_none(),
            "scratch EntityBuilder must be empty on entry"
        );
        // Snapshot the payload under read borrows, then spawn under a
        // mutable borrow.  The optional components accumulate in an
        // `EntityBuilder` so a single `spawn` lands the clone in its
        // final archetype directly — chained `insert_one` calls would
        // migrate the entity through one intermediate archetype per
        // component, re-copying everything inserted so far (quadratic
        // in component count, per node).
        // `.map(|t| (*t).clone())` — `*` dereferences the hecs `Ref`
        // so `clone()` clones the *data* rather than the reference
        // handle (which would keep `self.world` borrowed and block
        // the subsequent `spawn`).
        let tag = if kind == NodeKind::Element {
            self.world.get::<&TagType>(src).ok().map(|t| (*t).clone())
        } else {
            None
        };
        let text = self
            .world
            .get::<&TextContent>(src)
            .ok()
            .map(|t| (*t).clone());
        let comment = self
            .world
            .get::<&CommentData>(src)
            .ok()
            .map(|c| (*c).clone());
        let doc_type = self
            .world
            .get::<&DocTypeData>(src)
            .ok()
            .map(|d| (*d).clone());
        let attrs = self
            .world
            .get::<&Attributes>(src)
            .ok()
            .map(|a| (*a).clone());
        // Intrinsic copy (`Namespace` — "clone a single node" step 2.4
        // passes the source namespace; sparse-by-absence, so only
        // foreign elements carry it), derived copy (`InlineStyle`) and
        // derived re-derive (`IframeData` — presence preserved from
        // src, content rebuilt from the cloned attributes so the
        // attrs↔component pair is consistent by construction; policy
        // rationale in the module doc).  All three are element-only
        // components, so one gate on the TagType probe above lets
        // Text/Comment/DocType nodes (the bulk of a typical subtree)
        // skip the archetype lookups entirely.
        let (namespace, inline_style, iframe_data) = if tag.is_some() {
            (
                self.world.get::<&Namespace>(src).ok().map(|n| *n),
                self.world
                    .get::<&InlineStyle>(src)
                    .ok()
                    .map(|s| (*s).clone()),
                self.world.get::<&IframeData>(src).is_ok().then(|| {
                    attrs
                        .as_ref()
                        .map_or_else(IframeData::default, IframeData::from_attributes)
                }),
            )
        } else {
            (None, None, None)
        };
        // HTML §4.12.1.1, the cloning steps for script elements: a clone of a
        // started script counts as started, and nothing else is copied.
        let script_started = tag.is_some()
            && self
                .world
                .get::<&ScriptState>(src)
                .is_ok_and(|state| state.already_started);
        // The clone copies the facts the source has and invents none:
        // `kind` is the source's own `NodeKind`, read by the caller (a
        // source without one is not cloned; no kind is inferred from
        // payload components).
        builder.add(TreeRelation::default());
        if kind == NodeKind::Document {
            builder.add(super::DocumentVisibility::default());
            self.copy_document_facts(src, builder);
        }
        builder.add(kind);
        if let Some(tag) = tag {
            if self.matches_element_name(src, crate::ElementNameQuery::Html("iframe")) {
                builder.add(super::iframe_connection::IframeConnection::default());
            }
            builder.add(tag);
        }
        if let Some(text) = text {
            builder.add(text);
        }
        if let Some(comment) = comment {
            builder.add(comment);
        }
        if let Some(doc_type) = doc_type {
            builder.add(doc_type);
        }
        if let Some(attrs) = attrs {
            builder.add(attrs);
        }
        if let Some(namespace) = namespace {
            builder.add(namespace);
        }
        if let Some(inline_style) = inline_style {
            builder.add(inline_style);
        }
        if let Some(iframe_data) = iframe_data {
            builder.add(iframe_data);
        }
        if script_started {
            builder.add(ScriptState::started());
        }
        if let Some(doc) = self.validate_owner_document(stamp) {
            builder.add(AssociatedDocument(doc));
        }
        let cloned = self.spawn_with_link_revision(kind, builder.build());
        self.enroll_slot_route(cloned);
        cloned
    }

    /// Add to `builder` what a clone of the Document `src` takes over.
    fn copy_document_facts(&self, src: Entity, builder: &mut EntityBuilder) {
        // DOM §4.4, clone a single node, the step for a Document.
        if let Some(kind) = self.document_kind(src) {
            builder.add(kind);
        }
        if let Ok(mime) = self.world.get::<&crate::DocumentContentType>(src) {
            builder.add((*mime).clone());
        }
        if let Ok(encoding) = self.world.get::<&DocumentEncoding>(src) {
            builder.add(*encoding);
        }
        // HTML §3.1.1, the cloning steps for Document nodes.
        if let Ok(about_base) = self.world.get::<&AboutBaseUrl>(src) {
            builder.add((*about_base).clone());
        }
    }

    /// Clone each child of `src` under `dst`, then every descendant
    /// depth-first.  Uses an explicit `(src_parent, dst_parent)` stack
    /// rather than Rust recursion so trees up to `MAX_ANCESTOR_DEPTH`
    /// (10 000) deep can be cloned without risk of a thread-stack
    /// overflow.  [`ShadowRoot`](crate::ShadowRoot) children are skipped (matches
    /// `children_iter` semantics — the shadow root is not part of
    /// the light tree).  Every cloned `(src, dst)` pair is appended
    /// to `pairs` for the caller's post-passes.
    fn clone_children_recursive(
        &mut self,
        src: Entity,
        dst: Entity,
        propagate_doc: Option<Entity>,
        pairs: &mut Vec<(Entity, Entity)>,
        builder: &mut EntityBuilder,
    ) {
        let mut stack: Vec<(Entity, Entity)> = vec![(src, dst)];
        while let Some((src_parent, dst_parent)) = stack.pop() {
            // Snapshot children before spawning new entities — tree
            // mutations during clone would invalidate
            // `children_iter`'s `next_sibling` reads.
            let kids: Vec<Entity> = self.children(src_parent);
            // Clone each child into the destination, recording the
            // `(src, dst)` pair once in `pairs` — the slice appended
            // this iteration doubles as the stack feed (reversed so
            // the explicit-stack traversal preserves the same
            // left-to-right depth-first ordering the recursive
            // version produced).
            let start = pairs.len();
            for child_src in kids {
                // `kids` was snapshotted from the live tree, so each
                // entry is guaranteed to exist; the unchecked variant
                // skips the redundant `contains` lookup. A child without a
                // `NodeKind` is not a DOM node and is not cloned; this is
                // unreachable under the link-time invariant (`link_node`
                // asserts every tree child carries a `NodeKind`), and
                // debug-asserted here as loudly as there.
                let Some(kind) = self.node_kind(child_src) else {
                    debug_assert!(
                        false,
                        "link-time invariant violated: tree child {child_src:?} has no NodeKind"
                    );
                    continue;
                };
                let child_dst =
                    self.clone_node_shallow_unchecked(child_src, kind, propagate_doc, builder);
                let _ = self.append_child(dst_parent, child_dst);
                pairs.push((child_src, child_dst));
            }
            stack.extend(pairs[start..].iter().rev().copied());
        }
    }
}
