//! Dedicated worker thread entry + per-worker event loop (WHATWG HTML §10.2.4
//! "run a worker" + §10.2.2 worker event loop).
//!
//! Runs **on the worker thread** (invoked as the `elidex_api_workers::spawn_worker`
//! body). [`run_worker`] is the full entry: it fetches / decodes the worker
//! script ([`obtain_worker_source`] — `data:` inline-decode, else fetch +
//! validate via the supplied `network_handle`, WHATWG HTML §10.2.4 "fetch a
//! classic worker script"), then [`run_worker_with_source`] builds a fresh
//! worker-mode [`Vm`] bound to an empty [`EcsDom`], evaluates the script, and
//! drives the worker's own event loop: inbound `postMessage` → MessageEvent
//! dispatch, task + microtask + timer + network drain each tick,
//! outgoing-message + close/shutdown handling. ([`run_worker_with_source`] is
//! also the unit-test seam, exercised directly with already-fetched source.)
//!
//! The per-tick step is `VmInner::pump_once` (shared with the service-worker
//! pumps): it drains the `pending_tasks` queue too, so IndexedDB / FileReader /
//! Cache API completions queued in the worker realm settle without a timer.
//!
//! The `network_handle` is supplied by the caller (the main-side `Worker`
//! constructor, `host/worker.rs`): it mints a sibling on the **main** thread via
//! `NetworkHandle::create_sibling_handle()` and moves it here. `NetworkHandle`
//! is `Send` (its `RefCell` / `Arc` / crossbeam fields are all `Send`; it is
//! only `!Sync`), so the by-value move across the spawn boundary is sound — the
//! worker wraps it in a thread-local `Rc` here.

#![cfg(feature = "engine")]

use std::rc::Rc;
use std::time::Duration;

use crossbeam_channel::RecvTimeoutError;
use elidex_api_workers::{ParentToWorker, WorkerToParent};
use elidex_ecs::EcsDom;
use elidex_net::broker::NetworkHandle;
use elidex_plugin::{ClosingFlag, LocalChannel, SecurityOrigin};
use elidex_script_session::SessionCore;

use super::{Vm, VmInner};

/// 16 ms frame interval for the recv-timeout / timer-drain cadence (matches the
/// content thread).
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

type WorkerChannel = LocalChannel<WorkerToParent, ParentToWorker>;

pub(crate) struct WorkerSettings {
    pub(crate) script_url: url::Url,
    pub(crate) origin: SecurityOrigin,
}

impl WorkerSettings {
    /// HTML §10.2.6.2 steps 3–4, before the script fetch (§10.2.4).
    pub(crate) fn new(script_url: url::Url, outside: &SecurityOrigin) -> Self {
        let origin = if script_url.scheme() == "data" {
            SecurityOrigin::opaque()
        } else {
            outside.clone()
        };
        Self { script_url, origin }
    }
}

/// Worker thread entry (WHATWG HTML §10.2.4 "run a worker", from the "fetch a
/// classic worker script" step). Runs **on the worker thread** as the
/// A local source account does not give the worker a network connection.
pub(crate) enum WorkerClient {
    Network(NetworkHandle),
    SourceOnly(NetworkHandle),
}

/// `spawn_worker` closure body: obtains the script source, then hands off to
/// [`run_worker_with_source`].
///
/// `data:` URLs use the worker account and decode inline, even offline.
/// Every other scheme fetches through
/// the `Send` sibling `NetworkHandle` minted on the main thread by the `Worker`
/// constructor (`NetworkHandle::create_sibling_handle()`, WHATWG HTML §10.2.6.3)
/// and validates the response per §10.2.4 ("fetch a classic worker script").
/// A missing handle, a fetch failure, or a validation
/// failure reports an `error` to the parent and ends the worker.
///
/// This is the production consumer of [`run_worker_with_source`] +
/// `elidex_api_workers` (it is what the main-side ctor passes to `spawn_worker`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_worker(
    script_url: url::Url,
    outside: &SecurityOrigin,
    name: String,
    is_secure_context: bool,
    credentials: elidex_net::CredentialsMode,
    client: Option<WorkerClient>,
    engine_mode: elidex_plugin::EngineMode,
    channel: &WorkerChannel,
    closing: ClosingFlag,
) {
    let settings = WorkerSettings::new(script_url, outside);
    let (source, muted_errors) = match obtain_worker_source(
        &settings.script_url,
        outside,
        credentials,
        client.as_ref().map(|client| match client {
            WorkerClient::Network(handle) | WorkerClient::SourceOnly(handle) => handle,
        }),
    ) {
        Ok(source) => source,
        Err(message) => {
            send_error(channel, message, settings.script_url.as_str());
            let _ = channel.send(WorkerToParent::Closed);
            return;
        }
    };
    run_worker_with_source(
        elidex_script_element::ClassicScript {
            source: &source,
            muted_errors,
        },
        settings,
        name,
        is_secure_context,
        credentials,
        match client {
            Some(WorkerClient::Network(handle)) => Some(handle),
            _ => None,
        },
        engine_mode,
        channel,
        closing,
    );
}

/// Fetch (or inline-decode) the worker script source (WHATWG HTML §10.2.4
/// "fetch a classic worker script"). Returns the decoded source text and muted errors or a
/// human-readable error message for the parent's `error` event.
///
/// HTML §8.1.4.2, fetch a classic worker script, step 1 uses the
/// outside settings object as client and same-origin mode.
fn obtain_worker_source(
    script_url: &url::Url,
    outside: &SecurityOrigin,
    credentials: elidex_net::CredentialsMode,
    network_handle: Option<&NetworkHandle>,
) -> Result<(String, bool), String> {
    let handle = network_handle.ok_or_else(|| {
        "NetworkError: no network handle available to fetch the worker script".to_string()
    })?;
    let request = elidex_net::Request {
        method: "GET".to_string(),
        url: script_url.clone(),
        origin: Some(outside.clone()),
        credentials,
        mode: elidex_net::RequestMode::SameOrigin,
        ..Default::default()
    };
    if script_url.scheme() == "data" {
        let data = handle
            .admit_data(request)
            .map_err(|_| "NetworkError: failed to fetch worker script".to_string())?
            .decode(std::convert::identity)
            .map_err(|e| format!("NetworkError: invalid worker data: URL: {e}"))?;
        // HTML, fetch a classic worker script, response step 3 exempts data URLs.
        return elidex_api_workers::validate_worker_script_response(
            Some(&data.media_type),
            200,
            &data.body,
            script_url,
        )
        .map(|source| (source, false))
        .map_err(|e| format!("NetworkError: {e}"));
    }

    let mode = request.mode;
    let response = handle
        .fetch_blocking(request)
        .map_err(|e| format!("NetworkError: failed to fetch worker script: {e}"))?;
    elidex_api_workers::validate_fetched_script(
        elidex_api_workers::ScriptKind::Dedicated,
        &response.headers,
        response.status,
        &response.body,
        &response.url,
    )
    .map(|source| {
        (
            source,
            response.is_cors_cross_origin(outside, script_url, mode),
        )
    })
    .map_err(|e| format!("NetworkError: {e}"))
}

/// Build + run a worker VM from already-fetched `source` (WHATWG HTML §10.2.4
/// from the "run the worker" step onward). Constructs a worker-mode VM bound to
/// an empty `EcsDom`, evaluates the script, then drives the per-worker event
/// loop until `close()` / `terminate()` / channel disconnect.
///
/// `network_handle = None` leaves `fetch` / `importScripts` unavailable (fine
/// for messaging-only scenarios + isolation tests); the `Worker` constructor
/// passes a `Send` sibling minted on the main thread
/// (`NetworkHandle::create_sibling_handle()`), which is wrapped in a
/// thread-local `Rc` here.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_worker_with_source(
    script: elidex_script_element::ClassicScript<'_>,
    settings: WorkerSettings,
    name: String,
    is_secure_context: bool,
    credentials: elidex_net::CredentialsMode,
    network_handle: Option<NetworkHandle>,
    engine_mode: elidex_plugin::EngineMode,
    channel: &WorkerChannel,
    closing: ClosingFlag,
) {
    // Declared before `vm` so they outlive it: `vm`'s `HostData` holds raw
    // pointers into `session` / `dom` and must drop first (reverse declaration
    // order). The VM is never `unbind`-ed — `HostData::drop` does not deref the
    // pointers, so dropping in this order is sound.
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let mut session = SessionCore::new();

    let WorkerSettings { script_url, origin } = settings;
    let mut vm = Vm::new_worker_with_origin(
        name,
        script_url.clone(),
        origin,
        is_secure_context,
        credentials,
        engine_mode,
    );
    vm.inner.worker_closing = closing;
    if let Some(handle) = network_handle {
        vm.install_network_handle(Rc::new(handle));
    }
    // A PR that installs a shared IndexedDB backend here calls
    // `VmInner::release_object_stores` at each exit of this function
    // (`#11-idb-origin-backend-not-installed`).
    // SAFETY: `session` / `dom` outlive `vm` (declared before it) and are not
    // touched via any Rust reference while the VM is bound — all access goes
    // through the VM's raw pointers until it drops at function return.
    #[allow(unsafe_code)]
    unsafe {
        vm.bind_worker(
            std::ptr::from_mut(&mut session),
            std::ptr::from_mut(&mut dom),
            document,
        );
    }

    // HTML §10.2.4, terminate a worker. Script acquisition can block.
    if vm.inner.worker_closing.is_set() {
        let _ = channel.send(WorkerToParent::Closed);
        return;
    }
    if let Err(e) = vm.inner.run_initial_worker_script(script, || {}) {
        let message = uncaught_error_message(&mut vm, &e);
        send_error(channel, message, script_url.as_str());
        let _ = channel.send(WorkerToParent::Closed);
        return;
    }
    drain_outgoing(&mut vm, channel);

    loop {
        if vm.inner.worker_closing.is_set() {
            let _ = channel.send(WorkerToParent::Closed);
            break;
        }

        match channel.recv_timeout(FRAME_INTERVAL) {
            // origin = "" per the message-port post-message steps — see
            // `elidex_api_workers::ParentToWorker`.
            Ok(ParentToWorker::PostMessage { data }) => {
                vm.inner.dispatch_worker_message(&data, "");
            }
            // `terminate()` (Shutdown) and a dropped parent channel both end
            // the worker (WHATWG HTML §10.2.4 "terminate a worker").
            Ok(ParentToWorker::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }

        vm.inner.pump_once();
        drain_outgoing(&mut vm, channel);

        if vm.inner.worker_closing.is_set() {
            let _ = channel.send(WorkerToParent::Closed);
            break;
        }
    }
}

impl VmInner {
    /// HTML §10.2.4, terminate a worker. Observe termination between
    /// ParseScript and ScriptEvaluation, before any script code runs.
    pub(super) fn run_initial_worker_script(
        &mut self,
        script: elidex_script_element::ClassicScript<'_>,
        registered: impl FnOnce(),
    ) -> Result<super::value::JsValue, super::value::VmError> {
        let result = self.evaluate_classic_script_if(script.source, script.muted_errors, |vm| {
            registered();
            !vm.worker_closing.is_set()
        });
        self.finish_classic_script(result)
    }

    /// One event-loop iteration of a non-window realm: drain queued tasks
    /// (completions settled via `pending_tasks` — IndexedDB, FileReader, Cache
    /// API `settle_async`) + microtask checkpoint + timer drain + network tick.
    /// The shared per-iteration step of the dedicated-worker loop (this file)
    /// and both service-worker pumps (`sw_thread.rs`), so no loop re-spells the
    /// sequence (HTML §8.1.7.3: run a task, then a microtask checkpoint —
    /// the task drain runs one after each task; the following `drain_microtasks`
    /// is the checkpoint when no task ran).
    ///
    /// Once the worker's closing flag is set, timers and the network tick are
    /// skipped: a timer firing and a fetch / WebSocket / EventSource delivery
    /// are tasks the closed event loop discards (HTML §10.2.2
    /// `dom-workerglobalscope-closing`: "timers stop firing, notifications for
    /// all pending background operations are dropped"). Tasks queued after the
    /// flag never enter the queue (`queue_task`), and those that wait are discarded
    /// (`run_first_task`).
    pub(crate) fn pump_once(&mut self) {
        self.settle_tasks_and_reactions();
        self.drain_microtasks();
        if self.worker_closing.is_set() {
            return;
        }
        self.drain_timers(std::time::Instant::now());
        self.tick_network();
    }
}

/// Forward any `self.postMessage()` data queued during the last tick to the
/// parent. No origin is stamped — origin = `""` per the message-port
/// post-message steps, see [`elidex_api_workers::WorkerToParent`].
fn drain_outgoing(vm: &mut Vm, channel: &WorkerChannel) {
    if vm.inner.worker_outgoing.is_empty() {
        return;
    }
    for data in std::mem::take(&mut vm.inner.worker_outgoing) {
        let _ = channel.send(WorkerToParent::PostMessage { data });
    }
}

/// Resolve a human-readable message for an uncaught worker-script error
/// (WHATWG HTML §10.2.5 — the `message` of the `error` event). For a thrown
/// `Error` instance, read its `message` property (the VM is still live after
/// the failed `eval`); for everything else fall back to the [`VmError`](super::value::VmError)'s own
/// diagnostic message.
fn uncaught_error_message(vm: &mut Vm, error: &super::value::VmError) -> String {
    use super::value::{JsValue, PropertyKey, VmErrorKind};
    if let VmErrorKind::ThrowValue(JsValue::Object(id)) = error.kind {
        let key = PropertyKey::String(vm.inner.strings.intern("message"));
        if let Ok(JsValue::String(sid)) = vm.inner.get_property_value(id, key) {
            let message = vm.inner.strings.get_utf8(sid);
            if !message.is_empty() {
                return message;
            }
        }
    }
    error.message.to_string()
}

/// Report an uncaught worker error to the parent (WHATWG HTML §10.2.5).
fn send_error(channel: &WorkerChannel, message: String, filename: &str) {
    let _ = channel.send(WorkerToParent::Error {
        message: message.clone(),
        filename: filename.to_string(),
        lineno: 0,
        colno: 0,
        error_value: message,
    });
}

#[test]
fn fetch_redirect_classic_worker_request_shape() {
    let url = url::Url::parse("https://example.test/worker.js").unwrap();
    let handle =
        NetworkHandle::mock_with_responses(vec![(url.clone(), Err("network error".into()))]);
    let outside = SecurityOrigin::from_url(&url::Url::parse("https://outside.test/").unwrap());
    assert!(obtain_worker_source(
        &url,
        &outside,
        elidex_net::CredentialsMode::SameOrigin,
        Some(&handle)
    )
    .is_err());
    let requests = handle.drain_recorded_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].origin, Some(outside));
    assert_eq!(requests[0].mode, elidex_net::RequestMode::SameOrigin);
    assert_eq!(requests[0].redirect, elidex_net::RedirectMode::Follow);
}

#[test]
fn fetch_redirect_steps_worker_status() {
    let url = url::Url::parse("https://example.test/worker.js").unwrap();
    let response = elidex_net::Response {
        url: url.clone(),
        url_list: vec![url.clone()],
        headers: vec![("Content-Type".into(), "application/javascript".into())],
        version: elidex_net::HttpVersion::H1,
        status: 302,
        body: bytes::Bytes::from_static(b"postMessage(1)"),
        encoded_size: None,
        status_message: std::borrow::Cow::Borrowed(&[]),
        is_redirect_tainted: false,
        checked_cors: None,
    };
    let handle = NetworkHandle::mock_with_responses(vec![(url.clone(), Ok(response))]);
    assert!(obtain_worker_source(
        &url,
        &SecurityOrigin::from_url(&url),
        elidex_net::CredentialsMode::SameOrigin,
        Some(&handle)
    )
    .is_err());
    assert_eq!(handle.drain_recorded_requests().len(), 1);
}

#[test]
fn local_request_limit_precedes_worker_source_decode() {
    let broker = elidex_net::broker::spawn_network_process(elidex_net::NetClient::default());
    let (_root, main) = broker.create_root();
    let handle = main.create_sibling_handle();
    let url = url::Url::parse("data:text/javascript,42").unwrap();
    let outside = SecurityOrigin::from_url(&url::Url::parse("https://outside.test/").unwrap());
    let load = || {
        obtain_worker_source(
            &url,
            &outside,
            elidex_net::CredentialsMode::SameOrigin,
            Some(&handle),
        )
    };
    let full = main.test_hold_tree_metadata();
    let calls = elidex_net::data_url::test_decode_calls;
    let before = calls();
    assert!(load().is_err());
    assert_eq!(calls(), before);
    drop(full);
    assert_eq!(load().unwrap().0, "42");
    assert_eq!(calls(), before + 1);
    assert_eq!(handle.test_request_usage(), (0, 0, 0));
    broker.shutdown();
}
