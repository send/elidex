//! Subtree teardown and the HTML §13.4 fragment-build frame for [`EcsDom`].
//!
//! - `destroy_entity` — single-node "hard delete": detach, fire one
//!   `MutationEvent::Remove`, orphan the children, despawn from the world.
//! - `despawn_subtree` — raw structural teardown of a whole subtree
//!   (shadow-including, event-free), reclaiming every entity inside a
//!   [`TeardownWindow`].
//! - `begin_detached_fragment` / `finish_detached_fragment` — the throwaway
//!   document of an HTML §13.4 fragment parse.
//!
//! These live together because they share the `detach` / `fire_after_remove`
//! plumbing and the uncapped shadow-inclusive walk
//! ([`EcsDom::for_each_uncapped_shadow_inclusive`], `walkers.rs`), and belong with the
//! tree-mutation family.

use super::super::{DispatcherSlot, EcsDom};
use crate::components::{Attributes, FragmentParseRoot, ShadowRoot};
use crate::dom::DispatcherTake;
use hecs::Entity;

/// The window of a complete subtree teardown: a [`DispatcherTake`] plus the two
/// suppression flags.
///
/// - `version_propagation_suppressed`: `destroy_entity` ends with
///   `rev_version(parent)`, which walks all ancestors (O(depth)); per node that is
///   O(n²) for a maliciously deep subtree. Inside the window a bump is deferred to a
///   marker on its target.
/// - `focus_clear_suppressed`: with the dispatcher out, `destroy_entity` runs
///   `clear_focus_if_disconnected`, a full `ElementState` world scan; per node that
///   is an O(n·world) sweep.
///
/// [`Self::close`] writes the flags back, pays the deferred work (one focus reset,
/// one bump for each surviving marked target) and then closes the take. An unwind
/// writes the flags back and restores the dispatcher, and pays nothing. The flags
/// return to their values at [`Self::open`], so an inner window leaves an outer
/// one's suppression on.
#[must_use = "close the window on every returning path"]
pub(in crate::dom) struct TeardownWindow<'a> {
    take: DispatcherTake<'a>,
    /// The version and focus flags as they were at `open`; emptied by
    /// `restore_flags`.
    saved: Option<(bool, bool)>,
}

impl<'a> TeardownWindow<'a> {
    pub(in crate::dom) fn open(dom: &'a mut EcsDom) -> Self {
        let version = std::mem::replace(&mut dom.version_propagation_suppressed, true);
        let focus = std::mem::replace(&mut dom.focus_clear_suppressed, true);
        Self {
            take: DispatcherTake::open(dom),
            saved: Some((version, focus)),
        }
    }

    /// Lends the dom to the window's body.
    pub(in crate::dom) fn dom(&mut self) -> &mut EcsDom {
        self.take.dom()
    }

    /// Destroys an admitted set, given as `(entity, enclosing tree)` with parents
    /// before children.
    ///
    /// Deepest first: each `destroy_entity` runs before its parent orphans it. The
    /// set is frozen, so the link mutations do not affect the order.
    /// `destroy_entity` skips its own admission check while the version flag is on,
    /// so the caller must have admitted the whole set.
    pub(in crate::dom) fn reclaim(&mut self, nodes: Vec<(Entity, Option<Entity>)>) {
        let dom = self.dom();
        for (entity, parent_tree) in nodes.into_iter().rev() {
            dom.invalidate_teardown_parent(dom.get_parent(entity), parent_tree);
            let _ = dom.destroy_entity(entity);
        }
    }

    /// Closes the window on a returning path: the flags, then the deferred work,
    /// then the dispatcher.
    pub(in crate::dom) fn close(mut self) {
        // With the version flag still on, the bumps below would be deferred again.
        self.restore_flags();
        let dom = self.dom();
        // A focused node inside the subtree took its `FOCUS` bit with it; this one
        // sweep covers a holder that the teardown disconnected.
        dom.clear_focus_if_disconnected();
        dom.finish_slot_teardown();
        self.take.close_in_place();
    }

    /// Writes the saved flags back, once.
    fn restore_flags(&mut self) {
        if let Some((version, focus)) = self.saved.take() {
            let dom = self.take.dom();
            dom.version_propagation_suppressed = version;
            dom.focus_clear_suppressed = focus;
        }
    }
}

impl Drop for TeardownWindow<'_> {
    /// Writes the flags back when `close` was not reached; the `take` field then
    /// drops and restores the dispatcher.
    fn drop(&mut self) {
        self.restore_flags();
    }
}

impl EcsDom {
    /// Destroy an entity and remove it from the world entirely.
    ///
    /// The entity is first detached from its parent. Children are NOT
    /// recursively destroyed; they become clean orphans (parent and sibling
    /// links are cleared so they do not hold dangling references to the destroyed entity).
    ///
    /// Shadow DOM cleanup: if the entity is a shadow root, the host's
    /// `ShadowHost` component is removed. If the entity is a shadow host,
    /// the shadow root's `ShadowRoot` component is removed. This prevents
    /// stale cross-references after destruction.
    ///
    /// Inert template document cleanup: destroying a Document destroys its
    /// associated inert template document (HTML §4.12.3, linked by
    /// its private document association),
    /// so the rule never returns a destroyed one while its Document lives. A
    /// node whose node document was that inert document reads `None` through
    /// [`Self::node_document`]'s liveness check. No spec counterpart (the
    /// spec's lifetime is garbage collection).
    ///
    /// # Mutation dispatch contract
    ///
    /// Fires [`MutationEvent::Remove`](super::super::MutationEvent::Remove)
    /// exactly once if `entity` has a parent AND `entity` is not itself a
    /// shadow root, with the pre-removal index in the parent's child
    /// list. Descendant entities orphaned by the destroy do NOT receive
    /// individual `Remove` events — this is a "hard delete" with no
    /// per-descendant notification.
    ///
    /// Consumers (e.g. `LiveRangeRegistry`) MUST tolerate dangling boundary
    /// container references and lazily collapse such Ranges on next access
    /// (e.g. by checking [`Self::contains`] before use). Destroying a
    /// shadow root fires nothing: although `attach_shadow` sets
    /// `TreeRelation.parent = Some(host)`, a shadow root is not a child of
    /// its host (DOM §4.8).
    ///
    /// Returns `false` if the entity does not exist.
    #[must_use = "returns false if the entity does not exist"]
    pub fn destroy_entity(&mut self, entity: Entity) -> bool {
        if !self.contains(entity) {
            return false;
        }
        if !self.version_propagation_suppressed && !self.verified_single_target(entity) {
            self.invalidate_world_projections();
            return false;
        }
        let capture = self
            .prepare_despawn
            .and_then(|prepare| prepare(self, entity));
        // Clean up shadow DOM cross-references before despawn.
        // Extract references first to avoid borrow conflicts.
        let shadow_host_of = self.world.get::<&ShadowRoot>(entity).ok().map(|sr| sr.host);
        let shadow_root_of = self
            .world
            .get::<&crate::components::ShadowHost>(entity)
            .ok()
            .map(|sh| sh.shadow_root);
        // Publishing needs a physical attachment. A surviving reciprocal pointer
        // must also be retired when the physical edge was unlinked earlier.
        let shadow_pairs = || {
            shadow_host_of
                .map(|host| (host, entity))
                .into_iter()
                .chain(shadow_root_of.map(|root| (entity, root)))
        };
        for (host, root) in shadow_pairs() {
            if self.verify_attachment(host, root).is_ok() {
                self.clear_shadow_assignments(root);
            }
        }
        // Capture parent + pre-removal index + pre-detach connectedness for the
        // Remove hook before detach (same `was_connected` gating rationale as
        // `remove_child`). These feed ONLY `fire_after_remove`, so when no
        // dispatcher is installed skip them — `is_connected` is O(ancestor
        // depth), and recomputing it per node would make a deep
        // `despawn_subtree` O(n²) (a maliciously deep fragment's rollback).
        let parent = self.get_parent(entity);
        let fire = if matches!(self.dispatcher, DispatcherSlot::Installed(_)) {
            self.index_in_parent(entity)
                .map(|idx| (idx, self.is_connected(entity)))
        } else {
            None
        };

        self.invalidate_slot_routes(entity);
        self.retire_root_projection(entity);
        self.invalidate_projection_source(entity);
        self.update_iframe_connections(entity, false);
        self.detach(entity);
        if let Some(parent) = parent {
            self.slot_children_changed(parent, entity);
        }
        self.forget_manual_links(entity);

        // Fire BEFORE orphaning children + despawn so:
        //  - the shadow-root suppression check inside `fire_after_remove`
        //    (which inspects `entity`'s `ShadowRoot` component) still
        //    sees the live entity, AND
        //  - descendant walks rooted at children's `parent` chain still
        //    reach `entity` — `LiveRangeRegistry::finalize_pending`
        //    uses [`EcsDom::is_ancestor_or_self`] which walks UPWARD
        //    from a Range boundary container through `get_parent`; that
        //    walk only finds `entity` while children still hold their
        //    parent link.
        //
        // Without this ordering, a Range boundary on a still-live
        // descendant of `entity` would silently miss the
        // `(parent, removed_index)` collapse required by DOM §4.2.3
        // "remove" step 3 → live range pre-remove steps (DOM §5.6 Interface
        // Range), steps 4–5 (Copilot PR186 R2 #3).
        let defer_focus_clear = if let (Some(p), Some((idx, was_connected))) = (parent, fire) {
            self.fire_after_remove(entity, p, idx, was_connected);
            false
        } else {
            // No MutationDispatcher — OR `entity` is a parentless root (e.g. the
            // Document, for which `index_in_parent` is `None`) — so
            // `fire_after_remove` and its silent §2.1.4 focused-area reset were
            // skipped. The reset must still run (destroying a connected ancestor
            // *orphans*, not despawns, its focused descendant, so a surviving
            // `FOCUS` bit would resurrect on reattach), but it is DEFERRED to
            // after despawn below: a descendant is only genuinely disconnected
            // once `entity` is gone and its children unlinked. Running it here
            // would wrongly see a descendant of a not-yet-despawned Document root
            // as still connected (its `is_connected` walk reaches the live root).
            true
        };

        if fire.is_some()
            && (self.get_parent(entity).is_some() || !self.verified_single_target(entity))
        {
            self.invalidate_world_projections();
            return false;
        }
        if let Some(fragment) = self.template_contents_fragment(entity) {
            let _ = self
                .world
                .remove_one::<crate::components::TemplateHost>(fragment);
        }
        // Read before the despawn takes the link with `entity`.
        let inert_template_document = self.linked_inert_template_document(entity);

        self.release_inert_association(entity, inert_template_document);

        for (host, root) in shadow_pairs() {
            if self.reciprocal_shadow_links(host, root) {
                if root == entity {
                    let _ = self.world.remove_one::<crate::components::ShadowHost>(host);
                    self.rev_version(host);
                } else {
                    self.invalidate_slot_routes(root);
                    self.retire_root_projection(root);
                    let _ = self.world.remove_one::<ShadowRoot>(root);
                    self.rev_version(root);
                }
            }
        }

        // Keep parent chains intact through the removal hook above.
        self.orphan_children_before_despawn(entity);
        if let Some(capture) = capture {
            capture(self);
        }
        self.despawn_with_link_revision(entity);
        if self.projection_recovery_pending {
            self.invalidate_world_projections();
        }

        // Deferred §2.1.4 focused-area reset (no-dispatcher / parentless-root
        // path): with `entity` now despawned and its children orphaned, a focused
        // descendant left dangling by this teardown is disconnected, so its stale
        // `FOCUS` bit is cleared (idempotent — a no-op when the holder stays
        // connected). The dispatcher path already reset focus in `fire_after_remove`.
        if defer_focus_clear && !self.focus_clear_suppressed {
            self.clear_focus_if_disconnected();
        }

        if let Some(inert) = inert_template_document {
            let _ = self.destroy_entity(inert);
        }

        true
    }

    fn orphan_children_before_despawn(&mut self, entity: Entity) {
        self.invalidate_slot_routes(entity);
        self.invalidate_projection_source(entity);
        let first_child = self.read_rel(entity, |rel| rel.first_child);
        let mut child = first_child;
        while let Some(c) = child {
            let next = self.get_next_sibling(c);
            self.invalidate_slot_routes(c);
            self.invalidate_projection_source(c);
            self.clear_rel(c);
            child = next;
        }

        if first_child.is_some() {
            // A despawn callback can read both a new list and a saved snapshot.
            self.update_rel(entity, |rel| {
                rel.first_child = None;
                rel.last_child = None;
                rel.exposed_child_count = 0;
                rel.child_element_count = 0;
                rel.update_element_ends(None);
            });
            self.rev_version(entity);
        }
    }

    /// Despawn `root` and its entire subtree (shadow-including), returning
    /// `false` if `root` does not exist.
    ///
    /// Where [`Self::destroy_entity`] removes a single node and *orphans*
    /// its descendants (clearing their parent/sibling links but leaving them
    /// live in the world), this tears the whole subtree out of existence.
    /// It is the teardown counterpart used when a detached subtree must leave
    /// no live remnant — e.g. the strict HTML fragment parser's synthetic
    /// `<html>` root on the parse-error rollback path, where leaving the
    /// partially-built subtree as orphaned live entities would pollute the
    /// caller's `EcsDom` and break the parser's "dom is pristine on failure"
    /// isolation contract.
    ///
    /// Iterative explicit-stack walk — matches the deep-DOM
    /// stack-overflow-safe family (`nodes_equal` / `clone_children_recursive`)
    /// so a pathologically deep subtree cannot blow Rust's call stack. The full
    /// descendant set is snapshotted from the intact tree first, then each node
    /// is destroyed deepest-first; the snapshot makes the destroy order
    /// independent of the link mutations [`Self::destroy_entity`] performs as it
    /// goes. The enumeration is **uncapped in both depth and breadth**
    /// ([`Self::child_list_uncapped`], not the `MAX_ANCESTOR_DEPTH`-capped
    /// `children` / `for_each_shadow_inclusive_descendant`) — a complete
    /// teardown must reach every node or it leaks; a `visited` set replaces the
    /// caps as the corruption/cycle termination guard.
    ///
    /// **Raw structural teardown — fires no mutation events.** The walk runs
    /// inside a `TeardownWindow`, which suppresses dispatch, so this is *not* a
    /// connected-subtree removal: it does not run the WHATWG DOM "remove" steps
    /// and emits no `MutationEvent`s. That keeps it a layering-clean primitive — the
    /// remove algorithm (which owns shadow-host `disconnectedCallback`
    /// ordering: a host's shadow tree must be visited before the host's
    /// `ShadowHost` back-reference is cleared) lives in the DOM layer, not
    /// here. Were this primitive to fire events, the deepest-first walk would
    /// tear a host's shadow root out ahead of the host and the consumer would
    /// miss the shadow tree's `disconnectedCallback`s. Suppressing dispatch
    /// makes that unreachable *by construction*, so callers needing removal
    /// semantics on a connected subtree must go through the DOM remove path,
    /// not this reclaim-the-entities primitive.
    pub fn despawn_subtree(&mut self, root: Entity) -> bool {
        if !self.contains(root) {
            return false;
        }
        // Snapshot the full shadow-inclusive descendant set (uncapped in depth
        // and breadth — teardown must reach every node or it leaks).
        let Some(nodes) = self.verified_subtree(root).filter(|_| {
            self.world
                .get::<&crate::components::TemplateHost>(root)
                .is_err()
        }) else {
            self.invalidate_world_projections();
            return false;
        };
        let mut window = TeardownWindow::open(self);
        window.reclaim(nodes);
        window.close();
        true
    }

    // With version propagation suppressed, invalidate both the parent's light
    // list and the enclosing tree's slot discovery before unlink publication.
    fn invalidate_teardown_parent(&mut self, parent: Option<Entity>, parent_tree: Option<Entity>) {
        if let Some(root) = parent.and_then(|p| self.get_shadow_root(p)) {
            self.mark_projection_dirty(root);
        }
        if let Some(root) = parent_tree {
            self.mark_projection_dirty(root);
        }
    }

    /// Set up a WHATWG HTML §13.4 throwaway fragment build — the prologue
    /// companion to [`Self::finish_detached_fragment`], single-sourcing the
    /// setup both fragment backends (strict `elidex-html-parser-strict` +
    /// tolerant `elidex-html-parser`) share.
    ///
    /// Returns `(window, document, root)`:
    /// - **suppresses mutation dispatch** (returns the open [`DispatcherTake`],
    ///   through which the caller reaches the dom): the synthetic Document root is
    ///   `is_connected`, so building under it would otherwise fire insert/remove
    ///   events on internal fragment nodes the caller has not yet placed —
    ///   custom-element / observer / Range consumers must not react to them. The
    ///   caller's placement of the returned detached nodes fires the real events.
    /// - a **throwaway `Document`** created cache-free (`create_document_node`,
    ///   NOT `create_document_root`) so it never clobbers the caller's persistent
    ///   `document_root` cache.
    /// - a synthetic `<html>` **root** created in the throwaway (*initialize
    ///   an HTML fragment parser* step 12) and appended to it (step 13; the
    ///   caller then pushes it as the sole
    ///   initial entry on the stack of open elements). The parent link is
    ///   load-bearing: the strict parse-error rollback is
    ///   `despawn_subtree(document)`, which reaches `root` and everything built
    ///   under it only through this link — without it the subtree leaks.
    /// - `FragmentParseRoot` on root, carrying `context`'s node document
    ///   (*initialize an HTML fragment parser* step 15: the insertion target
    ///   redirection map's entry for root, whose fragment the *HTML fragment
    ///   parsing algorithm*'s step 2 creates in the target's node document). Every
    ///   node created on behalf of root or below it takes its node document
    ///   from [`Self::node_document_for_new_nodes`], so it holds the context's
    ///   document from its creation, never the throwaway.
    ///
    /// Teardown is **caller-owned** (not folded into the guard) because the two
    /// backends diverge: the success path runs [`Self::finish_detached_fragment`]
    /// (detach + despawn), while the strict parse-error path tears the
    /// throwaway subtree out without returning anything. The caller closes the
    /// returned guard after whichever teardown it runs; an unwind drops the
    /// guard, which restores the dispatcher too but tears nothing down.
    ///
    /// WHATWG HTML §13.4 *HTML fragment parsing algorithm*
    /// (`#html-fragment-parsing-algorithm`) steps 1–3 and *initialize an HTML
    /// fragment parser* (`#initialize-an-html-fragment-parser`) steps 12, 13, 15.
    pub fn begin_detached_fragment(
        &mut self,
        context: Entity,
    ) -> (DispatcherTake<'_>, Entity, Entity) {
        let mut window = DispatcherTake::open(self);
        let dom = window.dom();
        let document = dom.create_document_node();
        let owner = dom.node_document_for_new_nodes(document);
        let root = dom.create_element_with_owner("html", Attributes::default(), owner);
        // Keep the side effect outside `debug_assert!` (compiled out in release).
        let ok = dom.append_child(document, root);
        debug_assert!(ok, "appending a fresh root to a fresh document cannot fail");
        let redirect_document = dom.node_document(context);
        let _ = dom
            .world
            .insert_one(root, FragmentParseRoot { redirect_document });
        (window, document, root)
    }

    /// Finish a WHATWG HTML §13.4 fragment build on a throwaway document:
    /// return `root`'s children **detached** (parentless) in tree order, then
    /// tear down the throwaway `root` + `document`. This is elidex's model of
    /// the algorithm's result: the spec routes root's content into a
    /// `DocumentFragment` through the insertion target redirection map and
    /// returns that fragment; elidex returns the detached children instead.
    ///
    /// No re-home runs: every node the build created under root or below took
    /// the context's node document at its creation (root redirects, see
    /// [`Self::node_document_for_new_nodes`]), so the algorithm's step 6
    /// ("Adopt fragment into target's node document") is the identity, as it
    /// is in the spec, whose step 2 creates the fragment in target's node
    /// document. A documentless context's nodes are ownerless from creation.
    ///
    /// [`Self::child_list_uncapped`] snapshots the children **before**
    /// `destroy_entity(root)` orphans them (uncapped, so a fragment with very
    /// many top-level nodes does not lose its tail). This is the single
    /// canonical teardown shared by both fragment backends (strict
    /// `elidex-html-parser-strict` + tolerant `elidex-html-parser`) so the two
    /// never hand-mirror the detach/despawn sequence.
    ///
    /// WHATWG HTML §13.4 *HTML fragment parsing algorithm*
    /// (`#html-fragment-parsing-algorithm`) steps 6–7.
    pub fn finish_detached_fragment(
        &mut self,
        root: Entity,
        document: Entity,
    ) -> Option<Vec<Entity>> {
        if self.get_parent(root) != Some(document)
            || self.admit_child_list(document)? != [root]
            || !self.verified_ownership(document)
            || !self.verified_ownership(root)
        {
            self.invalidate_world_projections();
            return None;
        }
        let children = self.admit_child_list(root)?;
        (self.destroy_entity(root) && self.destroy_entity(document)).then_some(children)
    }
}
