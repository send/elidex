//! `Vm` document-lifecycle API — `unbind` / `teardown_document`.
//!
//! Carved out of `vm_api.rs` as a standalone prereq split: the
//! `unbind` / `teardown_document` pair is the document-lifecycle
//! cohesion seam (per-turn host-pointer clear + browsing-context
//! resource teardown) distinct from the `bind` / `eval` / API
//! surface that stays in `vm_api.rs`.  Pure move — no logic change.
//! Folds into the `#11-host-data-full-decomposition` sibling debt.

use super::Vm;

impl Vm {
    /// Clear host pointers after JS execution.  No-op if unbound.
    #[allow(clippy::too_many_lines)] // bookkeeping over many side tables — splitting would just add forwarding noise
    pub fn unbind(&mut self) {
        // Vm::call can edit the live range without a task checkpoint.
        // Compare while the bracket still owns the registration.
        #[cfg(feature = "engine")]
        if self.inner.is_bound() {
            super::host::dom_selection_proto::check_selection_boundaries(&mut self.inner);
        }
        // No bind reaches another World (`WorldBinding`, claimed at
        // `HostData::bind`), so a reason below that names another DOM no longer
        // holds. Each clear stays until its owner moves it
        // (`#11-unbind-clears-held-object-state`):
        // - child C2: the secondary wrapper rows that carry only identity
        //   (live collections, TreeWalker state and the 2D context
        //   registrations are not cleared here: `release_document_state` ends
        //   them);
        // - child C3: the events-modern-input tables and the
        //   IntersectionObserver root; it also pins the transient queues
        //   (MutationObserver records and custom element reactions) empty;
        // - child C4: the mutation dispatcher, and the Range, NodeIterator and
        //   Selection rows.
        //
        // The wrapper registrations are let go first, and then the collection
        // below: a getter collection is marked while it is registered, so a
        // collection that saw its registration would keep its row and reset
        // the counter.
        #[cfg(feature = "engine")]
        {
            // Retain primary wrapper registrations, including a closed Worker's
            // weak registration, across batches of the same document. The Entity-keyed and
            // ObjectId-keyed secondaries (classList / dataset /
            // inline+CSSOM style / the `[SameObject]` collections /
            // `<input>.files` FileList / DataTransferItem / …) all face
            // the cross-DOM Entity-index aliasing risk (lesson #195):
            // two `EcsDom::new()` worlds share entity-index space, so a
            // retained `el2.classList` after a rebind could surface the
            // previous DOM's cached wrapper.  Clearing them keeps
            // post-rebind lookups allocate-fresh.
            //
            // Attr identity spans turns. A held wrapper must still be
            // found when its element removes or replaces the attribute.
            // GC continues to use WeakViaOwnerEntity for this registration.
            //
            // Document teardown releases primary registrations. A bind to
            // another World is refused (`WorldBinding`), so the next bracket
            // resolves a retained registration in the World it was made in.
            //
            // The Scope-owned `ServiceWorkerRegistration` / `ServiceWorker`
            // wrappers are ALSO retained (`#11-per-batch-unbind-document-
            // lifetime-state`; Codex #459 R2): they are document-lifetime
            // (their `sw_registrations` backing state + brand maps survive
            // per-turn), so a page's retained registration must stay
            // `reg === getRegistration()` across a per-turn unbind (SW §3.2.1
            // service worker registration object map, `host/service_worker/mod.rs`). Unlike
            // the Entity-keyed getter wrappers dropped below, these are
            // `WrapperKey::scope` (String-keyed) → NO cross-DOM aliasing risk,
            // so retaining them is safe without world_id / agent-scoped EcsDom.
            // Released at `teardown_document` (the whole registration unit —
            // data + brand + wrapper — clears together at document destruction).
            //
            // This one retain also covers caches the prior per-field
            // clears OMITTED — `validity_state` / `options_collection` /
            // `form_controls_collection` (Entity-keyed) and the FileList
            // (ObjectId-keyed) were never cleared on unbind despite
            // carrying the identical cross-DOM aliasing risk.  Folding
            // them in is a net cross-DOM-safety improvement, not a
            // behaviour regression.
            if let Some(hd) = self.inner.host_data.as_deref_mut() {
                use super::wrapper_intern::WrapperKind;
                // Keep a held Attr's own state until GC, even if the
                // element has gone. Drop only its owner registration.
                let mut registrations = std::mem::take(&mut hd.wrapper_store);
                let dom = hd.is_bound().then(|| hd.dom_shared());
                registrations.retain(|key, id| {
                    key.kind.is_primary()
                    || (key.kind == WrapperKind::Attr && self.inner.attr_states.get(id).is_some_and(|state| {
                        state.owner().is_some_and(|owner| dom.is_none_or(|dom| dom.world().contains(owner)))
                    }))
                    || matches!(key.kind, WrapperKind::StyleSheet | WrapperKind::RootRuleList)
                    // IDs allocated after binding start at this VM's watermark.
                    // This assumes sessions have no IDs preallocated by a different VM.
                    // Keep weak entries for deletion and same-DOM reuse.
                    || matches!(key.subkey, super::wrapper_intern::WrapperSubkey::RuleId(_))
                    || matches!(
                        key.kind,
                        WrapperKind::ServiceWorkerRegistration | WrapperKind::ServiceWorker
                    )
                    // A held 2D context is a valid receiver through this
                    // registration (`require_2d_context`).
                    || matches!(
                        key.kind,
                        WrapperKind::Canvas2dContext | WrapperKind::OffscreenCanvas2dContext
                    )
                });
                hd.wrapper_store = registrations;
            }
        }
        // The host bracket also unbinds while unwinding a Rust panic.
        // A later bracket must be able to start a fresh outer turn.
        #[cfg(feature = "engine")]
        if std::thread::panicking() {
            self.inner.task_turn = super::host::pending_tasks::TaskTurn::Idle;
        } else if self.inner.is_bound() {
            // The end of a bracket is the one point of a turn where nothing
            // runs. A turn that allocates only inside natives has collected
            // nothing, as GC is off in them. Bound, because unbound the GC
            // keeps what it cannot ask the host about.
            debug_assert!(self.inner.execution_context_stack_is_empty());
            self.inner.collect_if_over_threshold(0);
        }
        if let Some(hd) = self.inner.host_data.as_deref_mut() {
            // D-8 PR-A2 — clear the `MutationBridge` from `EcsDom`
            // BEFORE HostData::unbind (which null-zeros `dom_ptr`).
            // Order: bridge drop releases its Arc<Mutex<>> halves
            // (ranges + node_iterators) so HostData becomes sole
            // owner; subsequent `live_range_registry.clear()` +
            // `node_iterator_states_shared.lock().clear()` then
            // run on uniquely-owned state.
            //
            // Plan-v4 §A-NI-1 Round 1 IMP-1: post-clear invariant
            // is `Arc::strong_count(&node_iterator_states_shared)
            // == 1` (HostData's clone is the sole owner).
            // Skip cleanup if HostData was never bound (e.g. test
            // path that constructed but never bound the VM). Without
            // `engine` the block is compiled out: the state it clears
            // exists only under `engine`.
            #[cfg(feature = "engine")]
            if hd.is_bound() {
                self.inner.next_cssom_id = hd.session().cssom_next_rule_id;
                // `clear_mutation_hook` returns the displaced hook
                // (currently `()`); we don't read the result — Drop
                // on the boxed bridge handles cleanup.
                hd.dom().clear_mutation_dispatcher();
                if let Some(document) = hd.document_entity_opt() {
                    hd.insertions.take(hd.dom_shared(), document, 0);
                }
                hd.retire_removed_handlers();
                // Custom element reactions that have not run are dropped: the
                // elements listed in the queues, and the reactions on each of
                // them. An element with a reaction is always listed, so none
                // keeps one into the next bind.
                elidex_custom_elements::discard_reactions(hd.dom_shared(), &hd.ce_element_queues);
                // Scrub transient MutationObserver registrations (DOM §4.2.3
                // step-15 entries) from the still-bound world. They are
                // delivery-cycle-ephemeral (the notify microtask, §4.3 step 6.3,
                // normally clears them), so dropping the cycle at unbind must
                // clear them too — otherwise a same-DOM rebind could deliver a
                // future detached-subtree mutation through a stale transient. The
                // `dom_ptr` is zeroed by `hd.unbind()` below, so this must run
                // here while bound. Permanent registrations are left as-is (they
                // despawn with the outgoing world, or persist for a same-DOM
                // rebind). (Codex PR413 R3.)
                elidex_api_observers::mutation::clear_all_transient_observers(hd.dom());
                hd.live_range_registry.clear();
                hd.node_iterator_states_shared
                    .lock()
                    .expect("NodeIterator state mutex poisoned")
                    .clear();
                hd.range_instances.clear();
                hd.node_iterator_instances.clear();
                // The wrapper and live registry end with the bracket.
                // Queued selectionchange tasks belong to the document.
                hd.selection_state = None;
                hd.selection_instance = None;
                debug_assert_eq!(
                    std::sync::Arc::strong_count(&hd.node_iterator_states_shared),
                    1,
                    "Vm::unbind: lingering Bridge-side Arc reference after clear_mutation_hook"
                );
            }
            hd.unbind();
        }
        // Reset the `globalThis` `HostObject`'s `entity_bits` to the
        // sentinel `0` so that post-unbind **`entity_from_this`
        // consumers** — `addEventListener` / `removeEventListener` /
        // `dispatchEvent` on `window`, and any future method that
        // resolves its Window entity from `this` — fall into the
        // `None` silent no-op path instead of dereferencing
        // `host_data.dom()` on a stale pointer (which would panic).
        //
        // Window-specific methods that do **not** consult
        // `entity_bits` (viewport getters `innerWidth` / `scrollX` /
        // …; scroll mutators `scrollTo` / `scrollBy`) still run after
        // unbind because they only read/write
        // `VmInner::viewport` — a purely VM-side struct with no
        // bound-state dependency.  That is intentional: scripts that
        // cache viewport values across a rebind should observe
        // continuous state, and none of these methods can
        // dereference a null pointer.
        //
        // `HostData::window_entity` itself is retained so the next
        // `bind` restores identity.
        #[cfg(feature = "engine")]
        {
            let global_id = self.inner.global_object;
            if let super::value::ObjectKind::HostObject {
                ref mut entity_bits,
            } = self.inner.get_object_mut(global_id).kind
            {
                *entity_bits = 0;
            }
            // D-9 events-modern-input (slot
            // `#11-events-modern-input`).  Three state tables hold
            // cross-DOM references and must be cleared on unbind:
            // - `data_transfer_states`: `drag_image_entity` is raw
            //   `entity_bits` from the previous EcsDom (`EcsDom::new()`
            //   worlds share Entity index space).
            // - `touch_states`: `target` ObjectId can be a HostObject
            //   wrapping an Entity from the previous EcsDom.
            // - `touch_list_states`: items list references Touch
            //   wrappers whose `target` faces the same cross-DOM risk.
            // (The DataTransferItem identity cache is cleared by the
            // unified `wrapper_store.retain` above.)
            self.inner.data_transfer_states.clear();
            self.inner.touch_states.clear();
            self.inner.touch_list_states.clear();
            // Service Worker realm (D-19 PR-2): drop the SW event / client
            // side-stores + the client snapshot + any unflushed outbound IPC.
            // The events are per-dispatch-transient, but a rebind must not let
            // a retained `Client` wrapper observe the prior bind's snapshot.
            self.inner.fetch_event_states.clear();
            self.inner.extendable_event_states.clear();
            self.inner.client_states.clear();
            self.inner.sw_clients.clear();
            self.inner.sw_outgoing.clear();
            // The `navigator.serviceWorker` CLIENT state is document-lifetime
            // (SW §3.4 ServiceWorkerContainer) and is cleared in
            // `teardown_document`, NOT here — so a `register()` staged inside a
            // script batch SURVIVES the per-batch unbind and reaches the
            // out-of-bracket event-loop drain (`drain_sw_client_requests`), and
            // a page's retained `ServiceWorkerRegistration` / `ServiceWorker`
            // wrapper stays a valid receiver across batches
            // (`#11-per-batch-unbind-document-lifetime-state`).  Survival is
            // safe: the keys are per-VM `ObjectId` / `String`, and a `Vm` is
            // refused at a bind to another World (`WorldBinding`).
            //
            // The wrapper-brand maps `sw_registration_states` /
            // `service_worker_states` (`ObjectId → scope`) SURVIVE too, in
            // lockstep with the `ServiceWorkerRegistration` / `ServiceWorker`
            // WRAPPERS the `wrapper_store.retain` above keeps (the whole
            // registration unit — data + brand + wrapper — is document-lifetime,
            // released together at `teardown_document`).  So a JS-retained
            // registration stays a valid receiver (`require_registration_scope`)
            // AND `reg === getRegistration()` across batches; clearing the brand
            // per-turn would instead break a retained wrapper (illegal receiver).
            // The GC sweep still prunes a brand entry if its wrapper `ObjectId`
            // is ever collected (`gc/prune.rs`), a harmless backstop now that
            // the wrapper is retained.
            //
            // The SW WORKER-side per-dispatch event state above
            // (`fetch_event_states` / `client_states` / `sw_clients` /
            // `sw_outgoing`) DOES stay a per-turn scrub — transient, must not
            // let a retained `Client` wrapper read a prior dispatch's snapshot.
            // NB: the container singleton + the three interface prototypes are
            // NOT cleared — like `navigator` / `clients_prototype` they are
            // realm-structural and persist across a rebind (so a post-rebind
            // deliver still finds the container); only the per-bind state above
            // resets.
            // D-8 PR-A2 — Range / NodeIterator state
            // clearing on unbind.  These live on `HostData` (not
            // `VmInner`) because the bridge pair-install happens
            // there; the `clear` happens via `HostData::unbind` in
            // the block below alongside `dom.clear_mutation_dispatcher()`
            // and the bridge teardown.  See plan-v4 §A-NI-1 Vm::unbind
            // install-order recap.
            // `mutation_observers.clear_pending_records()` drains every
            // observer's pending record queue so a post-rebind `notify`
            // cannot deliver records that reference `Entity` values from
            // the outgoing `EcsDom` world.  The observation target lists
            // need no scrub: they live as `MutationObservedBy` components
            // on entities, which are despawned with the outgoing world —
            // so the old Entity-index-collision hazard cannot occur.
            // Observer IDs themselves stay live in the registry so brand
            // checks on retained JS instances continue to succeed.
            //
            // `mutation_observer_bindings` (and its
            // `resize_observer_bindings` / `intersection_observer_bindings`
            // siblings) are intentionally NOT cleared here — they are
            // keyed by per-registry monotonic `observer_id` (not by
            // `Entity` or recycled `ObjectId`), so cross-DOM aliasing
            // does not apply, and a retained `mo` / `ro` / `io` that
            // re-observes after a rebind needs its callback intact to
            // fire.  Retained-but-idle bindings are no longer a
            // for-life leak: the GC keepalive seam keeps a binding
            // only per its liveness predicate (canonical statement =
            // `gc/keepalive.rs` `keepalive_survivors`), and the sweep
            // (`gc/prune.rs`) prunes collected binding rows and
            // `retire_collected`s their registry entries — including
            // after a rebind, once the World is readable again (while
            // unbound, bindings are kept fail-safe).
            //
            // Internal-config `Entity` references inside each registry
            // ARE cross-DOM-aliasing risks though: `IntersectionObserverInit
            // .root: Option<Entity>` lives on the retained
            // `RegisteredObserver`, so a script that constructs
            // `new IntersectionObserver(cb, { root: X })`, survives an
            // `unbind` (e.g. via global retention), and observes again
            // after rebind would otherwise have `root` point at a recycled
            // entity in the new world.  Scrub here to `None` (implicit
            // viewport) — same defensive pattern as
            // `clear_pending_records`.  Resize / Mutation registries
            // store target references as per-entity components, which
            // drop automatically on entity despawn (no scrub needed).
            // The world_id discriminator
            // (`#11-wrapper-cache-cross-dom-discriminator`) will
            // eventually subsume this.
            // ⚠ SUPERSEDED 2026-06-30: world_id retracted → agent-scoped
            // EcsDom World (PR #434 docs/plans/2026-06-agent-scoped-ecsdom-world.md
            // §6); interim form unchanged until B1.
            if let Some(hd) = self.inner.host_data.as_deref_mut() {
                hd.mutation_observers.clear_pending_records();
                hd.intersection_observers.clear_root_entities();
                // The authoritative CE REGISTRY (`ce_registry` /
                // `ce_constructors` / `ce_constructor_to_id` /
                // `ce_when_defined_promises` / the id counter) is
                // document-lifetime state and is cleared in
                // `teardown_document`, NOT here — so a
                // `customElements.define()` SURVIVES the per-batch
                // (BATCH-BIND) unbind and is visible to a later batch's
                // upgrade / `whenDefined` (HTML §4.13.4/§4.13.5).
                // Survival is safe: a `Vm` is refused at a bind to another
                // World (`WorldBinding`), so the per-VM ctor `ObjectId`s ride
                // the object heap validly across a turn.
                // (`#11-per-batch-unbind-document-lifetime-state`; the
                // grain migration to per-realm components rides
                // agent-scoped EcsDom,
                // docs/plans/2026-06-agent-scoped-ecsdom-world.md §5.)
            }
            // A later bind resumes the same World. Preserve the notification's
            // position relative to Promise reactions already in the queue.
            self.inner.microtask_queue.retain(|task| {
                !matches!(
                    task,
                    super::natives_promise::Microtask::InvokeBackupReactions
                )
            });
            // Cached `crypto` / `crypto.subtle` singletons.  Wrappers
            // are stateless (every method reuses the global OS CSPRNG /
            // hashes the input directly) and carry no per-DOM or
            // per-origin payload, so the clear here is a hygiene
            // measure — drops the GC roots so the wrappers can be
            // collected and re-allocated lazily after the next bind.
            self.inner.clear_crypto_instance_cache();
            // `screen` / `visualViewport` singletons + the VisualViewport
            // event-producer diff prior (S5-2) are deliberately NOT cleared here.
            // `unbind` closes every BATCH (script-exec / UA-event / frame-drain),
            // not only a navigation (the BATCH-BIND model, `HostDriver` doc), so
            // clearing them would break their `[SameObject]` identity across
            // batches AND drop a `visualViewport` resize listener registered in an
            // earlier batch — the next frame-drain producer would fire at a
            // freshly-allocated, listener-less singleton (Codex R4-B).
            // These singletons, their listeners and expandos live as long as
            // the realm. A navigation builds a new `Vm`; binding another World
            // is refused (`WorldBinding`), so no identity has to be reset here.
            // ── Wrapper-lifetime taxonomy (Codex #459 R1–R4; the SoT so each
            // field's class is not re-litigated per review round) ──
            //  1. REALM-STRUCTURAL singleton — the wrapper belongs to the
            //     realm even when its backing data is document-scoped.
            //     For `customElements`, the GC marks the cached wrapper
            //     directly, even after deletion of the global property.
            //     Preserve the cache whenever the VM compares wrapper IDs
            //     (see `convert_custom_element_registry_member` below).
            //     Where there is NO such compare
            //     (`crypto`), a per-turn slot-clear is redundant-but-benign (the
            //     property keeps the wrapper rooted; no divergence observable) —
            //     `sw_container` / `navigator` / prototypes are simply never
            //     cleared.
            //  2. DOCUMENT-LIFETIME — kept across turns until
            //     `release_document_state`. This includes dynamic wrappers
            //     (per-scope ServiceWorkerRegistration / ServiceWorker, live
            //     collections, TreeWalkers, 2D contexts) and the two Storage
            //     holders rooted for the Document (HTML §§12.2.2–12.2.3).
            //     It also includes the tables that are keyed by the wrapper's own
            //     `ObjectId` and refer to no `Entity`: `CryptoKey` (2), WebAssembly
            //     (7), IndexedDB (6) and `cache_handle_states`. The end of a
            //     bracket is no event for them. The sweep drops a row with its
            //     wrapper, and `release_object_stores` the rest:
            //     - A key or a wasm object lives as long as it is reachable, at
            //       most as long as the agent (Web Cryptography API §13.3, WASM
            //       JS API 2 §4.1). VM-defined: the document ends them early,
            //       which is sound because a `Vm` has one document.
            //     - An IndexedDB connection is closed when its execution context
            //       is destroyed (Indexed Database API 3.0 §2.1.1).
            //     The two tables of `VmInner::modules` with the loads of module
            //     graphs and the requests to the module loader are here too. A
            //     bracket can end while an answer is on its way.
            //     `drop_pending_module_loads` empties them.
            //     A new document has a new `Vm`, which is what keeps key material
            //     from it. A change that adds a way to replace the document adds
            //     the test that pins this for that way, in the same PR.
            //  3. PER-TURN / Entity-keyed transient — cleared every unbind
            //     (Node getter wrappers, validity/touch caches, the CE element
            //     queues).
            //  4. SNAPSHOT — values that refer to no entity, backend or document
            //     (`IDBRecord`, `IDBKeyRange`): never cleared; the row ends with its wrapper
            //     (`gc/prune.rs`).
            //
            // D-17 `#11-custom-elements-vm` — keep the class 1 (realm-structural)
            // `custom_element_registry_instance` GC root across unbind and
            // document teardown (Codex #459 R3-1 + R4). Script can delete
            // `globalThis.customElements` and still hold the original wrapper.
            // Clearing the cache would let `alloc_or_cached_custom_element_registry`
            // mint a second wrapper on its next call. The ID comparison in
            // `convert_custom_element_registry_member` would then classify the
            // original wrapper as `Foreign`.
        }
    }
    #[cfg(feature = "engine")]
    fn retire_document_requests(&mut self) {
        // No reactions run for a retired document. Release its wrapper rows too.
        self.inner.take_and_cancel_pending_fetches();
        #[cfg(feature = "compat-webapi")]
        self.inner.xhr.clear_document();
    }

    /// Release everything whose lifetime is the document: cancel every
    /// pending fetch (WHATWG HTML §7.5.11 *abort* a document, step 2),
    /// force-close every live WebSocket / EventSource connection, terminate
    /// every dedicated worker, and clear the side stores that outlive the per-turn
    /// [`unbind`](Self::unbind).  This is the WHATWG HTML §10.2.4 "terminate a
    /// worker" / WebSockets connection-teardown-on-Document-destruction moment
    /// (document unloading / pipeline replacement), NOT a per-turn event:
    /// `unbind` deliberately KEEPS these across the bracket storm.
    ///
    /// The host calls it inside an ordinary bracket
    /// (`HostDriver::teardown_document`), because closing the connections needs
    /// the bound state; on an unbound VM it skips the closes and does the rest.
    /// It does not unbind.  Idempotent: once the side tables and the worker
    /// registry are empty, a second call sends no cancel and no `Close` and
    /// terminates no worker.
    #[cfg(feature = "engine")]
    pub(crate) fn release_document_state(&mut self) {
        self.inner.discard_document_notifications();
        self.retire_document_requests();
        self.drop_pending_module_loads();

        // D-12 `#11-net-ws-sse` (CRIT-A): snapshot the active
        // realtime conn_ids BEFORE clearing HostData side-tables
        // so we can emit a `WebSocketClose` / `EventSourceClose`
        // per conn through the outgoing handle.  Without the explicit
        // teardown, the broker's per-conn I/O thread would only
        // observe its `command_tx`'s `request_rx` drop when the
        // renderer Drops the `NetworkHandle` itself — which can be
        // much later than document teardown if the embedder keeps
        // the handle around for a subsequent `bind`.  Sending the
        // Close eagerly bounds the I/O thread's lifetime to the
        // document.
        //
        // Held in a temporary so the broker `send` calls don't
        // interleave with the `HostData::*` clears (clean borrow
        // split: snapshot first, send after).
        let realtime_teardown = self
            .inner
            .host_data
            .as_deref_mut()
            .filter(|hd| hd.is_bound())
            .map(super::host_data::HostData::drain_realtime_for_unbind);
        if let Some((ws_conns, sse_conns)) = realtime_teardown {
            if let Some(handle) = self.inner.realtime_handle() {
                for conn_id in ws_conns {
                    let _ = handle.send(elidex_net::broker::RendererToNetwork::WebSocketClose(
                        conn_id,
                    ));
                }
                for conn_id in sse_conns {
                    let _ = handle.send(elidex_net::broker::RendererToNetwork::EventSourceClose(
                        conn_id,
                    ));
                }
            }
        }

        // Terminate every dedicated worker spawned by this document (WHATWG
        // HTML §10.2.4 "terminate a worker" runs from document teardown) and
        // uncache their `Worker` wrappers while still bound.
        self.inner.teardown_workers();
        self.inner.release_object_stores();
        #[cfg(feature = "compat-webapi")]
        self.inner.release_document_storage();

        // The rows behind held collections and `TreeWalker`s: `unbind` keeps
        // them, so they end here, also on the unbound path of the engine's
        // `Drop`.
        self.inner.live_collection_states.clear();
        self.inner.attr_states.clear();
        if let Some(hd) = self.inner.host_data.as_deref_mut() {
            hd.wrapper_store.retain(|key, _| {
                !key.kind.is_primary() && key.kind != super::wrapper_intern::WrapperKind::Attr
            });
            hd.tree_walker_states.clear();
            hd.tree_walker_instances.clear();
        }

        // Custom-Elements registry + `navigator.serviceWorker` client are
        // document-lifetime state (HTML §4.13.4 The CustomElementRegistry
        // interface / SW §3.4 ServiceWorkerContainer) — released here at
        // document destruction, NOT on the per-turn `unbind`, so they survive
        // the BATCH-BIND unbind between script batches
        // (`#11-per-batch-unbind-document-lifetime-state`).  Pure map clears
        // with no emit side-effect, so a double-fire (explicit call then the
        // engine-Drop backstop) is a trivial no-op.  NOT cleared here (they
        // stay on the per-turn scrub in `unbind`):
        // `ce_element_queues` + the SW worker-side per-dispatch state.  The SW
        // wrapper-brand maps (`sw_registration_states` / `service_worker_states`)
        // ARE released here (they are document-lifetime + GC-sweep-pruned, so a
        // retained wrapper stays a valid receiver across batches).  The
        // document-lifetime, per-scope SW WRAPPERS that `unbind` retains — the
        // Scope-keyed `ServiceWorkerRegistration` / `ServiceWorker`
        // `wrapper_store` entries — are dropped here too, in lockstep with
        // their data + brand rows (Codex #459 R3-2), so that per-registration
        // identity unit clears together.  (The CE registry SINGLETON wrapper is
        // NOT dropped here — it is realm-structural; see its note below the
        // `ce_*` clears — Codex #459 R4.)
        if let Some(hd) = self.inner.host_data.as_deref_mut() {
            hd.ce_registry
                .lock()
                .expect("CE registry mutex poisoned")
                .clear();
            hd.ce_constructors.clear();
            hd.ce_constructor_to_id.clear();
            hd.ce_when_defined_promises.clear();
            hd.ce_next_constructor_id = 0;
        }
        // Teardown clears the document's `ce_registry` data above. Keep
        // `custom_element_registry_instance` rooted so retained references
        // still identify the same wrapper and see an empty registry, even
        // if script deleted `globalThis.customElements` (Codex #459 R4).
        self.inner.pending_registration_promises.clear();
        self.inner.pending_unregister_promises.clear();
        self.inner.sw_ready_promise = None;
        // Drop the surviving SW registration/worker WRAPPERS in lockstep with
        // their data + brand rows (Codex #459 R3-2). The per-turn `unbind`
        // RETAINS `WrapperKind::ServiceWorkerRegistration`/`ServiceWorker`
        // (document-lifetime, so a page's `reg === getRegistration()` holds
        // across batches); at document destruction the whole unit clears
        // together. Leaving the Scope-keyed `wrapper_store` entries behind
        // would let a later same-`Vm` re-`register()` of the same scope hit
        // `intern_wrapper`'s cached `ObjectId`, skip the allocation closure
        // that repopulates `sw_registration_states`/`service_worker_states`,
        // and return a registration that fails its own brand check.
        {
            use super::wrapper_intern::{WrapperKey, WrapperKind};
            let scope_sids: Vec<_> = self
                .inner
                .sw_registrations
                .values()
                .map(|entry| entry.scope_sid)
                .collect();
            for scope_sid in scope_sids {
                let _ = self.inner.remove_wrapper_keyed(WrapperKey::scope(
                    scope_sid,
                    WrapperKind::ServiceWorkerRegistration,
                ));
                let _ = self
                    .inner
                    .remove_wrapper_keyed(WrapperKey::scope(scope_sid, WrapperKind::ServiceWorker));
            }
        }
        self.inner.sw_registrations.clear();
        self.inner.sw_registration_states.clear();
        self.inner.service_worker_states.clear();
        self.inner.sw_controller_scope = None;
        self.inner.sw_messages_enabled = false;
        self.inner.sw_message_buffer.clear();
        self.inner.sw_client_outgoing.clear();

        self.inner.discard_document_tasks();
        if let Some(host) = self.host_data() {
            host.window_inbox = None;
        }

        // The identities of the style sheets: `unbind` keeps them, so they end
        // here, with the document. So do the registrations of the 2D contexts,
        // which `unbind` keeps too, and of the collections whose rows were
        // cleared above: a read through a wrapper made after the release must
        // build a new object, not hand out one without a row.
        if let Some(hd) = self.inner.host_data.as_deref_mut() {
            use super::wrapper_intern::WrapperKind;
            hd.cssom_identity = std::sync::Weak::new();
            hd.wrapper_store.retain(|key, _| {
                !matches!(
                    key.kind,
                    WrapperKind::StyleSheet
                        | WrapperKind::RootRuleList
                        | WrapperKind::OptionsCollection
                        | WrapperKind::FormControlsCollection
                        | WrapperKind::Labels
                        | WrapperKind::MapAreas
                        | WrapperKind::TableRows
                        | WrapperKind::TableBodies
                        | WrapperKind::TableSectionRows
                        | WrapperKind::TableRowCells
                        | WrapperKind::DatalistOptions
                        | WrapperKind::Canvas2dContext
                        | WrapperKind::OffscreenCanvas2dContext
                )
            });
        }
    }

    /// `release_document_state`, then
    /// [`unbind`](Self::unbind): for a caller that has no bracket of its own
    /// to close (the backstop in `ElidexJsEngine`'s `Drop`).
    /// While unbound, ordered script state remains in the DOM (#11-document-teardown-without-dom-access).
    #[cfg(feature = "engine")]
    pub fn teardown_document(&mut self) {
        self.release_document_state();
        self.unbind();
    }
}

#[cfg(feature = "engine")]
impl super::VmInner {
    fn discard_document_notifications(&mut self) {
        // Today each VM serves one document. An unbound World owns its own lifetime.
        drop(super::host::html_slot_proto::snapshot_pending_slot_change_signals(self));
        self.mutation_observer_microtask_queued = false;
        self.microtask_queue.retain(|task| {
            !matches!(
                task,
                super::natives_promise::Microtask::NotifyMutationObservers
            )
        });
    }

    /// Release the state behind the WebAssembly, `CryptoKey`, IndexedDB and Cache
    /// objects.  Reads nothing of the document, so it needs no binding.  A wrapper
    /// that is still held answers with `released_row_error`.
    ///
    /// The whole tables, because a `Vm` serves one document.  When several share
    /// one, this is for the end of the agent, and the end of a document drops only
    /// the IndexedDB and Cache rows of that document
    /// (`docs/plans/2026-06-agent-scoped-ecsdom-world.md` §8).
    fn release_object_stores(&mut self) {
        // A held ArrayBuffer over a linear memory must not outlive the memory:
        // detached (ECMA-262 §25.1.3.5).  VM-defined: that this detaches it.
        let buffers: Vec<_> = self.wasm_backed_buffers.keys().copied().collect();
        for buffer in buffers {
            super::host::array_buffer::array_buffer_detach(self, buffer);
        }
        // `wasm_runtime` stays: it holds nothing of a document.  A JS function
        // that wasm imports is a GC root as long as the store, and no value that
        // depends on a binding goes into a store: `ScriptHostBinding` is made for
        // each call.
        self.wasm_module_storage.clear();
        self.wasm_instance_storage.clear();
        self.wasm_memory_storage.clear();
        self.wasm_table_storage.clear();
        self.wasm_global_storage.clear();
        self.wasm_exported_func_storage.clear();

        self.crypto_key_states.clear();
        self.crypto_key_js_cache.clear();

        // The backend's transaction does not roll back when it is dropped, and
        // the backend can outlive this.  VM-defined: a transaction that is still
        // open in the backend is aborted, also after `commit()`; its writes are
        // then undone (Indexed Database API 3.0 §2.7.1).  One that the backend has
        // committed keeps them, also before its `complete` event (§5.4).  No
        // request gets an `AbortError` and no event fires: §5.2 has those only for
        // a forced close.
        if let Some(backend) = self.idb_backend.clone() {
            self.idb_roll_back_and_delete(&backend);
        }
        self.idb_request_states.clear();
        self.idb_transaction_states.clear();
        self.idb_unfinished.clear();
        self.idb_database_states.clear();
        self.idb_object_store_states.clear();
        self.idb_index_states.clear();
        self.idb_cursor_states.clear();

        self.cache_handle_states.clear();
    }

    pub(super) fn discard_document_tasks(&mut self) {
        // HTML "destroy a document" step 6: remove its tasks without running
        // them.  The promises that wait for a report go with them.
        self.discard_tasks();
        self.pending_rejections.clear();
        self.outstanding_rejections.clear();
        self.task_turn.cancel();
        if let Some(host) = self.host_data.as_deref_mut() {
            host.selectionchange_pending = None;
            // The closing bracket must not requeue a discarded boundary edit.
            host.selection_state = None;
        }
    }
}

#[cfg(feature = "engine")]
impl Drop for super::VmInner {
    fn drop(&mut self) {
        // An embedder can retain the client after dropping the VM.
        if let (Some(host), Some(client)) = (self.host_data.as_deref(), self.realtime_handle()) {
            use elidex_net::broker::RendererToNetwork;
            for &id in host.ws_conn_to_object.keys() {
                let _ = client.send(RendererToNetwork::WebSocketClose(id));
            }
            for &id in host.sse_conn_to_object.keys() {
                let _ = client.send(RendererToNetwork::EventSourceClose(id));
            }
        }
    }
}
