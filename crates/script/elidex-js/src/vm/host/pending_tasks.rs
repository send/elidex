//! Same-window task queue + `window.postMessage` (WHATWG HTML
//! §9.3.3).
//!
//! The HTML event loop's *task queue* (§8.1.7.1 "Task"), restricted to
//! the VM's single JavaScript realm.  Each [`PendingTask`] variant names
//! its producer (`window.postMessage`, FileReader, IndexedDB, the Cache API,
//! same-document history steps).  `MessagePort` is not implemented
//! (`#11-messageport-transfer`).  A task is drained at the end of every top-level
//! [`super::super::VmInner::eval`] — after the script's stack
//! unwinds, after all microtasks have been flushed, matching the
//! spec's "perform a microtask checkpoint" step between each task.
//!
//! ## Dispatch model
//!
//! The `postMessage` path constructs a MessageEvent-shaped Event
//! object (core-9 layout + `data` / `origin` / `lastEventId` /
//! `source` / `ports` slots) and routes it through
//! [`super::event_target_dispatch::dispatch_script_event`].  That helper
//! builds the dispatch plan via the session crate's
//! `build_dispatch_plan` and applies standard per-listener option
//! semantics: registration order walk, shared Event identity across
//! handlers (WHATWG DOM §2.9 "same Event object"),
//! `stopImmediatePropagation`, plus `{once}` auto-removal,
//! `{signal}` back-ref cleanup, and the `passive` flag toggle.
//!
//! For `Window` targets, the propagation path is target-only in
//! practice: Window is a leaf in the composed-path walk and
//! `MessageEvent.bubbles === false` per spec, so capture / bubble
//! phases have no listeners.
//!
//! ## GC contract
//!
//! [`PendingTask`] variants hold `JsValue` / `ObjectId`s that would
//! otherwise become unreachable between the queue and the drain
//! step.  `mark_roots` in `gc/roots.rs` marks the GC handles each queued
//! task carries (for `PostMessage`: target, data, and the source when there
//! is one), so they survive a GC cycle between enqueue and the
//! eval-boundary drain.  A queued message carries no ports:
//! `dispatch_post_message` allocates the empty `ports` Array at drain time.

#![cfg(feature = "engine")]

use super::super::coerce;
use super::super::shape;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, StringId, VmError,
};
use super::super::VmInner;
use super::event_target_dispatch::dispatch_script_event;
use super::structured_clone::clone_value;

// ---------------------------------------------------------------------------
// Task variants
// ---------------------------------------------------------------------------

/// A queued task awaiting dispatch on the HTML event loop (§8.1.7.1).
///
/// Each variant captures the minimum state needed to re-run the task
/// at drain time *without* re-running any of the producer's own
/// validation / cloning — those steps already ran at enqueue time
/// and their side effects (e.g. `DataCloneError`) were surfaced to
/// the caller synchronously.
#[derive(Clone, Debug)]
pub(crate) enum PendingTask {
    /// The same-window path queues cloned data after comparing targetOrigin.
    /// It captures the serialized sender origin at enqueue time. HTML §9.3.3
    /// checks the target origin in queued step 8.1 and reads the sender origin
    /// in 8.2 (#11-postmessage-target-origin-opaque-compare).
    PostMessage {
        target_window_id: ObjectId,
        data: JsValue,
        origin_sid: StringId,
        last_event_id_sid: StringId,
        source_window_id: Option<ObjectId>,
    },
    /// Produced by `FileReader.prototype.readAs*(blob, encoding?)`
    /// after the synchronous validation + `loadstart` fire (FileAPI
    /// §6.5).  Drained at the next eval boundary; the drain step
    /// snapshots the reader's current `abort_seq` against the carried
    /// `abort_seq_snapshot` and silent-discards if mismatched (an
    /// `abort()` OR a superseding `readAs*()` happened between
    /// enqueue and drain).
    ///
    /// `encoding` is the user-provided encoding label for `readAsText`
    /// (None when no arg given or for other read kinds).  The drain
    /// applies the 4-step encoding fallback chain per FileAPI §6.3.
    FileRead {
        reader_id: ObjectId,
        abort_seq_snapshot: u32,
        kind: super::file_reader::ReadKind,
        encoding: Option<StringId>,
    },
    /// Deliver a staged request result. Transaction requests follow IndexedDB
    /// §5.6 step 5.6. Ordinary factory results use the same VM task for §4.3
    /// (`open` step 5.3 and `deleteDatabase` step 4.3).
    #[cfg(feature = "engine")]
    IdbDeliver { request_id: ObjectId },
    /// W3C IndexedDB §5.4 step 2.5 "queue a database task" — the second
    /// (deferred) phase of committing a transaction: set state `finished`,
    /// fire `complete`, and (for an upgrade transaction) clear the open
    /// request's `transaction`. The VM also fires open success here, although
    /// §4.3 requires a separate task (#11-vm-idb-upgrade-open-success-same-task). The synchronous
    /// first phase (`state = committing` + the durable backend write) ran
    /// in `txn::commit_transaction`; deferring the event keeps the
    /// auto-commit sweep's map iteration safe (no user JS mid-iteration).
    #[cfg(feature = "engine")]
    IdbCommitDone { txn_id: ObjectId },
    /// W3C IndexedDB §5.5 "abort a transaction" deferred phase: fire the
    /// `abort` event at the transaction.  Rollback + state transition ran
    /// synchronously in `txn::abort_transaction`.
    #[cfg(feature = "engine")]
    IdbAbortDone { txn_id: ObjectId },
    /// W3C IndexedDB §5.7 "upgrade a database": fire `upgradeneeded`
    /// (an `IDBVersionChangeEvent` with `oldVersion` / `newVersion`) at the
    /// open request. For subsequent commit and open success delivery, see
    /// [`PendingTask::IdbCommitDone`].
    #[cfg(feature = "engine")]
    IdbUpgrade {
        request_id: ObjectId,
        old_version: u64,
        new_version: u64,
    },
    /// Cache API §5 "queue a task" deferred Promise settlement
    /// (`#11-cache-api-vm` / D-19 PR-1, DR-A.1).  Every `caches.*` /
    /// `Cache.*` op runs its backend call synchronously at the call site,
    /// marshals the result into an owned [`super::cache::CacheDelivery`]
    /// outcome, and queues this task; the drain step then settles
    /// `promise_id` (fulfill / reject).  The inline-outcome shape mirrors
    /// [`PendingTask::PostMessage`]'s owned payload (a Promise, not an
    /// IDBRequest object, so there is no request side-store to hang an
    /// `id`-only outcome on); the deferred-delivery *mechanism* mirrors
    /// [`PendingTask::IdbDeliver`] (sync backend call -> owned outcome ->
    /// settle at drain) so the VM keeps exactly one async-delivery model.
    #[cfg(feature = "engine")]
    CacheDeliver {
        promise_id: ObjectId,
        outcome: super::cache::CacheDelivery,
    },
    /// WHATWG HTML §7.4.6.2 "update document for history step application"
    /// step 7.4.5: the ENQUEUED hashchange of a same-document history-step
    /// application. [`super::history_events`]'s deliver fires popstate
    /// synchronously then queues this task (the spec's "queue a global task on
    /// the DOM manipulation task source" half), so popstate is observed strictly
    /// before hashchange. The drain step
    /// ([`super::history_events::dispatch_hashchange_task`]) builds a trusted
    /// `HashChangeEvent { oldURL, newURL }` and fires it at the Window. Both
    /// slots are interned `StringId`s (permanent StringPool entries, not GC
    /// objects), so its arm in `mark_roots` (`gc/roots.rs`) is a no-op.
    HashChange {
        old_url_sid: StringId,
        new_url_sid: StringId,
    },
    /// HTML §8.1.4.7 "notify about rejected promises" step 4: report the
    /// promises that were rejected without a handler at a microtask checkpoint
    /// (`natives_promise.rs`).  Being a task, it runs outside every other
    /// event's dispatch, and its listeners' microtasks end with it.
    NotifyRejectedPromises { promises: Vec<ObjectId> },
}

// ---------------------------------------------------------------------------
// Queue API on VmInner
// ---------------------------------------------------------------------------

impl VmInner {
    /// Enqueue `task` for the next drain.  Producer-visible wrapper
    /// around `pending_tasks.push_back` so the field can stay
    /// `pub(crate)` without letting every module mutate it.
    ///
    /// Once a dedicated worker's closing flag is set (`worker_close_requested`)
    /// the task is dropped: HTML §10.2.2 `dom-workerglobalscope-closing` — "the event
    /// loop's task queues must discard any further tasks that would be added
    /// to them (tasks already on the queue are unaffected ...) ... notifications
    /// for all pending background operations are dropped". The service-worker
    /// realm never sets the flag, so it is unaffected.
    pub(crate) fn queue_task(&mut self, task: PendingTask) {
        if self.worker_close_requested {
            return;
        }
        self.pending_tasks.push_back(task);
    }

    /// Drain every queued task in FIFO order, running a microtask
    /// checkpoint after each one (WHATWG HTML §8.1.7.3).
    ///
    /// Reentrancy-guarded: a nested call (a drained task enqueued
    /// another task that ran inline during its listener body) is
    /// a no-op — the outer loop picks up the newly-enqueued task
    /// on its next iteration.  Mirrors
    /// [`Self::microtask_drain_depth`]'s guard for the microtask
    /// queue.
    pub(crate) fn drain_tasks(&mut self) {
        if self.task_drain_depth > 0 {
            return;
        }
        self.task_drain_depth = self.task_drain_depth.saturating_add(1);
        loop {
            while let Some(task) = self.pending_tasks.pop_front() {
                self.execute_task(task);
                // Per §8.1.7.3: microtask checkpoint between tasks.
                self.drain_microtasks();
            }
            // Dispatch a pending document selectionchange inside the drain-depth
            // bracket so listeners cannot re-enter the drain. See
            // dispatch_selectionchange_if_pending for the scheduling difference.
            #[cfg(feature = "engine")]
            {
                super::dom_selection_proto::dispatch_selectionchange_if_pending(self);
            }
            // W3C IndexedDB §2.7.1 transaction auto-commit / deactivation
            // (`idb_cleanup_transactions`) is NOT run here — it runs at the END of
            // every microtask checkpoint (`drain_microtasks`), the exact HTML
            // "perform a microtask checkpoint" step 5 ("Cleanup Indexed
            // Database transactions") seam.  Because `drain_microtasks` runs
            // after EACH task above (HTML §8.1.7.3), a zero-request
            // transaction is deactivated/committed immediately after the task
            // that created it — before any LATER task in this drain can
            // observe it as still `Active`.  The sweep's `commit_transaction`
            // does the durable write synchronously but defers the `complete`
            // event to a queued `IdbCommitDone` task; the inner `while`
            // (and the outer `loop` re-entry below) drains that task so
            // `complete` still fires in THIS drain rather than being stranded.
            if self.pending_tasks.is_empty() {
                break;
            }
        }
        self.task_drain_depth = self.task_drain_depth.saturating_sub(1);
    }

    /// The end of an engine turn: run the queued tasks, then the custom-element
    /// reactions, until neither leaves a task: a reaction can queue one
    /// (`postMessage`, a rejected promise), and no loop is woken for it.
    pub(crate) fn settle_tasks_and_reactions(&mut self) {
        loop {
            self.drain_tasks();
            self.flush_ce_reactions();
            if self.task_drain_depth > 0 {
                // Inside a running task: its own turn continues.
                return;
            }
            if self.pending_tasks.is_empty() {
                break;
            }
        }
        self.rejections_reported_this_turn = false;
    }

    #[allow(clippy::needless_pass_by_value)] // task is destructured then dropped; ownership matches a one-shot run
    fn execute_task(&mut self, task: PendingTask) {
        match task {
            PendingTask::PostMessage {
                target_window_id,
                data,
                origin_sid,
                last_event_id_sid,
                source_window_id,
            } => {
                dispatch_post_message(
                    self,
                    target_window_id,
                    data,
                    origin_sid,
                    last_event_id_sid,
                    source_window_id,
                );
            }
            PendingTask::FileRead {
                reader_id,
                abort_seq_snapshot,
                kind,
                encoding,
            } => {
                dispatch_file_read(self, reader_id, abort_seq_snapshot, kind, encoding);
            }
            #[cfg(feature = "engine")]
            PendingTask::IdbDeliver { request_id } => {
                super::indexeddb::request::dispatch_idb_deliver(self, request_id);
            }
            #[cfg(feature = "engine")]
            PendingTask::IdbCommitDone { txn_id } => {
                super::indexeddb::txn::dispatch_commit_done(self, txn_id);
            }
            #[cfg(feature = "engine")]
            PendingTask::IdbAbortDone { txn_id } => {
                super::indexeddb::txn::dispatch_abort_done(self, txn_id);
            }
            #[cfg(feature = "engine")]
            PendingTask::IdbUpgrade {
                request_id,
                old_version,
                new_version,
            } => {
                super::indexeddb::factory::dispatch_idb_upgrade(
                    self,
                    request_id,
                    old_version,
                    new_version,
                );
            }
            #[cfg(feature = "engine")]
            PendingTask::CacheDeliver {
                promise_id,
                outcome,
            } => {
                super::cache::dispatch_cache_deliver(self, promise_id, outcome);
            }
            PendingTask::HashChange {
                old_url_sid,
                new_url_sid,
            } => {
                super::history_events::dispatch_hashchange_task(self, old_url_sid, new_url_sid);
            }
            PendingTask::NotifyRejectedPromises { promises } => {
                self.rejections_reported_this_turn = true;
                super::super::natives_promise::report_rejected_promises(self, &promises);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// FileRead dispatch (Phase 0b stub — Phase 4 implements)
// ---------------------------------------------------------------------------

/// Drain step for [`PendingTask::FileRead`]: snapshot vs current
/// `abort_seq` → if stale, discard; otherwise read Blob bytes, decode
/// per `kind`, set `result` + state=DONE, fire `progress` + terminal
/// event (`load` / `error`) + `loadend`.
///
/// Delegated to `vm/host/file_reader.rs::dispatch_file_read_task`
/// which owns the abort-snapshot compare + blob byte read + decode +
/// event fire sequence (progress → load/error → loadend).
fn dispatch_file_read(
    vm: &mut VmInner,
    reader_id: ObjectId,
    abort_seq_snapshot: u32,
    kind: super::file_reader::ReadKind,
    encoding: Option<StringId>,
) {
    super::file_reader::dispatch_file_read_task(vm, reader_id, abort_seq_snapshot, kind, encoding);
}

// ---------------------------------------------------------------------------
// postMessage dispatch
// ---------------------------------------------------------------------------

/// Build a MessageEvent and dispatch it at `target_window_id`'s
/// backing entity through the shared `dispatch_script_event` walker.
///
/// HTML §9.3.3 queues a task in step 8. On successful delivery, step 8.7
/// fires a `message` event at the target Window using MessageEvent (DOM §2.10).
/// The shared walker handles listener options during dispatch.
fn dispatch_post_message(
    vm: &mut VmInner,
    target_window_id: ObjectId,
    data: JsValue,
    origin_sid: StringId,
    last_event_id_sid: StringId,
    source_window_id: Option<ObjectId>,
) {
    // Drop queued delivery if the VM has lost or unbound its host data.
    let Some(host) = vm.host_data.as_deref() else {
        return;
    };
    if !host.is_bound() {
        return;
    }
    let ObjectKind::HostObject {
        entity_bits: target_entity_bits,
    } = vm.get_object(target_window_id).kind
    else {
        return;
    };
    let Some(target_entity) = elidex_ecs::Entity::from_bits(target_entity_bits) else {
        return;
    };

    let message_type_sid = vm.well_known.message;

    // Root `data` BEFORE allocating the event.  Between this call
    // and the slot-install that stores `data` on the event, the
    // payload is only reachable from this Rust local — which the
    // GC cannot see.  `drain_tasks` runs at eval boundaries with
    // `gc_enabled = true` (unlike inside native dispatch where the
    // interpreter pins it to false), so any intervening
    // `alloc_object` may trigger a cycle that collects the data
    // Object.
    let mut g_data = vm.push_temp_root(data);

    // Allocate the Event with the authoritative internal slots.
    // `cancelable = false` makes `preventDefault()` a spec-visible
    // no-op per MessageEvent's §2.2 default.  `is_trusted = true`
    // because UA is the synthesizer (postMessage is a browser-
    // initiated dispatch, not a user script `dispatchEvent(...)` call).
    //
    // D-10 §C-7 systemic UA-brand fix: prototype is the
    // MessageEvent.prototype (chains through Event.prototype) so
    // `e instanceof MessageEvent` returns true post-fix.  Falls back
    // to `event_prototype` if (somehow) MessageEvent isn't
    // registered yet — same belt-and-suspenders pattern as
    // `prototype_for_payload`.  This site bypasses
    // `create_event_object` (the standard UA-dispatch path) so the
    // §C-12 fix doesn't reach it transitively; per lesson #202 ("fix
    // the pattern, not just the call site") the prototype selection
    // is mirrored here too.
    let event_proto = g_data.message_event_prototype.or(g_data.event_prototype);
    let event_id = g_data.alloc_object(Object {
        kind: ObjectKind::Event {
            default_prevented: false,
            propagation_stopped: false,
            immediate_propagation_stopped: false,
            cancelable: false,
            passive: false,
            type_sid: message_type_sid,
            bubbles: false,
            composed: false,
            composed_path: None,
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: event_proto,
        extensible: true,
    });

    // Root the event across the subsequent slot installs + dispatch.
    // Nested under `g_data` so the data payload stays rooted until
    // slot 9 of the event holds it (see `define_with_precomputed_shape`
    // call below).
    let mut g = g_data.push_temp_root(JsValue::Object(event_id));

    // Install core-9 + MessageEvent payload via the precomputed
    // `shapes.message` terminal shape.  Slot order MUST match
    // `build_precomputed_event_shapes`'s `core_keys` + Message
    // extension ordering so `set_event_slot_raw(event_id,
    // EVENT_SLOT_TARGET=4, ...)` from inside `dispatch_script_event`
    // hits the `target` slot, and so the trailing payload positions
    // line up with `data` / `origin` / `lastEventId` / `source` /
    // `ports`.
    let message_shape = g
        .precomputed_event_shapes
        .as_ref()
        .expect("precomputed_event_shapes built during VM init")
        .message;
    let timestamp_ms = g.start_instant.elapsed().as_secs_f64() * 1000.0;
    // HTML §9.3.3 step 8.3 selects the incumbent window's WindowProxy, and
    // step 8.7 sets the message event's source to it. The same-window producer
    // supplies its window here. A missing source ID yields null (VM-defined).
    // `ports` is a fresh empty
    // Array until MessagePort lands (`#11-messageport-transfer`);
    // allocating per dispatch keeps identity fresh per event,
    // since each MessageEvent has its own ports FrozenArray.  Allocate the Array BEFORE
    // `define_with_precomputed_shape` so the slot vec already has
    // its `ObjectId`; the outer `g` GC root keeps the event alive,
    // and the slot install will write `ports_arr` into the event
    // before any subsequent allocation could collect it.
    let source_val = source_window_id.map_or(JsValue::Null, JsValue::Object);
    let ports_arr = g.create_array_object(Vec::new());
    let slots: Vec<PropertyValue> = vec![
        PropertyValue::Data(JsValue::String(message_type_sid)),
        PropertyValue::Data(JsValue::Boolean(false)),
        PropertyValue::Data(JsValue::Boolean(false)),
        PropertyValue::Data(JsValue::Number(0.0)),
        PropertyValue::Data(JsValue::Object(target_window_id)),
        PropertyValue::Data(JsValue::Object(target_window_id)),
        PropertyValue::Data(JsValue::Number(timestamp_ms)),
        PropertyValue::Data(JsValue::Boolean(false)),
        PropertyValue::Data(JsValue::Boolean(true)),
        PropertyValue::Data(data),
        PropertyValue::Data(JsValue::String(origin_sid)),
        PropertyValue::Data(JsValue::String(last_event_id_sid)),
        PropertyValue::Data(source_val),
        PropertyValue::Data(JsValue::Object(ports_arr)),
    ];
    g.define_with_precomputed_shape(event_id, message_shape, slots);

    // Bracket `dispatched_events` membership around the dispatch.
    // `dispatch_script_event`'s doc contract requires the event to
    // already be present; the outer `native_event_target_dispatch_event`
    // does the same insert/remove dance.
    g.dispatched_events.insert(event_id);
    let mut ctx = NativeContext::new_call(&mut g);
    let dispatch_result = dispatch_script_event(&mut ctx, event_id, target_entity);
    g.dispatched_events.remove(&event_id);
    // Delivery runs in the task queued by HTML §9.3.3 step 8. This helper
    // discards VM dispatch errors after removing the temporary GC root.
    let _ = dispatch_result;
}

// ---------------------------------------------------------------------------
// `window.postMessage` native
// ---------------------------------------------------------------------------

/// `window.postMessage(message, targetOrigin, transfer?)` — WHATWG
/// HTML §9.3.3.  Also accepts the dictionary signature
/// `postMessage(message, options)` where `options` is
/// `{targetOrigin?, transfer?}`.
#[allow(clippy::similar_names)] // arg1 mirrors WebIDL parameter indexing
pub(super) fn native_window_post_message(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    // 1. Binding-level arg count check (WebIDL "not enough
    //    arguments" — sync TypeError before §9.3.3 proper).
    let Some(&message) = args.first() else {
        return Err(VmError::type_error(
            "Failed to execute 'postMessage' on 'Window': 1 argument required, but only 0 present.",
        ));
    };

    // 2. Signature dispatch: legacy (message, targetOrigin string,
    //    transfer array) vs dict (message, options object).
    let arg1 = args.get(1).copied().unwrap_or(JsValue::Undefined);
    let (target_origin, transfer_val) = extract_signature(ctx, arg1, args.get(2).copied())?;

    // 3. targetOrigin parse + validate FIRST.  The window-post-message steps
    //    (WHATWG HTML §9.3.3) order the targetOrigin parse (steps 4–5, the
    //    SyntaxError source) BEFORE StructuredSerializeWithTransfer (step 7,
    //    the DataCloneError source covering BOTH the transfer list AND the
    //    message clone).  So an invalid `targetOrigin` combined with a
    //    non-empty transfer list — or an uncloneable message — must surface
    //    SyntaxError, never DataCloneError.  One parse, shared by both routing
    //    paths below (one spec order, two contexts): `validate_target_origin`
    //    returns the parsed URL, or `None` for the `"*"` / `"/"` keywords.
    let target_origin_str = ctx.vm.strings.get_utf8(target_origin);
    let parsed_target = validate_target_origin(ctx.vm, &target_origin_str)?;

    // HTML §9.3.3 step 7 calls StructuredSerializeWithTransfer after resolving
    // targetOrigin. HTML §2.7.8 checks each transfer list item individually.
    // VM defect: even valid nonempty lists are rejected with DataCloneError
    // (#11-history-state-structured-serialize-fidelity).
    validate_transfer(ctx, transfer_val)?;

    // 4b. iframe→parent routing (S5-6a, B16 — WHATWG HTML §9.3.3 Posting
    //     messages, `#dom-window-postmessage-options`).  In an iframe
    //     document's VM, `parent` / `top` resolve to `globalThis`
    //     (single-window stubs, `window.rs`), so a `postMessage` here is
    //     parent-DIRECTED: enqueue onto the `HostData` parent-message FIFO
    //     for the shell to forward to the parent document, instead of
    //     self-delivering.  The §9.3.3 origin gate is NOT applied here — it
    //     compares against the TARGET (parent) window's origin, which this
    //     VM cannot know, so the resolved `targetOrigin` rides the payload and
    //     the receiving side gates.  boa-parity interim: the routing-by-depth
    //     mirrors boa's context-routed single queue (top-level → self,
    //     iframe → parent), including its `ToString`-serialized `data` wire
    //     format; the real WindowProxy browsing-context targeting replaces
    //     this wholesale at S5-8/B1.
    let iframe_depth = ctx
        .vm
        .host_data
        .as_deref()
        .map_or(0, super::super::host_data::HostData::iframe_depth);
    if iframe_depth > 0 {
        // HTML §9.3.3 step 7 calls StructuredSerializeWithTransfer before the
        // receiving window checks the origin at step 8.1. VM defect: the
        // iframe-to-parent path converts the message to a string for transport
        // (#11-history-state-structured-serialize-fidelity).
        let data_sid = coerce::to_string(ctx.vm, message)?;
        let data = ctx.vm.strings.get_utf8(data_sid);
        // §9.3.3 RESOLVES `targetOrigin` at send time; the payload carries an
        // IDENTITY-PRESERVING origin key so the receiving-side gate can compare
        // origin-to-origin WITHOUT aliasing distinct opaque origins (a display
        // `"null"` would let any opaque parent match any opaque target):
        //   - step 5.3: a URL target → its parsed URL's ORIGIN. A TUPLE origin
        //     serializes (`ascii_serialization()` matches `match_target_origin`'s
        //     target-side form); an OPAQUE URL origin (e.g. `data:`) is a FRESH
        //     opaque that can never be same-origin with the parent, so the
        //     message is undeliverable — FAIL CLOSED (drop, don't enqueue, AFTER
        //     the serialization above) rather than emit a lossy `"null"` for the
        //     future gate to alias.
        //   - step 4: "/" → the SENDER's origin as its identity-preserving
        //     `storage_origin_key` (opaque sender → the per-VM sentinel, NOT
        //     `"null"`; a tuple sender → its serialization).  Resolved HERE —
        //     carried verbatim the receiver gate (which compares against the
        //     PARENT's origin) would read "/" as its own origin and always pass.
        //   - "*" (parse → `None`, not "/") rides verbatim: any origin.
        let target_origin = match &parsed_target {
            Some(parsed) => {
                let parsed_origin = parsed.origin();
                if parsed_origin.is_tuple() {
                    parsed_origin.ascii_serialization()
                } else {
                    // Opaque URL target: undeliverable → fail closed.
                    return Ok(JsValue::Undefined);
                }
            }
            None if target_origin_str == "/" => ctx.vm.storage_origin_key(),
            None => target_origin_str,
        };
        // Sender origin (→ parent-side `MessageEvent.origin`, §9.3.3),
        // captured HERE where incumbentSettings's origin is authoritative —
        // opaque/sandbox senders serialize to `"null"`, the correct value.
        let origin = ctx.vm.document_origin().serialize();
        if let Some(host) = ctx.vm.host_data.as_deref_mut() {
            host.enqueue_parent_message(elidex_script_session::ParentMessage {
                data,
                origin,
                target_origin,
            });
        }
        return Ok(JsValue::Undefined);
    }

    // 5. Structured serialize `message` (the spec's serialize step;
    //    rethrow).  Clone throws surface synchronously; origin mismatch
    //    is a silent return (checked after, step 6).
    let cloned = clone_value(ctx.vm, message)?;

    // 6. Resolve target origin match vs own origin.
    let own_origin_sid = compute_own_origin_sid(ctx.vm);
    if !match_target_origin(ctx, parsed_target.as_ref(), own_origin_sid) {
        // The mismatch is dropped before queueing (#11-postmessage-target-origin-opaque-compare).
        return Ok(JsValue::Undefined);
    }

    // 7. Determine target & source windows.  Phase 2 same-window
    //    only — target is the caller's globalThis, source is the
    //    same window (round-trip postMessage is observable).
    let target_window_id = ctx.vm.global_object;
    let source_window_id = Some(ctx.vm.global_object);

    // 8. Queue the task.  Drain runs at the end of the current
    //    `eval` (after microtasks); until then `message` listeners
    //    observe nothing.
    ctx.vm.queue_task(PendingTask::PostMessage {
        target_window_id,
        data: cloned,
        origin_sid: own_origin_sid,
        last_event_id_sid: ctx.vm.well_known.empty,
        source_window_id,
    });

    Ok(JsValue::Undefined)
}

/// Decompose the 2nd / 3rd arg into a `(targetOrigin, transfer)`
/// pair, matching the two WHATWG signatures:
///
/// - `postMessage(msg, targetOrigin, transfer?)` — arg1 is the
///   `targetOrigin` string, arg2 is the transfer array.
/// - `postMessage(msg, options)` — arg1 is an options dict whose
///   `targetOrigin` / `transfer` properties drive dispatch.
///
/// Overload selection: arg1 is an (non-null) Object → dict form;
/// otherwise legacy.
fn extract_signature(
    ctx: &mut NativeContext<'_>,
    arg1: JsValue,
    arg2: Option<JsValue>,
) -> Result<(StringId, JsValue), VmError> {
    let is_dict = matches!(arg1, JsValue::Object(_));
    if is_dict {
        let JsValue::Object(opts_id) = arg1 else {
            unreachable!()
        };
        // WebIDL dictionary conversion uses ordinary `Get` (§7.3.1):
        // walks the prototype chain and fires accessor getters.
        // `storage.get` alone would silently ignore inherited /
        // accessor-defined `targetOrigin` / `transfer` entries.
        let target_origin_key = PropertyKey::String(ctx.vm.strings.intern("targetOrigin"));
        let target_origin_val = ctx.vm.get_property_value(opts_id, target_origin_key)?;
        let target_origin_sid = coerce_to_string_or_default(ctx, target_origin_val, "/")?;
        let transfer_key = PropertyKey::String(ctx.vm.strings.intern("transfer"));
        let transfer_val = ctx.vm.get_property_value(opts_id, transfer_key)?;
        Ok((target_origin_sid, transfer_val))
    } else {
        // Legacy: arg1 is `targetOrigin` (ToString-coerced; default
        // `"/"` when `undefined`), arg2 is `transfer`.
        let target_origin_sid = coerce_to_string_or_default(ctx, arg1, "/")?;
        let transfer_val = arg2.unwrap_or(JsValue::Undefined);
        Ok((target_origin_sid, transfer_val))
    }
}

fn coerce_to_string_or_default(
    ctx: &mut NativeContext<'_>,
    v: JsValue,
    default_str: &str,
) -> Result<StringId, VmError> {
    match v {
        JsValue::Undefined => Ok(ctx.vm.strings.intern(default_str)),
        other => coerce::to_string(ctx.vm, other),
    }
}

fn validate_transfer(ctx: &mut NativeContext<'_>, transfer: JsValue) -> Result<(), VmError> {
    super::structured_clone_binding::ensure_empty_transfer_list(
        ctx,
        transfer,
        "Failed to execute 'postMessage' on 'Window'",
    )
}

/// Current window's origin as a StringId — `window.postMessage`'s origin is
/// **incumbentSettings's origin** (WHATWG HTML §9.3.3 "window post message
/// steps"), i.e. the document's settings-object origin: opaque (`"null"`) for
/// a sandboxed doc.  Reads the canonical [`VmInner::document_origin`] resolver
/// rather than `current_url.origin()` directly, so the sandbox override is
/// honoured (S1b §5 unification).
fn compute_own_origin_sid(vm: &mut VmInner) -> StringId {
    let origin_str = vm.document_origin().serialize();
    vm.strings.intern(&origin_str)
}

/// Syntax-validate a `targetOrigin` string (WHATWG HTML §9.3.3's
/// sender-side parse step): `"*"` and `"/"` are keywords (no parse,
/// returns `None`); anything else must parse as a URL — `SyntaxError`
/// otherwise — and returns the parsed URL for the caller's origin
/// compare.  Shared by [`match_target_origin`] (the same-window gate) and
/// the iframe→parent enqueue branch (which validates syntax but defers
/// the origin gate to the receiving side).
fn validate_target_origin(
    vm: &VmInner,
    target_origin_str: &str,
) -> Result<Option<url::Url>, VmError> {
    if target_origin_str == "*" || target_origin_str == "/" {
        return Ok(None);
    }
    match url::Url::parse(target_origin_str) {
        Ok(u) => Ok(Some(u)),
        Err(_) => Err(VmError::dom_exception(
            vm.well_known.dom_exc_syntax_error,
            format!(
                "Failed to execute 'postMessage' on 'Window': Invalid target origin '{target_origin_str}'.",
            ),
        )),
    }
}

/// Match a pre-parsed `targetOrigin` (the [`validate_target_origin`]
/// output — parsed by the caller BEFORE serialize, per the spec's step
/// order) against own origin.
///
/// - `"*"` / `"/"` (`None`) → match: `"*"` always matches; `"/"` means
///   "restrict the message to the same origin as the source", and this path
///   is same-window only (source and target share the settings object),
///   so the comparison is trivially satisfied.
/// - a parsed URL → compare its origin to own origin.
fn match_target_origin(
    ctx: &mut NativeContext<'_>,
    parsed_target: Option<&url::Url>,
    own_origin_sid: StringId,
) -> bool {
    match parsed_target {
        None => true,
        Some(u) => {
            let target_origin_serialized = u.origin().ascii_serialization();
            let own_origin_str = ctx.vm.strings.get_utf8(own_origin_sid);
            target_origin_serialized == own_origin_str
        }
    }
}
