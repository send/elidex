//! Async-fetch settlement: broker reply → Promise resolution.
//!
//! Hosts the [`VmInner`] methods that drive the M4-12
//! PR5-async-fetch lifecycle:
//!
//! - [`VmInner::tick_network`] — public-facing per-tick drain entry.
//!   Pulls fetch replies via
//!   [`elidex_net::broker::NetworkHandle::visit_fetches`]
//!   (which settles `response_rx` into the handle's internal buffer,
//!   fetch replies partitioned out), then consumes the realtime WS/SSE
//!   prefix fixed before the first callback. Nested ticks share the cursor.
//!   Each settled reply and each realtime event is a task of its own,
//!   followed by its microtask checkpoint (HTML §8.1.7.3 step 2.8).
//!   Except while a Window is unbound, one more checkpoint runs at
//!   the end, even when no handle is installed (R4.1).
//! - [`VmInner::settle_fetch`] — private helper that settles a single
//!   pending Promise from a `FetchResponse(id, result)` event,
//!   pruning the matching back-refs / abort-observer entries.
//! - [`VmInner::take_and_cancel_pending_fetches`] — ends every pending
//!   fetch without settling its Promise: the end of the document, and the
//!   first half of the next one.
//! - [`VmInner::reject_pending_fetches_with_error`] — handle-swap
//!   teardown invoked by [`super::super::Vm::install_network_handle`]
//!   so in-flight fetches against the old handle don't strand
//!   un-settleable Promises (R3.3).
//!
//! Split out of [`super::fetch`] to keep that file under the
//! project's 1000-line convention (R4.2).  Companion to
//! [`super::fetch::create_response_from_net`] which is `pub(super)`
//! so this module can build the success-branch Response.

#![cfg(feature = "engine")]

use elidex_net::broker::FetchId;

use super::super::natives_promise::reject_with_error;
use super::super::value::{JsValue, NativeContext, ObjectId, VmError};
use super::super::VmInner;
use super::blob::resolve_promise_sync;
use super::fetch::{create_response_from_net, filter_reply, FetchDestination};

impl VmInner {
    /// Allocate the local reply channel only when a request needs it.
    pub(in crate::vm) fn submission_client(&mut self) -> &elidex_net::broker::NetworkHandle {
        if let Some(handle) = &self.network_handle {
            return handle;
        }
        self.standalone_client.get_or_insert_with(|| {
            std::rc::Rc::new(elidex_net::broker::NetworkHandle::disconnected())
        })
    }

    pub(in crate::vm) fn realtime_handle(
        &self,
    ) -> Option<&std::rc::Rc<elidex_net::broker::NetworkHandle>> {
        self.network_handle
            .as_ref()
            .or(self.standalone_client.as_ref())
    }

    /// Drain pending fetch replies from the installed
    /// [`NetworkHandle`](elidex_net::broker::NetworkHandle) and
    /// dispatch them to the JS side.  See
    /// [`super::super::Vm::tick_network`] for the public-API
    /// contract.
    ///
    /// Uses
    /// [`elidex_net::broker::NetworkHandle::visit_fetches`]
    /// to settle fetch replies (it drains `response_rx` into the
    /// handle's internal buffer and partitions the fetch replies out),
    /// then consumes the realtime prefix captured before fetch callbacks.
    /// Nested ticks advance the same cursor. GC may collect later arrivals,
    /// but the outer tick stops at its original boundary.
    ///
    /// Each reply and each event is a task (HTML §8.1.7.3 step 2.8): its
    /// microtask checkpoint runs before the next one.  A reaction can
    /// abort a later reply of the same batch; `settle_fetch` then finds
    /// no entry.  In a dedicated worker a reaction can also call
    /// `close()`: *close a worker* step 1 (HTML §10.2.1.2) discards the
    /// tasks that wait, so nothing after it is delivered.
    ///
    /// Unless a Window is unbound, runs a final checkpoint even when
    /// no handle is installed — `tick_network` is also a generic
    /// "advance the event loop one beat" hook for embedders that
    /// only use the VM's microtask queue (R4.1).
    pub(in crate::vm) fn tick_network(&mut self) {
        use elidex_net::broker::FetchUpdate;
        if self.window_is_unbound() {
            return;
        }
        if let Some(handle) = self.realtime_handle().cloned() {
            // A callback can replace the client. Its successor owns a different
            // routing table even when both clients start their IDs at zero.
            let active = |vm: &Self| {
                !vm.worker_closing.is_set()
                    && vm
                        .realtime_handle()
                        .is_some_and(|current| std::rc::Rc::ptr_eq(current, &handle))
            };
            let batch = handle.visit_fetch_updates(|fetch_id, update| {
                if !active(self) {
                    return false;
                }
                match update {
                    FetchUpdate::Upload(progress) => {
                        #[cfg(feature = "compat-webapi")]
                        if let Some(FetchDestination::Xhr(route)) =
                            self.pending_fetches.get(&fetch_id)
                        {
                            self.receive_upload(*route, fetch_id, progress);
                        }
                        #[cfg(not(feature = "compat-webapi"))]
                        let _ = progress;
                    }
                    FetchUpdate::Response(result) => {
                        self.settle_fetch(fetch_id, result);
                        self.drain_microtasks();
                    }
                }
                active(self)
            });
            while active(self) {
                let Some(event) = batch.pop_front() else {
                    break;
                };
                self.dispatch_realtime_event(event);
            }
        }
        // Only an unbound Window skips this final checkpoint. It runs
        // even without a handle or new arrivals (R4.1).
        self.drain_microtasks();
    }

    /// Dispatch a single non-fetch broker event (WS or SSE) to the
    /// matching VM-side wrapper.
    ///
    /// Looks the receiver up through the reverse map and silently
    /// drops if the wrapper has been GC-swept (the sweep tail
    /// already emitted the matching `WebSocketClose` /
    /// `EventSourceClose` so the broker should not send further
    /// events for that `conn_id`; a late arrival between sweep and
    /// broker observe is benign).
    ///
    /// Implements every WebSocket arm (Phase 1+2) and every
    /// EventSource arm (Phase 3); delegates the actual event
    /// allocation + handler fire to
    /// [`super::websocket_dispatch`] / [`super::event_source_dispatch`].
    ///
    /// Borrow discipline: the reverse-map lookup snapshots the
    /// instance `ObjectId` into a local before the per-variant
    /// dispatch helpers are called, dropping the `host_data` borrow
    /// up front.  Each helper takes `&mut self` and re-borrows
    /// `host_data` for its mutation (state transition, field
    /// populate) before the handler call.
    ///
    /// GC-safety (Codex R3): the resolved `instance` is rooted for
    /// the whole dispatch window via
    /// [`VmInner::push_temp_root`](super::super::VmInner::push_temp_root)
    /// — the canonical dispatch-window rooting discipline, mirroring
    /// the S5-3a MQL arm (`host::media_query`) and the VisualViewport
    /// producer.  The temp-root is pushed BEFORE the per-variant
    /// helper transitions the connection state and allocates the
    /// event object.  Without it, an allocation-triggered GC inside
    /// `typed_event` (which runs after the state
    /// transition, before the handler) could sweep the target — whose
    /// new-state keepalive tier may exclude the listener the in-flight
    /// task will service — and dispatch would resume into a freed
    /// slot.  The guard pops on scope exit (panic-safe: `VmTempRoot`'s
    /// `Drop` restores the stack even during unwinding); a re-entrant
    /// `tick_network` from a JS callback nests naturally because each
    /// nested dispatch pushes its own temp-root above the outer
    /// target (`vm.stack` is a GC root and the dispatch helpers route
    /// through the shared `fire_vm_*` / `typed_event`
    /// core, which restores `vm.stack` before returning, so the outer
    /// entry survives with identity intact).
    #[allow(clippy::too_many_lines)] // One arm for each kind of event.
    fn dispatch_realtime_event(&mut self, event: elidex_net::broker::NetworkToRenderer) {
        use elidex_net::broker::NetworkToRenderer;
        use elidex_net::sse::SseEvent;
        use elidex_net::ws::WsEvent;
        match event {
            NetworkToRenderer::WebSocketEvent(conn_id, ws_event) => {
                let Some(instance) = self
                    .host_data
                    .as_deref()
                    .and_then(|hd| hd.ws_conn_to_object.get(&conn_id).copied())
                else {
                    return;
                };
                // Root the target for the dispatch window (Codex R3)
                // via the canonical `push_temp_root` discipline
                // (mirrors the S5-3a MQL arm `host::media_query`): the
                // state transition + event-object alloc below run with
                // the target otherwise rooted only by the keepalive
                // predicate, whose new-state tier may drop the servicing
                // listener.  The `NativeContext` is built from the guard
                // (which derefs to `&mut VmInner`); the dispatch helpers
                // UA-fire through the shared §2.9 VmObject core, which
                // needs a `NativeContext` (precedent:
                // `dispatch_file_read_task`).  `guard` drops at the end of
                // this arm, popping the temp-root off `vm.stack`.
                let mut guard = self.push_temp_root(JsValue::Object(instance));
                let mut ctx = NativeContext::new_call(&mut guard);
                match ws_event {
                    WsEvent::Connected {
                        protocol,
                        extensions,
                    } => {
                        super::websocket_dispatch::dispatch_ws_connected(
                            &mut ctx, instance, protocol, extensions,
                        );
                    }
                    WsEvent::ClosingHandshakeStarted => {
                        if let Some(state) = ctx
                            .vm
                            .host_data
                            .as_deref_mut()
                            .and_then(|hd| hd.websocket_states.get_mut(&instance))
                        {
                            let _ = state
                                .ready_state
                                .transition_to(elidex_api_ws::WsReadyState::Closing);
                        }
                    }
                    WsEvent::Closed {
                        code,
                        reason,
                        was_clean,
                        failed,
                    } => {
                        super::websocket_dispatch::dispatch_ws_closed(
                            &mut ctx, instance, code, &reason, was_clean, failed,
                        );
                    }
                    WsEvent::TextMessage(s) => {
                        super::websocket_dispatch::dispatch_ws_text_message(&mut ctx, instance, &s);
                    }
                    WsEvent::BinaryMessage(bytes) => {
                        super::websocket_dispatch::dispatch_ws_binary_message(
                            &mut ctx, instance, bytes,
                        );
                    }
                    WsEvent::BytesSent(n) => {
                        super::websocket_dispatch::dispatch_ws_bytes_sent(&mut ctx, instance, n);
                    }
                }
                // Promise reactions from this §4 task run before the next task.
                drop(guard);
                self.drain_microtasks();
            }
            NetworkToRenderer::EventSourceEvent(conn_id, sse_event) => {
                let Some(instance) = self
                    .host_data
                    .as_deref()
                    .and_then(|hd| hd.sse_conn_to_object.get(&conn_id).copied())
                else {
                    return;
                };
                // Root the target for the dispatch window (Codex R3)
                // via `push_temp_root` — see the WS arm above.  `guard`
                // drops at the end of this arm, popping the temp-root.
                let mut guard = self.push_temp_root(JsValue::Object(instance));
                let mut ctx = NativeContext::new_call(&mut guard);
                match sse_event {
                    SseEvent::Connected { final_url } => {
                        super::event_source_dispatch::dispatch_sse_connected(
                            &mut ctx, instance, &final_url,
                        );
                    }
                    SseEvent::Event {
                        event_type,
                        data,
                        last_event_id,
                    } => {
                        super::event_source_dispatch::dispatch_sse_event(
                            &mut ctx,
                            instance,
                            &event_type,
                            &data,
                            &last_event_id,
                        );
                    }
                    SseEvent::Error(_msg) => {
                        // Per WHATWG HTML §9.2.3 the script-visible
                        // "error" is a plain Event with no detail —
                        // the broker message is discarded
                        // intentionally to avoid leaking server-
                        // internals through the unsandboxed handler.
                        super::event_source_dispatch::dispatch_sse_error(&mut ctx, instance);
                    }
                    SseEvent::FatalError(_msg) => {
                        super::event_source_dispatch::dispatch_sse_fatal_error(&mut ctx, instance);
                    }
                }
                drop(guard);
                self.drain_microtasks();
            }
            NetworkToRenderer::EventSourceRetry(id, task, permit) => {
                // HTML §9.2.3 steps 1, 4 and 5. Error completion and the
                // subsequent permission to reconnect are distinct tasks.
                let Some(client) = self.realtime_handle().cloned() else {
                    return;
                };
                let Some(target) = self
                    .host_data
                    .as_deref()
                    .and_then(|hd| hd.sse_conn_to_object.get(&id).copied())
                else {
                    return;
                };
                if matches!(task, elidex_net::broker::RetryTask::Error) {
                    let mut guard = self.push_temp_root(JsValue::Object(target));
                    super::event_source_dispatch::dispatch_sse_error(
                        &mut NativeContext::new_call(&mut guard),
                        target,
                    );
                    drop(guard);
                    self.drain_microtasks();
                }
                if !self.worker_closing.is_set()
                    && self
                        .realtime_handle()
                        .is_some_and(|current| std::rc::Rc::ptr_eq(current, &client))
                    && self.host_data.as_deref().is_some_and(|hd| {
                        hd.sse_conn_to_object.get(&id) == Some(&target)
                            && hd.event_source_states.get(&target).is_some_and(|s| {
                                s.ready_state == elidex_api_ws::SseReadyState::Connecting
                            })
                    })
                {
                    let _ = permit.send(());
                }
            }
            // A fetch reply passed directly to this dispatcher still owns a Promise.
            NetworkToRenderer::FetchResponse(id, result) => {
                self.settle_fetch(id, result);
                self.drain_microtasks();
            }
            // The `RendererUnregistered` marker is consumed at settle-time
            // (`process_response`) and synthesised into `FetchResponse(id, Err(..))`
            // stragglers, so a bare marker never reaches here — exhaustive no-op.
            NetworkToRenderer::RendererUnregistered => {}
        }
    }

    /// Take every entry out of [`Self::pending_fetches`], with what is keyed
    /// on the entries (`pending_fetch_cors`, `fetch_signal_back_refs`,
    /// `fetch_abort_observers`), and send one `CancelFetch` for each through
    /// the installed handle, so that the broker stops the work.  Returns the
    /// Promises.
    ///
    /// Nothing is settled and no script runs; a late answer finds no entry.
    /// It needs no bound VM.  The returned Promises are not rooted any more:
    /// a caller that allocates roots them first.
    pub(in crate::vm) fn take_and_cancel_pending_fetches(&mut self) -> Vec<ObjectId> {
        #[cfg(feature = "compat-webapi")]
        self.retire_xhr_transfers(false);
        self.cancel_fetch_destinations()
    }

    fn cancel_fetch_destinations(&mut self) -> Vec<ObjectId> {
        self.pending_fetch_cors.clear();
        self.fetch_signal_back_refs.clear();
        self.fetch_abort_observers.clear();
        let mut promises = Vec::with_capacity(self.pending_fetches.len());
        let client = self.realtime_handle().cloned();
        for (fetch_id, destination) in self.pending_fetches.drain() {
            // Best effort: `false` from a handle without a broker.
            if let Some(handle) = &client {
                let _ = handle.cancel_fetch(fetch_id);
            }
            match destination {
                FetchDestination::Promise(promise) => promises.push(promise),
                FetchDestination::Script(_) => {}
                #[cfg(feature = "compat-webapi")]
                FetchDestination::Xhr(_) => {}
            }
        }
        promises
    }

    /// A live handle swap queues one task per script. The document may be
    /// unbound, so even retirement is delivered through the next bound tick.
    pub(in crate::vm) fn replace_fetch_client(&mut self, next: &elidex_net::broker::NetworkHandle) {
        let old = self.realtime_handle().cloned();
        let mut scripts = Vec::new();
        if let Some(client) = &old {
            scripts.extend(
                self.pending_fetches
                    .extract_if(|_, dest| matches!(dest, FetchDestination::Script(_))),
            );
            scripts.sort_unstable_by_key(|(id, _)| *id);
            for (id, _) in &mut scripts {
                *id = client.replace_delivery(*id, next);
            }
        }
        // XHR readers can outlive their fetch destinations.
        if old.is_some_and(|client| client.retirement().retired()) {
            self.take_and_cancel_pending_fetches();
        } else {
            self.reject_pending_fetches_with_error(
                "NetworkHandle replaced while request in flight",
            );
        }
        self.pending_fetches.extend(scripts);
    }

    /// Cancel old fetches, queue errors for active XHRs (including
    /// readers), and reject fetch Promises with a `TypeError` carrying `msg`.
    /// Used by [`super::super::Vm::install_network_handle`] before
    /// a handle swap (R3.3): the old handle's broker-reply channel
    /// becomes unreachable, so otherwise-pending Promises would be
    /// permanently un-settleable from the user's perspective, and this
    /// is the last chance to cancel through the old handle (R6.3).
    pub(in crate::vm) fn reject_pending_fetches_with_error(&mut self, msg: &str) {
        #[cfg(feature = "compat-webapi")]
        self.retire_xhr_transfers(true);
        let promises = self.cancel_fetch_destinations();
        let mut roots = self.root_promise_batch(promises.iter().copied());
        for promise in promises {
            let err = VmError::type_error(format!("Failed to fetch: {msg}"));
            let _ = reject_with_error(&mut roots, promise, &err);
        }
    }

    /// Settle a single in-flight fetch's Promise.  Removes the
    /// `pending_fetches` entry; if absent (already settled by
    /// abort), the late reply is silently dropped.  Prunes the
    /// reverse signal-back-refs entry and the abort fan-out list
    /// so a subsequent `controller.abort()` does not send a
    /// redundant CancelFetch for an already-completed fetch.
    fn settle_fetch(
        &mut self,
        fetch_id: FetchId,
        result: Result<elidex_net::Response, elidex_net::broker::FetchFailure>,
    ) {
        let Some(destination) = self.pending_fetches.remove(&fetch_id) else {
            // Late reply for a fetch already settled by abort —
            // the meta entry was already drained alongside the
            // Promise, but a defensive `remove` keeps the map
            // sized when an out-of-order arrival occurs.
            self.pending_fetch_cors.remove(&fetch_id);
            return;
        };
        // Prune the reverse index — drops a stale entry, harmless
        // if the fetch had no signal (entry never existed).
        if let Some(signal_id) = self.fetch_signal_back_refs.remove(&fetch_id) {
            if let Some(observers) = self.fetch_abort_observers.get_mut(&signal_id) {
                observers.retain(|&id| id != fetch_id);
                if observers.is_empty() {
                    self.fetch_abort_observers.remove(&signal_id);
                }
            }
        }
        let cors_meta = self.pending_fetch_cors.remove(&fetch_id);
        // Scripts consume the original response and must clear the document's
        // waiting set even when the network handle was retired.
        let filtered = |result: Result<elidex_net::Response, elidex_net::broker::FetchFailure>| {
            result.and_then(|response| {
                filter_reply(response, cors_meta.as_ref())
                    .map_err(elidex_net::broker::FetchFailure::Network)
            })
        };
        match destination {
            FetchDestination::Script(entity) => {
                if let Some(document) = self
                    .host_data
                    .as_deref()
                    .and_then(super::super::host_data::HostData::document_entity_opt)
                {
                    elidex_script_element::settle(self, document, entity, result);
                }
            }
            #[cfg(feature = "compat-webapi")]
            FetchDestination::Xhr(route) => {
                if matches!(result, Err(elidex_net::broker::FetchFailure::Retired)) {
                    self.discard_xhr_route(route);
                } else {
                    self.receive_xhr(route, filtered(result).ok());
                }
            }
            FetchDestination::Promise(promise) => {
                if matches!(result, Err(elidex_net::broker::FetchFailure::Retired)) {
                    return;
                }
                let reply = filtered(result);
                let mut g = self.push_temp_root(JsValue::Object(promise));

                match reply
                    // Keep broker diagnostics out of script-visible network errors.
                    .map_err(|_| VmError::type_error("Failed to fetch"))
                    .and_then(|response| create_response_from_net(&mut g, response))
                {
                    Ok(resp_id) => {
                        resolve_promise_sync(&mut g, promise, JsValue::Object(resp_id));
                    }
                    Err(err) => {
                        let _ = reject_with_error(&mut g, promise, &err);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use elidex_net::broker::{NetworkHandle, NetworkToRenderer};
    use elidex_net::{HttpVersion, Response as NetResponse};

    use super::super::super::value::JsValue;
    use super::super::super::Vm;

    #[test]
    fn fetch_teardown_roots_all_waiters_during_error_allocation() {
        let mut vm = Vm::new();
        vm.inner.navigation.current_url = url::Url::parse("http://example.com/page").unwrap();
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![])));
        vm.eval(
            "globalThis.count=0;
             fetch('http://example.com/a').catch(()=>count++);
             fetch('http://example.com/b').catch(()=>count++);",
        )
        .unwrap();
        assert_eq!(vm.inner.pending_fetches.len(), 2);
        vm.inner.gc_enabled = true;
        vm.inner.force_gc_before_next_alloc = true;
        vm.inner.reject_pending_fetches_with_error("handle swap");
        assert!(!vm.inner.force_gc_before_next_alloc);
        vm.inner.drain_microtasks();
        assert_eq!(vm.eval("count").unwrap(), JsValue::Number(2.0));
    }

    fn ok_response(url: &str) -> NetResponse {
        let parsed = url::Url::parse(url).expect("valid URL");
        NetResponse {
            status: 200,
            headers: vec![("content-type".to_string(), "text/plain".to_string())],
            body: bytes::Bytes::from_static(b"ok"),
            url: parsed.clone(),
            version: HttpVersion::H1,
            url_list: vec![parsed],
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
            checked_cors: None,
        }
    }

    #[test]
    fn retired_root_discards_buffered_and_late_replies_without_reactions() {
        use elidex_net::broker::spawn_network_process;
        use elidex_net::{NetClient, NetClientConfig, TransportConfig};
        use std::io::{BufRead, BufReader, Write};
        use std::time::{Duration, Instant};

        let broker = spawn_network_process(NetClient::with_config(NetClientConfig {
            transport: TransportConfig {
                allow_private_ips: true,
                ..Default::default()
            },
            ..Default::default()
        }));
        for retire_first in [false, true] {
            let (root, renderer) = broker.create_root();
            let handle = Rc::new(renderer);
            let mut vm = Vm::new();
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/", listener.local_addr().unwrap());
            vm.inner.navigation.current_url = url.parse().unwrap();
            vm.install_network_handle(handle.clone());
            vm.eval(&format!(
                "globalThis.ok=0; globalThis.failed=0;
                 function sendOne() {{ globalThis.last = fetch('{url}'); last.then(()=>ok++,()=>failed++); }}
                 sendOne();"
            ))
            .unwrap();
            let limit = Duration::from_secs(5);
            let deadline = Instant::now() + limit;
            listener.set_nonblocking(true).unwrap();
            let mut peer = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        std::thread::yield_now();
                    }
                    Err(e) => panic!("waiting for fetch: {e}"),
                }
            };
            // On macOS the accepted stream inherits the listener's nonblocking mode.
            peer.set_nonblocking(false).unwrap();
            peer.set_read_timeout(Some(limit)).unwrap();
            for line in BufReader::new(&peer).lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .unwrap();
            while !handle.has_events() {
                assert!(Instant::now() < deadline);
                std::thread::yield_now();
            }
            // A GC probe collects the notice without consuming the value.
            assert!(!handle.has_pending_event_for_conn(1));
            assert!(handle.has_events());
            if retire_first {
                root.end();
            }
            vm.inner.tick_network();
            assert!(vm.inner.pending_fetches.is_empty());
            root.end();
            vm.eval("sendOne()").unwrap();
            assert_eq!(vm.inner.pending_fetches.len(), 1);
            // An in-progress flush can deliver the local reply on
            // another thread. An unrelated notice need not settle this fetch.
            let deadline = Instant::now() + limit;
            while !vm.inner.pending_fetches.is_empty() {
                assert!(
                    Instant::now() < deadline,
                    "late fetch did not settle: retire_first={retire_first}, has_events={}",
                    handle.has_events()
                );
                vm.inner.tick_network();
                std::thread::yield_now();
            }
            let Some(JsValue::Object(last)) = vm.get_global("last") else {
                panic!("expected promise")
            };
            assert!(
                matches!(&vm.inner.get_object(last).kind, crate::vm::value::ObjectKind::Promise(state) if matches!(state.status, crate::vm::coroutine_types::PromiseStatus::Pending))
            );
            // Check the aggregate callback counts after another checkpoint.
            vm.inner.tick_network();
            assert!(vm.inner.pending_fetches.is_empty());
            assert_eq!(
                vm.eval("ok").unwrap(),
                JsValue::Number(if retire_first { 0.0 } else { 1.0 })
            );
            assert_eq!(vm.eval("failed").unwrap(), JsValue::Number(0.0));
        }
        broker.shutdown();
    }

    /// Codex R5-F1 regression: a `FetchResponse` that reaches
    /// `dispatch_realtime_event` (the realtime arm) must SETTLE its
    /// pending Promise, not drop it.
    ///
    /// This exercises Fix B (settle-instead-of-drop) directly at the
    /// arm.  The in-batch step-1 window that lets a fetch reply reach
    /// this arm is not reachable through a full `tick_network` today
    /// (`visit_fetches` partitions every fetch reply out
    /// before the batch snapshot, and the step-3 GC-settle lands past
    /// the batch boundary — both proven by the realtime batch broker
    /// tests in `elidex-net`), so the cleanest feasible level is a
    /// direct call to the private `dispatch_realtime_event` with a
    /// pending fetch registered.  If the arm dropped the reply (the
    /// pre-fix `FetchResponse => {}`), `globalThis.r` would stay at
    /// its initial value; a settle runs the `.then` reaction.
    #[test]
    fn realtime_arm_settles_fetch_response_instead_of_dropping() {
        let mut vm = Vm::new();
        // Same-origin so the fetch classifies as `Basic` (an opaque
        // about:blank origin would force the cross-origin reject path).
        vm.inner.navigation.current_url =
            url::Url::parse("http://example.com/page").expect("valid base URL");
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![])));
        vm.eval(
            "globalThis.r = 'untouched'; \
             fetch('http://example.com/api').then(resp => { globalThis.r = resp.status; });",
        )
        .unwrap();

        // Exactly one pending fetch was dispatched; grab its id.
        assert_eq!(vm.inner.pending_fetches.len(), 1, "one pending fetch");
        let fetch_id = *vm
            .inner
            .pending_fetches
            .keys()
            .next()
            .expect("pending fetch id");

        // Drive the reply THROUGH the realtime arm (not the fetch
        // partition path).  Pre-fix this dropped the reply and leaked
        // the Promise.
        vm.inner
            .dispatch_realtime_event(NetworkToRenderer::FetchResponse(
                fetch_id,
                Ok(ok_response("http://example.com/api")),
            ));

        assert_eq!(
            vm.inner.pending_fetches.len(),
            0,
            "the realtime arm must settle (remove) the pending fetch, not drop it",
        );

        // The checkpoint of the reply ran the `.then` reaction: the
        // Promise fulfilled with status 200.
        match vm.get_global("r") {
            Some(JsValue::Number(n)) => assert!(
                (n - 200.0).abs() < f64::EPSILON,
                "Promise must fulfil to 200, got {n}",
            ),
            other => panic!("expected r == 200 (settled), got {other:?}"),
        }
    }
    #[test]
    fn swapping_a_retired_handle_discards_unread_routes_without_reactions() {
        use elidex_net::broker::{FetchId, NetworkRoot};
        use std::cell::Cell;

        thread_local! {
            static ROOT: Cell<Option<NetworkRoot>> = const { Cell::new(None) };
            static UNREAD: Cell<Option<FetchId>> = const { Cell::new(None) };
        }
        let broker = elidex_net::broker::spawn_network_process(elidex_net::NetClient::default());
        let (owner, client) = broker.create_root();
        ROOT.set(Some(owner));
        let old = Rc::new(client);
        let mut vm = Vm::new();
        vm.inner.navigation.current_url = url::Url::parse("http://127.0.0.1:1/").unwrap();
        vm.install_network_handle(old.clone());
        let swap = vm.inner.create_native_function("swap", |ctx, _, _| {
            ROOT.take().unwrap().end();
            ctx.vm
                .install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![])));
            assert!(ctx.vm.pending_fetches.is_empty());
            assert!(ctx.vm.pending_fetch_cors.is_empty());
            assert!(ctx.vm.fetch_signal_back_refs.is_empty());
            assert!(ctx.vm.fetch_abort_observers.is_empty());
            Ok(JsValue::Undefined)
        });
        vm.set_global("swap", JsValue::Object(swap));
        let collide = vm.inner.create_native_function("collide", |ctx, _, _| {
            // Fetch IDs are process-wide. Re-key the new route so the second
            // reply in the active batch would consume it without the Rc guard.
            let id = *ctx.vm.pending_fetches.keys().next().unwrap();
            let unread = UNREAD.take().unwrap();
            let dest = ctx.vm.pending_fetches.remove(&id).unwrap();
            let meta = ctx.vm.pending_fetch_cors.remove(&id).unwrap();
            ctx.vm.pending_fetches.insert(unread, dest);
            ctx.vm.pending_fetch_cors.insert(unread, meta);
            ctx.vm
                .network_handle
                .as_ref()
                .unwrap()
                .rebuffer_events(vec![NetworkToRenderer::FetchResponse(
                    unread,
                    Ok(ok_response("http://127.0.0.1:1/new")),
                )]);
            Ok(JsValue::Undefined)
        });
        vm.set_global("collide", JsValue::Object(collide));
        vm.eval(
            "globalThis.log = '';
             const c = new AbortController();
             fetch('/a').then(() => {
                 log += 'a;';
                 swap();
                 fetch('/new').then(r => log += r.url);
                 collide();
             });
             fetch('/b', {signal: c.signal}).then(() => log += 'b;', () => log += 'error;');",
        )
        .unwrap();
        let first = *vm
            .inner
            .pending_fetches
            .keys()
            .find(|id| !vm.inner.fetch_signal_back_refs.contains_key(id))
            .unwrap();
        let second = *vm.inner.fetch_signal_back_refs.keys().next().unwrap();
        UNREAD.set(Some(second));
        old.rebuffer_events(vec![
            NetworkToRenderer::FetchResponse(first, Ok(ok_response("http://127.0.0.1:1/a"))),
            NetworkToRenderer::FetchResponse(second, Ok(ok_response("http://127.0.0.1:1/b"))),
        ]);
        vm.tick_network();
        assert!(vm.inner.pending_fetches.contains_key(&second));
        vm.tick_network();
        assert_eq!(
            vm.eval("log === 'a;http://127.0.0.1:1/new'").unwrap(),
            JsValue::Boolean(true)
        );
    }
}
