//! The keepalive-predicate seam (`#11-eventtarget-listener-keepalive-rooting`).
//!
//! A non-Node VM `EventTarget` (`MediaQueryList` / `AbortSignal` /
//! `WebSocket` / `EventSource` / the observers) lives in a side-store keyed
//! by its own `ObjectId`, with its listeners in
//! [`VmInner::vm_event_listeners`](super::super::VmInner::vm_event_listeners)
//! (callbacks rooted via `HostData::listener_store`).  The callback being a
//! root does NOT root the **target** — so a target anchored *only* by a
//! listener (e.g. `matchMedia(q).addEventListener('change', cb)` with no
//! retained reference) used to be swept, and its out-of-band state row pruned
//! with it (the `deliver_*` producer then silently skips the collected
//! target).
//!
//! ## The mechanism — a per-registrant predicate, NOT an any-listener root
//!
//! DOM §2.8 ("Observing event listeners") states that listener presence must
//! not be a general keepalive: there is **no** "an EventTarget with a listener
//! stays alive" rule.  Keepalive is a **per-interface opt-in**, and every real
//! GC-note gates on `<active/in-flight state> AND <type-restricted listener
//! subset>` (XHR §3.2 / WebSockets §7 / HTML §9.2.9 / DOM §3.2.1), never "any
//! listener of any type".  So the seam is a **keepalive PREDICATE**: one GC
//! mark pass ([`keepalive_survivors`]) that asks each registrant *its own*
//! spec-faithful question via [`KeepaliveClass`], and marks only the survivors.
//! An any-listener root would be over-rooting (a §2.8 violation in the leak
//! direction).
//!
//! ## Layering + ECS-native home
//!
//! The rooted thing is a per-VM `ObjectId` (the side-store→component rule's
//! per-VM-identity-handle exception (a) — `Vm::unbind`'s cross-DOM-aliasing
//! note): component-on-entity is B1-gated and deferred
//! (`#11-eventtarget-keepalive-component-migration`).  ⚠ SUPERSEDED 2026-06-30:
//! world_id retracted → agent-scoped `EcsDom` World (PR #434,
//! `docs/plans/2026-06-agent-scoped-ecsdom-world.md`); under B1 (1-agent=1-World)
//! per-entity identity is stable, so that migration becomes safe without a
//! discriminator.  A predicate whose rule
//! is engine-independent stays so (the `MediaQueryList` arm reuses
//! [`vm_path_has_listener`], itself composed from the engine-independent
//! `EventListeners` API; the `WebSocket` / `EventSource` arms [S5-3b] marshal VM
//! state and delegate their tier rule to `elidex-api-ws::{ws_keepalive,
//! es_keepalive}`).  The observer arm [S5-3c, LANDED] marshals to
//! `elidex-api-observers::observing_observer_ids` (OR-ed, MutationObserver
//! only, with `observers_with_pending_records` — the queued-undelivered-record
//! clause) — the Mutation / Resize / Intersection observers are **membership**
//! registrants marked directly in [`keepalive_survivors`] (shape B), NOT a
//! [`KeepaliveClass`] listener-predicate variant.  After S5-3c every non-Node
//! keepalive registrant is on this seam (the hard pre-flip gate
//! `#11-eventtarget-keepalive-registrant-coverage` is retired).

#![cfg(feature = "engine")]

use super::super::host::event_target_dispatch_vm::vm_path_has_listener;
use super::super::host_data::HostData;
use super::super::value::ObjectId;
use super::super::VmInner;

/// The **listener-predicate** mechanism of the keepalive seam — one of the two
/// the seam ([`keepalive_survivors`]) composes.  The other is plain *membership*
/// rooting (registration in an in-flight registry *is* the anchor), which asks
/// no per-registrant question and so needs no dispatch — it is marked directly,
/// not through this enum.  `KeepaliveClass` selects the spec-faithful predicate
/// for each non-Node `EventTarget` whose keepalive *is* a listener test.
///
/// Static enum dispatch: these are all **built-in** EventTargets (no runtime /
/// user extension), so the rule is selected by a per-kind `match` arm, not a
/// `dyn` registry — CLAUDE.md Plugin-first "hot path built-in = static
/// dispatch".  Each arm encodes *which* listener types its interface's GC-note
/// keeps alive; the seam supplies the per-VM listener state.
///
/// S5-3a landed the `MediaQueryList` arm (the FLIP-precondition); S5-3b adds the
/// `WebSocket` / `EventSource` arms (state-tiered listener subset, the tier rule
/// delegated to `elidex-api-ws::{ws_keepalive, es_keepalive}`).  S5-3c landed the
/// Mutation / Resize / Intersection observers (active-observation membership —
/// OR-ed, MutationObserver only, with the queued-undelivered-record clause —
/// delegated to `elidex-api-observers`) — but as a **membership** registrant
/// marked directly in [`keepalive_survivors`] (shape B), NOT a `KeepaliveClass`
/// variant: an observer's keepalive is not a listener test (its callback fires
/// from observation deliveries, not `addEventListener` on the observer).  With
/// the observers on the seam, the hard pre-flip gate
/// `#11-eventtarget-keepalive-registrant-coverage` is retired — every non-Node
/// EventTarget keepalive is now on this seam, so no divergent construct-time /
/// force-close root remains for the S5-6 flip.
/// A future `AbortSignalDependent` arm (slot
/// `#11-abort-signal-dependent-keepalive`) would root an `AbortSignal.any()`
/// result under the full DOM §3.2.1 predicate — "A non-aborted dependent
/// AbortSignal object must not be garbage collected while its source signals
/// is non-empty and it has registered event listeners for its abort event or
/// its abort algorithms is non-empty": non-aborted ∧ dependent ∧
/// source-signals-non-empty ∧ (an `abort` listener registered ∨ abort
/// algorithms non-empty).  The fields it reads are `AbortSignalState::links`
/// (`is_dependent()` / `source_signals()`), the `abort` listener home, and the
/// two abort-algorithm stores.  That is a **behavior change** (the dependent
/// sets are deliberate non-roots today, `mark_roots` note (k)), so it is NOT
/// part of behavior-neutral S5-3a.  Likewise the
/// `AbortController`-internal signal stays a **trace** edge (`gc/trace.rs`,
/// reachable-from-the-controller), not a keepalive root — a root pass would
/// over-root a signal whose controller is already dead.  Adding a client is a
/// new arm here + its registrant loop in [`keepalive_survivors`], never a new
/// divergent root pass.
#[derive(Clone, Copy)]
enum KeepaliveClass {
    /// `MediaQueryList` (CSSOM-View §4.2).  The interface has **no** GC-note;
    /// the spec keeps an MQL alive through its document's MQL set.  elidex
    /// narrows that listener-independent membership to **has a live `change`
    /// listener** — pragmatic-faithful: a listener-less unreferenced MQL can
    /// deliver nothing (collecting it is GC-observably sound), and the narrowing
    /// avoids the over-root a raw registry-membership root would bake in.  The
    /// test reuses [`vm_path_has_listener`], the dispatch-time SSoT, so
    /// *kept-alive ⇔ would-actually-fire*: it counts a `change`
    /// `addEventListener` **or** a live `onchange` handler, and correctly
    /// EXCLUDES a cleared `onchange = null` handler (whose callable is retired
    /// from `listener_store`, so the registration metadata lingers but fires
    /// nobody).
    MediaQueryList,
    /// `WebSocket` (WebSockets §7 Garbage collection).  **Pure state-tiered
    /// listener check**: kept while readyState ∈ {CONNECTING, OPEN, CLOSING} with
    /// the per-state listener subset.  The §7 no-listener `data-queued` clause is
    /// **OMITTED as vacuous** in elidex (F1): outbound bytes are broker-owned FIFO
    /// once `send()` emits (they transmit ahead of any GC-emitted close whether the
    /// wrapper survives or not), and `buffered_amount` is incremented
    /// unconditionally (incl. never-transmitted CLOSING/CLOSED sends) so keying on
    /// it would over-root a listener-less CLOSING socket into an indefinite leak.
    /// The arm marshals **only** the readyState from `HostData::websocket_states` +
    /// a typed-listener closure over [`vm_path_has_listener`], and delegates the
    /// tier rule to [`elidex_api_ws::ws_keepalive`].  A genuine orphan (no
    /// in-tier listener) or a CLOSED wrapper is NOT kept → the `gc/prune.rs` sweep
    /// prunes it and force-closes the connection (the spec's GC-while-open close).
    WebSocket,
    /// `EventSource` (HTML §9.2.9 Garbage collection).  **State-tiered OR
    /// task-queued**: kept while readyState ∈ {CONNECTING, OPEN} with the per-state
    /// listener subset, **OR** while an inbound SSE event is buffered for this
    /// conn awaiting dispatch — the §9.2.9 no-listener "task queued on the remote
    /// event task source" clause, **INCLUDED** because it is the GC root for the
    /// inbound buffer window (F3): an event buffers between
    /// `drain_fetch_responses_only` and `drain_events`, and a mid-turn GC that
    /// collects a named-event-only wrapper in that window would silently drop the
    /// event via a reverse-map miss.  The arm marshals `EventSourceState`
    /// (readyState + `conn_id`) and derives `has_queued_task` by peeking the
    /// `NetworkHandle` buffer (`has_pending_event_for_conn`) +
    /// [`vm_path_has_listener`], delegating to [`elidex_api_ws::es_keepalive`].
    EventSource,
    /// `IDBDatabase` (IndexedDB §4.4): kept while its close pending flag is
    /// false and it has a listener for `abort`, `error` or `versionchange`.  One
    /// that is collected is closed: without its state it is no longer among the
    /// connections that an upgrade or a deletion waits for.
    IdbDatabase,
}

impl KeepaliveClass {
    /// Whether `target` (a registrant of this class) must survive this GC.
    ///
    /// Takes `&VmInner` (not the [`GcRoots`](super::roots::GcRoots) snapshot) so
    /// the arm can reuse [`vm_path_has_listener`] rather than duplicate the
    /// listener-liveness walk into the snapshot.  Caller
    /// ([`keepalive_survivors`]) owns the per-class registrant set + document
    /// scope; this is the pure per-registrant rule.
    fn keepalive(self, vm: &VmInner, target: ObjectId) -> bool {
        match self {
            KeepaliveClass::MediaQueryList => vm_path_has_listener(vm, target, "change", false),
            KeepaliveClass::WebSocket => {
                // Marshal ONLY the readyState from `WebSocketState`, then delegate
                // the §7 pure tier rule — no `buffered_amount` input (the §7
                // data-queued clause is dropped as vacuous/F1; see
                // `elidex_api_ws::ws_keepalive`). (Copy the scalar out so the
                // `host_data` borrow is dropped before the listener closure.)
                //
                // KNOWN divergence (deferred — slot `#11-keepalive-event-loop-step1-snapshot`,
                // plan-memo §8/§10): WebSockets §7 keys these tiers to the readyState "as of the
                // last time the event loop reached step 1", but this reads the LIVE `ready_state`.
                // A bystander WS that flips CONNECTING→OPEN mid-turn can be force-closed one turn
                // early by a sibling-dispatch GC (the shipped `push_temp_root` roots only the
                // current dispatch target, not bystanders). WS-only: HTML §9.2.9 is live-keyed, so
                // the `EventSource` arm below reading live `ready_state` is already spec-correct.
                // Severity narrow (one-turn-early `WebSocketClose`, no JS callback lost); the fix
                // (a per-turn step-1 snapshot) is a plan-reviewed slice, orthogonal to push_temp_root.
                let Some(ready_state) = vm
                    .host_data
                    .as_deref()
                    .and_then(|hd| hd.websocket_states.get(&target))
                    .map(|s| s.ready_state)
                else {
                    return false;
                };
                elidex_api_ws::ws_keepalive(ready_state, |t| {
                    vm_path_has_listener(vm, target, t, false)
                })
            }
            KeepaliveClass::EventSource => {
                // Marshal readyState + conn_id from `EventSourceState`, then derive
                // `has_queued_task` from the NetworkHandle buffer peek (the §9.2.9
                // task-queued clause, F3). (Copy the scalars out so the `host_data`
                // borrow is dropped before the peek + the listener closure, which
                // both re-borrow `&VmInner`.)
                let Some((ready_state, conn_id)) = vm
                    .host_data
                    .as_deref()
                    .and_then(|hd| hd.event_source_states.get(&target))
                    .map(|s| (s.ready_state, s.conn_id))
                else {
                    return false;
                };
                // Is an inbound SSE event buffered for this conn awaiting drain?
                // `network_handle` lives on `VmInner` (installed post-construction);
                // absent in standalone/test-less mode → no queued task.
                let has_queued_task = vm
                    .network_handle
                    .as_ref()
                    .is_some_and(|h| h.has_pending_event_for_conn(conn_id));
                elidex_api_ws::es_keepalive(ready_state, has_queued_task, |t| {
                    vm_path_has_listener(vm, target, t, false)
                })
            }
            KeepaliveClass::IdbDatabase => {
                !vm.idb_close_pending(target)
                    && ["abort", "error", "versionchange"]
                        .into_iter()
                        .any(|t| vm_path_has_listener(vm, target, t, false))
            }
        }
    }
}

/// Collect every non-Node `EventTarget` `ObjectId` that this GC must keep
/// alive by its spec keepalive rule — the keepalive-predicate seam's mark set.
///
/// Returns an owned `Vec` (rather than marking in place) so the caller
/// ([`VmInner::collect_garbage`](super::super::VmInner::collect_garbage)) can
/// run it as an immutable `&VmInner` borrow that coexists with the live
/// `GcRoots` snapshot, then mark the survivors under the disjoint `&mut`
/// borrow of the mark bit-vectors.  Runs **before** `trace_work_list` so a
/// marked registrant's out-of-band state fan-out (e.g. an `AbortSignal`'s
/// `reason` + `abort` listener callbacks) is traced.
///
/// The seam composes two keepalive mechanisms (see the inline notes for the
/// per-mechanism rationale):
///
/// - **listener-predicate** registrants ([`KeepaliveClass`]) — survival is the
///   interface's own type-restricted rule.  `MediaQueryList` + `WebSocket` /
///   `EventSource` (S5-3a/b) + `IDBDatabase`.
///   `WebSocket` / `EventSource` are state-tiered (WebSockets §7 / HTML §9.2.9,
///   delegated to `elidex-api-ws`) over the per-VM `HostData::websocket_states` /
///   `event_source_states` side-stores; a kept connection survives the
///   `gc/prune.rs` sweep (so it is NOT force-closed and keeps delivering), the
///   un-kept orphan/CLOSED wrapper is swept + force-closed (the sweep is the
///   predicate's `false` else-branch — see [`KeepaliveClass::WebSocket`]).
///   `MediaQueryList` is document-scoped
///   through `MediaQueryEntry::keepalive_worthy` — the GC-LIVENESS gate, which
///   delegates to `deliver`'s dispatch gate (`deliverable_to`) while bound but
///   keeps a `document`-tagged MQL alive across an unbound inter-batch GC so a
///   later same-document `deliver` can still fire it (liveness ≠ dispatch; the
///   inline note covers the cross-`EcsDom` deferral, dissolved by B1 — PR #434).
/// - **membership** registrants — registration in an in-flight registry *is*
///   the anchor.  `AbortSignal.timeout` signals (timer-pending; the
///   `timeout()` step note, DOM §3.2 `#dom-abortsignal-timeout` — distinct from
///   §3.2.1 Garbage collection, the *dependent*-signal predicate) — routed here
///   from `mark_roots` pass (j) so non-Node EventTarget
///   keepalive lives in one home (behavior-neutral: the same signal set is
///   marked).  The Mutation / Resize / Intersection observers (S5-3c) are also
///   membership registrants: kept with ≥1 active observation — OR,
///   MutationObserver only, ≥1 queued undelivered record (the inline observer
///   notes below are the full statement).
pub(super) fn keepalive_survivors(vm: &VmInner) -> Vec<ObjectId> {
    let current_document = vm
        .host_data
        .as_deref()
        .and_then(HostData::document_entity_opt);

    // MediaQueryList — kept iff `MediaQueryEntry::keepalive_worthy` (the
    // GC-LIVENESS gate) holds AND it has a live `change` listener. Liveness ≠
    // dispatch deliverability (Codex R5): `keepalive_worthy` delegates to the
    // `deliver` gate (`deliverable_to`) while BOUND, but while UNBOUND it keeps
    // every `document`-tagged MQL — a listener-only MQL must survive an unbound
    // inter-batch GC so the next same-document rebind's `deliver` can fire it
    // (collecting it would reintroduce the lost-`change` bug the seam fixes). An
    // unbound-created MQL (`document == None`) is never deliverable → collected.
    // The cross-`EcsDom` rebind-with-index-collision case keepalive_worthy
    // cannot tell from a same-`EcsDom` rebind is `deliver`'s own pre-existing
    // raw-`Entity` exposure — inert until the S5-6 flip first drives `deliver`.
    // ⚠ SUPERSEDED 2026-06-30: dissolved by B1 (agent-scoped `EcsDom` World, PR
    // #434) not world_id — a `Vm` never rebinds across worlds, so the case does
    // not arise in production. See `MediaQueryEntry::keepalive_worthy`.
    let mut keep: Vec<ObjectId> = vm
        .media_query_list_registry
        .iter()
        .filter(|(_, entry)| entry.keepalive_worthy(current_document))
        .map(|(&id, _)| id)
        .filter(|&id| KeepaliveClass::MediaQueryList.keepalive(vm, id))
        .collect();

    // AbortSignal.timeout — membership (timer-pending). The signal is reachable
    // only via this map until the timer fires; the sweep tail
    // (`gc/prune.rs`) prunes any entry whose signal was somehow collected.
    keep.extend(vm.pending_timeout_signals.values().copied());

    // WebSocket / EventSource — state-tiered listener predicate (WebSockets §7 /
    // HTML §9.2.9), delegated to `elidex-api-ws`. A listener-held non-CLOSED WS
    // (pure tier — the §7 data-queued clause is OMITTED as vacuous/F1), or a
    // listener-held OR buffer-window (`has_queued_task`, §9.2.9/F3) non-CLOSED ES,
    // survives this GC and keeps delivering; a genuine orphan (no in-tier
    // listener, and for ES no queued task) or a CLOSED wrapper is NOT marked here,
    // so the `gc/prune.rs` sweep tail prunes its state row AND emits the broker
    // `WebSocketClose` / `EventSourceClose` (the spec's GC-while-open closing
    // handshake / fetch-abort). That sweep keys purely on the mark bit, so it is
    // already the predicate's `false` else-branch — no edit there. Keys collected
    // first so the `host_data` borrow is dropped before the per-id `keepalive`
    // calls (themselves `&VmInner`-borrowing).
    let (ws_ids, es_ids): (Vec<ObjectId>, Vec<ObjectId>) = match vm.host_data.as_deref() {
        Some(hd) => (
            hd.websocket_states.keys().copied().collect(),
            hd.event_source_states.keys().copied().collect(),
        ),
        None => (Vec::new(), Vec::new()),
    };
    keep.extend(
        ws_ids
            .into_iter()
            .filter(|&id| KeepaliveClass::WebSocket.keepalive(vm, id)),
    );
    keep.extend(
        es_ids
            .into_iter()
            .filter(|&id| KeepaliveClass::EventSource.keepalive(vm, id)),
    );

    // IDBDatabase — a connection that script holds only through its listeners
    // still gets its `versionchange` (IndexedDB §4.4).
    keep.extend(
        vm.idb_database_states
            .keys()
            .copied()
            .filter(|&id| KeepaliveClass::IdbDatabase.keepalive(vm, id)),
    );

    // Mutation / Resize / Intersection observers — a **membership** registrant
    // (shape B, marked directly like `AbortSignal.timeout`, NOT a
    // `KeepaliveClass` listener-predicate variant: an observer's callback fires
    // from OBSERVATION deliveries, not from `addEventListener` on the observer,
    // so its keepalive is not a listener test). Predicate = "has ≥1 active
    // observation" (DOM §4.3 registered-observer-list / RO §3.5 / IO §3.3
    // Lifetime; RO-IO `[[observationTargets]]` non-empty), owned by engine-indep
    // `elidex-api-observers::observing_observer_ids`. A surviving observer keeps
    // BOTH its `instance` (callback `this` + 2nd arg) AND its `callback` (what
    // actually fires) rooted; both release together when the last observation
    // ends (id ∉ set ⇒ neither pushed). Replaces the removed construct-time
    // for-life root in `HostData::gc_root_object_ids` (S5-3c over-root/leak fix).
    //
    // MutationObserver carries a SECOND, disjoint keepalive clause: an observer
    // with ≥1 pending undelivered record (its record queue awaiting the DOM §4.3
    // "notify mutation observers" microtask) must stay alive to deliver it, even
    // once its last observation has ended — see the bound-branch comment below.
    // RO/IO have NO analogous clause: their delivery is synchronous within
    // `deliver_{resize,intersection}_observations` (gather-then-deliver in one
    // call, entries recomputed each frame from live `*ObservedBy` components),
    // with no persistent per-observer entry queue that survives a GC-able window
    // between "entry queued" and "delivered". So only the mutation arm ORs in the
    // pending-records disjunct.
    if let Some(hd) = vm.host_data.as_deref() {
        if hd.is_bound() {
            // BOUND GC — evaluate the PRECISE membership predicate. The World is
            // readable via `dom_shared` (asserts `is_bound`), so derive the
            // observing-id set per kind from the live per-entity `*ObservedBy`
            // components (D2), then keep every binding whose id is a member.
            // Despawn-safe by construction (a despawned entity's component is
            // gone ⇒ its membership vanishes with no registry hook). The World
            // query is skipped when a kind's binding map is empty — the common
            // no-observer page pays nothing here every GC.
            if !hd.mutation_observer_bindings.is_empty() {
                let ids = elidex_api_observers::mutation::observing_observer_ids(hd.dom_shared());
                // Second keepalive clause (independent of observation membership):
                // an observer with ≥1 pending undelivered record must stay alive to
                // deliver it, even if its last observation just ended (target
                // despawned / `disconnect()`ed) between the record queuing (DOM
                // §4.3.2 "Queuing a mutation record") and the §4.3 "notify mutation
                // observers" microtask. Without this, a mid-window GC would prune
                // the binding row → `deliver_pending_mutation_records` takes the
                // records but finds no binding → the records are DROPPED and the
                // callback never fires = observable data loss. This mirrors the SSE
                // §9.2.9 "task queued on the remote event task source" strong-
                // reference clause (`es_keepalive`'s `has_queued_task`). Reads only
                // the registry (HostData, no World), so it is a separate disjunct
                // OR-ed with the World-derived observing-membership set above. Keyed
                // on non-empty `records` (not stale `pending` membership) so an
                // observer the page already drained via `takeRecords()` is NOT
                // over-kept (see `observers_with_pending_records`).
                //
                // Coverage boundary: this clause anchors the binding only up to
                // the point `deliver_pending_mutation_records` drains the queue
                // via `take_records` (records emptied ⇒ id ∉ `pending` on any
                // subsequent GC). The INTRA-delivery window — after `take_records`
                // has drained the queue but before/while the record-array is
                // built and the callback runs — is covered NOT by this clause but
                // by the batch root the shared delivery helper holds for the
                // binding (`observer_common::deliver_to_observer_callbacks`, which
                // roots every observer's `instance` + `callback` for the whole
                // delivery batch, spanning the GC-capable build + callback).
                let pending = hd.mutation_observers.observers_with_pending_records();
                for (oid, b) in &hd.mutation_observer_bindings {
                    if ids.contains(oid) || pending.contains(oid) {
                        keep.push(b.instance);
                        keep.push(b.callback);
                    }
                }
            }
            if !hd.resize_observer_bindings.is_empty() {
                let ids = elidex_api_observers::resize::observing_observer_ids(hd.dom_shared());
                for (oid, b) in &hd.resize_observer_bindings {
                    if ids.contains(oid) {
                        keep.push(b.instance);
                        keep.push(b.callback);
                    }
                }
            }
            if !hd.intersection_observer_bindings.is_empty() {
                let ids =
                    elidex_api_observers::intersection::observing_observer_ids(hd.dom_shared());
                for (oid, b) in &hd.intersection_observer_bindings {
                    if ids.contains(oid) {
                        keep.push(b.instance);
                        keep.push(b.callback);
                    }
                }
            }
        } else {
            // UNBOUND GC — `dom_ptr` is null, so the `EcsDom` World is
            // UNREADABLE (`dom_shared` would assert) and the membership
            // predicate CANNOT be evaluated. FAIL-SAFE = KEEP ALL observer
            // bindings, mirroring the MQL arm (`:236-256`, keeps every
            // `document`-tagged MQL across an unbound inter-batch GC) and the
            // unconditional `AbortSignal.timeout` membership mark (`:261`, no
            // `is_bound` guard). `Vm::unbind` NULLs `dom_ptr` but does NOT
            // despawn the externally-owned World (`HostData::unbind` vs the
            // raw-pointer `HostData::bind`, `host_data/engine_feature/bind.rs`),
            // so the `*ObservedBy` observations PERSIST across a mere unbind; a
            // genuinely-observing no-JS-ref observer must survive so the next
            // same-document rebind's `deliver` can fire
            // it (skipping-to-collect here would prune a still-observing
            // observer's binding = a NEW under-root regression). This over-keep
            // is TRANSIENT and SELF-CORRECTING: the next BOUND GC runs the
            // precise predicate and collects genuine idles. It is NOT the
            // immortal-until-unbind leak S5-3c fixes (idle observers are still
            // collected at the frequent bound GCs; unbound GCs are rare).
            keep.extend(
                hd.mutation_observer_bindings
                    .values()
                    .flat_map(|b| [b.instance, b.callback]),
            );
            keep.extend(
                hd.resize_observer_bindings
                    .values()
                    .flat_map(|b| [b.instance, b.callback]),
            );
            keep.extend(
                hd.intersection_observer_bindings
                    .values()
                    .flat_map(|b| [b.instance, b.callback]),
            );
        }
    }

    keep
}
