//! Service Worker thread harness tests (WHATWG SW §4; slot
//! `#11-service-workers-vm` / D-19 PR-2).
//!
//! Each test spawns the VM `sw_thread::run_service_worker` on a worker
//! thread driven over the *exact* `ContentToSw` / `SwToContent` IPC contract
//! the shell coordinator uses (so the D-26 boa→VM spawn swap is mechanical),
//! and asserts the replies.  The matrix is densest on the DR-C
//! `respondWith` real-promise drain — the central novelty boa cannot do.

#![cfg(feature = "engine")]

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use elidex_api_sw::{
    ClientSnapshot, ClientType, ContentToSw, FrameType, LifecycleEvent, SwRequest, SwResponse,
    SwToContent, VisibilityState,
};
use elidex_ecs::EcsDom;
use elidex_net::broker::NetworkHandle;
use elidex_net::{HttpVersion, Response as NetResponse};
use elidex_plugin::{channel_pair, ClosingFlag, LocalChannel};
use elidex_script_session::SessionCore;
use elidex_storage_core::SqliteConnection;

use super::super::host::cache::CacheBackend;
use super::super::host_data::HostData;
use super::super::sw_thread::{deadline_passed, pump_lifetime, pump_response, run_service_worker};
use super::super::value::JsValue;
use super::super::Vm;
use super::tests_worker::with_service_worker_vm;

const SCRIPT_URL: &str = "https://example.com/sw.js";
const SCOPE_URL: &str = "https://example.com/";

/// Drain bound for the two NEVER-settle tests
/// (`install_wait_until_never_settles_times_out`,
/// `respond_with_never_settles_times_out_to_passthrough`).  Their verdict IS
/// the timed-out branch, and a promise that never settles cannot settle
/// sooner under load, so a short bound only shortens the wait — it cannot
/// change the verdict.  Every other test passes `None` (drain until settled;
/// rule: `.config/nextest.toml`).
const NEVER_SETTLE_PUMP_TIMEOUT: Duration = Duration::from_millis(150);

// ---------------------------------------------------------------------------
// Drain deadline predicate (`sw_thread::deadline_passed`): pure, so it is
// tested with fixed instants, not a wall clock.  It is the one check of the
// production `Some(DEFAULT_IDLE_TIMEOUT)` path, which the harness tests below
// do not take (they drain with `None`, or a short `Some` that never settles).
// ---------------------------------------------------------------------------

#[test]
fn deadline_passed_none_never_passes() {
    let t = std::time::Instant::now();
    assert!(!deadline_passed(None, t));
    assert!(!deadline_passed(None, t + Duration::from_secs(1)));
}

#[test]
fn deadline_passed_some_is_now_at_or_after_the_deadline() {
    let before = std::time::Instant::now();
    let d = before + elidex_api_sw::handle::DEFAULT_IDLE_TIMEOUT;
    assert!(!deadline_passed(Some(d), before));
    assert!(deadline_passed(Some(d), d));
    assert!(deadline_passed(Some(d), d + Duration::from_millis(1)));
}

/// A spawned SW thread + the content-side channel driving it.
struct Harness {
    content: LocalChannel<ContentToSw, SwToContent>,
    closing: ClosingFlag,
    join: Option<JoinHandle<()>>,
}

impl Harness {
    fn spawn(source: &str) -> Self {
        Self::spawn_full(source, Vec::new(), Vec::new(), None)
    }

    fn spawn_full(
        source: &str,
        clients: Vec<ClientSnapshot>,
        responses: Vec<(url::Url, Result<NetResponse, String>)>,
        pump_timeout: Option<Duration>,
    ) -> Self {
        let mode = elidex_plugin::EngineMode::BrowserCompat;
        Self::spawn_shared(
            source,
            clients,
            responses,
            pump_timeout,
            shared_conn(),
            mode,
        )
    }

    /// A realm under `engine_mode`, which the shell does not select.
    #[cfg(feature = "compat-webapi")]
    fn spawn_in(source: &str, engine_mode: elidex_plugin::EngineMode) -> Self {
        Self::spawn_shared(
            source,
            Vec::new(),
            Vec::new(),
            None,
            shared_conn(),
            engine_mode,
        )
    }

    fn spawn_shared(
        source: &str,
        clients: Vec<ClientSnapshot>,
        responses: Vec<(url::Url, Result<NetResponse, String>)>,
        pump_timeout: Option<Duration>,
        cache_conn: Arc<Mutex<SqliteConnection>>,
        engine_mode: elidex_plugin::EngineMode,
    ) -> Self {
        let (sw_ch, content_ch) = channel_pair::<SwToContent, ContentToSw>();
        let closing = ClosingFlag::default();
        let sw_closing = closing.clone();
        let source = source.to_string();
        let join = std::thread::spawn(move || {
            let script_url = url::Url::parse(SCRIPT_URL).unwrap();
            let scope = url::Url::parse(SCOPE_URL).unwrap();
            let nh = NetworkHandle::mock_with_responses(responses);
            run_service_worker(
                &source,
                &script_url,
                &scope,
                &sw_ch,
                sw_closing,
                nh,
                cache_conn,
                clients,
                pump_timeout,
                engine_mode,
            );
        });
        Harness {
            content: content_ch,
            closing,
            join: Some(join),
        }
    }

    /// Send to the SW.  ⚠ Still timing-dependent: the SW idle-exits after
    /// `DEFAULT_IDLE_TIMEOUT` between messages, so a test thread stalled that
    /// long between a reply and its next send sees a dead SW
    /// (`#11-test-harness-wallclock-verdicts`).
    fn send(&self, msg: ContentToSw) {
        self.content.send(msg).expect("SW thread alive");
    }

    /// Read the next reply, blocking until it arrives; `None` = the SW thread
    /// exited (channel disconnected).  The `recv_timeout` slice is a poll
    /// cadence, not a bound (rule + liveness: `.config/nextest.toml`).
    fn next_reply(&self) -> Option<SwToContent> {
        loop {
            match self.content.recv_timeout(Duration::from_millis(100)) {
                Ok(msg) => return Some(msg),
                Err(e) if e.is_timeout() => {}
                Err(_) => return None,
            }
        }
    }

    /// The next reply; the only failure is the SW thread exiting without one.
    fn recv(&self) -> SwToContent {
        self.next_reply()
            .expect("SW thread exited without replying")
    }

    /// Read replies until one satisfies `pred`, returning it (skips unrelated
    /// outbound messages like `SkipWaiting` that may precede the result).
    /// Fails, naming what did arrive, when the SW thread exits first or 8
    /// replies pass without a match.
    fn recv_find(&self, pred: impl Fn(&SwToContent) -> bool) -> SwToContent {
        let mut seen = Vec::new();
        for _ in 0..8 {
            let Some(msg) = self.next_reply() else {
                panic!("no matching SwToContent before the SW thread exited; got {seen:?}");
            };
            if pred(&msg) {
                return msg;
            }
            seen.push(msg);
        }
        panic!("no matching SwToContent within 8 messages; got {seen:?}");
    }

    fn shutdown(mut self) {
        let _ = self.content.send(ContentToSw::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            let _ = self.content.send(ContentToSw::Shutdown);
            let _ = join.join();
        }
    }
}

/// A fresh shared in-memory cache connection (the DR-A `Arc<Mutex<…>>`).
fn shared_conn() -> Arc<Mutex<SqliteConnection>> {
    Arc::new(Mutex::new(
        SqliteConnection::open_in_memory().expect("in-memory sqlite"),
    ))
}

/// A `GET` `FetchEvent` for `url` from client `client_id`.
fn fetch_event(url: &str, client_id: &str) -> ContentToSw {
    ContentToSw::FetchEvent {
        fetch_id: 7,
        request: Box::new(SwRequest {
            url: url::Url::parse(url).unwrap(),
            method: "GET".to_string(),
            headers: vec![("x-test".to_string(), "1".to_string())],
            body: Vec::new(),
            mode: "same-origin".to_string(),
            destination: "document".to_string(),
            integrity: None,
            redirect: "follow".to_string(),
            referrer: "about:client".to_string(),
            referrer_policy: String::new(),
            cache_mode: "default".to_string(),
            keepalive: false,
        }),
        client_id: client_id.to_string(),
        resulting_client_id: String::new(),
    }
}

fn client(id: &str, url: &str, ty: ClientType) -> ClientSnapshot {
    ClientSnapshot {
        id: id.to_string(),
        url: url.to_string(),
        client_type: ty,
        frame_type: FrameType::TopLevel,
        visibility: VisibilityState::Visible,
        focused: true,
    }
}

fn net_ok(url: &str, body: &'static str) -> (url::Url, Result<NetResponse, String>) {
    let parsed = url::Url::parse(url).unwrap();
    (
        parsed.clone(),
        Ok(NetResponse {
            status: 200,
            headers: vec![("content-type".to_string(), "text/plain".to_string())],
            body: bytes::Bytes::from_static(body.as_bytes()),
            url: parsed.clone(),
            version: HttpVersion::H1,
            url_list: vec![parsed],
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(b"From network"),
            is_redirect_tainted: false,
        }),
    )
}

fn body_string(resp: &SwResponse) -> String {
    String::from_utf8(resp.body.clone()).unwrap()
}

// ---------------------------------------------------------------------------
// Lifecycle (install / activate + waitUntil)
// ---------------------------------------------------------------------------

#[test]
fn install_no_handler_succeeds() {
    let h = Harness::spawn("// no listeners");
    h.send(ContentToSw::Install);
    assert!(matches!(
        h.recv(),
        SwToContent::LifecycleComplete {
            event: LifecycleEvent::Install,
            success: true
        }
    ));
    h.shutdown();
}

#[test]
fn install_wait_until_resolve_succeeds() {
    let h = Harness::spawn("self.oninstall = e => e.waitUntil(Promise.resolve(42));");
    h.send(ContentToSw::Install);
    assert!(matches!(
        h.recv(),
        SwToContent::LifecycleComplete { success: true, .. }
    ));
    h.shutdown();
}

#[test]
fn install_wait_until_reject_fails() {
    // The real boa-gap fix: a rejected `waitUntil` promise fails install
    // (boa stubs `waitUntil`, so this would have spuriously succeeded).
    let h = Harness::spawn("self.oninstall = e => e.waitUntil(Promise.reject(new Error('x')));");
    h.send(ContentToSw::Install);
    assert!(matches!(
        h.recv(),
        SwToContent::LifecycleComplete {
            event: LifecycleEvent::Install,
            success: false
        }
    ));
    h.shutdown();
}

#[test]
fn install_wait_until_timer_resolve_succeeds() {
    // `waitUntil` settled via a real timer (drained by the pump), not a
    // microtask — proves the pump advances timers.
    let h = Harness::spawn(
        "self.oninstall = e => e.waitUntil(new Promise(r => setTimeout(() => r(1), 5)));",
    );
    h.send(ContentToSw::Install);
    assert!(matches!(
        h.recv(),
        SwToContent::LifecycleComplete { success: true, .. }
    ));
    h.shutdown();
}

#[test]
fn install_wait_until_never_settles_times_out() {
    let h = Harness::spawn_full(
        "self.oninstall = e => e.waitUntil(new Promise(() => {}));",
        Vec::new(),
        Vec::new(),
        Some(NEVER_SETTLE_PUMP_TIMEOUT),
    );
    h.send(ContentToSw::Install);
    assert!(matches!(
        h.recv(),
        SwToContent::LifecycleComplete {
            event: LifecycleEvent::Install,
            success: false
        }
    ));
    h.shutdown();
}

/// Terminate Service Worker, step 1.4: a message that waits is discarded.
#[test]
fn a_closing_service_worker_handles_no_message() {
    let h = Harness::spawn("self.oninstall = () => {};");
    h.closing.set();
    h.send(ContentToSw::Install);
    assert!(h.next_reply().is_none());
}

#[test]
fn service_worker_waits_end_only_for_their_own_retired_client() {
    let broker = elidex_net::broker::spawn_network_process(elidex_net::NetClient::default());
    for bounded in [true, false] {
        with_service_worker_vm(|vm| {
            let (owner, handle) = broker.create_root();
            let (other, _client) = broker.create_root();
            vm.install_network_handle(std::rc::Rc::new(handle));
            other.end();
            assert!(!super::super::sw_thread::wait_ended(&vm.inner, None));
            owner.end();
            vm.eval("globalThis.calls = 0; globalThis.request = fetch('/missing'); request.then(() => calls++, () => calls++); globalThis.unrelated = new Promise(() => {});").unwrap();
            assert_eq!(vm.inner.pending_fetches.len(), 1);
            let limit = std::time::Instant::now() + Duration::from_secs(20);
            let deadline = bounded.then_some(limit);
            for name in ["request", "unrelated"] {
                let Some(JsValue::Object(promise)) = vm.get_global(name) else {
                    panic!("expected promise")
                };
                assert!(!pump_lifetime(&mut vm.inner, &[promise], deadline));
                assert!(pump_response(&mut vm.inner, promise, deadline).is_none());
            }
            assert!(!deadline_passed(Some(limit), std::time::Instant::now()));
            assert!(vm.inner.pending_fetches.is_empty());
            assert_eq!(vm.get_global("calls"), Some(JsValue::Number(0.0)));
            assert!(!vm.inner.worker_closing.is_set());
        });
    }
}

/// A pump that waits for a promise ends with the realm, long before its deadline.
#[test]
fn a_closing_service_worker_waits_for_no_promise() {
    with_service_worker_vm(|vm| {
        let JsValue::Object(promise) = vm.eval("new Promise(() => {})").unwrap() else {
            panic!("a promise");
        };
        vm.inner.worker_closing.set();
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        assert!(!pump_lifetime(&mut vm.inner, &[promise], Some(deadline)));
        assert!(pump_response(&mut vm.inner, promise, Some(deadline)).is_none());
        assert!(!deadline_passed(Some(deadline), std::time::Instant::now()));
    });
}

#[test]
fn install_throwing_handler_without_wait_until_succeeds() {
    // Spec-faithful (parity-or-better vs boa): a synchronous handler throw
    // without `waitUntil` is merely reported — install still succeeds (see the
    // `sw_thread.rs` module doc).  Boa's `dispatch_sw_event` would (non-spec) fail here.
    let h = Harness::spawn("self.oninstall = () => { throw new Error('boom'); };");
    h.send(ContentToSw::Install);
    assert!(matches!(
        h.recv(),
        SwToContent::LifecycleComplete { success: true, .. }
    ));
    h.shutdown();
}

#[test]
fn activate_wait_until_reject_fails() {
    let h = Harness::spawn("self.onactivate = e => e.waitUntil(Promise.reject(1));");
    h.send(ContentToSw::Activate);
    assert!(matches!(
        h.recv(),
        SwToContent::LifecycleComplete {
            event: LifecycleEvent::Activate,
            success: false
        }
    ));
    h.shutdown();
}

#[test]
fn wait_until_after_dispatch_throws_invalid_state() {
    // A late `waitUntil` that runs *during* the lifetime pump (dispatch flag
    // cleared, brand still alive) throws InvalidStateError rather than being
    // silently dropped — the loop snapshotted `lifetime_promises` right after
    // dispatch (SW §4.4.1 "active": the dispatch-flag half; the pending-promises
    // half is deferred `#11-sw-fetchevent-waituntil`).  A *timer* callback is
    // the genuine post-dispatch window: a microtask (`.then`) would instead run
    // inside `dispatch_script_event`'s trailing checkpoint (flag still set) and
    // be correctly accepted.  The `catch` keeps the outer `waitUntil` promise
    // fulfilled (install succeeds); the captured name is surfaced via a fetch.
    let h = Harness::spawn(
        "self.lateName = 'unset';
         self.oninstall = e => {
             e.waitUntil(new Promise(resolve => {
                 setTimeout(() => {
                     try { e.waitUntil(Promise.resolve()); self.lateName = 'no-throw'; }
                     catch (err) { self.lateName = err.name; }
                     resolve(1);
                 }, 0);
             }));
         };
         self.onfetch = e => e.respondWith(new Response(self.lateName));",
    );
    h.send(ContentToSw::Install);
    assert!(matches!(
        h.recv(),
        SwToContent::LifecycleComplete {
            event: LifecycleEvent::Install,
            success: true
        }
    ));
    h.send(fetch_event("https://example.com/x", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), "InvalidStateError");
        }
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

// ---------------------------------------------------------------------------
// respondWith (DR-C) — the densest surface
// ---------------------------------------------------------------------------

#[test]
fn respond_with_sync_response() {
    let h = Harness::spawn("self.onfetch = e => e.respondWith(new Response('sync'));");
    h.send(fetch_event("https://example.com/x", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), "sync");
            assert!(response.status_text.is_empty());
        }
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

#[test]
fn respond_with_published_body() {
    let h =
        Harness::spawn("self.onfetch=e=>{const r=new Response('sync');r.body;e.respondWith(r)};");
    h.send(fetch_event("https://example.com/x", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => assert_eq!(body_string(&response), "sync"),
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

#[test]
fn respond_with_resolved_promise() {
    // The microtask-settle path.
    let h = Harness::spawn(
        "self.onfetch = e => e.respondWith(Promise.resolve(new Response('promised')));",
    );
    h.send(fetch_event("https://example.com/x", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), "promised");
        }
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

#[test]
fn respond_with_fetch_network_path() {
    // The central proof: `respondWith(fetch(req))` resolves via the network
    // tick inside the pump (boa reads the response synchronously → a fetched
    // Response never resolves).
    let h = Harness::spawn_full(
        "self.onfetch = e => e.respondWith(fetch('https://example.com/api'));",
        Vec::new(),
        vec![net_ok("https://example.com/api", "from-network")],
        None,
    );
    h.send(fetch_event("https://example.com/page", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), "from-network");
            assert_eq!(response.status_text, "From network");
        }
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

#[test]
fn no_respond_with_passes_through() {
    let h = Harness::spawn("self.onfetch = () => { /* observe only */ };");
    h.send(fetch_event("https://example.com/x", "c1"));
    assert!(matches!(
        h.recv(),
        SwToContent::FetchPassthrough { fetch_id: 7 }
    ));
    h.shutdown();
}

#[test]
fn double_respond_with_throws_invalid_state() {
    // First `respondWith` wins; the second throws InvalidStateError (caught
    // and surfaced through the first response's body).
    let h = Harness::spawn(
        "self.onfetch = e => {
            let resolve;
            e.respondWith(new Promise(r => { resolve = r; }));
            let name = 'no-throw';
            try { e.respondWith(new Response('second')); }
            catch (err) { name = err.name; }
            resolve(new Response(name));
        };",
    );
    h.send(fetch_event("https://example.com/x", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), "InvalidStateError");
        }
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

#[test]
fn respond_with_rejected_promise_passes_through() {
    let h = Harness::spawn("self.onfetch = e => e.respondWith(Promise.reject(new Error('no')));");
    h.send(fetch_event("https://example.com/x", "c1"));
    assert!(matches!(h.recv(), SwToContent::FetchPassthrough { .. }));
    h.shutdown();
}

#[test]
fn respond_with_never_settles_times_out_to_passthrough() {
    let h = Harness::spawn_full(
        "self.onfetch = e => e.respondWith(new Promise(() => {}));",
        Vec::new(),
        Vec::new(),
        Some(NEVER_SETTLE_PUMP_TIMEOUT),
    );
    h.send(fetch_event("https://example.com/x", "c1"));
    assert!(matches!(h.recv(), SwToContent::FetchPassthrough { .. }));
    h.shutdown();
}

#[test]
fn handler_throws_before_respond_with_passes_through() {
    let h = Harness::spawn("self.onfetch = () => { throw new Error('pre'); };");
    h.send(fetch_event("https://example.com/x", "c1"));
    assert!(matches!(h.recv(), SwToContent::FetchPassthrough { .. }));
    h.shutdown();
}

#[test]
fn non_response_fulfilled_value_passes_through() {
    let h = Harness::spawn("self.onfetch = e => e.respondWith(Promise.resolve('not a response'));");
    h.send(fetch_event("https://example.com/x", "c1"));
    assert!(matches!(h.recv(), SwToContent::FetchPassthrough { .. }));
    h.shutdown();
}

#[test]
fn network_error_response_passes_through() {
    // SW §4.6.7: respondWith(Response.error()) is a network error → passthrough,
    // not a bogus status-0 response delivered to the page.
    let h = Harness::spawn("self.onfetch = e => e.respondWith(Response.error());");
    h.send(fetch_event("https://example.com/x", "c1"));
    assert!(matches!(h.recv(), SwToContent::FetchPassthrough { .. }));
    h.shutdown();
}

#[test]
fn respond_with_survives_gc_in_listener() {
    // GC-safety regression: the respondWith promise lives ONLY in the
    // fetch_event_states side-store between the native and the SW loop reading
    // it. The listener allocates heavily AFTER respondWith (forcing a GC while
    // the side-store is the sole owner), so the promise — and its Response —
    // must be marked as a root by the GC mark phase, else it is swept and the
    // fetch wrongly passes through (or the loop panics on a recycled id).
    let h = Harness::spawn(
        "self.onfetch = e => {
            e.respondWith(new Response('survived'));
            let sink = [];
            for (let i = 0; i < 200000; i++) { sink.push({ n: i }); }
            globalThis.__sink = sink.length;
        };",
    );
    h.send(fetch_event("https://example.com/x", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), "survived");
        }
        other => panic!("expected FetchResponse (promise swept by GC?), got {other:?}"),
    }
    h.shutdown();
}

// ---------------------------------------------------------------------------
// FetchEvent.request marshalling
// ---------------------------------------------------------------------------

#[test]
fn fetch_event_request_marshals_url_method_headers() {
    let h = Harness::spawn(
        "self.onfetch = e => {
            const p = FetchEvent.prototype;
            const get = Object.getOwnPropertyDescriptor(p, 'request').get;
            const request = get.call(e);
            const keys = Object.getOwnPropertyNames(p).slice(0,4).join();
            if (keys !== 'request,clientId,resultingClientId,respondWith' ||
                request !== e.request || Object.getOwnPropertyDescriptor(e,'request')) throw new Error(keys);
            Object.defineProperty(e, 'request', {value:null});
            if (get.call(e) !== request) throw new Error('request identity');
            e.respondWith(new Response(
                request.method + ' ' + request.url + ' ' + request.headers.get('x-test') +
                ' ' + e.clientId));
        };",
    );
    h.send(fetch_event("https://example.com/data?q=1", "client-9"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(
                body_string(&response),
                "GET https://example.com/data?q=1 1 client-9"
            );
        }
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

// ---------------------------------------------------------------------------
// Clients + skipWaiting
// ---------------------------------------------------------------------------

#[test]
fn clients_match_all_returns_seeded_snapshot() {
    let h = Harness::spawn_full(
        "self.onfetch = e => e.respondWith(
            clients.matchAll().then(cs => new Response(cs.map(c => c.id).join(','))));",
        vec![
            client("a", "https://example.com/a", ClientType::Window),
            client("b", "https://example.com/b", ClientType::Window),
        ],
        Vec::new(),
        None,
    );
    h.send(fetch_event("https://example.com/x", "a"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => assert_eq!(body_string(&response), "a,b"),
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

#[test]
fn client_list_message_replaces_snapshot() {
    let h = Harness::spawn_full(
        "self.onfetch = e => e.respondWith(
            clients.matchAll().then(cs => new Response(cs.map(c => c.id).join(','))));",
        vec![client("old", "https://example.com/o", ClientType::Window)],
        Vec::new(),
        None,
    );
    h.send(ContentToSw::ClientList {
        clients: vec![client("new", "https://example.com/n", ClientType::Window)],
    });
    h.send(fetch_event("https://example.com/x", "new"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => assert_eq!(body_string(&response), "new"),
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

#[test]
fn clients_get_hit_and_miss() {
    let h = Harness::spawn_full(
        "self.onfetch = e => e.respondWith(
            clients.get('hit').then(a =>
                clients.get('absent').then(b =>
                    new Response((a ? a.id : 'none') + '/' + (b ? b.id : 'none')))));",
        vec![client("hit", "https://example.com/h", ClientType::Window)],
        Vec::new(),
        None,
    );
    h.send(fetch_event("https://example.com/x", "hit"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), "hit/none");
        }
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

#[test]
fn clients_get_returns_same_object_for_same_id() {
    // NG-1: `clients.get(id)` returns the SAME object on every access — PR-2
    // minted a fresh `Client` each call; PR-3 routes `build_client_object`
    // through `intern_wrapper` (`WrapperKind::Client`, keyed by client id) so
    // the §4.2 `[SameObject]` invariant holds.
    let h = Harness::spawn_full(
        "self.onfetch = e => e.respondWith(
            Promise.all([clients.get('hit'), clients.get('hit')]).then(
                arr => new Response(String(arr[0] === arr[1]))));",
        vec![client("hit", "https://example.com/h", ClientType::Window)],
        Vec::new(),
        None,
    );
    h.send(fetch_event("https://example.com/x", "hit"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => assert_eq!(body_string(&response), "true"),
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

#[test]
fn clients_claim_emits_claim_message() {
    let h = Harness::spawn("self.onactivate = e => e.waitUntil(clients.claim());");
    h.send(ContentToSw::Activate);
    // `ClientsClaim` (queued during the handler) + `LifecycleComplete` arrive;
    // assert the claim wire signal is present.
    assert!(matches!(
        h.recv_find(|m| matches!(m, SwToContent::ClientsClaim)),
        SwToContent::ClientsClaim
    ));
    h.shutdown();
}

#[test]
fn skip_waiting_emits_skip_message() {
    let h = Harness::spawn("self.oninstall = () => { self.skipWaiting(); };");
    h.send(ContentToSw::Install);
    assert!(matches!(
        h.recv_find(|m| matches!(m, SwToContent::SkipWaiting)),
        SwToContent::SkipWaiting
    ));
    h.shutdown();
}

#[test]
fn client_post_message_routes_to_client_id() {
    // F7: the routed `client_id` is the client's own id (NOT boa's empty
    // string).
    let h = Harness::spawn_full(
        "self.onfetch = e => e.respondWith(
            clients.get('target').then(c => { c.postMessage('ping'); return new Response('ok'); }));",
        vec![client("target", "https://example.com/t", ClientType::Window)],
        Vec::new(),
        None,
    );
    h.send(fetch_event("https://example.com/x", "target"));
    match h.recv_find(|m| matches!(m, SwToContent::PostMessage { .. })) {
        SwToContent::PostMessage { client_id, data } => {
            assert_eq!(client_id, "target");
            assert_eq!(data, "\"ping\"");
        }
        other => panic!("expected PostMessage, got {other:?}"),
    }
    h.shutdown();
}

// ---------------------------------------------------------------------------
// postMessage delivery (ContentToSw::PostMessage → message event)
// ---------------------------------------------------------------------------

#[test]
fn inbound_post_message_fires_message_event() {
    // Regression pin (S5-4e contrast): the SW channel KEEPS carrying the
    // sender's origin — `ExtendableMessageEvent.origin` is spec-required
    // (Service Workers §3.1.5 `postMessage(message, options)`: "Let origin be
    // incumbentSettings's origin"), the opposite polarity of the
    // dedicated-worker port channel (HTML §9.4.4 step 7.7: origin stays "").
    let h = Harness::spawn(
        "self.__last = '';
         self.onmessage = e => { self.__last = e.origin + '|' + e.data; };
         self.onfetch = e => e.respondWith(new Response(String(self.__last)));",
    );
    h.send(ContentToSw::PostMessage {
        data: "\"hello-sw\"".to_string(),
        origin: "https://example.com".to_string(),
        client_id: "c1".to_string(),
    });
    h.send(fetch_event("https://example.com/x", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), "https://example.com|hello-sw");
        }
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

// ---------------------------------------------------------------------------
// Cache API in the SW realm — CROSS-realm visibility (F2)
// ---------------------------------------------------------------------------

#[test]
fn cache_shared_window_put_then_sw_match() {
    // Install the SAME backend connection into a window VM and the SW thread;
    // a window-realm `put` must be visible to an SW-realm `match` (asserts
    // cross-realm sharing — a same-realm round-trip would pass even with a
    // private in-memory fallback, masking a DR-A regression).
    let conn = shared_conn();
    window_put(
        conn.clone(),
        "globalThis.__out = caches.open('v1').then(c =>
            c.put(new Request('https://example.com/shared'), new Response('cross-realm'))
        ).then(() => 'done');",
    );

    let h = Harness::spawn_shared(
        "self.onfetch = e => e.respondWith(
            caches.open('v1')
                .then(c => c.match('https://example.com/shared'))
                .then(r => r ? r.text() : Promise.resolve('MISS'))
                .then(t => new Response(t)));",
        Vec::new(),
        Vec::new(),
        None,
        conn,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    h.send(fetch_event("https://example.com/x", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), "cross-realm");
        }
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

/// Run a window-realm cache script against the shared `conn` (the `put`
/// half of the cross-realm test).
fn window_put(conn: Arc<Mutex<SqliteConnection>>, script: &str) {
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    if let Some(hd) = vm.inner.host_data.as_deref_mut() {
        hd.install_cache_storage(Arc::new(CacheBackend::new(conn)));
    }
    vm.inner.navigation.current_url = url::Url::parse("https://example.com/page").unwrap();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    // SAFETY: `session` / `dom` outlive the VM (unbound below before they drop).
    #[allow(unsafe_code)]
    unsafe {
        super::super::test_helpers::bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(script).expect("window cache put evaluates");
    // `eval` drains the `.then` tail; a few extra task/microtask passes make
    // the commit robust regardless of chain depth.
    for _ in 0..20 {
        vm.inner.settle_tasks_and_reactions();
        vm.inner.drain_microtasks();
    }
    let _ = vm.eval("String(globalThis.__out)");
    vm.unbind();
    drop((session, dom));
    let _ = doc;
}

#[test]
fn handover_respond_with_cannot_resend_bytes() {
    for setup in [
        "const r=new Response('x'); self.onfetch=e=>e.respondWith(r);",
        "const r=new Response('x'); r.body; self.onfetch=e=>e.respondWith(r);",
    ] {
        let h = Harness::spawn(setup);
        for expected in ["x", ""] {
            h.send(fetch_event("https://example.com/x", "c1"));
            match h.recv() {
                SwToContent::FetchResponse { response, .. } => {
                    assert_eq!(body_string(&response), expected, "{setup}");
                }
                other => panic!("expected FetchResponse, got {other:?}"),
            }
        }
        h.shutdown();
    }
}

// ---------------------------------------------------------------------------
// A plain `=` to a name that nothing binds, in the first script
// ---------------------------------------------------------------------------

#[cfg(feature = "compat-webapi")]
const UNDECLARED: &str = "swMade = 'made';
    self.onfetch = e => e.respondWith(new Response(swMade));";

#[cfg(feature = "compat-webapi")]
#[test]
fn the_first_script_makes_the_property_of_an_undeclared_name() {
    let h = Harness::spawn(UNDECLARED);
    h.send(fetch_event("https://example.com/x", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => assert_eq!(body_string(&response), "made"),
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

#[cfg(feature = "compat-webapi")]
#[test]
fn the_first_script_of_a_core_realm_keeps_the_error() {
    let h = Harness::spawn_in(UNDECLARED, elidex_plugin::EngineMode::BrowserCore);
    match h.recv() {
        SwToContent::Error { message, .. } => assert!(message.contains("swMade"), "{message}"),
        other => panic!("expected Error, got {other:?}"),
    }
    h.shutdown();
}

#[test]
fn inactive_wait_until_converts_before_state_check() {
    with_service_worker_vm(|vm| {
        let id = super::super::host::service_worker::event::create_extendable_event(
            &mut vm.inner,
            "install",
        );
        vm.set_global("inactive", JsValue::Object(id));
        let result = vm
            .eval(
                r"
            var log = '';
            var argument = { get then() { log += 'get '; } };
            try { inactive.waitUntil.call({}, argument); } catch (e) { log += e.name + ' '; }
            try { inactive.waitUntil(); } catch (e) { log += e.name + ' '; }
            try { inactive.waitUntil(argument); } catch (e) { log += e.name; }
            log === 'TypeError TypeError get InvalidStateError'
        ",
            )
            .unwrap();
        assert_eq!(result, JsValue::Boolean(true));
    });
}

#[test]
fn reentrant_respond_with_keeps_the_inner_response() {
    let h = Harness::spawn(
        "self.onfetch = e => {
            let resolve;
            let name = 'no-throw';
            try {
                e.respondWith({ get then() {
                    e.respondWith(new Promise(r => { resolve = r; }));
                    return r => r(new Response('outer'));
                }});
            } catch (err) { name = err.name; }
            let missing = 'no-throw';
            try { e.respondWith(); } catch (err) { missing = err.name; }
            resolve(new Response(name + ' ' + missing));
        };",
    );
    h.send(fetch_event("https://example.com/x", "c1"));
    match h.recv() {
        SwToContent::FetchResponse { response, .. } => {
            assert_eq!(body_string(&response), "InvalidStateError TypeError");
        }
        other => panic!("expected FetchResponse, got {other:?}"),
    }
    h.shutdown();
}

mod encoding;
