//! Dedicated Web Worker tests (slot `#11-web-workers-vm`, PR-A).
//!
//! Two layers:
//! 1. Direct worker-VM assertions (no thread / no network) — worker globals,
//!    `self.onmessage` / `addEventListener` delivery via
//!    `dispatch_worker_message`, and `close()` / `postMessage` state.
//! 2. Thread-level round-trip + close via `elidex_api_workers::spawn_worker` +
//!    `run_worker_with_source` (the post-fetch runtime-harness seam).

#![cfg(feature = "engine")]
// Worker VMs are bound via the `unsafe` `Vm::bind_worker` raw-pointer contract
// (identical to `Vm::bind`); the binding is scoped to each test's locals.
#![allow(unsafe_code)]

use std::rc::Rc;
use std::time::Duration;

use elidex_api_workers::{spawn_worker, WorkerToParent};
use elidex_ecs::{EcsDom, Entity};
use elidex_net::broker::NetworkHandle;
use elidex_net::{CredentialsMode, HttpVersion, Response as NetResponse};
use elidex_script_session::{SessionCore, TargetOrigin};
use url::Url;

use super::super::host_data::HostData;
use super::super::value::JsValue;
use super::super::worker_thread::{run_worker, run_worker_with_source};
use super::super::Vm;

pub(super) const WORKER_URL: &str = "https://example.com/app/worker.js";

/// Bind `vm` (a worker-mode VM) against `session` / `dom`. The caller must keep
/// both alive and untouched for the VM's lifetime (raw-pointer aliasing
/// contract — see [`Vm::bind_worker`]).
#[allow(unsafe_code)]
pub(super) unsafe fn bind_worker_vm(
    vm: &mut Vm,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    doc: Entity,
) {
    if vm.host_data().is_none() {
        vm.install_host_data(HostData::new());
    }
    unsafe {
        vm.bind_worker(std::ptr::from_mut(session), std::ptr::from_mut(dom), doc);
    }
}

pub(super) fn eval_str_on(vm: &mut Vm, src: &str) -> String {
    match vm.eval(src).expect("eval succeeds") {
        JsValue::String(sid) => vm.get_string(sid),
        other => panic!("expected string, got {other:?}"),
    }
}

pub(super) fn eval_bool_on(vm: &mut Vm, src: &str) -> bool {
    match vm.eval(src).expect("eval succeeds") {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?}"),
    }
}

/// Receive the next `WorkerToParent`, blocking until it arrives; `None` = the
/// worker thread exited (`TryRecvError::Disconnected`) without sending one.
/// The sleep is a poll cadence, not a bound (rule + liveness:
/// `.config/nextest.toml`).
fn recv_next(handle: &elidex_api_workers::WorkerHandle) -> Option<WorkerToParent> {
    loop {
        match handle.try_recv() {
            Ok(msg) => return Some(msg),
            Err(crossbeam_channel::TryRecvError::Empty) => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(crossbeam_channel::TryRecvError::Disconnected) => return None,
        }
    }
}

/// Run `f` against a bound dedicated-worker VM. `session` / `dom` are declared
/// **before** `vm`, and `vm` is dropped first, satisfying the `Vm::bind_worker`
/// safety contract (the pointed-to `SessionCore` / `EcsDom` must outlive the
/// bound VM). `secure` is the creator-inherited `isSecureContext` flag.
pub(super) fn with_worker_vm<F, R>(name: &str, url: &str, secure: bool, f: F) -> R
where
    F: FnOnce(&mut Vm) -> R,
{
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new_worker(
        name.to_string(),
        Url::parse(url).unwrap(),
        secure,
        CredentialsMode::SameOrigin,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    unsafe { bind_worker_vm(&mut vm, &mut session, &mut dom, doc) };
    let result = f(&mut vm);
    // `vm` (whose `HostData` holds raw pointers into `session` / `dom`) drops
    // first, while both are still live.
    drop(vm);
    drop(session);
    drop(dom);
    result
}

/// Run `f` against a bound service-worker VM. As [`with_worker_vm`], `vm` is
/// dropped before `session` and `dom`.
pub(super) fn with_service_worker_vm<R>(f: impl FnOnce(&mut Vm) -> R) -> R {
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new_service_worker(
        Url::parse("https://example.com/").unwrap(),
        Url::parse("https://example.com/sw.js").unwrap(),
        true,
        CredentialsMode::SameOrigin,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    // SAFETY: `session` and `dom` outlive `vm`, which is dropped first.
    unsafe { bind_worker_vm(&mut vm, &mut session, &mut dom, doc) };
    let result = f(&mut vm);
    drop(vm);
    result
}

// ---------------------------------------------------------------------------
// Worker global scope
// ---------------------------------------------------------------------------

#[test]
fn grouping_interfaces_are_window_only() {
    const ABSENT: &str = "['CSSGroupingRule','CSSConditionRule','CSSMediaRule','CSSSupportsRule','MediaList'].every(k=>!(k in globalThis))";
    with_worker_vm("", WORKER_URL, true, |vm| assert!(eval_bool_on(vm, ABSENT)));
    with_service_worker_vm(|vm| assert!(eval_bool_on(vm, ABSENT)));
}

#[test]
fn worker_self_is_global() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert!(eval_bool_on(vm, "self === globalThis"));
        assert!(eval_bool_on(vm, "typeof self.postMessage === 'function'"));
        assert!(eval_bool_on(vm, "typeof self.close === 'function'"));
        assert!(eval_bool_on(
            vm,
            "typeof self.addEventListener === 'function'"
        ));
    });
}

/// C1-pre G1: `Range` is installed in every scope (pre-existing
/// over-exposure, slot `#11-worker-scope-exposes-window-only-interfaces`) and
/// a worker VM binds an internal Document entity, so `new Range()` reaches it.
/// The wrapper must not panic and must carry no Document members.
const RANGE_CONTAINER_PROBE: &str = "\
var x = new Range().startContainer; \
[typeof x, typeof x.createElement, 'cookie' in x].join('|')";

#[test]
fn worker_range_start_container_is_not_a_document() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert_eq!(
            eval_str_on(vm, RANGE_CONTAINER_PROBE),
            "object|undefined|false"
        );
    });
}

#[test]
fn service_worker_range_start_container_is_not_a_document() {
    with_service_worker_vm(|vm| {
        assert_eq!(
            eval_str_on(vm, RANGE_CONTAINER_PROBE),
            "object|undefined|false"
        );
    });
}

#[test]
fn worker_has_no_document_or_window() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert!(eval_bool_on(vm, "typeof document === 'undefined'"));
        assert!(eval_bool_on(vm, "typeof window === 'undefined'"));
    });
}

/// Web IDL §3.8 puts a `[Global]` interface's own regular members on the object:
/// those of `DedicatedWorkerGlobalScope` are own properties, those of
/// `WorkerGlobalScope` stay on its prototype.
#[test]
fn worker_handler_attributes_are_split_by_interface() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert!(eval_bool_on(
            vm,
            "typeof document === 'undefined' && !('document' in globalThis)"
        ));
        assert!(eval_bool_on(
            vm,
            "['onmessage', 'onmessageerror'].every(k => {
                 var d = Object.getOwnPropertyDescriptor(self, k);
                 return d !== undefined && d.enumerable && d.configurable;
             })"
        ));
        assert!(eval_bool_on(
            vm,
            "['onerror', 'onlanguagechange', 'onoffline', 'ononline', 'onrejectionhandled',
              'onunhandledrejection'].every(
                 k => k in self && Object.getOwnPropertyDescriptor(self, k) === undefined)"
        ));
    });
}

#[test]
fn service_worker_handler_attributes_are_own() {
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new_service_worker(
        Url::parse("https://example.com/").unwrap(),
        Url::parse("https://example.com/sw.js").unwrap(),
        true,
        CredentialsMode::SameOrigin,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    unsafe { bind_worker_vm(&mut vm, &mut session, &mut dom, doc) };
    assert!(eval_bool_on(
        &mut vm,
        "['oninstall', 'onactivate', 'onfetch', 'onmessage'].every(
             k => Object.getOwnPropertyDescriptor(self, k) !== undefined)"
    ));
    drop(vm);
    drop(session);
    drop(dom);
}

/// T-37 (T3 memo §6.1): a service worker VM has no active document, and its
/// global's handlers still have a target (HTML §8.1.8.1 *determine the target of an
/// event handler* step 1 returns before step 3 asks for one).
#[test]
fn service_worker_global_handler_reads_back() {
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new_service_worker(
        Url::parse("https://example.com/").unwrap(),
        Url::parse("https://example.com/sw.js").unwrap(),
        true,
        CredentialsMode::SameOrigin,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    unsafe { bind_worker_vm(&mut vm, &mut session, &mut dom, doc) };
    assert!(eval_bool_on(
        &mut vm,
        "var f = function () {}; self.onfetch = f; self.onfetch === f"
    ));
    drop(vm);
    drop(session);
    drop(dom);
}

#[test]
fn worker_name_and_location_and_navigator() {
    with_worker_vm("my-worker", WORKER_URL, true, |vm| {
        assert_eq!(eval_str_on(vm, "self.name"), "my-worker");
        assert_eq!(eval_str_on(vm, "self.location.href"), WORKER_URL);
        assert_eq!(eval_str_on(vm, "self.location.protocol"), "https:");
        assert_eq!(eval_str_on(vm, "self.location.toString()"), WORKER_URL);
        assert!(eval_bool_on(
            vm,
            "typeof self.navigator.userAgent === 'string'"
        ));
        assert!(eval_bool_on(vm, "self.isSecureContext === true"));
    });
}

#[test]
fn worker_navigator_realm_scoping_omits_navigator_only_members() {
    // WHATWG HTML §10.3.2: `WorkerNavigator` includes ONLY NavigatorID
    // (§8.10.1.1), NavigatorLanguage (§8.10.1.2), NavigatorOnLine (§8.10.1.3),
    // and NavigatorConcurrentHardware (§10.2.7). The `Navigator`-only mixins
    // NavigatorCookies / NavigatorPlugins and the `[Exposed=Window]` NavigatorID
    // members must NOT leak into the worker realm.
    with_worker_vm("", WORKER_URL, true, |vm| {
        // Shared NavigatorID member present (appCodeName, both realms).
        assert_eq!(eval_str_on(vm, "self.navigator.appCodeName"), "Mozilla");
        // Included mixins present.
        assert!(eval_bool_on(vm, "self.navigator.onLine === true"));
        assert!(eval_bool_on(
            vm,
            "typeof self.navigator.hardwareConcurrency === 'number'"
        ));
        // NavigatorCookies — Navigator-only.
        assert!(eval_bool_on(
            vm,
            "typeof self.navigator.cookieEnabled === 'undefined'"
        ));
        // NavigatorPlugins — Navigator-only.
        assert!(eval_bool_on(
            vm,
            "typeof self.navigator.plugins === 'undefined'"
        ));
        assert!(eval_bool_on(
            vm,
            "typeof self.navigator.mimeTypes === 'undefined'"
        ));
        assert!(eval_bool_on(
            vm,
            "typeof self.navigator.javaEnabled === 'undefined'"
        ));
        assert!(eval_bool_on(
            vm,
            "typeof self.navigator.pdfViewerEnabled === 'undefined'"
        ));
        // `[Exposed=Window]` NavigatorID members.
        assert!(eval_bool_on(
            vm,
            "typeof self.navigator.productSub === 'undefined'"
        ));
        assert!(eval_bool_on(
            vm,
            "typeof self.navigator.vendor === 'undefined'"
        ));
        assert!(eval_bool_on(
            vm,
            "typeof self.navigator.vendorSub === 'undefined'"
        ));
    });
}

#[test]
fn worker_is_secure_context_inherits_from_creator_not_script_url() {
    // The flag is threaded from the creator, NOT derived from the worker script
    // URL (WHATWG HTML §8.1.3.5). An https script URL with a non-secure creator
    // reads `false`; a secure creator reads `true` regardless of the URL.
    with_worker_vm("", WORKER_URL, false, |vm| {
        assert!(eval_bool_on(vm, "self.isSecureContext === false"));
    });
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert!(eval_bool_on(vm, "self.isSecureContext === true"));
    });
}

// ---------------------------------------------------------------------------
// Inbound message delivery (dispatch_worker_message)
// ---------------------------------------------------------------------------

#[test]
fn onmessage_handler_receives_data_and_empty_origin() {
    // The dedicated-worker loop (`worker_thread.rs`) passes `origin = ""`:
    // the *message port post message steps* (WHATWG HTML §9.4.4, step 7.7)
    // initialize only `data` + `ports`, and `Worker.postMessage` delegates to
    // the port (§10.2.6.3) — `MessageEvent.origin` keeps its `""` default.
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.eval(
            "globalThis.got = null; globalThis.gotOrigin = null;
             self.onmessage = function(e) { globalThis.got = e.data; globalThis.gotOrigin = e.origin; };",
        )
        .unwrap();
        vm.inner.dispatch_worker_message("\"hello\"", "");

        assert_eq!(eval_str_on(vm, "globalThis.got"), "hello");
        assert_eq!(eval_str_on(vm, "globalThis.gotOrigin"), "");
    });
}

#[test]
fn add_event_listener_message_receives_in_order() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.eval(
            "globalThis.rx = [];
             self.addEventListener('message', function(e) { globalThis.rx.push(e.data); });",
        )
        .unwrap();
        vm.inner.dispatch_worker_message("\"a\"", "");
        vm.inner.dispatch_worker_message("42", "");

        assert_eq!(eval_str_on(vm, "globalThis.rx.join(',')"), "a,42");
    });
}

// ---------------------------------------------------------------------------
// importScripts (WHATWG HTML §10.3.1) — synchronous fetch + validate + run,
// driven through a mock NetworkHandle (no thread).
// ---------------------------------------------------------------------------

/// Build a 200 response for `url` with `content_type` and `body`.
pub(super) fn js_response(url: &str, content_type: &str, body: &'static [u8]) -> NetResponse {
    let parsed = Url::parse(url).expect("valid URL");
    NetResponse {
        status: 200,
        headers: vec![("content-type".to_string(), content_type.to_string())],
        body: bytes::Bytes::from_static(body),
        url: parsed.clone(),
        version: HttpVersion::H1,
        url_list: vec![parsed],
        is_redirect_tainted: false,
    }
}

#[test]
fn import_scripts_fetches_validates_and_runs() {
    let helper = "https://example.com/app/helper.js";
    let response = js_response(
        helper,
        "application/javascript",
        b"globalThis.imported = 42;",
    );
    with_worker_vm("", WORKER_URL, true, |vm| {
        let handle = Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(response),
        )]));
        vm.install_network_handle(handle.clone());
        // Relative URL resolves against the worker script URL base
        // (https://example.com/app/worker.js → .../app/helper.js).
        vm.eval("importScripts('helper.js');")
            .expect("importScripts");
        assert!(eval_bool_on(vm, "globalThis.imported === 42"));

        // The fetch must carry the worker's own origin + credentials mode
        // (F-R6-1/F-R6-3) — not `origin = None` (which would attach cookies
        // unconditionally).
        let recorded = handle.drain_recorded_requests();
        let req = recorded.last().expect("importScripts issued a request");
        assert_eq!(
            req.origin,
            Some(elidex_plugin::SecurityOrigin::from_url(
                &Url::parse(WORKER_URL).unwrap()
            )),
            "importScripts request must carry the worker origin"
        );
        assert_eq!(req.credentials, CredentialsMode::SameOrigin);
        // Explicit SameOrigin mode (not the NoCors default) so the broker
        // applies CORS/same-origin gating (F-R7-1).
        assert_eq!(req.mode, elidex_net::RequestMode::SameOrigin);
    });
}

/// Run `source` in a worker whose only fetchable script is `helper.js`.
fn with_helper_script(body: &'static [u8], source: &str) {
    let helper = "https://example.com/app/helper.js";
    let response = js_response(helper, "application/javascript", body);
    with_worker_vm("", WORKER_URL, true, |vm| {
        let handle = Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(response),
        )]));
        vm.install_network_handle(handle);
        assert!(eval_bool_on(vm, source), "{source}");
    });
}

/// HTML §10.3.1 step 6.2 runs each one as a classic script of this global
/// scope, so its `var`s and functions stay.
#[test]
fn import_scripts_keeps_the_declarations_of_the_script() {
    with_helper_script(
        b"var importedVar = 42; function importedFn() { return 7 }",
        "importScripts('helper.js'); importedVar === 42 && importedFn() === 7",
    );
}

/// The error of the script's GlobalDeclarationInstantiation is rethrown.
#[test]
fn import_scripts_rethrows_a_refused_declaration() {
    with_helper_script(
        b"globalThis.ran = 1; function undefined() {}",
        "let caught; try { importScripts('helper.js') } catch (e) { caught = e } \
         caught instanceof TypeError && !('ran' in globalThis)",
    );
}

/// The error is made before the script has code; its script is the imported one
/// all the same, and not the one that called `importScripts`.
#[test]
fn an_imported_script_that_does_not_parse_is_the_script_of_its_exception() {
    let helper = "https://example.com/app/helper.js";
    let response = js_response(helper, "application/javascript", b"let let");
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(response),
        )])));
        let source = "importScripts('helper.js')";
        let error = vm.inner.run_classic_script(source, true).unwrap_err();
        let script = error.script.get();
        assert!(script.is_some() && !vm.inner.has_muted_errors(script));
    });
}

/// Every URL is converted and parsed before the first one is fetched (HTML §10.3.1 step 5).
#[test]
fn import_scripts_parses_every_url_first() {
    let helper = "https://example.com/app/helper.js";
    for (second, error) in [
        ("'http://['", "SyntaxError"),
        ("{ toString() { throw { name: 'thrown' } } }", "thrown"),
    ] {
        with_worker_vm("", WORKER_URL, true, |vm| {
            let response = js_response(helper, "text/javascript", b"globalThis.imported = 1;");
            let handle = Rc::new(NetworkHandle::mock_with_responses(vec![(
                Url::parse(helper).unwrap(),
                Ok(response),
            )]));
            vm.install_network_handle(handle.clone());
            vm.eval(&format!(
                "try {{ importScripts('helper.js', {second}); }} catch (e) {{ globalThis.e = e; }}"
            ))
            .unwrap();
            assert!(
                eval_bool_on(vm, &format!("e.name === '{error}'")),
                "{error}"
            );
            assert!(
                eval_bool_on(vm, "typeof imported === 'undefined'"),
                "{error}"
            );
            assert!(handle.drain_recorded_requests().is_empty(), "{error}");
        });
    }
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![])));
        let source = "try { importScripts('http://['); false } \
                      catch (e) { e instanceof DOMException }";
        assert!(eval_bool_on(vm, source));
    });
}

#[test]
fn import_scripts_failed_fetch_throws_network_error_without_url() {
    let helper = "https://other.example/helper.js";
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Err(format!("unavailable: {helper}")),
        )])));
        assert!(eval_bool_on(
            vm,
            "try { importScripts('https://other.example/helper.js'); false } \
             catch (e) { e instanceof DOMException && e.name === 'NetworkError' && e.code === 19 \
                         && !e.message.includes('other.example') }"
        ));
    });
}

#[test]
fn fetch_redirect_import_scripts_sequence_request_shape() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        let base = Url::parse(WORKER_URL).unwrap();
        let first = base.join("first.js").unwrap();
        let next = base.join("next.js").unwrap();
        let response = js_response(
            next.as_str(),
            "application/javascript",
            b"globalThis.ran = true;",
        );
        let handle = Rc::new(NetworkHandle::mock_with_responses(vec![
            (first.clone(), Err("network error".into())),
            (next, Ok(response)),
        ]));
        vm.install_network_handle(handle.clone());
        assert!(eval_bool_on(vm, "try { importScripts('first.js','next.js'); false } catch(e) { e.name === 'NetworkError' && !globalThis.ran }"));
        let requests = handle.drain_recorded_requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].url, first);
        assert_eq!(requests[0].mode, elidex_net::RequestMode::SameOrigin);
    });
}

#[test]
fn import_scripts_rejects_non_js_mime() {
    let helper = "https://example.com/app/helper.js";
    let response = js_response(helper, "text/html", b"globalThis.imported = 1;");
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(response),
        )])));
        assert!(
            matches!(vm.eval("try { importScripts('helper.js'); false } catch (e) { e.name === 'NetworkError' }"), Ok(JsValue::Boolean(true))),
            "HTML imported script step 7 must throw NetworkError"
        );
    });
}

// ---------------------------------------------------------------------------
// Outbound message + close state
// ---------------------------------------------------------------------------

#[test]
fn post_message_queues_serialized_outgoing() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.eval("postMessage({ a: 1 }); postMessage('hi');")
            .unwrap();
        assert_eq!(
            vm.inner.worker_outgoing,
            vec!["{\"a\":1}".to_string(), "\"hi\"".to_string()]
        );
    });
}

/// Regression (Copilot R12): `postMessage` serialization must NOT intern the
/// transient JSON blob into the GC-less `StringPool`. With numeric payloads
/// (no string literals to intern as live values), a high-frequency send loop
/// must leave the pool size effectively unchanged — pre-fix this grew by one
/// entry per message (`native_json_stringify` interned every `"0"`, `"1"`, …).
#[test]
fn post_message_does_not_intern_transient_json() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        // Warm up: compile the loop + intern its identifiers once.
        vm.eval("for (let i = 0; i < 8; i++) postMessage(i);")
            .unwrap();
        let before = vm.inner.strings.len();
        vm.eval("for (let i = 0; i < 500; i++) postMessage(i);")
            .unwrap();
        let grew = vm.inner.strings.len() - before;
        assert!(
            grew < 50,
            "StringPool grew by {grew} over 500 numeric postMessage sends \
             (expected ~0 — transient JSON must not be interned)"
        );
        assert!(vm.inner.worker_outgoing.len() >= 500);
    });
}

#[test]
fn close_sets_the_closing_flag() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert!(!vm.inner.worker_closing.is_set());
        vm.eval("close();").unwrap();
        assert!(vm.inner.worker_closing.is_set());
    });
}

/// What the parent's `terminate()` does to the realm: it sets the flag from outside, so
/// tasks may wait. HTML §10.2.4 *terminate a worker* step 2 discards them.
#[test]
fn a_closing_worker_runs_no_task_that_waits() {
    for (closing, expected) in [(false, "task;message;timer;"), (true, "")] {
        with_worker_vm("", WORKER_URL, true, |vm| {
            vm.eval(
                "globalThis.log = ''; globalThis.kind = 'task';
                 onmessage = () => { log += kind + ';'; };
                 setTimeout(() => { log += 'timer;'; }, 0);",
            )
            .unwrap();
            vm.inner.queue_window_message("1", "", TargetOrigin::Any);
            if closing {
                vm.inner.worker_closing.set();
            }
            vm.inner.settle_tasks_and_reactions();
            assert!(vm.inner.pending_tasks.is_empty());
            vm.eval("kind = 'message';").unwrap();
            vm.inner.dispatch_worker_message("2", "");
            let later = std::time::Instant::now() + Duration::from_secs(1);
            vm.inner.drain_timers(later);
            assert_eq!(eval_str_on(vm, "log"), expected);
        });
    }
}

// ---------------------------------------------------------------------------
// Thread-level round-trip (spawn_worker + run_worker_with_source)
// ---------------------------------------------------------------------------

#[test]
fn worker_thread_round_trip_echo() {
    let url = Url::parse(WORKER_URL).unwrap();
    let handle = spawn_worker(String::new(), move |ch, closing| {
        run_worker_with_source(
            "self.onmessage = function(e) { postMessage(e.data + ' pong'); };",
            &url,
            String::new(),
            true,
            CredentialsMode::SameOrigin,
            None,
            elidex_plugin::EngineMode::BrowserCompat,
            &ch,
            closing,
        );
    });

    handle.post_message("\"ping\"".to_string());

    match recv_next(&handle) {
        Some(WorkerToParent::PostMessage { data }) => assert_eq!(data, "\"ping pong\""),
        other => panic!("expected echoed PostMessage, got {other:?}"),
    }
}

/// `pending_tasks` completions (FileReader load here) must settle in the real
/// dedicated-worker loop with no timer armed: the loop owns the task-queue
/// drain (HTML §8.1.7.3 Processing model), not only `eval`'s trailing drain.
#[test]
fn worker_thread_drains_pending_tasks_without_timer() {
    let url = Url::parse(WORKER_URL).unwrap();
    let handle = spawn_worker(String::new(), move |ch, closing| {
        run_worker_with_source(
            "self.onmessage = () => {
                 const fr = new FileReader();
                 fr.onload = () => postMessage(fr.result);
                 fr.readAsText(new Blob(['x']));
             };",
            &url,
            String::new(),
            true,
            CredentialsMode::SameOrigin,
            None,
            elidex_plugin::EngineMode::BrowserCompat,
            &ch,
            closing,
        );
    });

    handle.post_message("\"go\"".to_string());

    // Without the loop's task drain this blocks; nextest's slow-timeout
    // kills it with the test name (rule: `.config/nextest.toml`).
    match recv_next(&handle) {
        Some(WorkerToParent::PostMessage { data }) => assert_eq!(data, "\"x\""),
        other => panic!("expected the FileReader result, got {other:?}"),
    }
}

#[test]
fn worker_thread_discards_task_queued_before_close() {
    check_close("read(); close();");
}

#[test]
fn worker_thread_discards_task_queued_after_close() {
    check_close("close(); read();");
}

fn check_close(actions: &'static str) {
    let url = Url::parse(WORKER_URL).unwrap();
    let handle = spawn_worker(String::new(), move |ch, closing| {
        run_worker_with_source(
            &format!(
                "self.onmessage = () => {{
                 postMessage('first');
                 const fr = new FileReader();
                 fr.onload = () => postMessage('leak');
                 const read = () => fr.readAsText(new Blob(['x']));
                 {actions}
             }};"
            ),
            &url,
            String::new(),
            true,
            CredentialsMode::SameOrigin,
            None,
            elidex_plugin::EngineMode::BrowserCompat,
            &ch,
            closing,
        );
    });

    handle.post_message("\"go\"".to_string());
    match recv_next(&handle) {
        Some(WorkerToParent::PostMessage { data }) => assert_eq!(data, "\"first\""),
        other => panic!("expected the pre-close message, got {other:?}"),
    }
    assert!(
        matches!(recv_next(&handle), Some(WorkerToParent::Closed)),
        "local task survived {actions}"
    );
}

#[test]
fn worker_thread_discards_timer_set_before_close() {
    let url = Url::parse(WORKER_URL).unwrap();
    let handle = spawn_worker(String::new(), move |ch, closing| {
        run_worker_with_source(
            "self.onmessage = () => {
                 postMessage('first');
                 setTimeout(() => postMessage('late'), 0);
                 close();
             };",
            &url,
            String::new(),
            true,
            CredentialsMode::SameOrigin,
            None,
            elidex_plugin::EngineMode::BrowserCompat,
            &ch,
            closing,
        );
    });

    handle.post_message("\"go\"".to_string());
    match recv_next(&handle) {
        Some(WorkerToParent::PostMessage { data }) => assert_eq!(data, "\"first\""),
        other => panic!("expected the pre-close message, got {other:?}"),
    }
    // HTML §10.2.2 `dom-workerglobalscope-closing`: once the closing flag is set the
    // event loop discards further tasks, so nothing may follow but `Closed`.
    assert!(
        matches!(recv_next(&handle), Some(WorkerToParent::Closed)),
        "a task queued after close() must be discarded"
    );
}

#[test]
fn worker_thread_inbound_message_origin_is_empty() {
    // Parent→worker direction of the S5-4e contract: the worker-side
    // `message` event fires with `origin = ""` — the *message port post
    // message steps* (WHATWG HTML §9.4.4, step 7.7) initialize only `data` +
    // `ports`, and `Worker.postMessage` delegates to the port (§10.2.6.3).
    // The worker echoes `typeof e.origin` + the emptiness verdict so a
    // missing property and a stamped origin both fail distinctly.
    let url = Url::parse(WORKER_URL).unwrap();
    let handle = spawn_worker(String::new(), move |ch, closing| {
        run_worker_with_source(
            "self.onmessage = function(e) {
                 postMessage(typeof e.origin + ':' + (e.origin === '' ? 'empty' : e.origin));
             };",
            &url,
            String::new(),
            true,
            CredentialsMode::SameOrigin,
            None,
            elidex_plugin::EngineMode::BrowserCompat,
            &ch,
            closing,
        );
    });

    handle.post_message("\"ping\"".to_string());
    match recv_next(&handle) {
        Some(WorkerToParent::PostMessage { data }) => assert_eq!(data, "\"string:empty\""),
        other => panic!("expected origin probe reply, got {other:?}"),
    }
}

/// Proves the Q3 main-side mechanism end-to-end: a `Send` sibling
/// `NetworkHandle` minted on this (parent) thread crosses into the worker
/// thread's `spawn_worker` closure (compiles ⇒ `NetworkHandle: Send`) and is
/// installed, so `fetch` is available inside the worker. This is exactly the
/// path the main-side `Worker` constructor will use
/// (`self.network_handle.create_sibling_handle()`).
#[test]
fn worker_thread_accepts_sibling_network_handle() {
    let np = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let sibling = np.create_renderer_handle().create_sibling_handle();

    let url = Url::parse(WORKER_URL).unwrap();
    let handle = spawn_worker(String::new(), move |ch, closing| {
        run_worker_with_source(
            "self.onmessage = function(e) { postMessage(typeof fetch); };",
            &url,
            String::new(),
            true,
            CredentialsMode::SameOrigin,
            Some(sibling),
            elidex_plugin::EngineMode::BrowserCompat,
            &ch,
            closing,
        );
    });

    handle.post_message("\"probe\"".to_string());
    match recv_next(&handle) {
        Some(WorkerToParent::PostMessage { data }) => assert_eq!(data, "\"function\""),
        other => panic!("expected `typeof fetch` reply, got {other:?}"),
    }
    drop(handle);
    // Keep the network process alive until the worker has exited.
    drop(np);
}

#[test]
fn worker_data_url_skips_mime_check() {
    let url = Url::parse("data:text/plain,postMessage(42);close()").unwrap();
    let handle = spawn_worker(String::new(), move |ch, closing| {
        run_worker(
            &url,
            String::new(),
            true,
            CredentialsMode::SameOrigin,
            None,
            elidex_plugin::EngineMode::BrowserCompat,
            &ch,
            closing,
        );
    });
    match recv_next(&handle) {
        Some(WorkerToParent::PostMessage { data }) => assert_eq!(data, "42"),
        other => panic!("expected data URL script message, got {other:?}"),
    }
}

#[test]
fn worker_thread_close_sends_closed_and_exits() {
    let url = Url::parse(WORKER_URL).unwrap();
    let handle = spawn_worker(String::new(), move |ch, closing| {
        run_worker_with_source(
            "close();",
            &url,
            String::new(),
            true,
            CredentialsMode::SameOrigin,
            None,
            elidex_plugin::EngineMode::BrowserCompat,
            &ch,
            closing,
        );
    });

    assert!(
        matches!(recv_next(&handle), Some(WorkerToParent::Closed)),
        "worker should report Closed after close()"
    );
}

#[test]
fn worker_scope_post_message_circular_throws_data_clone() {
    // The worker-global sender uses the same interim JSON cycle handling.
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert_eq!(
            eval_str_on(
                vm,
                "const o = {}; o.self = o; try { postMessage(o); 'no-throw' } catch (e) { e.name }",
            ),
            "DataCloneError"
        );
    });
}

/// An ordinary object's enumerable getter throws during the HTML property walk
/// (§2.7.4 step 28.4). This fixture checks propagation of the original error.
#[test]
fn post_message_throwing_getter_propagates_original_error() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        // A throwing getter surfaces the user's TypeError verbatim, not a
        // DataCloneError DOMException.
        assert!(eval_bool_on(
            vm,
            r"const o = { get x() { throw new TypeError('boom'); } };
               try { postMessage(o); false }
               catch (e) { e instanceof TypeError && e.message === 'boom' }",
        ));
        // The interim JSON encoder reports a circular object as DataCloneError.
        assert_eq!(
            eval_str_on(
                vm,
                "const c = {}; c.self = c; try { postMessage(c); 'no-throw' } catch (e) { e.name }",
            ),
            "DataCloneError"
        );
    });
}

#[test]
fn index_width_import_scripts_reports_the_local_limit_and_recovers() {
    let helper = "https://example.com/app/big.js";
    let mut response = js_response(helper, "application/javascript", b"");
    response.body = bytes::Bytes::from(super::tests_index_width::too_many_locals());
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            Url::parse(helper).unwrap(),
            Ok(response),
        )])));
        vm.eval(
            "try { importScripts('big.js'); } catch (e) { postMessage(e.name); } postMessage(6*7);",
        )
        .unwrap();
        assert_eq!(vm.inner.worker_outgoing, [r#""RangeError""#, "42"]);
    });
}

#[test]
fn handler_return_worker_global_error_uses_five_arguments_and_true_cancels() {
    with_worker_vm("worker", "https://example.com/w.js", true, |vm| {
        assert!(eval_bool_on(
            vm,
            r"
            let seen = false;
            self.onerror = function(message,file,line,column,error) {
                seen = this === self && arguments.length === 5 && message === 'boom' &&
                    file === 'w.js' && line === 2 && column === 4 && error === 7;
                return true;
            };
            const e = new ErrorEvent('error', {cancelable:true, message:'boom',
                filename:'w.js', lineno:2, colno:4, error:7});
            !self.dispatchEvent(e) && seen && e.defaultPrevented
        "
        ));
    });
}

#[test]
fn deactivate_worker_handler_preserves_object_then_appends_new_listener() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.eval(
            r"
            globalThis.log = '';
            const obj = {get handleEvent() { log += 'x'; }};
            self.onmessage = obj;
            self.addEventListener('message', () => { log += 'a'; });
        ",
        )
        .unwrap();
        assert!(eval_bool_on(vm, "self.onmessage === obj"));
        vm.inner.dispatch_worker_message("null", "");
        vm.eval("self.onmessage = null; self.onmessage = () => { log += 'b'; };")
            .unwrap();
        vm.inner.dispatch_worker_message("null", "");
        assert_eq!(eval_str_on(vm, "log"), "aab");
    });
}

#[test]
fn fetch_redirect_steps_import_status() {
    let url = Url::parse(WORKER_URL).unwrap().join("helper.js").unwrap();
    let mut response = js_response(
        url.as_str(),
        "application/javascript",
        b"globalThis.imported = 1",
    );
    response.status = 302;
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
            url,
            Ok(response),
        )])));
        assert!(eval_bool_on(
            vm,
            "try { importScripts('helper.js'); false }
             catch (e) { e.name === 'NetworkError' && globalThis.imported === undefined }"
        ));
    });
}
