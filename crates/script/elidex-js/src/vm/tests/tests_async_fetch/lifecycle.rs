//! Basic Promise lifecycle (`tick_network`, microtask drain), WS/SSE
//! interaction with the same handle, `install_network_handle`
//! semantics, and the end of the document.
//!
//! Companion to [`super::abort`] (`controller.abort()` fan-out) and
//! [`super::cors`] (PR5-cors Stages 3 / 4 / 5).

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;

use super::super::super::value::JsValue;
use super::super::super::Vm;
use super::{drain, mock_vm, ok_response};

#[test]
fn promise_stays_pending_until_tick_network() {
    // Without an explicit `tick_network`, the broker reply sits in
    // the handle's buffer and the Promise stays Pending — observable
    // via `globalThis.r` never being assigned.  Tick once and the
    // `.then` reaction fires.
    let url = url::Url::parse("http://example.com/pending").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/pending", "x")),
    )]);
    vm.eval(
        "globalThis.r = 'untouched'; \
         fetch('http://example.com/pending').then(resp => { globalThis.r = resp.status; });",
    )
    .unwrap();
    // No tick_network yet — the reaction must not have fired.
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "untouched"),
        other => panic!("expected r untouched, got {other:?}"),
    }
    drain(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 200.0).abs() < f64::EPSILON),
        other => panic!("expected r to be 200 after tick_network, got {other:?}"),
    }
}

#[test]
fn tick_network_with_no_pending_is_noop() {
    // Idempotent / cheap when nothing is in flight.  Both with and
    // without a handle installed.
    let mut vm = Vm::new();
    vm.tick_network();
    let mut vm2 = mock_vm(vec![]);
    vm2.tick_network();
    vm2.tick_network();
}

#[test]
fn tick_network_drains_microtasks_without_handle() {
    // R4.1: only an unbound Window skips the final checkpoint.
    // Queue a reaction outside eval so it cannot drain before the tick.
    let mut vm = Vm::new();
    let JsValue::Object(queue) = vm
        .eval("globalThis.r = 0; () => { Promise.resolve(7).then(v => { r = v; }); }")
        .unwrap()
    else {
        panic!("missing function")
    };
    vm.inner.call(queue, JsValue::Undefined, &[]).unwrap();
    assert!(matches!(vm.get_global("r"), Some(JsValue::Number(0.0))));
    vm.tick_network();
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 7.0).abs() < f64::EPSILON),
        other => panic!("expected r to be 7 after handle-less tick, got {other:?}"),
    }
}

#[test]
fn tick_network_consumes_ws_sse_events_for_dispatch() {
    // D-12 `#11-net-ws-sse` (IMP-6): VM's `tick_network` now
    // extends to consume `WebSocketEvent` / `EventSourceEvent`
    // via the broker handle's `drain_events()` after the fetch
    // partition pass, dispatching each to the matching wrapper
    // through the `HostData::ws_conn_to_object` /
    // `sse_conn_to_object` reverse maps.
    //
    // Events for conn_ids with no live wrapper (e.g. this test
    // never instantiates a WebSocket) are silently dropped —
    // the GC sweep tail emitted the matching `WebSocketCollected`
    // already so a late-arrival event is benign.  Verifies the
    // post-#6.8-superseded behaviour: the partition still
    // happens, but VM owns the realtime consumption now (no
    // sibling-consumer responsibility post-boa-deletion).
    use elidex_net::broker::NetworkToRenderer;
    use elidex_net::ws::WsEvent;
    let mut vm = mock_vm(vec![]);
    let handle = vm.inner.network_handle.clone().expect("handle installed");
    handle.rebuffer_events(vec![
        NetworkToRenderer::WebSocketEvent(7, WsEvent::TextMessage("hi".to_string())),
        NetworkToRenderer::WebSocketEvent(7, WsEvent::BytesSent(2)),
    ]);
    vm.tick_network();
    let leftover = handle.drain_events();
    assert!(
        leftover.is_empty(),
        "VM must consume WS events from drain_events; leftover = {leftover:?}",
    );
}

#[test]
fn tick_network_settles_fetch_and_consumes_surrounding_ws_in_order() {
    // D-12 `#11-net-ws-sse` (IMP-6): post-`tick_network`
    // contract — fetch responses still drain via the partition
    // pass (`drain_fetch_responses_only` runs first), then
    // realtime events are consumed by the VM through
    // `drain_events`.  Verifies on a [WS_before, FetchResponse,
    // WS_after] stage that:
    //  (a) the fetch settlement still completes (promise
    //      reaction runs to `r == 200`)
    //  (b) every WS event is consumed by the VM (leftover is
    //      empty) — Phase 0b dispatch is a no-op stub but the
    //      handle drain is unconditional, so no realtime event
    //      survives the VM tick once `drain_events` is wired.
    use elidex_net::broker::NetworkToRenderer;
    use elidex_net::ws::WsEvent;
    let url = url::Url::parse("http://example.com/ordered").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/ordered", "ok")),
    )]);
    let handle = vm.inner.network_handle.clone().expect("handle installed");
    vm.eval(
        "globalThis.r = 0; \
         fetch('http://example.com/ordered').then(resp => { globalThis.r = resp.status; });",
    )
    .unwrap();
    let drained = handle.drain_events();
    assert_eq!(drained.len(), 1, "exactly one buffered FetchResponse");
    let mut staged: Vec<NetworkToRenderer> = vec![NetworkToRenderer::WebSocketEvent(
        1,
        WsEvent::TextMessage("before".to_string()),
    )];
    staged.extend(drained);
    staged.push(NetworkToRenderer::WebSocketEvent(
        1,
        WsEvent::TextMessage("after".to_string()),
    ));
    handle.rebuffer_events(staged);

    vm.tick_network();

    // (a) FetchResponse extracted and settled — promise reaction ran.
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 200.0).abs() < f64::EPSILON),
        other => panic!("fetch must have settled to 200, got {other:?}"),
    }
    // (b) WS events consumed by the VM via `drain_events`.
    let leftover = handle.drain_events();
    assert!(
        leftover.is_empty(),
        "VM must consume WS events via drain_events; leftover = {leftover:?}",
    );
}

#[test]
#[should_panic(expected = "a VM can install only one network handle")]
fn a_different_second_network_handle_is_rejected() {
    let mut vm = Vm::new();
    vm.install_network_handle(Rc::new(NetworkHandle::disconnected()));
    vm.install_network_handle(Rc::new(NetworkHandle::disconnected()));
}

#[test]
fn install_network_handle_same_rc_is_noop_for_pending_fetches() {
    // R6.1 regression: re-installing the same Rc<NetworkHandle>
    // (pointer-equal) must NOT spuriously reject in-flight
    // requests.  This protects benign re-install patterns where
    // an embedder threads the handle through a shared accessor.
    let url = url::Url::parse("http://example.com/same-rc").expect("valid");
    let handle = Rc::new(NetworkHandle::mock_with_responses(vec![(
        url,
        Ok(ok_response("http://example.com/same-rc", "ok")),
    )]));
    let mut vm = Vm::new();
    // Same-origin context so the fetch classifies as Basic
    // (Copilot R3 — without explicit document origin the default
    // about:blank → opaque origin would force the cors path).
    vm.inner.navigation.current_url = url::Url::parse("http://example.com/page").expect("valid");
    vm.install_network_handle(Rc::clone(&handle));
    vm.eval(
        "globalThis.r = 0; \
         fetch('http://example.com/same-rc').then(resp => { globalThis.r = resp.status; });",
    )
    .unwrap();
    assert_eq!(vm.inner.pending_fetches.len(), 1, "fetch dispatched");
    // Re-install the SAME Rc — must preserve pending_fetches.
    vm.install_network_handle(Rc::clone(&handle));
    assert_eq!(
        vm.inner.pending_fetches.len(),
        1,
        "same-Rc re-install must not drain pending_fetches"
    );
    drain(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 200.0).abs() < f64::EPSILON),
        other => panic!("expected r to be 200, got {other:?}"),
    }
}

/// WHATWG HTML §7.5.11 *abort* a document, step 2: the fetches are cancelled
/// and what arrives for them is discarded.  The cancels need no bound VM; the
/// close of a socket does.
#[test]
#[allow(unsafe_code)]
fn the_end_of_the_document_cancels_its_fetches_without_settling_them() {
    for bound in [true, false] {
        let mut vm = mock_vm(vec![]);
        let handle = vm.inner.network_handle.clone().expect("handle installed");
        let mut session = elidex_script_session::SessionCore::new();
        let mut dom = elidex_ecs::EcsDom::new();
        let doc = dom.create_document_root();
        let mut expected = Vec::new();
        if bound {
            // SAFETY: `session` and `dom` outlive the `unbind` below.
            unsafe {
                super::super::super::test_helpers::bind_vm(&mut vm, &mut session, &mut dom, doc);
            }
            vm.eval("globalThis.socket = new WebSocket('ws://example.com/socket');")
                .unwrap();
            expected.push("WebSocketClose(0)".to_owned());
        }
        vm.eval(
            "globalThis.ran = 0;
             globalThis.controller = new AbortController();
             const run = () => { ran++; };
             fetch('http://example.com/a').then(run, run);
             fetch('http://example.com/b', { signal: controller.signal }).then(run, run);",
        )
        .unwrap();
        assert_eq!(vm.inner.pending_fetches.len(), 2);
        expected.extend(
            vm.inner
                .pending_fetches
                .keys()
                .map(|id| format!("CancelFetch({id:?})")),
        );
        expected.sort();
        let _ = handle.drain_recorded_outgoing();

        vm.release_document_state();

        let mut outgoing = handle.drain_recorded_outgoing();
        outgoing.sort();
        assert_eq!(outgoing, expected, "bound: {bound}");
        assert!(vm.inner.pending_fetches.is_empty());
        assert!(vm.inner.pending_fetch_cors.is_empty());
        assert!(vm.inner.fetch_signal_back_refs.is_empty());
        assert!(vm.inner.fetch_abort_observers.is_empty());

        // The answers are in the handle, and find nothing to settle.
        vm.tick_network();
        assert_eq!(vm.eval("ran").unwrap(), JsValue::Number(0.0));

        vm.release_document_state();
        assert!(handle.drain_recorded_outgoing().is_empty());
        vm.unbind();
    }
}

/// An engine that is dropped without an explicit end of its document cancels
/// the fetches too.
#[test]
fn a_dropped_engine_cancels_its_fetches() {
    let mut engine = crate::ElidexJsEngine::new();
    let handle = Rc::new(NetworkHandle::mock_with_responses(vec![]));
    engine.vm().install_network_handle(Rc::clone(&handle));
    engine.vm().eval("fetch('http://example.com/a');").unwrap();
    drop(engine);
    let outgoing = handle.drain_recorded_outgoing();
    assert!(
        matches!(&outgoing[..], [only] if only.starts_with("CancelFetch(")),
        "{outgoing:?}"
    );
}

#[test]
fn failed_submission_rejects_once_and_releases_the_pending_fetch() {
    let mut vm = Vm::new();
    vm.inner.navigation.current_url = url::Url::parse("http://example.com/page").unwrap();
    vm.install_network_handle(Rc::new(NetworkHandle::disconnected()));
    vm.eval(
        "globalThis.rejections = 0;
         globalThis.controller = new AbortController();
         fetch('http://example.com/disconnected', {signal: controller.signal})
             .catch(e => { if (e instanceof TypeError) rejections++; });",
    )
    .unwrap();
    assert_eq!(vm.inner.pending_fetches.len(), 1);
    vm.tick_network();
    assert!(vm.inner.pending_fetches.is_empty());
    assert!(vm.inner.pending_fetch_cors.is_empty());
    assert!(vm.inner.fetch_abort_observers.is_empty());
    assert!(vm.inner.fetch_signal_back_refs.is_empty());
    assert_eq!(vm.eval("rejections").unwrap(), JsValue::Number(1.0));
    vm.eval("controller.abort()").unwrap();
    vm.tick_network();
    assert_eq!(vm.eval("rejections").unwrap(), JsValue::Number(1.0));
}
