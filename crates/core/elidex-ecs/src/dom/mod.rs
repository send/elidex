//! ECS DOM wrapper providing tree-manipulation API.
//!
//! # Tree invariants
//!
//! The DOM tree maintained by [`EcsDom`] guarantees:
//!
//! - **No cycles**: A node cannot be an ancestor of itself. All mutation
//!   methods (`append_child`, `insert_before`, `replace_child`) perform an
//!   ancestor walk to reject operations that would create cycles.
//! - **Consistent sibling links**: `prev_sibling` / `next_sibling` form a
//!   doubly-linked list among children of the same parent.
//! - **Parent <-> child consistency**: A child's `parent` field always matches
//!   the parent whose `first_child` / `last_child` chain reaches it.
//! - **Destroyed entity safety**: Operations on entities that have been
//!   removed from the world via `destroy_entity` return `false` and never
//!   mutate the tree.

mod attribute;
mod attribute_reconcile;
mod classify;
pub(crate) mod equality;
mod geometry;
mod mutation_event;
mod node_document;
pub mod shadow;
mod slot;
pub use slot::{ComposedTraversal, SlotProjection, SummarySlots};
pub use tree::StructuralStop;
mod template_owner;
mod text_data;
mod text_util;
mod tree;
mod tree_clone;

pub use attribute::AttributeWrite;
pub use geometry::{FragmentView, ScreenGeometry};
pub use mutation_event::{AdoptedContents, CloneScope, MutationDispatcher, MutationEvent};
pub use node_document::NewNodeOwner;
pub(crate) use text_util::splice_utf16;
pub use tree::TemplateContentsWalk;

use crate::components::{
    AssociatedDocument, AttrData, Attributes, CommentData, DocTypeData, DocumentBaseUrl, Namespace,
    NodeKind, ShadowRoot, TagType, TemplateContents, TextContent, TreeRelation,
};
use hecs::{Entity, World};
use std::borrow::Cow;

/// Maximum ancestor walk depth before assuming tree corruption.
///
/// Also used by `elidex-css` selector matching to cap descendant walks.
pub const MAX_ANCESTOR_DEPTH: usize = 10_000;

/// The mutation-dispatcher slot. `Taken` is a dispatcher handed out by
/// `take_mutation_dispatcher` for a window (despawn / throwaway parse); the
/// caller's restore is pending. `Absent` is "never installed", "cleared at
/// unbind", or the slot during a dispatch (`dispatch_depth > 0` says which).
enum DispatcherSlot {
    Absent,
    Installed(Box<dyn MutationDispatcher + Send + Sync>),
    Taken,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProjectionChange {
    Invalidate,
    Unchanged,
    VerifiedPseudoEdit,
}

/// ECS-backed DOM storage.
///
/// Each DOM node is an `Entity` in the `hecs::World`, with component data
/// describing its type, attributes, tree relationships, and content.
///
/// See the module-level documentation for tree invariant guarantees.
pub struct EcsDom {
    world: World,
    slot_change_trace: Option<Vec<Entity>>,
    /// Cached document root entity, set by [`create_document_root()`](Self::create_document_root).
    document_root: Option<Entity>,
    /// Optional mutation event dispatcher.  Fires synchronously from
    /// `append_child` / `insert_before` / `remove_child` /
    /// `replace_child` / `destroy_entity` / `set_text_data` /
    /// `replace_text_data` / `set_attribute` / `attr_remove` /
    /// `fire_split_text` / `fire_normalize_merge` / `fire_clone_created`.  Single dispatcher
    /// per [`Self`] — multi-consumer composition is handled by a
    /// typed composer (`elidex_js::vm::consumer_dispatcher::ConsumerDispatcher`) impl'ing
    /// [`MutationDispatcher`] with typed consumer fields.
    dispatcher: DispatcherSlot,
    /// Re-entry detection counter — incremented at the start of every
    /// [`Self::dispatch_event`] invocation, decremented in
    /// [`RestoreDispatcher::drop`].  Used by [`Self::dispatch_event`]
    /// to fire a `debug_assert!` when a mutation primitive is called
    /// recursively from within a consumer's `dispatch` body (violates
    /// the re-entry contract on [`MutationDispatcher::dispatch`]).
    dispatch_depth: u8,
    /// Standalone fragment tree — layout's output for N:M-fragmented content
    /// (§15.4.1), a sibling structure to `world` rather than a per-entity
    /// component. Populated by layout (multicol box fragments, Z-1a), read by
    /// render. Cleared + rebuilt each layout pass. See
    /// [`crate::FragmentTree`].
    fragment_tree: crate::FragmentTree,
    /// When set, [`rev_version`](Self::rev_version) is a no-op. Scoped on by
    /// [`despawn_subtree`](Self::despawn_subtree) so the per-node version bump
    /// (which walks all ancestors, O(depth)) does not turn a complete teardown
    /// into O(n²): every bump during the walk targets a node inside the doomed
    /// subtree, so the propagation is wasted. The single live-tree effect — a
    /// version bump on the root's *external* parent — is applied once after the
    /// walk.
    version_propagation_suppressed: bool,
    /// When set, [`destroy_entity`](Self::destroy_entity)'s no-dispatcher
    /// §2.1.4 focused-area reset ([`EcsDom::clear_focus_if_disconnected`], a full
    /// `ElementState` world query) is skipped. Scoped on by
    /// [`despawn_subtree`](Self::despawn_subtree) for the same reason as
    /// `version_propagation_suppressed`: that per-node global scan would turn a
    /// complete teardown into an O(n·world) sweep. A despawned node loses its
    /// `FOCUS` component with the entity, so the reset is run once after the
    /// walk instead of per node.
    focus_clear_suppressed: bool,
    /// Runs of the DOM §4.5 *adopt* walk (C0b §6.2's walk counter): a
    /// re-stamp with the node's own document changes no component, so a
    /// counter is the only observation that a link did not walk.
    #[cfg(any(test, feature = "fixtures"))]
    adopt_walks: u64,
    /// Append-panic fixture countdown (0 = disarmed): see
    /// [`EcsDom::arm_append_panic_fixture`].
    #[cfg(any(test, feature = "fixtures"))]
    append_panic_countdown: u32,
}

/// Panic-safe Drop guard for [`EcsDom::dispatch_event`]: restores the
/// taken-out dispatcher back into `dom.dispatcher` AND decrements the
/// re-entry depth counter on scope exit, even if the dispatch callback
/// panics.
///
/// The guard owns the `&mut EcsDom` borrow (no raw pointers).  The call
/// site borrows the guard's two fields separately: the callback is lent
/// the whole `&mut EcsDom` through `dom` while the taken-out dispatcher
/// stays in `pending`, and `Drop` writes back through the same borrow
/// afterwards.  Unwinding drops the guard, so the slot and the counter
/// are restored on the panic path as well.  The callback can reach
/// `dispatcher` / `dispatch_depth` itself.  `Drop` always restores the
/// slot and the counter first, then reports: a dispatcher *installed* from
/// inside a dispatch (the slot is `Installed` at drop) is displaced by the
/// restore and trips the debug assertion, after the state is already
/// consistent.  A dispatcher *cleared* or taken from inside a dispatch
/// cannot be told apart (the slot is `Absent` either way), so the restore
/// silently puts the old one back.
struct RestoreDispatcher<'a> {
    dom: &'a mut EcsDom,
    pending: Option<Box<dyn MutationDispatcher + Send + Sync>>,
}

impl Drop for RestoreDispatcher<'_> {
    fn drop(&mut self) {
        let displaced = std::mem::replace(
            &mut self.dom.dispatcher,
            match self.pending.take() {
                Some(d) => DispatcherSlot::Installed(d),
                None => DispatcherSlot::Absent,
            },
        );
        self.dom.dispatch_depth = self.dom.dispatch_depth.saturating_sub(1);
        debug_assert!(
            !matches!(displaced, DispatcherSlot::Installed(_)) || std::thread::panicking(),
            "a dispatcher was installed inside MutationDispatcher::dispatch; \
             the take-and-restore overwrote it"
        );
    }
}

impl EcsDom {
    /// Create a new, empty DOM.
    pub fn new() -> Self {
        Self {
            world: World::new(),
            slot_change_trace: None,
            document_root: None,
            dispatcher: DispatcherSlot::Absent,
            dispatch_depth: 0,
            fragment_tree: crate::FragmentTree::default(),
            version_propagation_suppressed: false,
            focus_clear_suppressed: false,
            #[cfg(any(test, feature = "fixtures"))]
            adopt_walks: 0,
            #[cfg(any(test, feature = "fixtures"))]
            append_panic_countdown: 0,
        }
    }

    // ---- Fragment tree (standalone layout-output structure, §15.4.1) ----

    /// Read access to the standalone [`FragmentTree`](crate::FragmentTree)
    /// (render's consume entry; layout's read-back).
    #[must_use]
    pub fn fragment_tree(&self) -> &crate::FragmentTree {
        &self.fragment_tree
    }

    /// Mutable access to the standalone [`FragmentTree`](crate::FragmentTree)
    /// (layout populates box fragments here).
    pub fn fragment_tree_mut(&mut self) -> &mut crate::FragmentTree {
        &mut self.fragment_tree
    }

    // ---- Mutation event dispatcher ----

    /// Install the (single) mutation event dispatcher.  Returns the
    /// previously-installed dispatcher (if any) for replace-then-
    /// retrieve patterns; a window's restore (slot `Taken`) returns `None`.
    /// Production caller: `Vm::bind` installs a `ConsumerDispatcher`
    /// composing the mutation consumers.
    pub fn set_mutation_dispatcher(
        &mut self,
        dispatcher: Box<dyn MutationDispatcher + Send + Sync>,
    ) -> Option<Box<dyn MutationDispatcher + Send + Sync>> {
        match std::mem::replace(&mut self.dispatcher, DispatcherSlot::Installed(dispatcher)) {
            DispatcherSlot::Installed(previous) => Some(previous),
            DispatcherSlot::Absent | DispatcherSlot::Taken => None,
        }
    }

    /// Drop the installed dispatcher, if any.  Also closes a pending
    /// take-window (`Taken`): unbind is legitimate at any time.
    pub fn clear_mutation_dispatcher(&mut self) {
        self.dispatcher = DispatcherSlot::Absent;
    }

    /// Take the installed dispatcher out without dropping it.
    /// Returns `None` if none was installed (or one is already taken).
    ///
    /// **Contract**: a take that returned `Some` owes a restore
    /// ([`Self::set_mutation_dispatcher`] with the box) or a
    /// [`Self::clear_mutation_dispatcher`].  Until then the slot is
    /// `Taken`, and a [`Self::fire_clone_created`] in that state asserts in
    /// debug builds (the event would be dropped).  A take that finds nothing
    /// returns `None` and opens no window.
    pub fn take_mutation_dispatcher(
        &mut self,
    ) -> Option<Box<dyn MutationDispatcher + Send + Sync>> {
        match std::mem::replace(&mut self.dispatcher, DispatcherSlot::Taken) {
            DispatcherSlot::Installed(d) => Some(d),
            previous @ (DispatcherSlot::Absent | DispatcherSlot::Taken) => {
                self.dispatcher = previous;
                None
            }
        }
    }

    /// Dispatch one [`MutationEvent`] to the installed dispatcher (if
    /// any), using a take-and-restore borrow pattern so the dispatch
    /// callback can receive `&mut EcsDom`.  Panic-safe via the inline
    /// [`RestoreDispatcher`] `Drop` guard — both the dispatcher slot
    /// AND the re-entry depth counter are restored even if the
    /// callback unwinds.
    ///
    /// **Re-entry contract**: the dispatcher's `dispatch` impl MUST NOT
    /// invoke mutation primitives on the same `EcsDom`.  A
    /// `debug_assert!` on the `dispatch_depth` counter fires in debug
    /// builds when this is violated; release builds silently no-op
    /// (nested dispatch sees an empty dispatcher slot and skips).
    fn dispatch_event(&mut self, event: &MutationEvent<'_>) {
        debug_assert_eq!(
            self.dispatch_depth, 0,
            "EcsDom mutation primitive called from inside \
             MutationDispatcher::dispatch — violates re-entry contract \
             (see `MutationDispatcher::dispatch` docstring).  Queue the \
             work via per-consumer deferred state instead."
        );
        let dispatcher = match std::mem::replace(&mut self.dispatcher, DispatcherSlot::Absent) {
            DispatcherSlot::Installed(d) => d,
            // Absent / Taken: no dispatcher; the slot is left as it is.
            other => {
                self.dispatcher = other;
                return;
            }
        };
        self.dispatch_depth = self.dispatch_depth.saturating_add(1);
        let mut guard = RestoreDispatcher {
            dom: self,
            pending: Some(dispatcher),
        };
        // Disjoint borrows of the guard's two fields: the callback gets the
        // dom, the guard keeps the dispatcher to restore.
        if let Some(d) = guard.pending.as_mut() {
            d.dispatch(event, guard.dom);
        }
    }

    /// Fire [`MutationEvent::SplitText`] from a caller in another crate.
    /// WHATWG DOM §4.11 Interface Text "split a Text node" step 7 — call
    /// it only when `node` has a parent (`parent` / `node_index` are its
    /// parent and pre-split index). `node_index` is `None` under the sibling
    /// cap — see [`MutationEvent::SplitText`].
    ///
    /// **Caller ordering contract**: MUST be invoked AFTER `new_node`
    /// has been inserted as a sibling of `node` but BEFORE `node`'s
    /// text is truncated via [`Self::set_text_data`] (which would
    /// otherwise fire `TextChange` and clamp Range boundaries on
    /// `node` to the truncated length, destroying offsets needed for
    /// migration).
    pub fn fire_split_text(
        &mut self,
        node: Entity,
        new_node: Entity,
        offset_utf16: usize,
        parent: Entity,
        node_index: Option<usize>,
    ) {
        let event = MutationEvent::SplitText {
            node,
            new_node,
            offset_utf16,
            parent,
            node_index,
        };
        self.dispatch_event(&event);
    }

    /// Fire [`MutationEvent::NormalizeMerge`] from a caller in another
    /// crate.  WHATWG DOM §4.4 Interface Node `normalize()` steps 6.1–6.4.
    ///
    /// **Caller ordering contract**: MUST be invoked AFTER `prev` has
    /// absorbed `merged_child`'s data but BEFORE `merged_child` is
    /// detached.  Firing before detach lets consumers migrate
    /// boundaries on `merged_child` to `(prev, prev_old_len + off)`
    /// instead of collapsing via the subsequent
    /// [`MutationEvent::Remove`].
    pub fn fire_normalize_merge(
        &mut self,
        merged_child: Entity,
        prev: Entity,
        prev_old_len_utf16: usize,
        parent: Option<Entity>,
        merged_child_index: Option<usize>,
    ) {
        let event = MutationEvent::NormalizeMerge {
            merged_child,
            prev,
            prev_old_len_utf16,
            parent,
            merged_child_index,
        };
        self.dispatch_event(&event);
    }

    /// Fire [`MutationEvent::CloneCreated`]: a DOM §4.4 "clone a node" call
    /// created `root` and (per `scope`) its descendants.
    ///
    /// **Caller ordering contract**: MUST be invoked after the whole copy
    /// exists and before the cloning entry returns.  Debug-asserts that the
    /// dispatcher slot is not `Taken` (see [`Self::take_mutation_dispatcher`]).
    pub fn fire_clone_created(&mut self, root: Entity, scope: CloneScope) {
        debug_assert!(
            !matches!(self.dispatcher, DispatcherSlot::Taken),
            "fire_clone_created while the mutation dispatcher is taken out \
             (take_mutation_dispatcher without its restore or clear): the CloneCreated \
             event would be dropped and the clone's custom-element upgrade and form-state \
             passes lost.  Restore the dispatcher before cloning."
        );
        self.dispatch_event(&MutationEvent::CloneCreated { root, scope });
    }

    /// Provides read-only access to the underlying `hecs::World`.
    ///
    /// Use this for queries and component reads. Tree mutations **must** go
    /// through [`EcsDom`] methods to preserve invariants.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Returns `true` if the entity exists in this DOM world.
    #[must_use]
    pub fn contains(&self, entity: Entity) -> bool {
        self.world.contains(entity)
    }

    /// Check if an entity is editable via `contenteditable`, considering ancestor inheritance.
    ///
    /// Per HTML 6.6.1: `contenteditable` is inherited. An element with
    /// `contenteditable="true"` (or empty string) makes itself and its descendants
    /// editable. `contenteditable="false"` overrides the inherited state.
    #[must_use]
    pub fn is_contenteditable(&self, entity: Entity) -> bool {
        let mut current = Some(entity);
        for _ in 0..MAX_ANCESTOR_DEPTH {
            let Some(e) = current else { break };
            let attr = self
                .world
                .get::<&Attributes>(e)
                .ok()
                .and_then(|a| a.get("contenteditable").map(String::from));
            match attr.as_deref() {
                Some("true" | "") => return true,
                Some("false") => return false,
                _ => {}
            }
            current = self.get_parent(e);
        }
        false
    }

    /// Provides mutable access to the underlying `hecs::World`.
    ///
    /// **Warning:** Tree mutations (parent/child/sibling links) **must** go
    /// through [`EcsDom`] methods to preserve invariants. Use this only for
    /// adding or modifying non-tree components (e.g., [`crate::InlineStyle`]).
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    /// Create an ownerless element node with the given tag and attributes.
    ///
    /// Test fixture: an ownerless node, which production code cannot create
    /// (production creators take a [`NewNodeOwner`] from
    /// [`node_document_for_new_nodes`](Self::node_document_for_new_nodes)).
    #[cfg(any(test, feature = "fixtures"))]
    pub fn create_element_ownerless_fixture(
        &mut self,
        tag: impl Into<String>,
        attrs: Attributes,
    ) -> Entity {
        self.create_element_with_owner(tag, attrs, NewNodeOwner::NONE)
    }

    /// Create an element node whose node document is `owner` (WHATWG DOM §4.4
    /// *node document*, set upon creation), stamped in the spawn tuple.
    pub fn create_element_with_owner(
        &mut self,
        tag: impl Into<String>,
        attrs: Attributes,
        owner: NewNodeOwner,
    ) -> Entity {
        let entity = self.spawn_node(
            NodeKind::Element,
            (TagType(tag.into()), attrs, TreeRelation::default()),
            owner,
        );
        self.enroll_slot_route(entity);
        entity
    }

    /// Create a foreign-namespace element node (SVG / MathML).
    ///
    /// Like [`create_element_with_owner`](Self::create_element_with_owner)
    /// but tags the element with an explicit [`Namespace`].  The
    /// [`Namespace`] component is attached **only** for non-HTML
    /// namespaces — an absent component means [`Namespace::Html`] by
    /// construction — so HTML elements created via
    /// [`create_element_with_owner`](Self::create_element_with_owner) stay
    /// component-free and unchanged.  Used by the strict HTML parser's foreign-content path
    /// (WHATWG HTML §13.2.6.5).
    pub fn create_element_ns(
        &mut self,
        tag: impl Into<String>,
        namespace: Namespace,
        attrs: Attributes,
        owner: NewNodeOwner,
    ) -> Entity {
        let entity = self.create_element_with_owner(tag, attrs, owner);
        if namespace != Namespace::Html {
            let _ = self.world.insert_one(entity, namespace);
        }
        entity
    }

    /// Create a document root entity (no tag, only tree relations).
    ///
    /// The document root serves as the parent of the `<html>` element.
    /// The entity is cached for fast retrieval via [`document_root()`](Self::document_root).
    ///
    /// Eagerly attaches [`DocumentBaseUrl`] initialised to
    /// [`about_blank_url`](crate::about_blank_url): for a browsing-context
    /// Document that is pending slot `#11-document-base-url`.
    /// `elidex_dom_api::BaseUrlMaintainer` mutates it as `<base>`
    /// elements enter / leave the doc tree.
    pub fn create_document_root(&mut self) -> Entity {
        let entity = self.create_document_node();
        self.document_root = Some(entity);
        entity
    }

    /// Spawn a bare `Document` node ([`NodeKind::Document`]) **without**
    /// registering it as the dom's cached document root.
    ///
    /// For transient / throwaway documents that must not clobber the
    /// persistent [`document_root()`](Self::document_root) cache — e.g. the
    /// WHATWG HTML §13.4 *HTML fragment parsing algorithm*'s throwaway document
    /// (step 1), which exists only to own the fragment's nodes during the
    /// parse and is despawned afterwards. Sharing the spawn with
    /// [`create_document_root`](Self::create_document_root) keeps the
    /// `Document` node shape (`TreeRelation` + base URL) defined in one place.
    /// For the inert template document (HTML §4.12.3) `about:blank` is the
    /// spec's document base URL while it has no `<base href>`: HTML §2.4.3
    /// *document base URL* steps 1–3 → *fallback base URL* steps 1–2 (its URL
    /// is DOM §4.5's default "about:blank", its about base URL is null).
    pub fn create_document_node(&mut self) -> Entity {
        self.world.spawn((
            TreeRelation::default(),
            NodeKind::Document,
            DocumentBaseUrl(crate::about_blank_url()),
        ))
    }

    /// Returns the document root entity created by [`create_document_root()`](Self::create_document_root).
    ///
    /// Returns `None` if no document root has been created yet.
    #[must_use]
    pub fn document_root(&self) -> Option<Entity> {
        self.document_root
    }

    /// Create a Window root entity (WHATWG HTML §7.2.2).
    ///
    /// The Window entity is **not** a Node and does **not** participate in
    /// the DOM tree: it carries only the [`NodeKind::Window`] component and
    /// has no `TreeRelation`. It exists purely as a stable ECS address so
    /// that the scripting layer can attach `EventListeners` / other
    /// window-scoped component data to a single entity per `Vm`.
    pub fn create_window_root(&mut self) -> Entity {
        self.world.spawn((NodeKind::Window,))
    }

    /// Locate the single [`NodeKind::Window`] entity, if one exists.
    ///
    /// One Window entity is created per `Vm` (via [`Self::create_window_root`]
    /// at bind time). Engine-independent consumers (e.g. the inline
    /// event-handler detector routing `<body>` WindowEventHandlers content
    /// attributes to the Window per WHATWG HTML §8.1.8.2) need it without a
    /// VM-side handle. Linear scan — only invoked off the hot path (a body
    /// element gaining a WindowEventHandlers `on*` attribute).
    #[must_use]
    pub fn window_entity(&self) -> Option<Entity> {
        self.world
            .query::<(Entity, &NodeKind)>()
            .iter()
            .find(|(_, kind)| matches!(**kind, NodeKind::Window))
            .map(|(entity, _)| entity)
    }

    /// Create a worker global scope root entity (WHATWG HTML §10.2.1.1).
    ///
    /// The worker realm's analog of [`create_window_root`](Self::create_window_root):
    /// the entity carries only the [`NodeKind::Worker`] component, has no
    /// `TreeRelation`, and exists purely as a stable ECS address for the
    /// worker scope's `EventListeners`. One per worker `Vm`.
    pub fn create_worker_global_scope_root(&mut self) -> Entity {
        self.world.spawn((NodeKind::Worker,))
    }

    /// Locate the worker-global-scope entity, if one exists **unambiguously**.
    ///
    /// **Worker-VM DOMs only**: a worker `Vm`'s `EcsDom` holds exactly one
    /// [`NodeKind::Worker`] entity (the worker scope, created at bind time), so
    /// the lookup is unambiguous and returns it. A *main*-VM DOM may hold many
    /// `NodeKind::Worker` entities (one per main-side `Worker` object) — this
    /// helper is not meant for that DOM, so rather than return an arbitrary one
    /// it returns `None` when zero **or more than one** `Worker` entity exists.
    /// Misuse on a main DOM therefore fails safe (no silent misrouting) instead
    /// of resolving to a random `Worker` handle. Linear scan (stops after the
    /// second hit) — only invoked off the hot path (worker bind / WEH routing).
    #[must_use]
    pub fn worker_scope_entity(&self) -> Option<Entity> {
        let mut query = self.world.query::<(Entity, &NodeKind)>();
        let mut workers = query
            .iter()
            .filter(|(_, kind)| matches!(**kind, NodeKind::Worker))
            .map(|(entity, _)| entity);
        match (workers.next(), workers.next()) {
            (Some(entity), None) => Some(entity),
            _ => None,
        }
    }

    /// Create an ownerless text node.
    ///
    /// Test fixture: an ownerless node, which production code cannot create
    /// (production creators take a [`NewNodeOwner`] from
    /// [`node_document_for_new_nodes`](Self::node_document_for_new_nodes)).
    #[cfg(any(test, feature = "fixtures"))]
    pub fn create_text_ownerless_fixture(&mut self, text: impl Into<String>) -> Entity {
        self.create_text_with_owner(text, NewNodeOwner::NONE)
    }

    /// Create a text node whose node document is `owner` (DOM §4.4).
    pub fn create_text_with_owner(
        &mut self,
        text: impl Into<String>,
        owner: NewNodeOwner,
    ) -> Entity {
        self.spawn_node(
            NodeKind::Text,
            (TextContent(text.into()), TreeRelation::default()),
            owner,
        )
    }

    /// Create an ownerless document fragment node.
    ///
    /// Test fixture: an ownerless node, which production code cannot create
    /// (production creators take a [`NewNodeOwner`] from
    /// [`node_document_for_new_nodes`](Self::node_document_for_new_nodes)).
    #[cfg(any(test, feature = "fixtures"))]
    pub fn create_document_fragment_ownerless_fixture(&mut self) -> Entity {
        self.create_document_fragment_with_owner(NewNodeOwner::NONE)
    }

    /// Create a document fragment node whose node document is `owner`
    /// (DOM §4.4).
    pub fn create_document_fragment_with_owner(&mut self, owner: NewNodeOwner) -> Entity {
        self.spawn_node(
            NodeKind::DocumentFragment,
            (TreeRelation::default(),),
            owner,
        )
    }

    /// HTML §4.12.3 establishing steps 1–3: give `template` its associated
    /// **template contents** `DocumentFragment`, returning the fragment entity.
    ///
    /// Spawns a fresh detached [`NodeKind::DocumentFragment`] and forward-links
    /// it via a [`TemplateContents`] component on `template`. Every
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
    /// with that node document (its *host* is not modelled,
    /// `#11-template-contents-host-link`); step 3 links it. A `None` owner (a
    /// documentless context, an orphan clone) gives an orphan fragment. The
    /// parser tiers and `createElement` pass
    /// [`node_document_for_new_nodes(template)`](Self::node_document_for_new_nodes),
    /// the clone post-pass the document its copy was made with.
    pub fn attach_template_contents(
        &mut self,
        template: Entity,
        owner_doc: NewNodeOwner,
    ) -> Entity {
        // Called exactly once per `<template>` creation (both parser tiers,
        // `createElement`, clone post-pass). Re-attaching would orphan the
        // prior fragment (no longer reachable by despawn/adopt), so enforce
        // the single-attach contract in debug rather than silently leaking.
        debug_assert!(
            self.template_contents_fragment(template).is_none(),
            "attach_template_contents called twice on the same <template> \
             (would orphan the prior content fragment)"
        );
        let owner = owner_doc.document().map_or(owner_doc, |document| {
            let inert = self.appropriate_template_contents_owner_document(document);
            self.node_document_for_new_nodes(inert)
        });
        let fragment = self.create_document_fragment_with_owner(owner);
        let _ = self
            .world
            .insert_one(template, TemplateContents { fragment });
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

    /// Create an ownerless comment node.
    ///
    /// Test fixture: an ownerless node, which production code cannot create
    /// (production creators take a [`NewNodeOwner`] from
    /// [`node_document_for_new_nodes`](Self::node_document_for_new_nodes)).
    #[cfg(any(test, feature = "fixtures"))]
    pub fn create_comment_ownerless_fixture(&mut self, data: impl Into<String>) -> Entity {
        self.create_comment_with_owner(data, NewNodeOwner::NONE)
    }

    /// Create a comment node whose node document is `owner` (DOM §4.4).
    pub fn create_comment_with_owner(
        &mut self,
        data: impl Into<String>,
        owner: NewNodeOwner,
    ) -> Entity {
        self.spawn_node(
            NodeKind::Comment,
            (CommentData(data.into()), TreeRelation::default()),
            owner,
        )
    }

    /// Create a document type node whose node document is `owner` (WHATWG
    /// DOM §4.4 *node document*, set upon creation).
    pub fn create_document_type(
        &mut self,
        name: impl Into<String>,
        public_id: impl Into<String>,
        system_id: impl Into<String>,
        owner: NewNodeOwner,
    ) -> Entity {
        let data = DocTypeData {
            name: name.into(),
            public_id: public_id.into(),
            system_id: system_id.into(),
        };
        self.spawn_node(
            NodeKind::DocumentType,
            (data, TreeRelation::default()),
            owner,
        )
    }

    /// Create an attribute node whose node document is `owner` (WHATWG DOM
    /// §4.5 `createAttribute`, `#dom-document-createattribute`: "creating an
    /// attribute given this").
    pub fn create_attribute(
        &mut self,
        local_name: impl Into<String>,
        owner: NewNodeOwner,
    ) -> Entity {
        let data = AttrData {
            local_name: local_name.into(),
            value: String::new(),
            owner_element: None,
        };
        self.spawn_node(NodeKind::Attribute, (data,), owner)
    }

    // ---- Version tracking ----

    /// Bump the `inclusive_descendants_version` on `entity` and propagate to all ancestors.
    ///
    /// This is the Servo-style version cache invalidation mechanism: any tree
    /// mutation on `entity` (child add/remove, text content change, attribute change
    /// via `elidex-dom-api` handlers) sets the same new version counter on `entity`
    /// and all its ancestors up to the root.
    ///
    /// The new version is computed as `max(entity_version, doc_root_version) + 1`,
    /// ensuring a globally monotonic value across the entire tree.
    pub fn rev_version(&mut self, entity: Entity) {
        self.advance_descendants_version(entity, ProjectionChange::Invalidate);
    }

    /// Notify live collections of a change that preserves physical links and slot inputs.
    pub fn rev_version_preserving_assignment(&mut self, entity: Entity) {
        self.advance_descendants_version(entity, ProjectionChange::Unchanged);
    }

    fn advance_descendants_version(&mut self, entity: Entity, change: ProjectionChange) {
        // Suppressed during a complete-subtree teardown (`despawn_subtree`),
        // where every bump would target a doomed node and walk its ancestors.
        if self.version_propagation_suppressed {
            return;
        }
        // Compute a single new version: max of entity and doc_root versions + 1.
        let entity_ver = self.read_rel(entity, |rel| rel.inclusive_descendants_version);
        let doc_root_ver = self.document_root.map_or(0, |dr| {
            self.read_rel(dr, |rel| rel.inclusive_descendants_version)
        });
        let new_version = entity_ver.max(doc_root_ver).wrapping_add(1);

        // Set the same version on entity and all ancestors.
        // When the parent chain ends at a ShadowRoot (no parent), jump to the
        // shadow host and continue propagating, so that LiveCollections rooted
        // at the host see the version change.
        let mut current = Some(entity);
        let mut depth = 0;
        let mut overflow_path = std::collections::HashSet::new();
        while let Some(e) = current {
            // Deep valid trees still reach the document. Pay for cycle detection
            // only after the normal fast path's ancestor budget has been spent.
            if depth > MAX_ANCESTOR_DEPTH && !overflow_path.insert(e) {
                break;
            }
            if change != ProjectionChange::Invalidate {
                self.restamp_slot_projection(
                    e,
                    new_version,
                    change == ProjectionChange::VerifiedPseudoEdit,
                );
            }
            self.update_rel(e, |rel| {
                rel.inclusive_descendants_version = new_version;
            });
            let parent = self
                .world
                .get::<&TreeRelation>(e)
                .ok()
                .and_then(|rel| rel.parent);
            current = if parent.is_some() {
                parent
            } else {
                // No parent -- if this is a ShadowRoot, jump to host.
                self.world.get::<&ShadowRoot>(e).ok().map(|sr| sr.host)
            };
            depth += 1;
        }
    }

    /// Returns the `inclusive_descendants_version` for an entity.
    ///
    /// Returns 0 if the entity does not exist or has no `TreeRelation`.
    #[must_use]
    pub fn inclusive_descendants_version(&self, entity: Entity) -> u64 {
        self.read_rel(entity, |rel| rel.inclusive_descendants_version)
    }

    /// WHATWG DOM §4.9 — the HTML-namespace-gated ASCII-lowercase applied by
    /// get-an-attribute-by-name step 1 / setAttribute() step 2 / hasAttribute()
    /// step 1 (and transitively remove-an-attribute-by-name) — the single
    /// canonical attribute-name caser for **every** name-based lookup
    /// (One-issue-one-way).
    ///
    /// ASCII-lowercase `qname` iff `entity` is an HTML-namespace element
    /// (returning an owned `Cow`); otherwise return the borrowed `qname`
    /// **case-preserved** — so SVG / MathML local names (`viewBox`,
    /// `gradientUnits`, …) survive verbatim. [`Self::is_html_namespace`] gates non-
    /// elements (and foreign elements) to `false`, so they take the
    /// case-preserving `Cow::Borrowed` arm too.
    ///
    /// The `Cow` borrows the **argument** `qname`, never `&self`, so a caller
    /// can hand the result straight to a later `&mut self` write
    /// (`apply_set_attribute(dom, …, resolved, …)`) without a borrow conflict.
    ///
    /// ## Gate completeness (spec note)
    ///
    /// DOM gates the lowercase on *"the element is in the HTML namespace AND
    /// its node document is an HTML document"*. elidex has **no** node-document-
    /// type predicate at the ECS layer and the [`Namespace`] enum is
    /// `{Html, Svg, MathMl}`, so "an HTML-namespace element inside an XML
    /// document" is not a representable state — [`Self::is_html_namespace`] is the
    /// **complete** available gate and resolves the only representable concern
    /// (SVG / MathML case-preservation). Folding a future `is_html_document`
    /// conjunct is a one-line localized change here (there is exactly ONE
    /// resolver), so no re-sweep is owed.
    #[must_use]
    pub fn resolve_attribute_qname<'a>(&self, entity: Entity, qname: &'a str) -> Cow<'a, str> {
        if self.is_html_namespace(entity) {
            Cow::Owned(qname.to_ascii_lowercase())
        } else {
            Cow::Borrowed(qname)
        }
    }

    // ---- AssociatedDocument (WHATWG §4.4 "node document") ----

    /// Validate the node document a spawn path is about to stamp
    /// (`spawn_node` for the `create_*_with_owner` creators, and the
    /// cloner).  Returns the entity unchanged when it
    /// still points at a live [`NodeKind::Document`]; returns `None`
    /// otherwise (destroyed / non-Document / never set).
    ///
    /// Write-time counterpart to the read-time validation in
    /// [`node_document`](Self::node_document): both layers together
    /// guarantee that an [`AssociatedDocument`] component in the
    /// world always points at a real Document as long as it persists.
    /// A `debug_assert!` fires when the caller passes a non-Document
    /// owner so misuse surfaces immediately in test builds while
    /// release builds keep the silent-skip safety net.
    fn validate_owner_document(&self, owner: Option<Entity>) -> Option<Entity> {
        let doc = owner?;
        if self.is_live_document(doc) {
            Some(doc)
        } else {
            debug_assert!(
                false,
                "a spawn path was given a node document that is not a live Document entity"
            );
            None
        }
    }

    /// Returns the [`AssociatedDocument`] component value for an
    /// entity, or `None` if absent.
    ///
    /// The raw component — readers use [`node_document`](Self::node_document),
    /// which adds the Document self-case and the liveness check.
    #[must_use]
    pub(crate) fn get_associated_document(&self, entity: Entity) -> Option<Entity> {
        self.world
            .get::<&AssociatedDocument>(entity)
            .ok()
            .map(|a| a.0)
    }

    /// Attach or overwrite an entity's [`AssociatedDocument`] (WHATWG
    /// §4.4 "node document").
    ///
    /// Idempotent: inserts when absent, updates in place when present.
    /// Returns `false` if the entity has been destroyed.
    pub(crate) fn set_associated_document(&mut self, entity: Entity, doc: Entity) -> bool {
        if !self.contains(entity) {
            return false;
        }
        if let Ok(mut slot) = self.world.get::<&mut AssociatedDocument>(entity) {
            slot.0 = doc;
            return true;
        }
        self.world
            .insert_one(entity, AssociatedDocument(doc))
            .is_ok()
    }

    /// WHATWG DOM §4.4 `ownerDocument` getter (`#dom-node-ownerdocument`):
    /// `None` if `entity` is a Document, else its node document
    /// ([`Self::node_document`]) — `None` too for a node without one (its
    /// document was destroyed; it was created ownerless, i.e. on behalf of a
    /// fragment-parse context or a non-node source that has no node document,
    /// see [`Self::node_document_for_new_nodes`]; or a test fixture).
    #[must_use]
    pub fn owner_document(&self, entity: Entity) -> Option<Entity> {
        if matches!(self.node_kind(entity), Some(NodeKind::Document)) {
            return None;
        }
        self.node_document(entity)
    }
}

/// Zero-allocation iterator over direct children of a DOM node.
///
/// Created by [`EcsDom::children_iter()`].
pub struct ChildrenIter<'a> {
    pub(crate) dom: &'a EcsDom,
    pub(crate) next: Option<Entity>,
    pub(crate) remaining: usize,
}

impl Iterator for ChildrenIter<'_> {
    type Item = Entity;

    fn next(&mut self) -> Option<Entity> {
        loop {
            let entity = self.next?;
            if self.remaining == 0 {
                self.next = None;
                return None;
            }
            self.remaining -= 1;
            self.next = self.dom.read_rel(entity, |rel| rel.next_sibling);
            // M1: Skip ShadowRoot entities -- not exposed as children.
            if self.dom.world.get::<&ShadowRoot>(entity).is_err() {
                return Some(entity);
            }
        }
    }
}

/// Zero-allocation reverse iterator over direct children of a DOM node.
///
/// Walks from `last_child` via `prev_sibling` — yields children in
/// reverse sibling order.  Like [`ChildrenIter`], internal
/// [`ShadowRoot`] entities are skipped so the yielded items are the
/// externally visible direct children.  Stops after
/// [`MAX_ANCESTOR_DEPTH`] iterations to guard against corrupted
/// sibling chains.  Created by [`EcsDom::children_iter_rev()`].
pub struct ChildrenIterRev<'a> {
    pub(crate) dom: &'a EcsDom,
    pub(crate) next: Option<Entity>,
    pub(crate) remaining: usize,
}

impl Iterator for ChildrenIterRev<'_> {
    type Item = Entity;

    fn next(&mut self) -> Option<Entity> {
        loop {
            let entity = self.next?;
            if self.remaining == 0 {
                self.next = None;
                return None;
            }
            self.remaining -= 1;
            self.next = self.dom.read_rel(entity, |rel| rel.prev_sibling);
            if self.dom.world.get::<&ShadowRoot>(entity).is_err() {
                return Some(entity);
            }
        }
    }
}

impl Default for EcsDom {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;
