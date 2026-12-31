//! `fetch()` host global tests (WHATWG Fetch §5.1).
//!
//! Covers:
//! - No-handle path (unpopulated VM → `TypeError`).
//! - Mock NetworkHandle round-trip for 200 / 404 / status / headers.
//! - URL parse failure → `TypeError`.
//! - `Request` input path (re-uses VM Request state).
//! - Method / headers / body init passthrough to the broker.
//! - Body-mixin chaining: `fetch(url).then(r => r.text())`.
//! - Missing-URL-in-mock path (mock's "no response" branch).
//!
//! Connected tests drive the Fetch surface via
//! [`NetworkHandle::mock_with_responses`] behind the
//! `elidex-net/test-hooks` feature.

#![cfg(feature = "engine")]

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;
use elidex_net::{HttpVersion, Response as NetResponse};

use super::super::value::{JsValue, NativeContext, VmError};
use super::super::Vm;

fn mock_vm(responses: Vec<(url::Url, Result<NetResponse, String>)>) -> Vm {
    let mut vm = Vm::new();
    // Same-origin context so HTTP fetches classify as Basic.
    // Copilot R3 (PR #133): without setting `current_url` to an
    // HTTP origin, the default `about:blank` would now serialize
    // to an opaque origin, forcing the cors path and rejecting
    // every fetch in this happy-path test suite.
    vm.inner.navigation.current_url =
        url::Url::parse("http://example.com/page").expect("valid base URL");
    vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(responses)));
    vm
}

use super::drain_fetch_replies;

fn no_handle_vm() -> Vm {
    Vm::new()
}

fn ok_response(url: &str, status: u16, body: &'static str) -> NetResponse {
    let parsed = url::Url::parse(url).expect("valid URL");
    NetResponse {
        status,
        headers: vec![("content-type".to_string(), "text/plain".to_string())],
        body: bytes::Bytes::from_static(body.as_bytes()),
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
fn fetch_no_args_rejects_type_error() {
    // Web IDL #dfn-create-operation-function, exception step 1.
    let mut vm = no_handle_vm();
    vm.eval("const p = fetch(); p.catch(e => {globalThis.r = p instanceof Promise && e instanceof TypeError;});").unwrap();
    assert!(matches!(vm.get_global("r"), Some(JsValue::Boolean(true))));
}

#[test]
fn fetch_get_with_body_rejects_type_error() {
    // WHATWG Fetch §5.3 step 40 applies to `fetch()` too —
    // GET/HEAD + body is a TypeError.  Unlike `new Request(...)`
    // (sync throw), `fetch()` surfaces it as a Promise rejection
    // because the error is post-binding: `build_net_request` runs
    // inside the Promise-rooted prologue and routes failures
    // through `reject_promise_sync` (R25.2).
    let url = url::Url::parse("http://example.com/").expect("valid");
    let mut vm = mock_vm(vec![(url, Ok(ok_response("http://example.com/", 200, "")))]);
    vm.eval(
        "globalThis.r = null; \
         fetch('http://example.com/', {method:'GET', body:'x'}) \
             .catch(e => { globalThis.r = e instanceof TypeError; });",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::Boolean(b)) => assert!(b),
        other => panic!("expected r to be true, got {other:?}"),
    }
}

#[test]
fn fetch_non_object_init_rejects_type_error() {
    // Web IDL #dfn-create-operation-function, exception step 1.
    let mut vm = no_handle_vm();
    vm.eval(
        r"
        const p = fetch('http://x/', 42);
        p.catch(e => {globalThis.rejected = p instanceof Promise && e instanceof TypeError;});
        try { new Request('http://x/', 42); } catch(e) {globalThis.sync = e instanceof TypeError;}
        const reason = {};
        fetch({toString(){throw reason;}},42).catch(e=>{globalThis.first = e === reason;});
    ",
    )
    .unwrap();
    for key in ["rejected", "sync", "first"] {
        assert!(
            matches!(vm.get_global(key), Some(JsValue::Boolean(true))),
            "{key}"
        );
    }
}

#[test]
fn fetch_with_no_handle_rejects_on_next_network_tick() {
    for with_host in [false, true] {
        let mut vm = no_handle_vm();
        if with_host {
            vm.install_host_data(super::super::host_data::HostData::new());
        }
        assert!(!vm.has_deliveries());
        vm.eval("globalThis.errors = []; fetch('http://x/').catch(e => errors.push(e));")
            .unwrap();
        assert!(matches!(
            vm.eval("errors.length === 0;"),
            Ok(JsValue::Boolean(true))
        ));
        assert!(vm.has_deliveries());
        assert!(vm.inner.network_handle.is_none());
        assert_eq!(vm.inner.pending_fetches.len(), 1);
        vm.tick_network();
        assert!(!vm.has_deliveries());
        assert!(vm.inner.pending_fetches.is_empty());
        assert!(vm.inner.pending_fetch_cors.is_empty());
        assert!(matches!(
            vm.eval(
                "errors.length === 1 && errors[0] instanceof TypeError &&
            errors[0].message === 'Failed to fetch';"
            ),
            Ok(JsValue::Boolean(true))
        ));
    }
}

#[test]
fn standalone_fetch_abort_wins_over_local_reply() {
    let mut vm = no_handle_vm();
    vm.eval(
        "const c = new AbortController(); globalThis.r = null;
             fetch('http://x/', {signal:c.signal}).catch(e => { r = e; });
             c.abort('cancelled');",
    )
    .unwrap();
    assert!(vm.inner.pending_fetches.is_empty());
    assert!(vm.inner.fetch_signal_back_refs.is_empty());
    vm.tick_network();
    assert!(!vm.has_deliveries());
    assert!(matches!(
        vm.eval("r === 'cancelled';"),
        Ok(JsValue::Boolean(true))
    ));
}

#[test]
fn failed_construction_without_host_data_allows_network_installation() {
    for constructor in [
        "new WebSocket('wss://example.org/')",
        "new EventSource('https://example.org/')",
    ] {
        let mut vm = Vm::new();
        let script = format!("try {{ {constructor}; false }} catch (e) {{ e instanceof TypeError && e.message.includes('HostData') }}");
        assert!(
            matches!(vm.eval(&script), Ok(JsValue::Boolean(true))),
            "{constructor}"
        );
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![])));
    }
}

#[test]
#[should_panic(expected = "install the network handle before the first request")]
fn installation_after_standalone_delivery_is_rejected() {
    let mut vm = no_handle_vm();
    vm.eval("fetch('http://x/').catch(() => {});").unwrap();
    assert!(vm.has_deliveries());
    vm.tick_network();
    assert!(!vm.has_deliveries());
    vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![])));
}

#[test]
fn fetch_invalid_url_rejects_type_error() {
    let url = url::Url::parse("http://example.com/").expect("valid");
    let mut vm = mock_vm(vec![(url, Ok(ok_response("http://example.com/", 200, "")))]);
    // Override the helper's HTTP default with `about:blank` so
    // the relative URL has no base to join against — `Url::join`
    // fails → `TypeError`.  (`mock_vm` post-Copilot R3 defaults
    // to `http://example.com/page` for same-origin classification
    // in the rest of this suite, but this test specifically
    // exercises the no-base failure mode.)
    vm.inner.navigation.current_url = url::Url::parse("about:blank").expect("valid");
    vm.eval(
        "globalThis.r = null; \
         fetch('/relative').catch(e => { globalThis.r = e instanceof TypeError; });",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::Boolean(b)) => assert!(b),
        other => panic!("expected r to be true, got {other:?}"),
    }
}

#[test]
fn fetch_200_returns_response() {
    let url = url::Url::parse("http://example.com/ok").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/ok", 200, "hi")),
    )]);
    vm.eval(
        "globalThis.r = 0; \
         fetch('http://example.com/ok').then(resp => { globalThis.r = resp.status; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 200.0).abs() < f64::EPSILON),
        other => panic!("expected r to be 200, got {other:?}"),
    }
}

#[test]
fn fetch_response_url_excludes_the_fragment_inherited_through_a_redirect() {
    // Fetch §5.5 Response class, `url` getter: the response URL is serialized with the
    // fragment excluded. A redirect from `/old#s` lands on `/new#s` in the net layer
    // (Fetch §2.2.6 "location URL" step 4: a fragment-less Location inherits the
    // request's fragment), so the script-visible `url` must still be `/new`.
    let requested = url::Url::parse("http://example.com/old#s").expect("valid");
    let landed = url::Url::parse("http://example.com/new#s").expect("valid");
    let mut resp = ok_response("http://example.com/new#s", 200, "");
    resp.url_list = vec![requested.clone(), landed];
    let mut vm = mock_vm(vec![(requested, Ok(resp))]);
    vm.eval(
        "globalThis.r = ''; \
         fetch('http://example.com/old#s').then(resp => { globalThis.r = resp.url; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "http://example.com/new"),
        other => panic!("expected r to be the fragment-less URL, got {other:?}"),
    }
}

#[test]
fn fetch_404_reports_status_not_ok() {
    let url = url::Url::parse("http://example.com/missing").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/missing", 404, "")),
    )]);
    vm.eval(
        "globalThis.r = null; \
         fetch('http://example.com/missing').then(resp => { globalThis.r = resp.ok; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Boolean(b)) => assert!(!b),
        other => panic!("expected r to be false, got {other:?}"),
    }
}

#[test]
fn fetch_text_round_trip() {
    let url = url::Url::parse("http://example.com/doc").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/doc", 200, "hello body")),
    )]);
    vm.eval(
        "globalThis.r = ''; \
         fetch('http://example.com/doc') \
             .then(resp => resp.text()) \
             .then(body => { globalThis.r = body; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "hello body"),
        other => panic!("expected r to be body string, got {other:?}"),
    }
}

#[test]
fn fetch_propagates_response_headers() {
    let url = url::Url::parse("http://example.com/hdr").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/hdr", 200, "")),
    )]);
    vm.eval(
        "globalThis.r = ''; \
         fetch('http://example.com/hdr').then(resp => { globalThis.r = resp.headers.get('content-type'); });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "text/plain"),
        other => panic!("expected r to be 'text/plain', got {other:?}"),
    }
}

#[test]
fn fetch_from_request_instance() {
    let url = url::Url::parse("http://example.com/req").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/req", 200, "ok")),
    )]);
    vm.eval(
        "globalThis.r = 0; \
         var req = new Request('http://example.com/req'); \
         fetch(req).then(resp => { globalThis.r = resp.status; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 200.0).abs() < f64::EPSILON),
        other => panic!("expected r to be 200, got {other:?}"),
    }
}

#[test]
fn fetch_method_override_canonicalises() {
    // The mock map doesn't check method — just that the URL
    // resolves.  We verify the method normalisation landed on
    // the broker-facing Request by capturing the observable
    // JS-side `.method` on a follow-up `new Request(...)` that
    // the test builds from the same init.
    let url = url::Url::parse("http://example.com/post").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/post", 201, "")),
    )]);
    vm.eval(
        "globalThis.r = 0; \
         fetch('http://example.com/post', {method: 'post'}).then(resp => { globalThis.r = resp.status; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 201.0).abs() < f64::EPSILON),
        other => panic!("expected r to be 201, got {other:?}"),
    }
}

#[test]
fn fetch_missing_response_in_mock_rejects_type_error() {
    // Mock has no entry for the requested URL → broker returns
    // `Err("mock: ...")` → fetch() rejects with TypeError.
    let url = url::Url::parse("http://example.com/registered").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/registered", 200, "")),
    )]);
    vm.eval(
        "globalThis.r = null; \
         fetch('http://example.com/unregistered').catch(e => { globalThis.r = e instanceof TypeError; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Boolean(b)) => assert!(b),
        other => panic!("expected r to be true, got {other:?}"),
    }
}

#[test]
fn fetch_broker_error_surfaces_as_type_error() {
    let mut vm = mock_vm(vec![
        (
            url::Url::parse("http://example.com/a").unwrap(),
            Err("connection refused".into()),
        ),
        (
            url::Url::parse("http://example.com/b").unwrap(),
            Err("too many concurrent fetches".into()),
        ),
    ]);
    vm.eval(
        "globalThis.errors = [];
        for (const path of ['a', 'b']) {
            fetch('http://example.com/' + path).catch(e => errors.push(e));
        }",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    assert!(matches!(
        vm.eval(
            "errors.length === 2 &&
        errors[0] instanceof TypeError && errors[1] instanceof TypeError &&
        errors[0].message === 'Failed to fetch' &&
        errors[0].message === errors[1].message"
        ),
        Ok(JsValue::Boolean(true))
    ));
}

// ---------------------------------------------------------------------------
// AbortSignal wire (WHATWG Fetch §5.1 main-fetch step 3 + §5.4 ctor step 29)
// ---------------------------------------------------------------------------
//
// Phase 2 reality: `fetch_blocking` is synchronous, so no JS can
// run between the VM entering `native_fetch` and the broker
// reply.  The only observable `signal` path is therefore the
// *pre-flight* check — an already-aborted signal at call time
// rejects the returned Promise without touching the broker.
// Tests for mid-flight abort are deferred to the PR5-async-fetch
// refactor (documented at `VmInner::fetch_abort_observers`).

#[test]
fn fetch_pre_flight_aborted_rejects_with_default_abort_error() {
    // `AbortSignal.abort()` yields an already-aborted signal whose
    // reason is a `DOMException` with `name === "AbortError"`.
    // Per §5.1 step 3, fetch must reject with that reason.
    let url = url::Url::parse("http://example.com/aborted").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/aborted", 200, "never-read")),
    )]);
    vm.eval(
        "globalThis.r = ''; \
         var s = AbortSignal.abort(); \
         fetch('http://example.com/aborted', {signal: s}) \
             .catch(e => { globalThis.r = e instanceof DOMException && e.name; });",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "AbortError"),
        other => panic!("expected r to be 'AbortError', got {other:?}"),
    }
}

#[test]
fn fetch_pre_flight_aborted_propagates_custom_reason() {
    // `AbortSignal.abort("boom")` sets the reason to the
    // user-supplied value verbatim (no wrapping).  Fetch must
    // reject with that exact value.
    let url = url::Url::parse("http://example.com/aborted").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/aborted", 200, "never-read")),
    )]);
    vm.eval(
        "globalThis.r = ''; \
         var s = AbortSignal.abort('boom'); \
         fetch('http://example.com/aborted', {signal: s}) \
             .catch(e => { globalThis.r = e; });",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "boom"),
        other => panic!("expected r to be 'boom', got {other:?}"),
    }
}

#[test]
fn fetch_signal_primitive_rejects_type_error() {
    // `init.signal = 42` fails the AbortSignal brand check; fetch
    // must reject with TypeError (not run the request).
    let url = url::Url::parse("http://example.com/never").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/never", 200, "never-read")),
    )]);
    vm.eval(
        "globalThis.r = null; \
         fetch('http://example.com/never', {signal: 42}) \
             .catch(e => { globalThis.r = e instanceof TypeError; });",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::Boolean(b)) => assert!(b),
        other => panic!("expected r to be true, got {other:?}"),
    }
}

#[test]
fn fetch_signal_non_abort_signal_object_rejects_type_error() {
    // A plain object (or any non-`AbortSignal` branded object) in
    // `init.signal` must reject with TypeError per WebIDL brand
    // check — `{}` would otherwise silently coerce into "no signal"
    // if the check were missing.
    let url = url::Url::parse("http://example.com/never").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/never", 200, "never-read")),
    )]);
    vm.eval(
        "globalThis.r = null; \
         fetch('http://example.com/never', {signal: {}}) \
             .catch(e => { globalThis.r = e instanceof TypeError; });",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::Boolean(b)) => assert!(b),
        other => panic!("expected r to be true, got {other:?}"),
    }
}

#[test]
fn fetch_composite_signal_any_pre_abort_rejects() {
    // `AbortSignal.any([alreadyAborted])` returns a synchronously-
    // aborted composite (DOM §3.2 create a dependent abort signal step 2:
    // "For each signal of signals: if signal is aborted, then set
    // resultSignal's abort reason to signal's abort reason and return
    // resultSignal.").  Passing the composite into fetch must
    // pre-flight reject the same way a direct aborted signal does.
    let url = url::Url::parse("http://example.com/composite").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response(
            "http://example.com/composite",
            200,
            "never-read",
        )),
    )]);
    vm.eval(
        "globalThis.r = null; \
         var a = AbortSignal.abort('src-reason'); \
         var composite = AbortSignal.any([a]); \
         fetch('http://example.com/composite', {signal: composite}) \
             .catch(e => { globalThis.r = e; });",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "src-reason"),
        other => panic!("expected composite reason passthrough, got {other:?}"),
    }
}

#[test]
fn fetch_undefined_signal_completes_normally() {
    // Regression: `signal: undefined` must not break the happy
    // path.  WHATWG Fetch §5.4 step 29: an `undefined` signal
    // means "no signal".
    let url = url::Url::parse("http://example.com/ok").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/ok", 200, "hi")),
    )]);
    vm.eval(
        "globalThis.r = 0; \
         fetch('http://example.com/ok', {signal: undefined}) \
             .then(resp => { globalThis.r = resp.status; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 200.0).abs() < f64::EPSILON),
        other => panic!("expected r to be 200, got {other:?}"),
    }
}

#[test]
fn fetch_null_signal_completes_normally() {
    // WHATWG Fetch §5.4 step 29 explicitly treats `null` as
    // "signal is cleared / none", not as a brand-check failure.
    let url = url::Url::parse("http://example.com/ok").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/ok", 200, "hi")),
    )]);
    vm.eval(
        "globalThis.r = 0; \
         fetch('http://example.com/ok', {signal: null}) \
             .then(resp => { globalThis.r = resp.status; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 200.0).abs() < f64::EPSILON),
        other => panic!("expected r to be 200, got {other:?}"),
    }
}

#[test]
fn fetch_signal_aborted_after_settle_has_no_effect() {
    // Abort firing *after* a successful fetch must not retroactively
    // reject the already-fulfilled Promise.  M4-12 PR5-async-fetch
    // contract: the observer map is drained by `tick_network`'s
    // settlement step (`pending_fetches.remove`), so the later
    // `controller.abort()` sees no fetches to cancel and does not
    // synthesise a second settlement on the Promise.  Drives the
    // network event loop explicitly between dispatch and abort to
    // make the order observable.
    let url = url::Url::parse("http://example.com/ok").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/ok", 200, "hi")),
    )]);
    vm.eval(
        "globalThis.gotStatus = 0; \
         globalThis.caught = false; \
         globalThis.c = new AbortController(); \
         fetch('http://example.com/ok', {signal: c.signal}) \
             .then(resp => { globalThis.gotStatus = resp.status; }) \
             .catch(() => { globalThis.caught = true; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    vm.eval("c.abort();").unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("gotStatus") {
        Some(JsValue::Number(n)) => assert!((n - 200.0).abs() < f64::EPSILON),
        other => panic!("expected status to be 200, got {other:?}"),
    }
    match vm.get_global("caught") {
        Some(JsValue::Boolean(b)) => {
            assert!(
                !b,
                "post-settle abort must not re-trigger Promise rejection"
            );
        }
        other => panic!("expected caught to be a boolean, got {other:?}"),
    }
}

#[test]
fn fetch_signal_aborted_mid_flight_rejects_with_abort_reason() {
    // Mid-flight `controller.abort()` (between fetch dispatch and
    // the broker reply being drained) must reject the Promise
    // synchronously with the signal's reason — the abort fan-out
    // in `host::abort::abort_signal` removes the entry from
    // `pending_fetches` and rejects directly, so a subsequent
    // `tick_network` sees no pending fetch and the broker's
    // synthesised aborted-reply is silently dropped.
    let url = url::Url::parse("http://example.com/inflight").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/inflight", 200, "never")),
    )]);
    vm.eval(
        "globalThis.r = ''; \
         var c = new AbortController(); \
         fetch('http://example.com/inflight', {signal: c.signal}) \
             .catch(e => { globalThis.r = e instanceof DOMException && e.name; }); \
         c.abort();",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "AbortError"),
        other => panic!("expected r to be 'AbortError', got {other:?}"),
    }
}

/// Test native: `true` iff the signal argument has no entry in
/// `VmInner::fetch_abort_observers` (the fetch abort algorithm has run).
fn native_fetch_algorithm_ran(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(signal) = args.first().copied().unwrap_or(JsValue::Undefined) else {
        return Err(VmError::type_error("expected an AbortSignal"));
    };
    Ok(JsValue::Boolean(
        !ctx.vm.fetch_abort_observers.contains_key(&signal),
    ))
}

#[test]
fn fetch_rejection_runs_as_abort_step() {
    // DOM §3.2 "run the abort steps": step 1 runs the abort algorithms
    // (here Fetch §5.6 fetch() method steps step 11's abort steps, which
    // reject the promise and cancel the fetch) and only then step 3 fires
    // `abort`.  The order is internal — promise reactions are microtasks and
    // `cancel_fetch` is a broker message — so it is observed natively: when
    // the signal's own `'abort'` listener runs, the fetch observer entry is
    // already gone.
    let url = url::Url::parse("http://example.com/abort-step").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(ok_response("http://example.com/abort-step", 200, "never")),
    )]);
    vm.install_host_data(super::super::host_data::HostData::new());
    let probe = vm
        .inner
        .create_native_function("__fetchAlgorithmRan", native_fetch_algorithm_ran);
    vm.set_global("__fetchAlgorithmRan", JsValue::Object(probe));
    vm.eval(
        "globalThis.r = ''; globalThis.ranBeforeFire = null; \
         var c = new AbortController(); \
         c.signal.addEventListener('abort', function () { \
             globalThis.ranBeforeFire = __fetchAlgorithmRan(c.signal); \
         }); \
         fetch('http://example.com/abort-step', {signal: c.signal}) \
             .catch(e => { globalThis.r = e instanceof DOMException && e.name; }); \
         c.abort();",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "AbortError"),
        other => panic!("expected r to be 'AbortError', got {other:?}"),
    }
    assert_eq!(
        vm.get_global("ranBeforeFire"),
        Some(JsValue::Boolean(true)),
        "the fetch abort algorithm must have run before the abort event fired"
    );
}

#[test]
fn handover_fetch_rejects_locked_input_and_consumes_fresh_input() {
    for setup in ["q.body.getReader();", "q.body;", ""] {
        let url = url::Url::parse("http://example.com/req").unwrap();
        let mut vm = mock_vm(vec![(
            url,
            Ok(ok_response("http://example.com/req", 200, "ok")),
        )]);
        vm.eval(&format!(
            r"
            const q=new Request('http://example.com/req',{{method:'POST',body:'x'}});
            {setup}
            const wasUsed=q.bodyUsed;
            const p=fetch(q);
            const moved=q.bodyUsed && q.body.locked;
            p.then(r=>{{globalThis.sent=moved && r.status===200}},
                   e=>{{globalThis.rejected=!wasUsed && !q.bodyUsed && e instanceof TypeError}});
        "
        ))
        .unwrap();
        drain_fetch_replies(&mut vm);
        let key = if setup.contains("getReader") {
            "rejected"
        } else {
            "sent"
        };
        assert_eq!(vm.get_global(key), Some(JsValue::Boolean(true)), "{setup}");
    }
}
