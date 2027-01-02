//! Core session state coordinating identity mapping and mutation buffering.

use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

use elidex_css::Stylesheet;
use elidex_ecs::{EcsDom, Entity};

use crate::event_queue::{EventQueue, QueuedEvent};
use crate::identity_map::IdentityMap;
use crate::mutation::{apply_mutation, Mutation, MutationRecord};
use crate::types::{ComponentKind, DomApiError, JsObjectRef};

/// Synchronous DOM effects, matched before the next operation can change ancestry.
/// A Wasm host that permits JS reentry (#11-wasm-user-import-host-fn-builder)
/// must schedule pending observer and slot notifications before reentering JS.
pub trait DomOperationEffects {
    /// DOM §4.2.3 remove step 15, even when observer notification is suppressed.
    fn follow_removals(&mut self, dom: &mut EcsDom, record: &MutationRecord) -> bool;

    /// DOM §4.3.2. Return whether delivery is needed.
    fn match_record(
        &mut self,
        dom: &EcsDom,
        record: &MutationRecord,
        path: &mut dyn Iterator<Item = Entity>,
    ) -> bool;
}

/// CSSOM §6.1.2. Parsed owner generation.
#[derive(Debug)]
pub struct CssomSheetState {
    pub parsed: Stylesheet,
    pub snapshot_version: u64,
    /// Keep the allocation alive for identity comparison, even when a
    /// replacement link source starts at the same version.
    pub link_source: Option<std::sync::Arc<str>>,
}

/// CSSOM §6.4. A deleted rule keeps the subtree below it, independently
/// of the owner’s current stylesheet. Only live wrappers keep the tree alive.
#[derive(Debug, Default)]
pub struct DetachedRules {
    trees: HashMap<u64, Stylesheet>,
    roots: HashMap<(Entity, u64), u64>,
}

impl DetachedRules {
    pub fn insert(&mut self, owner: Entity, root: u64, tree: Stylesheet) {
        for id in tree.rule_ids() {
            self.roots.insert((owner, id), root);
        }
        self.trees.insert(root, tree);
    }

    #[must_use]
    pub fn get(&self, owner: Entity, id: u64) -> Option<&Stylesheet> {
        self.trees.get(self.roots.get(&(owner, id))?)
    }

    /// Edit only the detached tree. The owner key locates its wrappers,
    /// but no source or generation of the owner's sheet participates.
    pub fn edit<R>(
        &mut self,
        owner: Entity,
        id: u64,
        edit: impl FnOnce(&mut Stylesheet) -> R,
    ) -> Option<R> {
        let root = *self.roots.get(&(owner, id))?;
        let tree = self.trees.get_mut(&root)?;
        for old in tree.rule_ids() {
            self.roots.remove(&(owner, old));
        }
        let result = edit(tree);
        for new in tree.rule_ids() {
            self.roots.insert((owner, new), root);
        }
        Some(result)
    }

    /// Membership snapshot used to connect wrappers during GC.
    #[must_use]
    pub fn roots(&self) -> &HashMap<(Entity, u64), u64> {
        &self.roots
    }

    pub fn discard(&mut self, owner: Entity, root: u64) {
        if let Some(tree) = self.trees.remove(&root) {
            for id in tree.rule_ids() {
                self.roots.remove(&(owner, id));
            }
        }
    }

    pub fn retain(&mut self, live: &std::collections::HashSet<u64>) {
        self.trees.retain(|root, _| live.contains(root));
        self.roots.retain(|_, root| live.contains(root));
    }
}

/// Central session state for a single script execution context.
///
/// `SessionCore` coordinates:
/// - **Identity mapping** — stable JS object references for ECS entities
/// - **Mutation buffering** — DOM changes are recorded and applied on [`flush()`](Self::flush)
/// - **CSSOM stylesheet cache** — parsed `Stylesheet` per `<style>` for
///   `CSSStyleSheet` rule-list stability across `insertRule`/`deleteRule`
///   (CSSOM §6.1.2)
///
/// In Phase 2's single-threaded model, `flush()` is called at the end of each
/// script task (microtask checkpoint).
#[derive(Debug)]
pub struct SessionCore {
    layout_reader: Option<Box<dyn LayoutReader>>,
    identity: IdentityMap,
    pending: Vec<Mutation>,
    /// MutationObserver records produced by **already-applied** synchronous DOM
    /// operations, awaiting `notify` + microtask delivery (WHATWG DOM §4.3.2).
    /// Distinct from `pending` (which holds *deferred* mutations applied at
    /// `flush`): records here are for writes that already went through the
    /// `EcsDom` chokepoint, so they preserve read-your-writes. The VM drains
    /// this once per bridge op (`invoke_dom_api`) into `queue_mutation_record`.
    notify_records: Vec<MutationRecord>,
    operation_sequence: Option<Arc<AtomicU64>>,
    operation_mark: u64,
    replacements: Vec<(u64, MutationRecord)>,
    event_queue: EventQueue,
    /// Per-`<style>` parsed-stylesheet cache for CSSOM rule-list APIs.
    pub cssom_sheets: HashMap<Entity, CssomSheetState>,
    /// Upper bound across all sheets, including evicted cache entries. A
    /// retained CSSRule wrapper must never address a later generation.
    pub cssom_next_rule_id: u64,
    pub detached_rules: DetachedRules,
    cssom_identity: std::sync::Arc<()>,
}

/// Rendering owner supplied at document binding. Refresh must not dispatch script.
pub trait LayoutReader: std::fmt::Debug + Send + Sync {
    /// Update the fallback URL for synchronous reads in this callback.
    fn document_url_changed(&mut self, url: &url::Url);

    /// Publish current screen geometry and report whether `property` applies to the target's
    /// box (`width`: CSS 2 §10.2; `transform-origin`: CSS Transforms 1 §4), which decides
    /// whether its resolved value is the used value (CSSOM §9).
    ///
    /// # Errors
    /// Returns the renderer's error if the synchronous read cannot proceed.
    fn refresh(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
        property: &str,
    ) -> Result<bool, DomApiError>;

    /// The styles from the document down to `target`, an element of its flat tree, `target`
    /// last, where the published style does not answer for a value that no box decides:
    /// `target` has none yet, or script has been given such an answer since the last frame.
    /// `None` where the published style answers. Publishes nothing.
    ///
    /// # Errors
    /// Returns the renderer’s error if a required synchronous layout cannot proceed.
    fn style_path(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
    ) -> Result<Option<Vec<(Entity, elidex_plugin::ComputedStyle)>>, DomApiError>;

    /// Publish current screen layout before reading a scroll range.
    ///
    /// # Errors
    /// Returns the renderer's error if synchronous layout cannot proceed.
    fn ensure_layout(&mut self, dom: &mut EcsDom, target: Entity) -> Result<(), DomApiError>;

    /// Before a read of boxes: publish a pass where [`Self::style_path`] has answered for an
    /// element that no pass has laid out.
    ///
    /// # Errors
    /// Returns the renderer’s error if a required synchronous layout cannot proceed.
    fn refresh_boxes(&mut self, dom: &mut EcsDom, target: Entity) -> Result<(), DomApiError>;

    /// Refresh screen layout and collect HTML §3.2.7 text for a rendered target.
    ///
    /// # Errors
    /// Returns the renderer's error if the synchronous read cannot proceed.
    fn rendered_text(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
    ) -> Result<Option<Vec<elidex_plugin::RenderedTextItem>>, DomApiError>;
}

impl SessionCore {
    /// Compare session identity across binding gaps without retaining the session.
    #[must_use]
    pub fn cssom_identity(&self) -> std::sync::Weak<()> {
        std::sync::Arc::downgrade(&self.cssom_identity)
    }

    /// Keep same-script reads current after a synchronous history write.
    pub fn document_url_changed(&mut self, url: &url::Url) {
        if let Some(reader) = self.layout_reader.as_mut() {
            reader.document_url_changed(url);
        }
    }

    /// Install the current document and viewport inputs before entering script.
    pub fn set_layout_reader(&mut self, reader: impl LayoutReader + 'static) {
        self.layout_reader = Some(Box::new(reader));
    }

    /// Whether `property` applies to the target's box ([`LayoutReader::refresh`]); `None`
    /// when there is no renderer, which can only expose computed values.
    ///
    /// # Errors
    /// Returns the renderer's error if the synchronous read cannot proceed.
    pub fn refresh_layout(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
        property: &str,
    ) -> Result<Option<bool>, DomApiError> {
        self.layout_reader
            .as_mut()
            .map(|reader| reader.refresh(dom, target, property))
            .transpose()
    }

    /// [`LayoutReader::style_path`]; `None` also without a renderer.
    ///
    /// # Errors
    /// Returns the renderer’s error if a required synchronous layout cannot proceed.
    pub fn style_path(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
    ) -> Result<Option<Vec<(Entity, elidex_plugin::ComputedStyle)>>, DomApiError> {
        self.layout_reader
            .as_mut()
            .map_or(Ok(None), |reader| reader.style_path(dom, target))
    }

    /// [`LayoutReader::ensure_layout`]. Without a renderer use existing output.
    ///
    /// # Errors
    /// Returns the renderer's error if synchronous layout cannot proceed.
    pub fn ensure_layout(&mut self, dom: &mut EcsDom, target: Entity) -> Result<(), DomApiError> {
        if let Some(reader) = self.layout_reader.as_mut() {
            reader.ensure_layout(dom, target)?;
        }
        Ok(())
    }

    /// [`LayoutReader::refresh_boxes`] for reads of previously published boxes.
    ///
    /// # Errors
    /// Returns the renderer’s error if a required synchronous layout cannot proceed.
    pub fn refresh_boxes(&mut self, dom: &mut EcsDom, target: Entity) -> Result<(), DomApiError> {
        if let Some(reader) = self.layout_reader.as_mut() {
            reader.refresh_boxes(dom, target)?;
        }
        Ok(())
    }

    /// HTML §3.2.7. Without a renderer or a rendered target the caller
    /// falls back to descendant text content.
    ///
    /// # Errors
    /// Returns the renderer's error if the synchronous read cannot proceed.
    pub fn rendered_text(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
    ) -> Result<Option<Vec<elidex_plugin::RenderedTextItem>>, DomApiError> {
        self.layout_reader
            .as_mut()
            .map_or(Ok(None), |reader| reader.rendered_text(dom, target))
    }

    /// Read delivered visibility for the receiver Document (HTML §6.2).
    #[must_use]
    pub fn document_is_visible(&self, dom: &EcsDom, document: Entity) -> bool {
        dom.document_is_visible(document)
    }

    /// Publish an HTMLSlotElement.assign call synchronously after WebIDL coercion.
    pub fn assign_slot(
        &mut self,
        dom: &mut EcsDom,
        slot: Entity,
        nodes: Vec<Entity>,
    ) -> Result<(), elidex_ecs::SlotAssignError> {
        dom.slot_assign(slot, nodes)
    }

    /// Share the native exit boundary with reactions and inserted scripts.
    /// A record cannot cross a binding change.
    pub fn set_operation_sequence(&mut self, sequence: Option<Arc<AtomicU64>>) {
        self.operation_sequence = sequence;
        self.operation_mark = 0;
        self.replacements.clear();
    }

    /// Select the current native exit, returning the enclosing exit's mark.
    pub fn replace_operation_mark(&mut self, mark: u64) -> u64 {
        std::mem::replace(&mut self.operation_mark, mark)
    }

    /// Detach this operation's record before running any reentrant script.
    pub fn take_replacement(&mut self, mark: u64) -> Option<MutationRecord> {
        self.replacements
            .pop_if(|(owner, _)| *owner == mark)
            .map(|(_, record)| record)
    }

    /// Preserve the previous target's path across a non-reentrant import.
    /// A failed or empty operation leaves the pending record untouched.
    #[must_use]
    pub fn replacement_path(&self, dom: &EcsDom) -> Option<Vec<Entity>> {
        self.replacements
            .last()
            .filter(|(owner, _)| *owner == self.operation_mark)
            .map(|(_, record)| record.observer_path(dom).collect())
    }

    /// Commit in operation order. Only the final replacement can still be
    /// waiting for scripts when control returns to the native exit.
    pub fn commit_record(
        &mut self,
        dom: &mut EcsDom,
        sink: &mut dyn DomOperationEffects,
        record: MutationRecord,
        previous_path: Option<Vec<Entity>>,
    ) -> bool {
        let mut pending = self
            .take_replacement(self.operation_mark)
            .is_some_and(|previous| {
                if let Some(path) = previous_path {
                    sink.match_record(dom, &previous, &mut path.into_iter())
                } else {
                    sink.match_record(dom, &previous, &mut previous.observer_path(dom))
                }
            });
        pending |= sink.follow_removals(dom, &record);
        if record.after_insertion {
            if let Some(sequence) = &self.operation_sequence {
                sequence.fetch_add(1, Ordering::Relaxed);
                self.replacements.push((self.operation_mark, record));
                return pending;
            }
        }
        sink.match_record(dom, &record, &mut record.observer_path(dom)) || pending
    }

    /// Create a new session with empty identity map and mutation buffer.
    pub fn new() -> Self {
        Self {
            layout_reader: None,
            identity: IdentityMap::new(),
            pending: Vec::new(),
            notify_records: Vec::new(),
            operation_sequence: None,
            operation_mark: 0,
            replacements: Vec::new(),
            event_queue: EventQueue::new(),
            cssom_sheets: HashMap::new(),
            cssom_next_rule_id: 0,
            detached_rules: DetachedRules::default(),
            cssom_identity: std::sync::Arc::new(()),
        }
    }

    /// Get or create a JS object wrapper for the given entity and component kind.
    pub fn get_or_create_wrapper(&mut self, entity: Entity, kind: ComponentKind) -> JsObjectRef {
        self.identity.get_or_create(entity, kind)
    }

    /// Record a DOM mutation to be applied on the next [`flush()`](Self::flush).
    pub fn record_mutation(&mut self, mutation: Mutation) {
        self.pending.push(mutation);
    }

    /// Record a `MutationRecord` for an **already-applied** synchronous DOM
    /// operation, to be delivered via `notify` + the §4.3 microtask. Pushed by
    /// engine-independent DOM-algorithm handlers (e.g. `appendChild`); drained
    /// at the JS or Wasm handler boundary via [`Self::take_notify_records`].
    pub fn push_notify_record(&mut self, record: MutationRecord) {
        self.notify_records.push(record);
    }

    /// Drain the synchronous-op `MutationRecord` scratch (see
    /// [`Self::push_notify_record`]). Both bridges match records in operation order.
    #[must_use]
    pub fn take_notify_records(&mut self) -> Vec<MutationRecord> {
        std::mem::take(&mut self.notify_records)
    }

    /// Apply all pending mutations to the ECS DOM and return their records.
    ///
    /// The mutation buffer is drained regardless of individual success/failure.
    /// Each mutation is applied in order; a failed mutation contributes no
    /// records, and a childList **move** contributes two (a source-parent removal
    /// followed by a destination record), so the result is a flat record stream
    /// in mutation order rather than one entry per mutation.
    pub fn flush(&mut self, dom: &mut EcsDom) -> Vec<MutationRecord> {
        // Leak-guard: the synchronous-op `notify_records` scratch is drained by
        // the VM per bridge op (so it is empty here under the VM). A non-draining
        // embedder (the boa runtime, which shares these dom-api handlers but does
        // not yet wire `queue_mutation_record` — removed at S5) would otherwise
        // accumulate records forever; clear them at the natural per-turn boundary.
        self.notify_records.clear();
        let mutations = std::mem::take(&mut self.pending);
        mutations
            .iter()
            .flat_map(|m| apply_mutation(m, dom))
            .collect()
    }

    /// Enqueue an event for deferred dispatch after the current JS execution.
    pub fn enqueue_event(&mut self, event: QueuedEvent) {
        self.event_queue.enqueue(event);
    }

    /// Drain all queued events, returning them in FIFO order.
    #[must_use]
    pub fn drain_event_queue(&mut self) -> Vec<QueuedEvent> {
        self.event_queue.drain()
    }

    /// Release all JS object references for the given entity.
    ///
    /// Also drops any cached CSSOM stylesheet state keyed by `entity`
    /// (only `<style>` elements ever have one, so this is a no-op for
    /// every other node kind).  Without this prune the parsed
    /// `Stylesheet` would live until the session was dropped, since
    /// nothing else flushes the cache when the owning element leaves
    /// the DOM.
    pub fn release(&mut self, entity: Entity) -> usize {
        self.cssom_sheets.remove(&entity);
        self.identity.release_entity(entity)
    }

    /// Returns the number of pending (unflushed) mutations.
    #[cfg(test)]
    fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Returns a reference to the identity map.
    pub fn identity_map(&self) -> &IdentityMap {
        &self.identity
    }

    /// Snapshot of currently-live CSSOM rule_ids per `<style>` entity,
    /// built from [`Self::cssom_sheets`].  GC mark-roots consults this
    /// to avoid pinning stale `(<style>, rule_id)` wrapper cache
    /// entries: `insertRule` / `deleteRule` cycles produce unbounded
    /// rule_ids over the session's lifetime, and cache entries whose
    /// rule_id is no longer in the parsed rules list must be evictable
    /// rather than rooted forever via the owner `<style>` wrapper.
    /// Each call rebuilds the snapshot — GC is rare enough that the
    /// O(rules) walk is not a concern.
    #[must_use]
    pub fn active_cssom_rule_ids(&self) -> HashMap<Entity, std::collections::HashSet<u64>> {
        self.cssom_sheets
            .iter()
            .map(|(entity, state)| {
                let ids = state.parsed.rule_ids().collect();
                (*entity, ids)
            })
            .collect()
    }
}

impl Default for SessionCore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[allow(unused_must_use)] // Test setup calls dom.append_child() etc. without checking return values
mod tests {
    use super::*;
    use elidex_ecs::Attributes;

    fn elem(dom: &mut EcsDom, tag: &str) -> Entity {
        dom.create_element_ownerless_fixture(tag, Attributes::default())
    }

    #[test]
    fn record_increments_pending() {
        let mut session = SessionCore::new();
        assert_eq!(session.pending_count(), 0);

        let mut dom = EcsDom::new();
        let p = elem(&mut dom, "div");
        let c = elem(&mut dom, "span");

        session.record_mutation(Mutation::AppendChild {
            parent: p,
            child: c,
        });
        assert_eq!(session.pending_count(), 1);
    }

    #[test]
    fn flush_applies_mutations() {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        let child = elem(&mut dom, "span");

        let mut session = SessionCore::new();
        session.record_mutation(Mutation::AppendChild { parent, child });

        let records = session.flush(&mut dom);
        assert_eq!(records.len(), 1);
        assert_eq!(dom.children(parent), vec![child]);
    }

    #[test]
    fn flush_clears_buffer() {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        let child = elem(&mut dom, "span");

        let mut session = SessionCore::new();
        session.record_mutation(Mutation::AppendChild { parent, child });
        session.flush(&mut dom);

        assert_eq!(session.pending_count(), 0);
    }

    #[test]
    fn flush_returns_no_record_for_failed_mutations() {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        let child = elem(&mut dom, "span");
        dom.append_child(parent, child);

        let mut session = SessionCore::new();
        // Try to append parent to its own child (cycle — will fail).
        session.record_mutation(Mutation::AppendChild {
            parent: child,
            child: parent,
        });
        // A failed mutation contributes no records to the flat stream.
        let records = session.flush(&mut dom);
        assert!(records.is_empty());
    }

    #[test]
    fn multi_mutation_flush() {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        let a = elem(&mut dom, "span");
        let b = elem(&mut dom, "p");

        let mut session = SessionCore::new();
        session.record_mutation(Mutation::AppendChild { parent, child: a });
        session.record_mutation(Mutation::AppendChild { parent, child: b });
        session.record_mutation(Mutation::SetAttribute {
            entity: parent,
            name: "class".into(),
            value: "container".into(),
        });

        let records = session.flush(&mut dom);
        assert_eq!(records.len(), 3);
        assert_eq!(dom.children(parent), vec![a, b]);

        let attrs = dom.world().get::<&Attributes>(parent).unwrap();
        assert_eq!(attrs.get("class"), Some(&"container".into()));
    }

    #[test]
    fn identity_wrapper_idempotent() {
        let mut dom = EcsDom::new();
        let e = elem(&mut dom, "div");

        let mut session = SessionCore::new();
        let r1 = session.get_or_create_wrapper(e, ComponentKind::Element);
        let r2 = session.get_or_create_wrapper(e, ComponentKind::Element);
        assert_eq!(r1, r2);
    }

    #[test]
    fn release_clears_identity() {
        let mut dom = EcsDom::new();
        let e = elem(&mut dom, "div");

        let mut session = SessionCore::new();
        session.get_or_create_wrapper(e, ComponentKind::Element);
        session.get_or_create_wrapper(e, ComponentKind::Style);

        let count = session.release(e);
        assert_eq!(count, 2);
        assert!(session.identity_map().is_empty());
    }

    #[test]
    fn enqueue_and_drain_events() {
        let session_core = &mut SessionCore::new();
        let mut dom = EcsDom::new();
        let e = elem(&mut dom, "input");

        session_core.enqueue_event(crate::event_queue::QueuedEvent {
            event_type: "invalid".to_string(),
            target: e,
            bubbles: false,
            cancelable: true,
            payload: elidex_plugin::EventPayload::default(),
        });

        let events = session_core.drain_event_queue();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, "invalid");

        // Drain again — should be empty.
        let events2 = session_core.drain_event_queue();
        assert!(events2.is_empty());
    }

    #[test]
    fn multiple_flushes_independent() {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        let a = elem(&mut dom, "span");
        let b = elem(&mut dom, "p");

        let mut session = SessionCore::new();

        // First flush
        session.record_mutation(Mutation::AppendChild { parent, child: a });
        let r1 = session.flush(&mut dom);
        assert_eq!(r1.len(), 1);

        // Second flush
        session.record_mutation(Mutation::AppendChild { parent, child: b });
        let r2 = session.flush(&mut dom);
        assert_eq!(r2.len(), 1);

        assert_eq!(dom.children(parent), vec![a, b]);
    }
}
