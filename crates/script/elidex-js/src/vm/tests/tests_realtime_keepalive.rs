//! S5-3b — the keepalive-predicate seam's `WebSocket` / `EventSource` arms
//! (`#11-eventtarget-keepalive-registrant-coverage`).
//!
//! A `WebSocket` / `EventSource` wrapper is a non-Node `EventTarget` anchored
//! only by its listeners (callbacks rooted in `listener_store`, the wrapper
//! itself NOT a GC root). Before this arm, the GC sweep
//! (`gc/prune.rs`) pruned its state row AND emitted a broker
//! `WebSocketCollected` / `EventSourceClose` — force-closing a connection a page
//! was still listening on. The seam (`gc::keepalive::keepalive_survivors`)
//! marks a listener-held non-CLOSED WS (pure §7 tier), or a listener-held OR
//! buffer-window (`has_queued_task`, §9.2.9) non-CLOSED ES, BEFORE the sweep, so
//! it survives and keeps delivering; the genuine orphan / CLOSED wrapper is
//! still swept + force-closed (the spec's GC-while-open close / abort-fetch —
//! WebSockets §7 / HTML §9.2.9). The tier rule is the engine-independent
//! `elidex_api_ws::{ws_keepalive, es_keepalive}`.
//!
//! Kept in a dedicated file (not `tests_websocket` / `tests_event_source`, both
//! already over the 1000-line convention) — the S5-3a
//! `tests_match_media_keepalive` split precedent; WS + ES keepalive share the
//! seam and the recorded-outgoing drain pattern.

#![cfg(feature = "engine")]

use std::rc::Rc;

use elidex_ecs::{Attributes, EcsDom};
use elidex_net::broker::{NetworkHandle, NetworkToRenderer};
use elidex_net::sse::SseEvent;
use elidex_net::ws::WsEvent;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::Vm;
use super::assert_eval_number;

fn build_min_doc(dom: &mut EcsDom) -> elidex_ecs::Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    doc
}

/// Run `body` against a VM bound to a fresh session with a mock
/// `NetworkHandle`, exposing the handle so the test can drain the recorded
/// `WebSocketCollected` / `EventSourceClose` outgoing log. `https` selects the page
/// scheme (`false` = `http`, so `ws://` is not mixed-content blocked; `true` =
/// `https`, for `EventSource`). Mirrors `tests_websocket::with_ws_vm` +
/// `tests_realtime`'s handle-keeping setup.
fn with_realtime_vm(https: bool, body: impl FnOnce(&mut Vm, &Rc<NetworkHandle>)) {
    let mut vm = Vm::new();
    let scheme = if https { "https" } else { "http" };
    vm.inner.navigation.current_url =
        url::Url::parse(&format!("{scheme}://example.com/page/")).expect("valid base URL");
    let handle = Rc::new(NetworkHandle::mock_with_responses(vec![]));
    vm.install_network_handle(Rc::clone(&handle));

    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_min_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    body(&mut vm, &handle);
    vm.unbind();
    drop(session);
    drop(dom);
}

fn inject_ws(vm: &mut Vm, conn_id: u64, ev: WsEvent) {
    let handle = vm.inner.network_handle.clone().expect("handle installed");
    handle.rebuffer_events(vec![NetworkToRenderer::WebSocketEvent(conn_id, ev)]);
    vm.tick_network();
}

fn inject_sse(vm: &mut Vm, conn_id: u64, ev: SseEvent) {
    let handle = vm.inner.network_handle.clone().expect("handle installed");
    handle.rebuffer_events(vec![NetworkToRenderer::EventSourceEvent(conn_id, ev)]);
    vm.tick_network();
}

/// Buffer an SSE event WITHOUT draining it — leaves it in the `NetworkHandle`
/// buffer (as if it arrived between `drain_fetch_responses_only` and
/// `drain_events`), so a subsequent `collect_garbage()` runs in the buffer
/// window. Unlike [`inject_sse`], does NOT call `tick_network` (no drain /
/// dispatch). Drives the §9.2.9 `has_queued_task` path for the F3 regression.
fn buffer_sse_no_tick(vm: &Vm, conn_id: u64, ev: SseEvent) {
    let handle = vm.inner.network_handle.clone().expect("handle installed");
    handle.rebuffer_events(vec![NetworkToRenderer::EventSourceEvent(conn_id, ev)]);
}

/// Inject a WS event and drive `tick_network` with a GC armed to fire during
/// the FIRST object allocation of the dispatch — i.e. INSIDE the event-object
/// build (`typed_event`), which runs AFTER the connection-state
/// transition but BEFORE the handler fires. This is the Codex R3
/// dispatch-window: the target is rooted there only by the keepalive predicate,
/// whose new-state tier can exclude the servicing listener. The
/// `force_gc_before_next_alloc` one-shot (checked in `VmInner::alloc_object`)
/// lands the collection precisely in that window — the pressure threshold can't
/// hit it deterministically.
fn inject_ws_gc_in_dispatch(vm: &mut Vm, conn_id: u64, ev: WsEvent) {
    let handle = vm.inner.network_handle.clone().expect("handle installed");
    handle.rebuffer_events(vec![NetworkToRenderer::WebSocketEvent(conn_id, ev)]);
    vm.inner.force_gc_before_next_alloc = true;
    vm.tick_network();
}

fn ws_connected() -> WsEvent {
    WsEvent::Connected {
        protocol: String::new(),
        extensions: String::new(),
    }
}

fn sse_connected() -> SseEvent {
    SseEvent::Connected {
        final_url: url::Url::parse("https://example.com/events").expect("valid URL"),
    }
}

fn ws_state_count(vm: &Vm) -> usize {
    vm.inner
        .host_data
        .as_deref()
        .map_or(0, |hd| hd.websocket_states.len())
}

fn es_state_count(vm: &Vm) -> usize {
    vm.inner
        .host_data
        .as_deref()
        .map_or(0, |hd| hd.event_source_states.len())
}

/// Count outgoing `<prefix>(…)` messages in the mock handle's recorded log.
fn outgoing_count(handle: &Rc<NetworkHandle>, prefix: &str) -> usize {
    handle
        .drain_recorded_outgoing()
        .iter()
        .filter(|s| s.starts_with(prefix))
        .count()
}

// ---------------------------------------------------------------------------
// WebSocket — WebSockets §7
// ---------------------------------------------------------------------------

#[test]
fn ws_listener_held_open_survives_gc_no_force_close_and_keeps_delivering() {
    // Headline: a listener-only OPEN WebSocket (no retained reference) must
    // survive GC — NOT be swept + force-closed — and keep delivering.
    with_realtime_vm(false, |vm, handle| {
        vm.eval(
            "globalThis.msgs = 0; \
             new WebSocket('ws://example.com/socket') \
                 .addEventListener('message', function () { globalThis.msgs++; });",
        )
        .unwrap();
        inject_ws(vm, 0, ws_connected()); // → OPEN
        let _ = handle.drain_recorded_outgoing(); // clear ctor WebSocketOpen

        vm.inner.collect_garbage();
        assert_eq!(
            ws_state_count(vm),
            1,
            "a listener-held OPEN WebSocket must survive GC via the keepalive seam",
        );
        assert_eq!(
            outgoing_count(handle, "WebSocketCollected("),
            0,
            "a survived connection must NOT be force-closed",
        );

        // Still functional: a subsequent server frame is delivered.
        inject_ws(vm, 0, WsEvent::TextMessage("hi".to_string()));
        assert_eval_number(vm, "msgs", 1.0);
    });
}

#[test]
fn ws_orphan_open_collected_and_force_closed() {
    // Negative control: an OPEN WebSocket with no listener and no queued data is
    // a genuine orphan — collected AND force-closed (the §7 GC-while-open close).
    with_realtime_vm(false, |vm, handle| {
        vm.eval("new WebSocket('ws://example.com/socket');")
            .unwrap();
        inject_ws(vm, 0, ws_connected()); // → OPEN
        let _ = handle.drain_recorded_outgoing();

        vm.inner.collect_garbage();
        assert_eq!(
            ws_state_count(vm),
            0,
            "an orphan OPEN WebSocket must be collected"
        );
        assert_eq!(
            outgoing_count(handle, "WebSocketCollected("),
            1,
            "a swept orphan must be force-closed (WebSocketCollected emitted)",
        );
    });
}

#[test]
fn ws_open_with_only_open_listener_collected() {
    // Tier proof (not any-listener): `open` is NOT in the OPEN tier
    // {message,error,close}, so an OPEN WebSocket whose only listener is `open`
    // is collected + force-closed.
    with_realtime_vm(false, |vm, handle| {
        vm.eval(
            "new WebSocket('ws://example.com/socket') \
                 .addEventListener('open', function () {});",
        )
        .unwrap();
        inject_ws(vm, 0, ws_connected()); // → OPEN
        let _ = handle.drain_recorded_outgoing();

        vm.inner.collect_garbage();
        assert_eq!(
            ws_state_count(vm),
            0,
            "an OPEN WebSocket with only an out-of-tier `open` listener must be collected",
        );
        assert_eq!(outgoing_count(handle, "WebSocketCollected("), 1);
    });
}

#[test]
fn ws_closing_no_listener_collected_f1_regression() {
    // F1 regression guard: a CLOSING WebSocket with NO listener and a bumped
    // `buffered_amount` (from a post-close `send()` that never transmits and
    // never clears) must be COLLECTED + force-closed — NOT rooted by the removed
    // §7 data-queued clause. Keying keepalive on `buffered_amount` here would
    // over-root the socket into an indefinite leak (Codex F1); `ws_keepalive` is
    // now a pure tier check, so a listener-less CLOSING socket is collectible.
    with_realtime_vm(false, |vm, handle| {
        vm.eval("globalThis.s = new WebSocket('ws://example.com/socket');")
            .unwrap();
        inject_ws(vm, 0, ws_connected()); // → OPEN
                                          // close() → CLOSING; then send() while CLOSING bumps `buffered_amount`
                                          // but does NOT transmit (and never clears). Drop the reference.
        vm.eval("s.close(); s.send('payload-bytes'); globalThis.s = null;")
            .unwrap();
        let _ = handle.drain_recorded_outgoing(); // clear ctor open + close/send commands

        vm.inner.collect_garbage();
        assert_eq!(
            ws_state_count(vm),
            0,
            "a listener-less CLOSING WebSocket must be COLLECTED — the removed \
             data-queued clause must not root it (F1)",
        );
        assert_eq!(
            outgoing_count(handle, "WebSocketCollected("),
            1,
            "the collected CLOSING socket must be force-closed",
        );
    });
}

#[test]
fn ws_closed_never_kept() {
    // CLOSED is never kept — even with a `close` listener registered.
    with_realtime_vm(false, |vm, handle| {
        vm.eval(
            "new WebSocket('ws://example.com/socket') \
                 .addEventListener('close', function () {});",
        )
        .unwrap();
        inject_ws(vm, 0, ws_connected()); // → OPEN
        inject_ws(
            vm,
            0,
            WsEvent::Closed {
                code: 1000,
                reason: "normal".to_string(),
                was_clean: true,
                failed: false,
            },
        ); // → CLOSED
        let _ = handle.drain_recorded_outgoing();

        vm.inner.collect_garbage();
        assert_eq!(
            ws_state_count(vm),
            0,
            "a CLOSED WebSocket must be collected even with a close listener",
        );
    });
}

#[test]
fn ws_onmessage_handler_only_survives_gc() {
    // The on-handler path counts too: `ws.onmessage = cb` (no addEventListener,
    // no retained wrapper) keeps an OPEN WebSocket alive.
    with_realtime_vm(false, |vm, handle| {
        vm.eval("new WebSocket('ws://example.com/socket').onmessage = function () {};")
            .unwrap();
        inject_ws(vm, 0, ws_connected()); // → OPEN
        let _ = handle.drain_recorded_outgoing();

        vm.inner.collect_garbage();
        assert_eq!(
            ws_state_count(vm),
            1,
            "an onmessage-handler-only OPEN WebSocket must survive GC",
        );
        assert_eq!(outgoing_count(handle, "WebSocketCollected("), 0);
    });
}

// ---------------------------------------------------------------------------
// EventSource — HTML §9.2.9
// ---------------------------------------------------------------------------

#[test]
fn es_listener_held_open_survives_gc_no_force_close_and_keeps_delivering() {
    // Headline: a listener-only OPEN EventSource (no retained reference) must
    // survive GC, NOT be force-closed, and keep delivering.
    with_realtime_vm(true, |vm, handle| {
        vm.eval(
            "globalThis.n = 0; \
             new EventSource('/events') \
                 .addEventListener('message', function () { globalThis.n++; });",
        )
        .unwrap();
        inject_sse(vm, 0, sse_connected()); // → OPEN
        let _ = handle.drain_recorded_outgoing(); // clear ctor EventSourceOpen

        vm.inner.collect_garbage();
        assert_eq!(
            es_state_count(vm),
            1,
            "a listener-held OPEN EventSource must survive GC via the keepalive seam",
        );
        assert_eq!(
            outgoing_count(handle, "EventSourceClose("),
            0,
            "a survived connection must NOT be force-closed",
        );

        inject_sse(
            vm,
            0,
            SseEvent::Event {
                event_type: "message".to_string(),
                data: "hello".to_string(),
                last_event_id: String::new(),
            },
        );
        assert_eval_number(vm, "n", 1.0);
    });
}

#[test]
fn es_orphan_open_collected_and_force_closed() {
    // Negative control: an OPEN EventSource with no listener AND no buffered
    // inbound event is collected AND force-closed (§9.2.9 GC-while-open ⇒ abort
    // fetch). With no queued task and no in-tier listener it is a genuine orphan.
    // (The §9.2.9 task-queued clause only roots it while an event is buffered —
    // see `es_named_event_buffer_window_survives_gc_and_delivers_f3_regression`.)
    with_realtime_vm(true, |vm, handle| {
        vm.eval("new EventSource('/events');").unwrap();
        inject_sse(vm, 0, sse_connected()); // → OPEN
        let _ = handle.drain_recorded_outgoing();

        vm.inner.collect_garbage();
        assert_eq!(
            es_state_count(vm),
            0,
            "an orphan OPEN EventSource must be collected"
        );
        assert_eq!(
            outgoing_count(handle, "EventSourceClose("),
            1,
            "a swept orphan must be force-closed (EventSourceClose emitted)",
        );
    });
}

#[test]
fn es_named_event_buffer_window_survives_gc_and_delivers_f3_regression() {
    // F3 regression (headline for ES): an OPEN EventSource whose ONLY listener is
    // a NAMED event (`addEventListener('foo')` — NOT in the ES tier
    // {message,error}) must survive a GC that fires WHILE an inbound 'foo' event
    // sits buffered (the §9.2.9 task-queued clause), and the buffered event must
    // then be DELIVERED, not silently dropped via a reverse-map miss.
    with_realtime_vm(true, |vm, handle| {
        vm.eval(
            "globalThis.foos = 0; \
             new EventSource('/events') \
                 .addEventListener('foo', function () { globalThis.foos++; });",
        )
        .unwrap();
        inject_sse(vm, 0, sse_connected()); // → OPEN
        let _ = handle.drain_recorded_outgoing(); // clear ctor EventSourceOpen

        // Buffer a 'foo' event WITHOUT draining it — the GC now runs in the
        // buffer window (has_queued_task = true).
        buffer_sse_no_tick(
            vm,
            0,
            SseEvent::Event {
                event_type: "foo".to_string(),
                data: "hi".to_string(),
                last_event_id: String::new(),
            },
        );

        vm.inner.collect_garbage();
        assert_eq!(
            es_state_count(vm),
            1,
            "a named-event-only EventSource with a buffered event must SURVIVE GC \
             (the §9.2.9 task-queued clause / F3)",
        );
        assert_eq!(
            outgoing_count(handle, "EventSourceClose("),
            0,
            "the buffer-window EventSource must NOT be force-closed",
        );

        // Now drain: the buffered 'foo' event is delivered, not dropped.
        vm.tick_network();
        assert_eval_number(vm, "foos", 1.0);
    });
}

#[test]
fn es_named_event_no_buffered_event_collected_control() {
    // Control for the F3 regression: the SAME named-event-only OPEN EventSource
    // with NO buffered event (has_queued_task = false) is a genuine orphan — the
    // 'foo' listener is out of the {message,error} tier and no task is queued —
    // so it is collected + force-closed.
    with_realtime_vm(true, |vm, handle| {
        vm.eval(
            "new EventSource('/events') \
                 .addEventListener('foo', function () {});",
        )
        .unwrap();
        inject_sse(vm, 0, sse_connected()); // → OPEN
        let _ = handle.drain_recorded_outgoing();

        vm.inner.collect_garbage();
        assert_eq!(
            es_state_count(vm),
            0,
            "a named-event-only EventSource with no queued task must be collected",
        );
        assert_eq!(
            outgoing_count(handle, "EventSourceClose("),
            1,
            "the orphan EventSource must be force-closed",
        );
    });
}

#[test]
fn es_open_with_only_open_listener_collected() {
    // Tier proof: `open` is NOT in the ES OPEN tier {message,error}, so an OPEN
    // EventSource whose only listener is `open` is collected + force-closed.
    with_realtime_vm(true, |vm, handle| {
        vm.eval("new EventSource('/events').addEventListener('open', function () {});")
            .unwrap();
        inject_sse(vm, 0, sse_connected()); // → OPEN
        let _ = handle.drain_recorded_outgoing();

        vm.inner.collect_garbage();
        assert_eq!(
            es_state_count(vm),
            0,
            "an OPEN EventSource with only an out-of-tier `open` listener must be collected",
        );
        assert_eq!(outgoing_count(handle, "EventSourceClose("), 1);
    });
}

#[test]
fn es_connecting_open_listener_survives_gc() {
    // CONNECTING tier includes `open` (unlike OPEN): a CONNECTING EventSource
    // with an `open` listener survives a GC (e.g. fired before the handshake
    // completes). Proves the per-state tier, not a single flat type-set.
    with_realtime_vm(true, |vm, handle| {
        vm.eval("new EventSource('/events').addEventListener('open', function () {});")
            .unwrap();
        // No Connected injected → still CONNECTING.
        let _ = handle.drain_recorded_outgoing();

        vm.inner.collect_garbage();
        assert_eq!(
            es_state_count(vm),
            1,
            "a CONNECTING EventSource with an `open` listener must survive GC",
        );
        assert_eq!(outgoing_count(handle, "EventSourceClose("), 0);
    });
}

#[test]
fn es_closed_never_kept() {
    // CLOSED is never kept — even with a message listener. A fatal error closes
    // the source; the next GC collects it.
    with_realtime_vm(true, |vm, handle| {
        vm.eval(
            "new EventSource('/events') \
                 .addEventListener('message', function () {});",
        )
        .unwrap();
        inject_sse(vm, 0, sse_connected()); // → OPEN
        inject_sse(vm, 0, SseEvent::FatalError("server gone".to_string())); // → CLOSED
        let _ = handle.drain_recorded_outgoing();

        vm.inner.collect_garbage();
        assert_eq!(
            es_state_count(vm),
            0,
            "a CLOSED EventSource must be collected even with a message listener",
        );
    });
}

#[test]
fn es_closed_buffered_event_not_delivered_and_collected_r2b() {
    // Codex R2b: a CLOSED EventSource with a still-buffered inbound event must
    // NOT dispatch that event (`dispatch_sse_event` guards CLOSED, R2b-B), and —
    // because `es_keepalive` never roots a CLOSED source on `has_queued_task`
    // (R2b-A) — the wrapper is collected even though a task is queued. The message
    // handler must never run.
    //
    // A live JS reference (`globalThis.es`) keeps the state row present so the
    // dispatch path is reachable; the point is that dispatch *guards* it, not that
    // the row was swept before dispatch.
    with_realtime_vm(true, |vm, handle| {
        vm.eval(
            "globalThis.n = 0; \
             globalThis.es = new EventSource('/events'); \
             globalThis.es.addEventListener('message', function () { globalThis.n++; });",
        )
        .unwrap();
        inject_sse(vm, 0, sse_connected()); // → OPEN
        vm.eval("globalThis.es.close();").unwrap(); // → CLOSED
        let _ = handle.drain_recorded_outgoing(); // clear ctor open + EventSourceClose

        // Buffer a message event WITHOUT draining, as if it arrived just before /
        // during the close(); the GC keepalive peek sees has_queued_task=true but
        // R2b-A rejects it because the source is CLOSED.
        buffer_sse_no_tick(
            vm,
            0,
            SseEvent::Event {
                event_type: "message".to_string(),
                data: "late".to_string(),
                last_event_id: String::new(),
            },
        );

        // Drain: the buffered message must be DROPPED by the CLOSED dispatch guard,
        // not fired on the closed source.
        vm.tick_network();
        assert_eval_number(vm, "n", 0.0);
    });
}

#[test]
fn teardown_document_force_closes_even_listener_held_connection() {
    // Regression guard for the WebSockets §7 (Garbage collection) distinction:
    // the GC keepalive keeps a
    // listener-held connection, but `Vm::teardown_document` (the spec's "Document
    // goes away ⇒ make disappear / forcibly close") force-closes EVERY connection,
    // listener-held or not — so a connection the keepalive just kept across a GC
    // is still force-closed at document teardown. (The general per-conn document
    // teardown is covered in `tests_realtime`; here we assert it holds for a
    // connection the S5-3b keepalive arm actively kept alive.) Manual setup so the
    // single `teardown_document` + post-teardown drain ordering is observable.
    let mut vm = Vm::new();
    vm.inner.navigation.current_url =
        url::Url::parse("http://example.com/page/").expect("valid base URL");
    let handle = Rc::new(NetworkHandle::mock_with_responses(vec![]));
    vm.install_network_handle(Rc::clone(&handle));
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_min_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    vm.eval(
        "new WebSocket('ws://example.com/socket') \
             .addEventListener('message', function () {});",
    )
    .unwrap();
    inject_ws(&mut vm, 0, ws_connected()); // → OPEN
    vm.inner.collect_garbage(); // keepalive keeps it
    assert_eq!(
        ws_state_count(&vm),
        1,
        "keepalive kept the listener-held connection"
    );
    let _ = handle.drain_recorded_outgoing();

    vm.teardown_document();
    assert_eq!(
        outgoing_count(&handle, "WebSocketClose("),
        1,
        "teardown_document must force-close even a keepalive-kept connection (document teardown)",
    );
    drop(session);
    drop(dom);
}

// ---------------------------------------------------------------------------
// Dispatch-window under-rooting — Codex R3 findings 1/2/3
//
// The keepalive predicate samples the connection's INSTANTANEOUS
// post-transition readyState. During the dispatch window —
// `dispatch_realtime_event` has transitioned the side-table state, and the
// event object is being allocated (`typed_event` →
// `alloc_object`) — the target wrapper is rooted by NOTHING except the
// predicate, whose tier for the NEW state can exclude the listener the
// in-flight task will service. An allocation-triggered GC there (real:
// `tick_network` runs with `gc_enabled = true`) would sweep the target, and
// dispatch would then resume into a freed slot → VM panic
// (`expect("object already freed")`). The dispatch-window root — the target
// pushed onto `vm.stack` via `push_temp_root` for the whole per-event dispatch
// (the canonical dispatch-window rooting discipline, mirroring the S5-3a MQL
// arm in `host::media_query`) — closes the window. These tests arm a GC to fire
// INSIDE the event-object alloc via the `force_gc_before_next_alloc` one-shot;
// each FAILS without the root and passes with it.
// ---------------------------------------------------------------------------

#[test]
fn ws_open_window_target_rooted_during_dispatch_gc_f1_regression() {
    // F1 (`websocket.rs:162` OPEN tier {message,error,close}): a WebSocket
    // whose ONLY listener is `open` (out of the OPEN tier), no retained JS
    // reference. Drive the `Connected` dispatch: state transitions CONNECTING →
    // OPEN, then the `open` event object is allocated. A GC armed to fire during
    // that alloc sees an OPEN socket whose only listener (`open`) is NOT in the
    // OPEN keepalive tier — so WITHOUT the dispatch-window root it is swept
    // mid-dispatch and the resume panics. WITH the root: the `open` callback
    // runs, no `WebSocketCollected` is emitted, no panic.
    with_realtime_vm(false, |vm, handle| {
        vm.eval(
            "globalThis.opened = 0; \
             new WebSocket('ws://example.com/socket') \
                 .addEventListener('open', function () { globalThis.opened++; });",
        )
        .unwrap();
        let _ = handle.drain_recorded_outgoing(); // clear ctor WebSocketOpen

        // GC fires INSIDE the `open` event-object alloc (post-transition).
        inject_ws_gc_in_dispatch(vm, 0, ws_connected());

        // The `open` handler ran — the target survived the dispatch-window GC.
        assert_eval_number(vm, "opened", 1.0);
        assert_eq!(
            outgoing_count(handle, "WebSocketCollected("),
            0,
            "the dispatch target must NOT be force-closed by a mid-dispatch GC (F1)",
        );
    });
}

#[test]
fn ws_close_window_target_rooted_during_dispatch_gc_f2_regression() {
    // F2 (`websocket.rs:164` CLOSING/CLOSED window): a WebSocket whose ONLY
    // listener is `close`. Injecting a broker `Closed` transitions OPEN →
    // CLOSED and then allocates the CloseEvent. A GC armed during that alloc
    // sees a CLOSED socket — and `ws_keepalive(CLOSED)` is `false` for ANY
    // listener (a closed socket can deliver nothing more). WITHOUT the
    // dispatch-window root the target is swept mid-dispatch and the CloseEvent
    // resume panics; WITH it, the `close` callback runs and no panic occurs.
    // (This is the WS lifecycle-event instance of the former F2
    // event-loop-step-1 snapshot gap — the readyState the predicate samples
    // during dispatch differs from the pre-transition value, and the only
    // window where that is observable is exactly here.)
    with_realtime_vm(false, |vm, handle| {
        vm.eval(
            "globalThis.closed_n = 0; \
             new WebSocket('ws://example.com/socket') \
                 .addEventListener('close', function () { globalThis.closed_n++; });",
        )
        .unwrap();
        inject_ws(vm, 0, ws_connected()); // → OPEN (normal, no GC)
        let _ = handle.drain_recorded_outgoing();

        // GC fires INSIDE the CloseEvent alloc (post OPEN → CLOSED transition).
        inject_ws_gc_in_dispatch(
            vm,
            0,
            WsEvent::Closed {
                code: 1000,
                reason: "normal".to_string(),
                was_clean: true,
                failed: false,
            },
        );

        // The `close` handler ran — the target survived the dispatch-window GC.
        assert_eval_number(vm, "closed_n", 1.0);
    });
}

#[test]
fn es_drained_window_named_event_target_rooted_during_dispatch_gc_f3_regression() {
    // F3 (`keepalive.rs:175` drained-window): an OPEN EventSource whose ONLY
    // listener is a NAMED event (`'foo'`, NOT in the ES tier {message,error}),
    // with TWO buffered `'foo'` events. `tick_network` pulls them ONE at a time
    // (via `RealtimeBatch::pop_front`) — event 2 stays IN the
    // broker buffer while event 1 dispatches.
    // A GC armed during event 1's dispatch (event-object alloc) must keep the
    // target alive via BOTH mechanisms working together: the dispatch-window
    // root (event 1's target) AND `has_queued_task` (event 2 still buffered, so
    // `has_pending_event_for_conn` is true). Result: both events deliver and the
    // wrapper survives. WITHOUT the fix, the GC sweeps the wrapper mid-dispatch
    // (its `'foo'` listener is out of tier) and the resume — plus event 2's
    // reverse-map lookup — fail.
    with_realtime_vm(true, |vm, handle| {
        vm.eval(
            "globalThis.foos = 0; \
             new EventSource('/events') \
                 .addEventListener('foo', function () { globalThis.foos++; });",
        )
        .unwrap();
        inject_sse(vm, 0, sse_connected()); // → OPEN (normal, no GC)
        let _ = handle.drain_recorded_outgoing();

        // Buffer TWO 'foo' events; tick with a GC armed during dispatch of #1.
        let foo = |data: &str| SseEvent::Event {
            event_type: "foo".to_string(),
            data: data.to_string(),
            last_event_id: String::new(),
        };
        let net = vm.inner.network_handle.clone().expect("handle installed");
        net.rebuffer_events(vec![
            NetworkToRenderer::EventSourceEvent(0, foo("one")),
            NetworkToRenderer::EventSourceEvent(0, foo("two")),
        ]);
        vm.inner.force_gc_before_next_alloc = true;
        vm.tick_network();

        // BOTH events delivered and the wrapper survived.
        assert_eval_number(vm, "foos", 2.0);
        assert_eq!(
            es_state_count(vm),
            1,
            "the named-event EventSource must survive the mid-dispatch GC (F3)",
        );
        assert_eq!(
            outgoing_count(handle, "EventSourceClose("),
            0,
            "the survived EventSource must NOT be force-closed",
        );
    });

    // Sibling-conn variant: while conn 0's event 1 dispatches (GC armed), a
    // SECOND conn's event stays buffered. The realtime batch
    // (`RealtimeBatch::pop_front`) keeps it in the broker buffer, so
    // `has_pending_event_for_conn(conn 1)` stays true and the sibling
    // wrapper is kept alive; both conns then deliver.
    with_realtime_vm(true, |vm, handle| {
        vm.eval(
            "globalThis.a = 0; globalThis.b = 0; \
             globalThis.esA = new EventSource('/a'); \
             globalThis.esA.addEventListener('foo', function () { globalThis.a++; }); \
             globalThis.esB = new EventSource('/b'); \
             globalThis.esB.addEventListener('bar', function () { globalThis.b++; });",
        )
        .unwrap();
        // Two distinct conns: ctor assigns conn ids 0 and 1 in order.
        inject_sse(vm, 0, sse_connected()); // conn 0 → OPEN
        inject_sse(vm, 1, sse_connected()); // conn 1 → OPEN
                                            // Drop the retained JS refs so only the listeners anchor each wrapper.
        vm.eval("globalThis.esA = null; globalThis.esB = null;")
            .unwrap();
        let _ = handle.drain_recorded_outgoing();

        let net = vm.inner.network_handle.clone().expect("handle installed");
        net.rebuffer_events(vec![
            NetworkToRenderer::EventSourceEvent(
                0,
                SseEvent::Event {
                    event_type: "foo".to_string(),
                    data: "x".to_string(),
                    last_event_id: String::new(),
                },
            ),
            NetworkToRenderer::EventSourceEvent(
                1,
                SseEvent::Event {
                    event_type: "bar".to_string(),
                    data: "y".to_string(),
                    last_event_id: String::new(),
                },
            ),
        ]);
        vm.inner.force_gc_before_next_alloc = true;
        vm.tick_network();

        assert_eval_number(vm, "a", 1.0);
        assert_eval_number(vm, "b", 1.0);
        assert_eq!(
            es_state_count(vm),
            2,
            "both sibling EventSources must survive the mid-dispatch GC (F3 sibling-conn)",
        );
    });
}

mod connection_ids;

#[test]
fn nested_tick_consumes_the_shared_prefix_once() {
    use crate::vm::value::JsValue;

    with_realtime_vm(false, |vm, handle| {
        let nested = vm.inner.create_native_function("nestedTick", |ctx, _, _| {
            ctx.vm.tick_network();
            Ok(JsValue::Undefined)
        });
        vm.set_global("nestedTick", JsValue::Object(nested));
        let append = vm.inner.create_native_function("queueNext", |ctx, _, _| {
            // The inner tick has consumed the entire prefix. Simulate a GC
            // probe making the next event visible in the empty buffer.
            let client = ctx.vm.network_handle.as_ref().unwrap();
            assert!(!client.has_events());
            client.rebuffer_events(vec![NetworkToRenderer::WebSocketEvent(
                0,
                WsEvent::TextMessage("c".into()),
            )]);
            Ok(JsValue::Undefined)
        });
        vm.set_global("queueNext", JsValue::Object(append));
        vm.eval(
            "globalThis.trace = 0;
                 globalThis.socket = new WebSocket('ws://example.com/socket');
                 globalThis.source = new EventSource('/events');
                 socket.onmessage = function (e) {
                     if (e.data === 'a') {
                         trace = trace * 10 + 1;
                         nestedTick();
                         trace = trace * 10 + 3;
                     } else { trace = trace * 10 + 4; }
                 };
                 source.onmessage = function () {
                     trace = trace * 10 + 2;
                     queueNext();
                 };",
        )
        .unwrap();
        inject_ws(vm, 0, ws_connected());
        inject_sse(vm, 0, sse_connected());
        handle.rebuffer_events(vec![
            NetworkToRenderer::WebSocketEvent(0, WsEvent::TextMessage("a".into())),
            NetworkToRenderer::EventSourceEvent(
                0,
                SseEvent::Event {
                    event_type: "message".into(),
                    data: "b".into(),
                    last_event_id: String::new(),
                },
            ),
        ]);
        vm.tick_network();
        assert_eval_number(vm, "trace", 123.0);
        vm.tick_network();
        vm.tick_network();
        assert_eval_number(vm, "trace", 1234.0);
    });
}

#[test]
fn realtime_delivery_rejected_opens_finish_on_the_next_tick() {
    with_realtime_vm(false, |vm, _| {
        vm.install_network_handle(Rc::new(NetworkHandle::disconnected()));
        vm.eval(
            "globalThis.trace = 0;
            globalThis.ws = new WebSocket('ws://example.com/socket');
            globalThis.es = new EventSource('/events');
            ws.onerror = function () { trace = trace * 10 + ws.readyState; };
            ws.onclose = function (e) { if (e.code === 1006) trace = trace * 10 + 1; };
            es.onerror = function () { trace = trace * 10 + es.readyState; };",
        )
        .unwrap();
        assert_eval_number(vm, "trace + ws.readyState + es.readyState", 0.0);
        vm.tick_network();
        assert_eval_number(vm, "trace", 312.0);
        vm.tick_network();
        assert_eval_number(vm, "trace", 312.0);
    });
}

#[test]
fn realtime_delivery_only_transmitted_bytes_settle_before_close() {
    for written in [false, true] {
        with_realtime_vm(false, |vm, _| {
            vm.eval(
                "globalThis.s = new WebSocket('ws://example.com/socket');
                globalThis.amount = -1; globalThis.count = 0;
                s.onclose = function () { amount = s.bufferedAmount; count++; };
                s.onmessage = function () { count += 10; };",
            )
            .unwrap();
            inject_ws(vm, 0, ws_connected());
            vm.eval("s.send('abc'); s.close(); s.send('x');").unwrap();
            assert_eval_number(vm, "s.bufferedAmount", 4.0);
            inject_ws(vm, 0, WsEvent::TextMessage("late".into()));
            if written {
                inject_ws(vm, 0, WsEvent::BytesSent(3));
            }
            inject_ws(
                vm,
                0,
                WsEvent::Closed {
                    code: 1006,
                    reason: String::new(),
                    was_clean: false,
                    failed: true,
                },
            );
            assert_eval_number(vm, "count", 1.0);
            assert_eval_number(vm, "amount", if written { 1.0 } else { 4.0 });
            vm.eval("s = null;").unwrap();
            vm.inner.collect_garbage();
            assert_eq!(ws_state_count(vm), 0);
        });
    }
}

#[test]
fn realtime_delivery_unsettled_write_keeps_a_listenerless_socket_alive() {
    with_realtime_vm(false, |vm, _| {
        vm.eval("globalThis.s = new WebSocket('ws://example.com/socket');")
            .unwrap();
        inject_ws(vm, 0, ws_connected());
        vm.eval("s.send('abc'); s.close(); s.send('x'); s = null;")
            .unwrap();
        vm.inner.collect_garbage();
        assert_eq!(ws_state_count(vm), 1);
        inject_ws(vm, 0, WsEvent::BytesSent(3));
        vm.inner.collect_garbage();
        assert_eq!(ws_state_count(vm), 0);
    });
}

#[test]
fn realtime_delivery_resume_checks_state_after_intervening_tasks() {
    use elidex_net::broker::RetryTask;
    for close in ["error", "message", "never"] {
        with_realtime_vm(false, |vm, handle| {
            vm.eval(
                "globalThis.a = new EventSource('/events');
                     globalThis.b = new EventSource('/other');
                     globalThis.errors = 0;
                     a.onerror = function () { errors++; };",
            )
            .unwrap();
            inject_sse(vm, 0, sse_connected());
            inject_sse(vm, 1, sse_connected());
            if close == "error" {
                vm.eval("a.onerror = function () { errors++; Promise.resolve().then(function () { a.close(); }); };").unwrap();
            }
            let error = handle.mock_retry_task(0, RetryTask::Error);
            vm.tick_network();
            assert_eval_number(vm, "errors", 1.0);
            assert_eq!(error(), close != "error");
            if close == "message" {
                vm.eval("b.onmessage = function () { a.close(); };")
                    .unwrap();
                inject_sse(
                    vm,
                    1,
                    SseEvent::Event {
                        event_type: "message".into(),
                        data: "stop".into(),
                        last_event_id: String::new(),
                    },
                );
            }
            let resume = handle.mock_retry_task(0, RetryTask::Resume);
            vm.tick_network();
            assert_eq!(resume(), close == "never");
            assert_eval_number(vm, "errors", 1.0);
        });
    }
}

mod writes;
