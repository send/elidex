//! Mutation events fired synchronously from `EcsDom` mutation primitives.
//!
//! Replaces the 7-method `MutationHook` trait (D-31 PR) with a single
//! [`MutationEvent`] enum + single-method [`MutationDispatcher`] trait.
//!
//! ## Why event-as-data + single-method dispatch?
//!
//! - **Trait extension cascade (lesson #237) dissolved**: new mutation
//!   kinds are enum variant additions, not new trait methods. Adding
//!   a variant requires the variant declaration + an emit site; the
//!   single trait method's match in each dispatcher impl needs at
//!   most a new arm (or `_ => {}` to ignore).
//! - **ECS-native**: event-as-data, single dispatch method per consumer.
//!   Behavior-pluralization (7 trait methods) → data-pluralization (9
//!   enum variants).
//! - **Synchronous drain at chokepoint**: preserves "next IDL read sees
//!   adjusted state" semantics (LiveRangeBridge / NodeIterator
//!   pre-remove steps correctness; Bevy-style deferred drain would
//!   break this).
//! - **Single `Box<dyn MutationDispatcher>` in `EcsDom`** (NOT a Vec):
//!   typed composer (`elidex_js::vm::consumer_dispatcher::ConsumerDispatcher`) holds all
//!   consumers as typed fields, dispatches in declaration order.
//!   Compile-time-visible ordering, no subscriber-list runtime registry,
//!   monomorphized internal dispatch.
//!
//! ## Re-entry contract
//!
//! Consumers MUST NOT invoke `EcsDom` mutation primitives from within
//! [`MutationDispatcher::dispatch`] — nested dispatch would observe an
//! empty `dispatcher` slot (take-and-restore borrow pattern) and
//! silently no-op. Queue mutations for after-drain via per-consumer
//! deferred-action state if needed.
//!
//! ## Lifetime contract
//!
//! [`MutationEvent`] carries borrows in two variants:
//! [`MutationEvent::AttributeChange`]'s strings, and
//! [`MutationEvent::Adopt`]'s `contents` slice, which borrows the adopt
//! call's local `Vec`. The dispatcher MUST NOT retain these references
//! past the dispatch call. Borrows are released when
//! the chokepoint that fired the event returns.

use elidex_plugin::DomString;
use hecs::Entity;

use crate::EcsDom;

/// Scope of a [`CreationCause::Clone`] event: which of the root's
/// descendants were created by the same DOM §4.4 "clone a node" call.
/// `Subtree`: step 5 ran (subtree true), so the light children and, under
/// step 6.7, the shadow children of a clonable shadow host. `SelfOnly`: step 5
/// did not run; the shadow children were still created when the root is a
/// clonable shadow host (step 6 is not gated on subtree), each with subtree
/// true (step 6.7), so their descendants exist too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloneScope {
    Subtree,
    SelfOnly,
}

/// What created the subtree of a [`MutationEvent::SubtreeCreated`]. Both causes are
/// element creation that appends each attribute to the new element, so both owe the
/// attribute change steps: WHATWG DOM §4.9 *append an attribute* step 4 → *handle
/// attribute changes* step 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreationCause {
    /// One "clone a node" call: WHATWG DOM §4.4 *clone a node* steps 2, 5 and 6.7;
    /// *clone a single node* step 2.6 appends the attributes.
    Clone(CloneScope),
    /// One fragment parse: WHATWG HTML §13.4 *HTML fragment parsing algorithm* steps
    /// 5 to 7; HTML §13.2.6.1 *create an element for a token* step 25 appends the
    /// attributes. Also the build of a `DOMParser` document (HTML §8.5.1
    /// `parseFromString` step 4), which elidex runs as a fragment parse.
    FragmentParse,
}

/// One contents segment of a [`MutationEvent::Adopt`]: a `<template>`'s
/// contents fragment that the adopt walk reached and re-homed, with the pair
/// that fragment's own *adopt* runs with.
///
/// WHATWG DOM §4.5 *adopt* (`#concept-node-adopt`) step 3.4 runs each
/// template's adopting steps inside the per-descendant loop; HTML §4.12.3
/// template *adopting steps* (`#the-template-element`) 1–2 adopt the contents
/// into the *appropriate template contents owner document*
/// (`#appropriate-template-contents-owner-document`) of the template's new
/// node document — a nested *adopt*, whose oldDocument is the contents' own
/// node document, not the root's. `documents` is `(oldDocument, document)`
/// of that nested adopt: `old` read before the walk writes the fragment,
/// `new` the appropriate template contents owner document of the adopt's
/// target (never the target itself), which the walk writes on the fragment
/// and every node of its tree. It is `None` when `old` is `None` (a silent
/// re-home) or the template lies in a `None` segment.
///
/// A fragment whose nested adopt would not run (step 3's guard, "If document
/// is not oldDocument": its `old` equals `new`), or whose template lies in
/// such a fragment, has no segment: the walk leaves it and its nodes as they
/// are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdoptedContents {
    /// The template's contents `DocumentFragment`.
    pub fragment: Entity,
    /// The nested adopt's `(oldDocument, document)`, or `None`.
    pub documents: Option<(Entity, Entity)>,
}

/// One mutation event delivered to the dispatcher.
///
/// ## Spec coverage (variant → WHATWG section)
///
/// - [`Self::Insert`] — fired AFTER a node is linked into its parent.
///   Source spec: **WHATWG DOM §4.2.3** "Mutation algorithms" (insert
///   algorithm); the synchronous fire corresponds to the §4.2
///   "insertion steps" extension hook defined in the §4.2 / §4.2.3
///   preamble paragraphs.
///
/// - [`Self::Remove`] — fired AFTER a node is detached from its
///   parent. Source spec: **WHATWG DOM §4.2.3** "Mutation algorithms"
///   (remove algorithm); the synchronous fire corresponds to the §4.2
///   "removing steps" extension hook. Engine ordering: (1) capture
///   the inclusive descendant set into `descendants` BEFORE any
///   orphaning, (2) detach `node` from `parent`, (3) fire this event
///   carrying the pre-orphan snapshot — so the event itself fires
///   post-detach but the `descendants` slice reflects the intact
///   pre-detach subtree (PR186 R2 #3 / R4 #1 additive-snapshot
///   pattern; see "Tree shape at fire time" on the variant). `dom:
///   &EcsDom` access enables WHATWG DOM §6.1 NodeIterator pre-
///   removing-steps walk-forward through the about-to-be-removed
///   subtree.
///
/// - [`Self::TextChange`] — fired AFTER a Text / CData entity's
///   `TextContent` is rewritten as a single whole-string assignment
///   via [`EcsDom::set_text_data`]. Source spec: **WHATWG DOM §4.10**
///   Interface CharacterData "replace data" algorithm (whole-string
///   write path). Comment nodes use `CommentData` (NOT §4.10 covered)
///   and do NOT fire this event.
///
/// - [`Self::ReplaceData`] — fired AFTER an `appendData` / `insertData`
///   / `deleteData` / `replaceData` middle-splice via
///   [`EcsDom::replace_text_data`]. Source spec: **WHATWG DOM §4.10**
///   Interface CharacterData "replace data" algorithm middle-splice
///   path (steps 8-11 boundary-adjustment math).
///
/// - [`Self::SplitText`] — fired by `EcsDom::fire_split_text` AFTER
///   `new_node` is inserted as a sibling of `node` but BEFORE `node`'s
///   text is truncated, only when `node` has a parent. Source spec:
///   **WHATWG DOM §4.11** Interface Text "split a Text node" step 7. Boundary migration ordering
///   contract: consumer MUST migrate boundaries on `node` with
///   `off > offset` to `(new_node, off - offset)` BEFORE the
///   subsequent `set_text_data(node, head)` fires
///   [`Self::TextChange`].
///
/// - [`Self::NormalizeMerge`] — fired by `EcsDom::fire_normalize_merge`
///   AFTER `prev` has absorbed `merged_child`'s data but BEFORE
///   `merged_child` is detached. Source spec: **WHATWG DOM §4.4**
///   Interface Node `normalize()` steps 6–9. Firing before detach lets
///   consumers migrate boundaries on `merged_child` to
///   `(prev, prev_old_len + off)` instead of collapsing via the
///   subsequent [`Self::Remove`].
///
/// - [`Self::AttributeChange`] — fired AFTER an attribute write at the
///   `EcsDom::set_attribute` / `attr_remove` chokepoints. Source spec:
///   **WHATWG DOM §4.3.2** "Queuing a mutation record" step 5.1 +
///   MutationRecord shape per **WHATWG DOM §4.3.3** Interface
///   MutationRecord (`attributeName` / `attributeNamespace` /
///   `oldValue`). Attribute name ASCII case-insensitivity per **WHATWG
///   DOM §4.9** Interface Element `getAttribute` (case-insens match
///   for HTML documents).
///
/// - [`Self::SubtreeCreated`] — fired by `EcsDom::fire_subtree_created` once a
///   subtree that a clone or a fragment parse created exists as a whole, before
///   script can observe it. Source specs: see [`CreationCause`].
///
/// - [`Self::Adopt`] — fired by `EcsDom::adopt` (and the insertion
///   primitives' adoption) after the adopt walk re-homed the subtree and
///   before the primitive links it (so before [`Self::Insert`]). Source
///   spec: **WHATWG DOM §4.5** Interface Document, *adopt* steps 3 (the
///   guard), 3.3.3 (`adoptedCallback`) and 3.4 (template adopting steps,
///   **HTML §4.12.3** adopting steps 1–2). See [`AdoptedContents`].
pub enum MutationEvent<'a> {
    /// DOM §4.2.3 insert, children changed and post-connection steps.
    /// One notification after all individual Insert events, for the
    /// nonempty prefix actually linked, including a single replacement.
    InsertionFinished { parent: Entity, roots: &'a [Entity] },
    /// A node has been linked into a parent.
    ///
    /// - `node`: the newly-attached entity.
    /// - `parent`: the parent that received `node`.
    /// - `index`: light-tree exposed-sibling index, post-detach +
    ///   post-link. For `append_child` this equals the post-detach
    ///   child count of `parent`. For `insert_before(parent, new, ref)`
    ///   this equals `ref`'s post-detach index in parent. Per WHATWG
    ///   DOM §4.2.3 (insertion-steps boundary-adjustment), Range
    ///   boundaries at `(parent, offset)` where `offset > index` need
    ///   `+= 1` (strict comparison).
    /// - `was_connected`: connectedness of `node` BEFORE this mutation
    ///   began — captured by the dispatcher at the engine fire site
    ///   prior to the implicit detach + re-link. Per WHATWG DOM §4.2.2
    ///   "connected" (= shadow-including root is a Document).
    ///   Consumers that don't need the pre-mutation snapshot ignore
    ///   the field via the `..` destructure. The Custom Elements
    ///   consumer in particular currently fires `connectedCallback`
    ///   whenever the post-insertion position is connected (matches
    ///   DOM §4.2.3 "insert" step 7.7.1.2, which runs on within-tree moves — see
    ///   `elidex_custom_elements::CustomElementReactionConsumer::
    ///   handle_insert`); the field is reserved for future consumers
    ///   that need a transition diff.
    Insert {
        node: Entity,
        parent: Entity,
        index: usize,
        was_connected: bool,
    },

    /// A node has been removed from its parent.
    ///
    /// - `node`: the removed entity (alive when fired; in the
    ///   `destroy_entity` path despawn happens immediately after this
    ///   variant returns, so component queries on `node` still work
    ///   inside the dispatch).
    /// - `parent`: the former parent (still alive).
    /// - `removed_index`: pre-removal index of `node` in `parent`'s
    ///   child list, captured BEFORE detach. Per WHATWG DOM §4.2.3
    ///   (remove algorithm) this is what Range live-tracking needs.
    /// - `descendants`: inclusive snapshot of `node` plus every
    ///   light-tree descendant, captured BEFORE any orphaning. Lets
    ///   the dispatcher decide whether a Range boundary container
    ///   falls inside the about-to-be-removed subtree without walking
    ///   parent chains that may be cleared by the time the dispatch
    ///   returns (PR186 R2 #3 / R4 #1 additive pattern).
    /// - `was_connected`: connectedness of `node` BEFORE detach —
    ///   captured by the dispatcher at the engine fire site prior to
    ///   the `detach` call (so the `get_parent` walk still reaches
    ///   the document root). DOM §4.2.3 “remove” steps 11–12 and 14.1
    ///   use the parent's connectedness to decide whether to enqueue
    ///   `disconnectedCallback` for custom elements in the removed subtree.
    ///
    /// ## Tree shape at fire time
    ///
    /// Fire happens AFTER engine has detached `node` from `parent`:
    /// - `parent.children` no longer contains `node`.
    /// - `node`'s own parent / sibling links are cleared, but
    ///   `node.first_child` / `last_child` and descendant
    ///   parent-pointers remain intact (lesson #238 fire-before-
    ///   despawn invariant — only ECS despawn happens later).
    /// - `dom` reflects this post-detach, pre-despawn shape.
    Remove {
        node: Entity,
        parent: Entity,
        removed_index: usize,
        descendants: &'a [Entity],
        was_connected: bool,
    },

    /// A Text / CData entity's `TextContent` was rewritten as a
    /// single whole-string assignment.
    ///
    /// - `node`: the entity whose `TextContent` was rewritten.
    /// - `new_utf16_len`: new UTF-16 length of `TextContent`. WHATWG
    ///   DOM §4.10 CharacterData "replace data" clamps Range
    ///   boundaries on `node` to `min(offset, new_utf16_len)`.
    ///
    /// Comment nodes use `CommentData` (NOT covered by §4.10 Range
    /// live-tracking) and do NOT fire this event. Middle-splice
    /// operations fire [`Self::ReplaceData`] instead.
    TextChange { node: Entity, new_utf16_len: usize },

    /// An `appendData` / `insertData` / `deleteData` / `replaceData`
    /// splice on a Text / CData entity (WHATWG DOM §4.10 Interface
    /// CharacterData "replace data" steps 8-11 boundary adjustment).
    ///
    /// - `node`: the entity whose `TextContent` was spliced.
    /// - `offset_utf16`: the UTF-16 offset where the splice started.
    /// - `count_utf16`: the UTF-16 count removed at `offset`.
    /// - `new_data_len_utf16`: UTF-16 length of the inserted /
    ///   replacement string (0 for `deleteData`).
    ///
    /// Range live-tracking boundary adjustment per §4.10 step 8-11:
    /// - Boundary on `node` with `off ∈ [offset, offset + count]` →
    ///   collapse to `offset`.
    /// - Boundary on `node` with `off > offset + count` →
    ///   `off += new_data_len - count`.
    /// - Other boundaries unchanged.
    ReplaceData {
        node: Entity,
        offset_utf16: usize,
        count_utf16: usize,
        new_data_len_utf16: usize,
    },

    /// A `Text.splitText(offset)` operation (WHATWG DOM §4.11
    /// Interface Text "split a Text node" step 7).
    ///
    /// Fired inside step 7 only, i.e. when `node` has a parent: an orphan
    /// Text fires no `SplitText` (only step 8, *replace data*, touches its
    /// live ranges, via [`Self::TextChange`]). Hence `parent` is always
    /// present.
    ///
    /// **Ordering invariant**: fired AFTER `new_node` is inserted as a
    /// sibling of `node` but BEFORE `node`'s text is truncated.
    /// Boundary-on-`node` boundaries with `off > offset` MUST be
    /// migrated to `(new_node, off - offset)` BEFORE the subsequent
    /// `set_text_data(node, head)` fires [`Self::TextChange`] (which
    /// would otherwise clamp those boundaries on `node` to `head_len`
    /// and destroy the offset needed for migration). Boundaries with
    /// `off == offset` stay on `node` at the truncated end per spec.
    ///
    /// Per §4.11 step 7:
    /// - Boundary on `node` with `off > offset` →
    ///   migrate to `(new_node, off - offset)` (spec strict-greater).
    /// - Boundary on `parent` with `idx > node_idx` → `idx += 1`
    ///   (spec §4.11 steps 7.1 + 7.4–7.5; the [`Self::Insert`] fired by the
    ///   prior `insert_before` already handles `idx > node_idx + 1`
    ///   via strict-greater compare against the inserted-at index —
    ///   consumer MUST ONLY apply the missing `idx == node_idx + 1`
    ///   increment to avoid double-shifting).
    ///
    /// `parent` is non-Option: the event fires only inside step 7 (parent
    /// non-null). If a corrupt predecessor chain prevents computing the index,
    /// consumers still migrate the node-side endpoints.
    SplitText {
        node: Entity,
        new_node: Entity,
        offset_utf16: usize,
        parent: Entity,
        node_index: Option<usize>,
    },

    /// BEFORE the remove-merged-child step of `Node.normalize()`
    /// (WHATWG DOM §4.4 Interface Node `normalize()` steps 6–9) on
    /// adjacent Text-node merge.
    ///
    /// **Ordering invariant**: fired AFTER `prev` has absorbed
    /// `merged_child`'s data but BEFORE `merged_child` is detached
    /// from its parent. Firing before detach lets consumers compute
    /// the migration without the subsequent [`Self::Remove`]
    /// collapsing the boundary to `(parent, child_idx)` instead.
    ///
    /// - `merged_child`: nonempty Text node about to be removed.
    ///   Empty Text follows step 1 and fires only `Remove`.
    /// - `prev`: Text node that absorbed `merged_child`'s data
    ///   (`prev`'s `TextContent` already reflects the merged string).
    /// - `prev_old_len_utf16`: UTF-16 length of `prev`'s data BEFORE
    ///   the merge (the migration offset shift).
    /// - `parent`: parent of `merged_child`, or `None` if no parent
    ///   was set (vacuous case).
    /// - `merged_child_index`: pre-removal index of `merged_child` in
    ///   `parent`'s child list, or `None` matched with `parent: None`.
    ///
    /// Range live-tracking boundary adjustment per §4.4 `normalize()` steps 6–9:
    /// - Boundary on `merged_child` at `off` →
    ///   migrate to `(prev, prev_old_len + off)`.
    /// - Boundary on `parent` at exactly `child_idx` of `merged_child`
    ///   → migrate to `(prev, prev_old_len)` (the merged splice point).
    ///   The subsequent [`Self::Remove`] handles boundaries at
    ///   `off > child_idx` via the standard `-= 1` decrement —
    ///   consumer MUST NOT double-decrement those.
    NormalizeMerge {
        merged_child: Entity,
        prev: Entity,
        prev_old_len_utf16: usize,
        parent: Option<Entity>,
        merged_child_index: Option<usize>,
    },

    /// An attribute write at the `EcsDom::set_attribute` / `attr_remove`
    /// chokepoint (lesson #181 canonical write path).
    ///
    /// - `node`: element whose attribute changed.
    /// - `name`: local attribute name (case-preserving as stored).
    /// - `old_value`: previous attribute value, or `None` if the
    ///   attribute was absent (insert case).
    /// - `new_value`: post-mutation attribute value, or `None` if the
    ///   attribute was just removed.
    ///
    /// Source spec: WHATWG DOM §4.3.2 "Queuing a mutation record" step
    /// 5.1 + MutationRecord shape per WHATWG DOM §4.3.3 Interface
    /// MutationRecord.  MutationRecord attribute-*namespace* tracking
    /// (`attributeNamespace`, set per WHATWG DOM §4.3.2 step 5.1 and
    /// declared in §4.3.3 Interface MutationRecord) is a separate concern
    /// from element-namespace tracking and is deferred to the
    /// `#11-mutation-observer-extras` slot (sub-item (a)) — when it lands,
    /// a `namespace: Option<&'a str>` field will be added here.
    ///
    /// **Suppression contract** (per-consumer, NOT at EcsDom fire
    /// path): same-value `set_attribute` writes still fire this event
    /// because WHATWG DOM §4.3.2 requires same-value records be
    /// queued for MutationObserver consumers. Consumers that want to
    /// skip same-value processing apply the diff check inside their
    /// own `handle` body, NOT at the engine fire path.
    AttributeChange {
        node: Entity,
        name: &'a DomString,
        old_value: Option<&'a DomString>,
        new_value: Option<&'a DomString>,
    },

    /// `cause` created the subtree of `root`. elidex batches the attribute change
    /// steps of the created elements ([`CreationCause`]) into this one event.
    ///
    /// The created set, of which script has observed no node (T3-pre memo §4.2):
    ///
    /// - `Clone(scope)`: every node that the clone call created, once per call.
    ///   `EcsDom::for_each_clone_created` is the base walk of the set. It does not
    ///   enter the cloned template contents (HTML §4.12.3), and only its `SelfOnly`
    ///   walk visits the ShadowRoot entity of *clone a node* step 6.4.
    /// - `FragmentParse`: the shadow-including inclusive descendants (DOM §4.8) of
    ///   `root` with the template contents (HTML §4.12.3) of every `template` among
    ///   them, recursively, as they were when the parse returned `root`. One event
    ///   per returned root.
    ///
    /// A clone's event is dispatched before the cloner returns. A parse's event is
    /// dispatched before the caller places `root`, or, inside an open
    /// [`DispatcherTake`](crate::DispatcherTake) window, at the close of that window.
    SubtreeCreated { root: Entity, cause: CreationCause },

    /// WHATWG DOM §4.5 *adopt* (`#concept-node-adopt`) re-homed `node`'s
    /// shadow-including inclusive descendants: fired once per adopt call,
    /// after the walk and before the primitive links `node`, iff `documents`
    /// (the root's `(oldDocument, document)`, step 3's guard) is `Some`.
    ///
    /// `contents` lists, in walk order, each template contents fragment the
    /// walk re-homed with its own pair (step 3.4; HTML §4.12.3 adopting steps
    /// 1–2). A node's pair is its innermost segment's, found from the node's
    /// shadow-including root (`EcsDom::find_tree_root_composed`: a contents
    /// fragment has no parent and is not a shadow root, so the climb stops at
    /// the nearest one): `node` → the root's `documents`; a recorded
    /// segment's `fragment` → that segment's; anything else → `None`. That
    /// includes a fragment the walk skipped and an interior node where the
    /// `MAX_ANCESTOR_DEPTH` cap cut the climb short (a stated defect, C0c
    /// memo §8).
    Adopt {
        node: Entity,
        documents: Option<(Entity, Entity)>,
        contents: &'a [AdoptedContents],
    },
}

/// Synchronous mutation event dispatcher.
///
/// Installed via [`EcsDom::set_mutation_dispatcher`]; called once per
/// fired event in registration order.
///
/// Production impl: `elidex_js::vm::consumer_dispatcher::ConsumerDispatcher` (typed
/// composer of `LiveRangeBridge` + `NodeIteratorAdjuster` +
/// `BaseUrlMaintainer` + `FormControlReconciler` +
/// `EventHandlerAttributeConsumer` + `CanvasReconciler` +
/// `CustomElementReactionConsumer`). Dispatch order =
/// composer field declaration order = compile-time-visible.
///
/// New mutation kinds are added as [`MutationEvent`] variant additions;
/// existing dispatcher / consumer code compile-time-ignores via the
/// `_` arm. This is the ECS-native replacement for the OO 7-method
/// `MutationHook` trait (D-31 PR; lesson #237 cascade structurally
/// dissolved).
///
/// `Send + Sync` is required because some Worker-context impls (future)
/// may transfer `EcsDom` across threads. `hecs::World` is `Send + Sync`,
/// so this adds no constraint beyond what `EcsDom` already permits.
pub trait MutationDispatcher: Send + Sync {
    /// Dispatch ONE event synchronously. Consumers (called by the
    /// dispatcher's impl) pattern-match on variants of interest;
    /// unmatched variants are silently ignored.
    ///
    /// `dom: &mut EcsDom` is the canonical signature: consumers that
    /// derive secondary ECS state from the event (e.g.
    /// `BaseUrlMaintainer` writing `BaseFrozenUrl` / `DocumentBaseUrl`)
    /// need component-write access at dispatch time.  Read-only
    /// consumers (`LiveRangeBridge`, `NodeIteratorAdjuster`) accept
    /// the `&mut` and use it as `&` via auto-deref — uniformity beats
    /// a two-trait split.
    ///
    /// Re-entry: invoking an `EcsDom` mutation primitive (which would
    /// fire a nested event) from within `dispatch` would observe an
    /// empty dispatcher slot (take-and-restore pattern) and silently
    /// no-op — consumers MUST queue such work for after-drain via
    /// per-consumer deferred-action state instead.
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom);
}
