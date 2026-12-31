//! GC root-set walker: snapshot of every reachable origin in
//! [`super::super::VmInner`] plus the `mark_roots` step that seeds
//! the trace work list.
//!
//! Split from [`super::collect`] to keep each phase's file under the
//! 1000-line convention.  The struct + walker form a single
//! conceptual unit (the snapshot's only purpose is to feed
//! `mark_roots`), so they live together rather than across two
//! files.

#[cfg(feature = "engine")]
use std::collections::HashMap;

use super::super::frame::{CallFrame, Upvalue};
use super::super::global_env::GlobalDeclarativeRecord;
use super::super::module::Modules;
use super::super::natives_promise::Microtask;
use super::super::value::{JsValue, Object, ObjectId};
#[cfg(feature = "engine")]
use super::super::wrapper_intern::{MarkAgent, WrapperOwner, WrapperSubkey};
use super::modules::ModuleMarker;
use super::{mark_frame, mark_object, mark_reaction_target, mark_value};

/// Snapshot of all GC root sets, borrowed immutably from `VmInner`.
pub(super) struct GcRoots<'a> {
    pub(super) stack: &'a [JsValue],
    pub(super) frames: &'a [CallFrame],
    pub(super) completion_value: JsValue,
    /// Stack of `completion_value`s saved by
    /// [`super::super::VmInner::with_call_mode`] for the duration of
    /// nested dispatch invocations. Walked here so an outer-scope
    /// heap Object displaced from `completion_value` by an inner
    /// Eval body's `Op::PopCompletion` write stays reachable to the mark
    /// phase. Pre-D-17b-r2 the analogous root was
    /// `CallFrame::saved_completion`; the field-level migration
    /// moved the storage to this dedicated stack.
    pub(super) saved_completion_stack: &'a [JsValue],
    pub(super) current_exception: JsValue,
    /// The module records, which have marks of their own.
    pub(super) modules: &'a Modules,
    pub(super) proto_roots: [Option<ObjectId>; 247],
    pub(super) regexp_protocols: &'a [Option<ObjectId>],
    pub(super) regexp_flag_getters: &'a [Option<ObjectId>],
    /// The error prototypes, addressed by `super::super::value::ErrorClass`.
    pub(super) error_proto_roots: &'a [Option<ObjectId>],
    /// Per-subclass TypedArray prototype slots, addressed by
    /// `super::super::value::element_kind_index` (engine-only).  Held as a borrowed
    /// slice rather than inlined into `proto_roots` so all eleven
    /// subclass entries fold into a single iter step in the mark
    /// phase (SP14).  Empty in non-engine builds.
    pub(super) subclass_array_proto_roots: &'a [Option<ObjectId>],
    /// Per-subclass TypedArray constructor slots, parallel to
    /// [`Self::subclass_array_proto_roots`] and addressed by the
    /// same `super::super::value::element_kind_index` (engine-only).  Strong roots
    /// because `super::super::VmInner::subclass_array_ctors` (engine-only) holds
    /// these `ObjectId`s for the static `%TypedArray%.of` /
    /// `.from` reverse-lookup; without GC marking, severing the
    /// global ctor reference (e.g. `delete globalThis.Uint8Array`)
    /// would let the ctor be collected while the reverse table
    /// retains a stale id (SP8a R1 finding).  Empty in non-engine
    /// builds.
    pub(super) subclass_array_ctor_roots: &'a [Option<ObjectId>],
    pub(super) global_object: ObjectId,
    /// The top-level `let`, `const` and `class` of every script so far.
    pub(super) global_declarative: &'a GlobalDeclarativeRecord,
    /// `globalThis.HTMLElement` constructable function (D-17b §3.4 /
    /// §4.1). Held as a strong root so the user-observable identity
    /// check (`native_html_element_ctor` step 1 `new_target ==
    /// html_element_constructor`) cannot fire against a collected
    /// slot if script ever deletes `globalThis.HTMLElement`.
    pub(super) html_element_constructor: Option<ObjectId>,
    /// `globalThis.Object` constructable function (§20.1.1.1). Held as a strong
    /// root so the `new_target == object_constructor` identity compare cannot
    /// fire against a collected slot if script deletes `globalThis.Object`.
    pub(super) object_constructor: Option<ObjectId>,
    pub(super) upvalues: &'a [Upvalue],
    pub(super) objects: &'a [Option<Object>],
    /// Host-data (listeners, wrappers) if installed.
    pub(super) host_data: Option<&'a super::super::host_data::HostData>,
    /// Pending microtasks — hold references to handler functions, capability
    /// promises, and resolution values that would otherwise be unreachable.
    pub(super) microtask_queue: &'a std::collections::VecDeque<Microtask>,
    /// Currently-executing microtask (popped out of `microtask_queue`).
    /// Rooted here so the task's referenced objects survive a GC triggered
    /// by the user callback that we're running.
    pub(super) current_microtask: Option<&'a Microtask>,
    /// Rejected promises awaiting end-of-drain unhandled-rejection reporting.
    pub(super) pending_rejections: &'a [ObjectId],
    /// Pending timers — pin callbacks + args so they aren't collected
    /// between scheduling and firing.
    pub(super) timer_queue:
        &'a std::collections::BinaryHeap<super::super::natives_timer::TimerEntry>,
    /// Currently-firing timer entry (popped out of `timer_queue`); its
    /// lifetime is stated in `VmInner::drain_timers`.
    pub(super) current_timer: Option<&'a super::super::natives_timer::TimerEntry>,
    /// Navigation state — `NavigationState.current_state: JsValue` holds the
    /// value currently exposed by `history.state`.
    /// Without tracing it here, that object could be collected while still
    /// reachable via a `history.state` read.  Engine-only — `VmInner::navigation`
    /// is gated behind `feature = "engine"`.
    #[cfg(feature = "engine")]
    pub(super) navigation: &'a super::super::host::navigation::NavigationState,
    /// `AbortSignal` per-instance state, traced when the owning
    /// signal object survives.  Out-of-band `HashMap` so
    /// `ObjectKind::AbortSignal` stays payload-free; tracing visits
    /// every entry whose key was marked, marking the `reason` JsValue
    /// and any §3.2.1 candidates linked from this live source (see
    /// `mark_roots` (k)). Sweep tail prunes entries whose key was collected
    /// and dead handles from the surviving rows' link sets.
    #[cfg(feature = "engine")]
    pub(super) abort_signal_states:
        &'a std::collections::HashMap<ObjectId, super::super::host::abort::AbortSignalState>,
    /// `Request` / `Response` companion-Headers pointers live in
    /// these two side tables.  Passed through so `trace_work_list`
    /// can mark the paired Headers when the owning Request /
    /// Response is reachable — otherwise the Headers would be
    /// collected despite being reachable via the state entry.
    #[cfg(feature = "engine")]
    pub(super) request_states:
        &'a std::collections::HashMap<ObjectId, super::super::host::request_response::RequestState>,
    #[cfg(feature = "engine")]
    pub(super) attr_states:
        &'a std::collections::HashMap<ObjectId, super::super::host::attr_proto::AttrState>,
    #[cfg(feature = "engine")]
    pub(super) response_states: &'a std::collections::HashMap<
        ObjectId,
        super::super::host::request_response::ResponseState,
    >,
    /// `FormData` entry list — each entry's `Blob` ObjectId must
    /// be marked so `formData.append("file", blob)` keeps the
    /// Blob alive as long as the FormData is reachable.  Same
    /// shape as `request_states` / `response_states`: `trace_work_list`
    /// looks up the entry list when an `ObjectKind::FormData`
    /// instance pops off the work list.
    #[cfg(feature = "engine")]
    pub(super) form_data_states:
        &'a std::collections::HashMap<ObjectId, Vec<super::super::host::form_data::FormDataEntry>>,
    /// `ReadableStream` per-instance state — trace step marks
    /// queue chunks, source callbacks, controller / reader
    /// back-refs, the size algorithm, and the stored error
    /// reason.  Without this fan-out the chunk values held in
    /// the queue could be collected while the stream still has
    /// a pending reader.
    #[cfg(feature = "engine")]
    pub(super) readable_stream_states: &'a std::collections::HashMap<
        ObjectId,
        super::super::host::readable_stream::ReadableStreamState,
    >,
    /// `ReadableStreamDefaultReader` per-instance state — trace
    /// step marks the stream back-ref + every pending
    /// `read()` Promise + the cached `closed` Promise.  Pending
    /// read promises are owned through the reader (rather than a
    /// VM-level strong-root list) — collecting the reader makes
    /// its read promises unreachable too, matching the spec slot
    /// `[[readRequests]]`.
    #[cfg(feature = "engine")]
    pub(super) readable_stream_reader_states:
        &'a std::collections::HashMap<ObjectId, super::super::host::readable_stream::ReaderState>,
    /// Cached `Request` / `Response` `.body` lazy stream — value
    /// `ObjectId` must be marked when the receiver is reachable
    /// so `r.body === r.body` keeps the same instance alive
    /// across GC ticks.
    #[cfg(feature = "engine")]
    pub(super) body_streams: &'a std::collections::HashMap<ObjectId, ObjectId>,
    /// `URL` per-instance state — trace step marks the linked
    /// `URLSearchParams` `ObjectId` if any so the searchParams
    /// reference held only via `let p = new URL("…").searchParams`
    /// keeps the URL's wrapper instance alive.
    #[cfg(feature = "engine")]
    pub(super) url_states:
        &'a std::collections::HashMap<ObjectId, super::super::host::url::UrlState>,
    /// `URLSearchParams ObjectId → owning URL ObjectId` reverse
    /// linkage.  Trace step marks the URL value when the keyed
    /// `URLSearchParams` is reachable so the symmetric "drop URL
    /// wrapper" case keeps the parent alive when only the
    /// searchParams identity is observable.
    #[cfg(feature = "engine")]
    pub(super) usp_parent_url: &'a std::collections::HashMap<ObjectId, ObjectId>,
    /// `DataTransfer` per-instance state (slot
    /// `#11-events-modern-input`).  Trace step marks the
    /// `[SameObject]` cached wrappers (`items_wrapper` /
    /// `files_wrapper`) + every File-kind entry's blob ObjectId
    /// so a script holding only `dt.items` keeps the parent
    /// DataTransfer alive.  Drag-image element references are
    /// stored as raw `entity_bits` (not ObjectIds) and resolve
    /// through `HostData::wrapper_cache` — that cache is rooted
    /// separately, so no trace pass is required here.
    #[cfg(feature = "engine")]
    pub(super) data_transfer_states: &'a std::collections::HashMap<
        ObjectId,
        super::super::host::events_modern::DataTransferState,
    >,
    /// `Touch` per-instance state (slot
    /// `#11-events-modern-input`).  Trace step marks the
    /// `target` ObjectId (any EventTarget — HostObject /
    /// AbortSignal / etc.) so the target survives as long as the
    /// Touch is reachable.
    #[cfg(feature = "engine")]
    pub(super) touch_states:
        &'a std::collections::HashMap<ObjectId, super::super::host::events_modern::TouchState>,
    /// `TouchList` per-instance state.  Trace step marks every
    /// member Touch `ObjectId` so the list keeps its entries
    /// reachable.
    #[cfg(feature = "engine")]
    pub(super) touch_list_states:
        &'a std::collections::HashMap<ObjectId, super::super::host::events_modern::TouchListState>,
    /// Queued same-window tasks (HTML §8.1.7.1).  Each task holds a
    /// `JsValue` payload plus target / source `ObjectId`s that the
    /// dispatch step will read — tracing them here keeps the payload
    /// alive if GC triggers between `postMessage` and `drain_tasks`.
    #[cfg(feature = "engine")]
    pub(super) deferred_tasks:
        &'a std::collections::VecDeque<super::super::host::pending_tasks::PendingTask>,
    #[cfg(feature = "engine")]
    pub(super) pending_tasks:
        &'a std::collections::VecDeque<super::super::host::pending_tasks::PendingTask>,
    /// Snapshot of currently-live CSSOM rule_ids per `<style>` entity,
    /// rebuilt from [`elidex_script_session::SessionCore::cssom_sheets`]
    /// at the start of each GC cycle.  Used to gate the seam mark
    /// loop's `WeakViaOwnerEntityAndRuleId` arm (`CssStyleRule` /
    /// `RuleStyle` kinds) so wrappers for rule_ids that no longer
    /// exist in the parsed sheet are eligible for collection.
    #[cfg(feature = "engine")]
    pub(super) active_cssom_rule_ids:
        &'a HashMap<elidex_ecs::Entity, std::collections::HashSet<u64>>,
    /// In-flight async `fetch()` Promise pins.  Values are Promise
    /// ObjectIds that must survive until the broker reply (or abort
    /// fan-out) settles them — see [`super::super::VmInner::pending_fetches`]
    /// for the full lifecycle.  Without rooting, a `let p =
    /// fetch(url)` whose `p` is never stored elsewhere would let
    /// the Promise be collected before its settlement target lands.
    #[cfg(feature = "engine")]
    pub(super) pending_fetches:
        &'a HashMap<elidex_net::broker::FetchId, super::super::host::fetch::FetchDestination>,
    /// Which rows of the two tables below can be roots.
    #[cfg(feature = "engine")]
    pub(super) idb_unfinished: &'a super::super::host::indexeddb::schedule::IdbUnfinished,
    /// In-flight IndexedDB transactions (D-20).  A non-`Finished`
    /// transaction is "live" — it will auto-commit/abort and fire its
    /// `complete` / `abort` event.  A zero-request transaction awaiting the
    /// tail auto-commit sweep has NO pending task yet (the sweep is what
    /// queues `IdbCommitDone`), so without rooting it here a GC triggered by
    /// a microtask before the sweep could collect + abort it (the sweep-prune
    /// in `collect_garbage`), losing the required `complete` event.  Rooted by
    /// wrapper `ObjectId` for every non-`Finished` entry in [`mark_roots`].
    #[cfg(feature = "engine")]
    pub(super) idb_transaction_states:
        &'a HashMap<ObjectId, super::super::host::indexeddb::IdbTransactionState>,
    /// IndexedDB requests, of which one that is still in its connection queue is
    /// a root: while it waits, no task and no transaction refers to it.
    #[cfg(feature = "engine")]
    pub(super) idb_request_states:
        &'a HashMap<ObjectId, super::super::host::indexeddb::IdbRequestState>,
    /// `dispatched_events` — Event `ObjectId`s whose dispatch is
    /// currently in flight.  Rooting these keeps freshly-allocated
    /// synthetic events (e.g. `dispatch_simple_event` for `reset` /
    /// `invalid`) reachable across any GC triggered by transitive
    /// allocations inside `dispatch_script_event` (composedPath
    /// wrapper alloc, listener-fired user-code wrappers, etc.) —
    /// `dispatch_script_event` cannot push the event onto the JS
    /// stack until after it has set up the dispatch plan, leaving
    /// a window where a sweep-prune-only design would collect the
    /// event mid-setup.
    ///
    /// **Panic-leak caveat** — earlier comments (R22/R24) framed the
    /// `gc/prune.rs` sweep tail (`dispatched_events.retain(|id|
    /// bit_get(marks, id.0))`) as defensive cleanup if a Rust panic
    /// skipped the matching `.remove`.  That's not actually
    /// achievable now: rooting the entry here means the underlying
    /// `Event` object IS marked, so its mark bit IS set, so the
    /// `retain` call keeps the leaked id forever.  In practice the
    /// leak is unreachable on the listener-exception path. The walker records
    /// whether a listener threw, discards the exception, and continues without
    /// unwinding. DOM §2.9 inner invoke step 2.13.1 also requires reporting the
    /// exception to the callback's associated global (#11-html-report-an-exception). A real
    /// panic-safe shape would need either `unsafe` (`*mut VmInner`
    /// in a Drop guard) or a `RefCell<HashSet>` refactor; both are
    /// out of scope for this PR (`-D unsafe-code` workspace + the
    /// dispatch borrow-graph make in-place RAII non-trivial).
    #[cfg(feature = "engine")]
    pub(super) dispatched_events: &'a std::collections::HashSet<ObjectId>,
    // The DOM §3.2 dependent-signal sets (`AbortSignalState::links`) are
    // weak by spec — no GC roots live there.  The sweep tail prunes dead
    // `ObjectId`s from them (see `mark_roots` step (k) for the rationale).
}

/// Scan all GC roots and enqueue reachable objects.
#[allow(clippy::too_many_lines)]
pub(super) fn mark_roots(
    roots: &GcRoots<'_>,
    obj_marks: &mut [u64],
    uv_marks: &mut [u64],
    module_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    // (a) Stack values
    for &val in roots.stack {
        mark_value(val, obj_marks, work);
    }

    // (b) Call frame roots
    for frame in roots.frames {
        mark_frame(frame, roots.upvalues, uv_marks, obj_marks, work);
    }

    // (c) Completion and exception
    mark_value(roots.completion_value, obj_marks, work);
    for &val in roots.saved_completion_stack {
        mark_value(val, obj_marks, work);
    }
    mark_value(roots.current_exception, obj_marks, work);

    // (d) Prototype ObjectIds + global object and declarative record (the
    // values of the global names).  Subclass TypedArray prototypes share the
    // same mark step via the chained slice so adding a 12th subclass is a
    // single VmInner array bump rather than a per-entry edit here.
    for &id in roots
        .proto_roots
        .iter()
        .chain(roots.regexp_flag_getters.iter())
        .chain(roots.regexp_protocols.iter())
        .chain(roots.error_proto_roots.iter())
        .chain(roots.subclass_array_proto_roots.iter())
        .chain(roots.subclass_array_ctor_roots.iter())
        .flatten()
    {
        mark_object(id, obj_marks, work);
    }
    mark_object(roots.global_object, obj_marks, work);
    for value in roots.global_declarative.values() {
        mark_value(value, obj_marks, work);
    }
    if let Some(id) = roots.html_element_constructor {
        mark_object(id, obj_marks, work);
    }
    if let Some(id) = roots.object_constructor {
        mark_object(id, obj_marks, work);
    }
    if let Some(hd) = roots.host_data {
        for id in hd.gc_root_object_ids() {
            mark_object(id, obj_marks, work);
        }
        // (e) Unified wrapper-identity seam mark loop
        // (`#11-wrapper-identity-seam`).  Every `[SameObject]` wrapper
        // (the primary node wrapper + classList / dataset / Attr /
        // CSSOM / collection / … secondaries) is interned in one
        // `hd.wrapper_store` keyed by [`WrapperKey`].  The mark
        // behaviour is dispatched by [`WrapperKind::mark_agent`],
        // faithful to the per-cache behaviours this loop replaced:
        //
        // - `StrongRoot` (the primary `Node` wrapper): marked
        //   unconditionally — this *is* the marking path for node
        //   wrappers, replacing the `wrapper_cache.values()` strong
        //   chain that used to live in `HostData::gc_root_object_ids`.
        // - `WeakViaOwnerEntity` (classList / dataset / Attr / style /
        //   the collection caches): marked iff the owner element's
        //   primary `Node` wrapper is still cached
        //   (`hd.get_cached_wrapper(entity).is_some()`), so a dropped
        //   element releases its secondaries on the same GC.  All such
        //   wrappers are payload-free, so a single mark suffices.
        // - `WeakViaOwnerEntityAndRuleId` (CSSOM `CSSStyleRule` /
        //   `RuleStyle`): the owner gate AND rule_id liveness in the
        //   parsed sheet (`active_cssom_rule_ids`) — stale rule_ids
        //   (deleted via `deleteRule` or reissued after a textContent
        //   rewrite) go unmarked → swept (Copilot R9 finding).
        // - `ViaOwnerTrace` (`<input>.files` FileList): NOT marked
        //   here — the owning `<input>` `HostObject`'s trace fan-out
        //   marks it (`gc/trace.rs`).
        // - `NoProactiveMark` (`DataTransferItem`): nothing marks it;
        //   it survives only if independently JS-reachable.
        //
        // Borrow note: iterating `&hd.wrapper_store` and calling
        // `hd.get_cached_wrapper` are both shared borrows of `hd`, so
        // no two-phase snapshot is needed.
        #[cfg(feature = "engine")]
        for (key, &id) in &hd.wrapper_store {
            match key.kind.mark_agent() {
                MarkAgent::StrongRoot => mark_object(id, obj_marks, work),
                MarkAgent::WeakViaOwnerEntity => {
                    if let WrapperOwner::Entity(entity) = key.owner {
                        if hd.get_cached_wrapper(entity).is_some() {
                            mark_object(id, obj_marks, work);
                        }
                    }
                }
                MarkAgent::WeakViaOwnerEntityAndRuleId => {
                    if let (WrapperOwner::Entity(entity), WrapperSubkey::RuleId(rule_id)) =
                        (key.owner, key.subkey)
                    {
                        if hd.get_cached_wrapper(entity).is_some()
                            && (!hd.is_bound()
                                || roots
                                    .active_cssom_rule_ids
                                    .get(&entity)
                                    .is_some_and(|ids| ids.contains(&rule_id)))
                        {
                            mark_object(id, obj_marks, work);
                        }
                    }
                }
                MarkAgent::ViaOwnerTrace | MarkAgent::NoProactiveMark => {}
            }
        }
    }

    // (f) Pending microtasks.  Reactions reference their handler function
    // object, their target (the derived capability promise to settle, or the
    // internal owner a failed handler call settles), and the resolution
    // value — all of which may be otherwise unreachable while the task waits.
    let mark_microtask = |task: &Microtask, obj_marks: &mut [u64], work: &mut Vec<u32>| match task {
        Microtask::ResolveThenable {
            promise,
            receiver,
            then,
            script: _,
        } => {
            for id in [promise, receiver, then] {
                mark_object(*id, obj_marks, work);
            }
        }
        Microtask::PromiseReaction {
            handler,
            target,
            resolution,
            ..
        } => {
            if let Some(h) = handler {
                mark_object(*h, obj_marks, work);
            }
            mark_reaction_target(*target, obj_marks, work);
            mark_value(*resolution, obj_marks, work);
        }
        Microtask::Callback { func } => {
            mark_object(*func, obj_marks, work);
        }
        // No GC-traceable payload — the variant references
        // the DOM signal slots (entity bits, not
        // ObjectIds) via the dispatch path, not via the queued
        // task itself.
        #[cfg(feature = "engine")]
        Microtask::NotifyMutationObservers | Microtask::InvokeBackupReactions => {}
    };
    for task in roots.microtask_queue {
        mark_microtask(task, obj_marks, work);
    }
    if let Some(task) = roots.current_microtask {
        mark_microtask(task, obj_marks, work);
    }

    // (g) Unhandled-rejection watchlist.  These promises must survive until
    // the end-of-drain scan so their status/reason can be inspected for
    // diagnostic output.
    for &id in roots.pending_rejections {
        mark_object(id, obj_marks, work);
    }

    // (h) Pending timers.  Each entry pins its callback function and the
    // positional args captured at scheduling time.
    let mark_timer_entry = |entry: &super::super::natives_timer::TimerEntry,
                            obj_marks: &mut [u64],
                            work: &mut Vec<u32>| {
        use super::super::natives_timer::TimerOperation;
        match &entry.operation {
            TimerOperation::Callback { function, args, .. } => {
                mark_object(*function, obj_marks, work);
                for &v in args {
                    mark_value(v, obj_marks, work);
                }
            }
            #[cfg(feature = "engine")]
            TimerOperation::AbortSignal => {} // Rooted via keepalive (j).
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            TimerOperation::Xhr(..) => {}
        }
    };
    for entry in roots.timer_queue {
        mark_timer_entry(entry, obj_marks, work);
    }
    if let Some(entry) = roots.current_timer {
        mark_timer_entry(entry, obj_marks, work);
    }

    // (i) Keep the value exposed by `history.state` alive between reads.
    // The VM owns the current value and the shell owns the session-history stack.
    #[cfg(feature = "engine")]
    mark_value(roots.navigation.current_state, obj_marks, work);

    // (j) AbortSignal.timeout registrations are rooted by the keepalive
    // seam (`keepalive_survivors` in `super::keepalive`, run from
    // `collect_garbage` between `mark_roots` and `trace_work_list`), not
    // here: `VmInner::pending_timeout_signals` is read directly there, so
    // the non-Node `EventTarget` keepalives share one home
    // (`#11-eventtarget-listener-keepalive-rooting`).

    // (j.2) Queued same-window tasks — JsValue payload, target, and
    // source ObjectIds must survive between `postMessage` enqueue
    // and the `drain_tasks` dispatch at the end of eval.  An
    // intermediate GC cycle (triggered by a user-script allocation
    // burst, say) would otherwise collect a message payload whose
    // only reference lives inside a `PendingTask::PostMessage`.
    #[cfg(feature = "engine")]
    for task in roots.pending_tasks.iter().chain(roots.deferred_tasks) {
        match task {
            #[cfg(feature = "compat-webapi")]
            super::super::host::pending_tasks::PendingTask::Xhr(_) => {}
            super::super::host::pending_tasks::PendingTask::PostMessage {
                target_window_id,
                data,
                source_window_id,
                ..
            } => {
                mark_object(*target_window_id, obj_marks, work);
                mark_value(*data, obj_marks, work);
                if let Some(src) = source_window_id {
                    mark_object(*src, obj_marks, work);
                }
            }
            super::super::host::pending_tasks::PendingTask::FileRead { reader_id, .. } => {
                // The FileReader wrapper itself is rooted via
                // `HostData::gc_root_object_ids` for its lifetime
                // (Phase 4 of `#11-file-api` will hook up rooting),
                // but mark it defensively from the queued task too
                // so the per-instance side-data (target Blob, result
                // ArrayBuffer, error wrapper) reachable via the
                // FileReader's trace fan-out is preserved between
                // enqueue and drain.
                mark_object(*reader_id, obj_marks, work);
            }
            // IndexedDB (D-20): a queued delivery / commit / abort task
            // must keep its request / transaction wrapper alive between
            // enqueue and drain so the side-store fan-out (staged result,
            // handlers, listeners) survives an intermediate GC cycle.
            super::super::host::pending_tasks::PendingTask::IdbDeliver { request_id }
            | super::super::host::pending_tasks::PendingTask::IdbBlocked { request_id }
            | super::super::host::pending_tasks::PendingTask::IdbDeleteStep { request_id } => {
                mark_object(*request_id, obj_marks, work);
            }
            super::super::host::pending_tasks::PendingTask::IdbRecheckQueues => {}
            super::super::host::pending_tasks::PendingTask::IdbVersionChange {
                request_id,
                db_id,
            } => {
                mark_object(*request_id, obj_marks, work);
                mark_object(*db_id, obj_marks, work);
            }
            super::super::host::pending_tasks::PendingTask::IdbUpgrade { txn_id, .. }
            | super::super::host::pending_tasks::PendingTask::IdbStartTransaction { txn_id }
            | super::super::host::pending_tasks::PendingTask::IdbCommitDone { txn_id }
            | super::super::host::pending_tasks::PendingTask::IdbAbortDone { txn_id } => {
                mark_object(*txn_id, obj_marks, work);
            }
            // Cache API (D-19 PR-1): a queued deliver task holds the
            // Promise to settle plus an owned outcome value (the marshalled
            // Response / Request / Array / boolean built synchronously at
            // the native call site).  Both must survive between enqueue and
            // the `drain_tasks` settle — without marking the outcome, a GC
            // cycle triggered before the drain could collect a freshly-built
            // Response (and its companion Headers, reached via the Response's
            // own trace fan-out once the Response ObjectId is marked).
            super::super::host::pending_tasks::PendingTask::CacheDeliver {
                promise_id,
                outcome,
            } => {
                mark_object(*promise_id, obj_marks, work);
                match outcome {
                    super::super::host::cache::CacheDelivery::Resolve(v)
                    | super::super::host::cache::CacheDelivery::Reject(v, _) => {
                        mark_value(*v, obj_marks, work);
                    }
                }
            }
            // The target document entity carries no JS references.
            #[cfg(feature = "engine")]
            super::super::host::pending_tasks::PendingTask::SelectionChange(_)
            | super::super::host::pending_tasks::PendingTask::ParserResult(..)
            | super::super::host::pending_tasks::PendingTask::ScriptError(_)
            | super::super::host::pending_tasks::PendingTask::ContentLoaded(_)
            | super::super::host::pending_tasks::PendingTask::FrameLoad(_)
            | super::super::host::pending_tasks::PendingTask::LoadDocument(_) => {}
            // The enqueued hashchange (§7.4.6.2) carries only interned
            // `StringId`s (permanent StringPool entries), never a GC object —
            // nothing to trace between enqueue and drain.
            super::super::host::pending_tasks::PendingTask::HashChange { .. } => {}
            super::super::host::pending_tasks::PendingTask::RejectionHandled { promise } => {
                mark_object(*promise, obj_marks, work);
            }
            super::super::host::pending_tasks::PendingTask::NotifyRejectedPromises { promises } => {
                for &id in promises {
                    mark_object(id, obj_marks, work);
                }
            }
        }
    }

    // (j.2b) Non-`Finished` IndexedDB transactions are live roots — see the
    // `idb_transaction_states` field doc.  Covers the zero-request txn that
    // has no pending task between its creating task and the tail auto-commit
    // sweep; marking the wrapper fans out (gc/trace.rs IDB arms) to its db
    // back-ref + `on*` / listener handlers, so its `complete` event survives.
    #[cfg(feature = "engine")]
    for id in &roots.idb_unfinished.transactions {
        let finished = super::super::host::indexeddb::IdbTxnState::Finished;
        let row = roots.idb_transaction_states.get(id);
        if row.is_some_and(|st| st.state != finished) {
            mark_object(*id, obj_marks, work);
        }
    }

    // (j.2c) IndexedDB open requests in a connection queue — see the `idb_request_states`
    // field doc.
    #[cfg(feature = "engine")]
    for id in &roots.idb_unfinished.open_requests {
        let row = roots.idb_request_states.get(id);
        if row.is_some_and(|st| st.conn_queue.is_some()) {
            mark_object(*id, obj_marks, work);
        }
    }

    // (j.3) Pending async-fetch Promises.  Each entry's Promise
    // ObjectId must survive between `fetch_async` enqueue and the
    // `tick_network` settlement step — without this root, a fetch
    // whose Promise the user never stored (e.g. `fetch(url).then(...)`
    // where `.then` returns a derived Promise reachable only via
    // its own reaction queue) could be collected mid-flight.  The
    // Fetch back-references do not root signals. See (k).
    #[cfg(feature = "engine")]
    for destination in roots.pending_fetches.values() {
        use super::super::host::fetch::FetchDestination;
        match destination {
            FetchDestination::Script(_) => {}
            FetchDestination::Promise(id) => mark_object(*id, obj_marks, work),
            #[cfg(feature = "compat-webapi")]
            FetchDestination::Xhr(_) => {}
        }
    }

    // (j.4) In-flight dispatched events.  Any allocation triggered
    // mid-dispatch (`composedPath` Array, target wrappers,
    // listener-fired user code) could otherwise collect the event
    // before its own slots are read by `dispatch_script_event`'s
    // setup phase.
    #[cfg(feature = "engine")]
    for &event_id in roots.dispatched_events {
        mark_object(event_id, obj_marks, work);
    }

    // (k) DOM §3.2: both sets are weak. Only a live source can retain
    // a §3.2.1 candidate (gc/keepalive.rs and gc/trace/host.rs).

    // (l) Module records, and what they lead to.
    let mut modules = ModuleMarker::new(roots.modules, module_marks);
    modules.mark_roots(obj_marks, work);
    modules.trace();
}
