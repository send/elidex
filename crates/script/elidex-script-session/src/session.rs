//! Core session state coordinating identity mapping and mutation buffering.

use std::collections::HashMap;

use elidex_css::Stylesheet;
use elidex_ecs::{EcsDom, Entity};

use crate::event_queue::{EventQueue, QueuedEvent};
use crate::identity_map::IdentityMap;
use crate::mutation::{apply_mutation, Mutation, MutationRecord};
use crate::types::{ComponentKind, JsObjectRef, ReadyState};

/// Per-`<style>` parsed-stylesheet snapshot backing the CSSOM
/// `CSSStyleSheet` API surface (CSSOM §6.1.2). The cache is keyed by the
/// `<style>` element entity; entries are populated lazily on first
/// CSSOM access and refreshed when the `<style>` subtree's
/// `inclusive_descendants_version` diverges from
/// [`Self::snapshot_version`] (e.g. the script wrote
/// `<style>.textContent` or appended/removed text children).
///
/// Using the ECS version counter rather than a `String` snapshot makes
/// the divergence check O(1) per CSSOM access instead of
/// O(text-content-length); for a 100-rule sheet iterated read-only,
/// this avoids ~100 full text-tree walks + string comparisons. When
/// CSSOM handlers detect divergence they re-parse and reassign
/// `rule_id`s — wrappers held over a textContent rewrite become stale
/// by design.
#[derive(Debug)]
pub struct CssomSheetState {
    /// Cached parsed stylesheet.
    pub parsed: Stylesheet,
    /// `EcsDom::inclusive_descendants_version` of the owning `<style>`
    /// element at the time `parsed` was produced. Compared cheaply
    /// against the current version on every CSSOM access; mismatch
    /// triggers a re-walk + re-parse.
    pub snapshot_version: u64,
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
    // Applied by a synchronous layout read, awaiting the shell's next delivery.
    deferred_records: Vec<MutationRecord>,
    /// MutationObserver records produced by **already-applied** synchronous DOM
    /// operations, awaiting `notify` + microtask delivery (WHATWG DOM §4.3.2).
    /// Distinct from `pending` (which holds *deferred* mutations applied at
    /// `flush`): records here are for writes that already went through the
    /// `EcsDom` chokepoint, so they preserve read-your-writes. The VM drains
    /// this once per bridge op (`invoke_dom_api`) into `queue_mutation_record`.
    notify_records: Vec<MutationRecord>,
    event_queue: EventQueue,
    /// Current document ready state.
    pub document_ready_state: ReadyState,
    /// Per-`<style>` parsed-stylesheet cache for CSSOM rule-list APIs.
    pub cssom_sheets: HashMap<Entity, CssomSheetState>,
}

/// Rendering owner supplied at document binding. Refresh must not dispatch script.
pub trait LayoutReader: std::fmt::Debug + Send + Sync {
    /// Publish current screen geometry and report whether the target is replaced.
    fn refresh(&self, dom: &mut EcsDom, target: Entity) -> bool;
}

impl SessionCore {
    /// Install the current document and viewport inputs before entering script.
    pub fn set_layout_reader(&mut self, reader: impl LayoutReader + 'static) {
        self.layout_reader = Some(Box::new(reader));
    }

    /// A session without a renderer can only expose computed values.
    pub fn refresh_layout(&mut self, dom: &mut EcsDom, target: Entity) -> Option<bool> {
        self.layout_reader.as_ref()?;
        self.flush_for_layout_read(dom);
        Some(self.layout_reader.as_ref()?.refresh(dom, target))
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
    ) -> Result<Vec<Entity>, elidex_ecs::SlotAssignError> {
        dom.slot_assign(slot, nodes)
    }

    /// Create a new session with empty identity map and mutation buffer.
    pub fn new() -> Self {
        Self {
            layout_reader: None,
            identity: IdentityMap::new(),
            pending: Vec::new(),
            deferred_records: Vec::new(),
            notify_records: Vec::new(),
            event_queue: EventQueue::new(),
            document_ready_state: ReadyState::default(),
            cssom_sheets: HashMap::new(),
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
    /// by the VM at the `invoke_dom_api` boundary via [`Self::take_notify_records`].
    pub fn push_notify_record(&mut self, record: MutationRecord) {
        self.notify_records.push(record);
    }

    /// Drain the synchronous-op `MutationRecord` scratch (see
    /// [`Self::push_notify_record`]). The VM calls this once per bridge op and
    /// feeds each record to `Vm::queue_mutation_record`.
    #[must_use]
    pub fn take_notify_records(&mut self) -> Vec<MutationRecord> {
        std::mem::take(&mut self.notify_records)
    }

    /// Make pending writes visible to a layout read without invoking script.
    /// The VM owns synchronous handler notifications and drains them at the
    /// bridge boundary. Only buffered mutations enter this delivery stream.
    pub fn flush_for_layout_read(&mut self, dom: &mut EcsDom) {
        for mutation in self.pending.drain(..) {
            self.deferred_records.extend(apply_mutation(&mutation, dom));
        }
    }

    /// Deliver previously applied records followed by newly flushed mutations.
    /// Failed mutations add no records. A move records removal before insertion.
    pub fn flush(&mut self, dom: &mut EcsDom) -> Vec<MutationRecord> {
        self.flush_for_layout_read(dom);
        std::mem::take(&mut self.deferred_records)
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
                let ids = state.parsed.rules.iter().map(|r| r.rule_id).collect();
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
    fn layout_reads_defer_ordered_records_until_one_normal_flush() {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        let children = [
            elem(&mut dom, "span"),
            elem(&mut dom, "b"),
            elem(&mut dom, "i"),
        ];
        let mut session = SessionCore::new();
        for (index, child) in children.into_iter().enumerate() {
            session.record_mutation(Mutation::AppendChild { parent, child });
            if index < 2 {
                session.flush_for_layout_read(&mut dom);
                assert_eq!(dom.children(parent), children[..=index]);
                assert!(session.take_notify_records().is_empty());
            }
        }
        let records = session.flush(&mut dom);
        assert_eq!(records.len(), 3);
        for (record, child) in records.iter().zip(children) {
            assert_eq!(record.added_nodes, [child]);
        }
        assert!(session.flush(&mut dom).is_empty());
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
