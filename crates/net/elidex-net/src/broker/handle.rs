//! Handle types — [`NetworkProcessHandle`] (browser side) and
//! [`NetworkHandle`] (renderer / content thread side) — plus the
//! [`spawn_network_process`] entry point that boots the dedicated
//! Network Process thread.
//!
//! `NetworkHandle` is the only API surface a content thread sees;
//! all network access is mediated through one of its methods so
//! the renderer can run in an OS-level sandbox without direct IO
//! capability.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(feature = "test-hooks")]
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::{NetClient, Request, Response};

use super::dispatch::{network_process_main, MAX_CONCURRENT_FETCHES};
use super::register::register_with_ack;
use super::requests::RequestSender;
use super::{
    BrokerRequest, FetchId, NetworkFamily, NetworkProcessControl, NetworkToRenderer,
    RendererToNetwork, CLIENT_ID_COUNTER,
};

// ---------------------------------------------------------------------------
// NetworkProcessHandle (Browser side)
// ---------------------------------------------------------------------------

/// Handle held by the browser thread to control the Network Process.
///
/// Creates [`NetworkHandle`]s for content threads and manages the Network
/// Process lifecycle.
pub struct NetworkProcessHandle {
    control_tx: crossbeam_channel::Sender<NetworkProcessControl>,
    thread: Option<JoinHandle<()>>,
    /// Shared cookie jar from the `NetClient` (for `document.cookie` access).
    cookie_jar: Arc<crate::CookieJar>,
}

impl NetworkProcessHandle {
    /// Create a new renderer handle and register it with the Network Process.
    ///
    /// The returned [`NetworkHandle`] should be passed to the content thread.
    ///
    /// **Blocks** until the broker acknowledges the registration
    /// with the dedicated sender for this connection. The wait is
    /// bounded by an internal 500 ms `REGISTER_ACK_TIMEOUT`;
    /// on timeout or channel disconnect the call falls through
    /// to a **pre-unregistered** [`NetworkHandle`].  The
    /// pre-unregistered fallback uses slot #10.6b's same
    /// short-circuit machinery, which differs by method:
    /// `fetch_async` and `fetch_blocking` emit the synthetic
    /// terminal `Err("renderer unregistered")` reply (buffered
    /// for `fetch_async`, returned directly for
    /// `fetch_blocking`) so the renderer-side
    /// `pending_fetches[id]` Promise settles; `cancel_fetch`
    /// and `send` short-circuit by returning `false` (no
    /// synthetic event — the caller's bool return is the
    /// signal).  Healthy registration latency is sub-
    /// millisecond; the 500 ms ceiling is tight by design
    /// because this method is called from browser-thread paths
    /// (`App::open_new_tab`, `sw_coordinator::register`) that
    /// do not tolerate multi-second event-loop freezes —
    /// Copilot R1.  On timeout the helper also emits a follow-
    /// up `UnregisterRenderer` so a stalled-but-alive broker
    /// that resumes draining later cleans up the orphan entry
    /// itself (no reliance on the caller's eventual handle
    /// `Drop`).
    #[must_use]
    pub fn create_renderer_handle(&self) -> NetworkHandle {
        let client_id = CLIENT_ID_COUNTER.fetch_add(1, Ordering::Relaxed);
        let family = NetworkFamily(client_id);
        let (response_tx, response_rx) = crossbeam_channel::unbounded();
        let sender = register_with_ack(
            &self.control_tx,
            client_id,
            family,
            response_tx,
            "create_renderer_handle",
        );
        let pre_unregistered = sender.is_none();

        NetworkHandle {
            client_id,
            family,
            request_tx: sender.unwrap_or_else(RequestSender::disconnected),
            control_tx: self.control_tx.clone(),
            response_rx,
            buffered: std::cell::RefCell::new(VecDeque::new()),
            // Slot #10.6c: pre-set to `true` if the ack was lost
            // (timeout / disconnect).  Reuses slot #10.6b's
            // `unregistered` short-circuit machinery so the
            // user-observable error is consistent across "broker
            // dead at register time" and "broker tore us down
            // post-register" without inventing a new error
            // variant.  `false` on a healthy ack matches the
            // pre-#10.6c shape.
            unregistered: Arc::new(AtomicBool::new(pre_unregistered)),
            outstanding_fetches: std::cell::RefCell::new(HashSet::new()),
            #[cfg(feature = "test-hooks")]
            mock_responses: None,
            #[cfg(feature = "test-hooks")]
            recorded_requests: None,
            #[cfg(feature = "test-hooks")]
            recorded_outgoing: None,
        }
    }

    /// Get a reference to the shared cookie jar (for `document.cookie`).
    #[must_use]
    pub fn cookie_jar(&self) -> &Arc<crate::CookieJar> {
        &self.cookie_jar
    }

    /// Unregister a renderer. All its connections will be closed.
    pub fn unregister_renderer(&self, client_id: u64) {
        let _ = self
            .control_tx
            .send(NetworkProcessControl::UnregisterRenderer { client_id });
    }

    /// End every handle of `family`, as [`Self::unregister_renderer`] ends one:
    /// its fetches come back with an error and its sockets are closed. A sibling
    /// that is made later is unregistered from the start.
    ///
    /// For an owner that is left behind while it may still run. The broker keeps
    /// the family in memory until it exits.
    pub fn end_family(&self, family: NetworkFamily) {
        let _ = self
            .control_tx
            .send(NetworkProcessControl::EndFamily(family));
    }

    /// Shutdown the Network Process and wait for the thread to finish.
    pub fn shutdown(mut self) {
        let _ = self.control_tx.send(NetworkProcessControl::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for NetworkProcessHandle {
    fn drop(&mut self) {
        let _ = self.control_tx.send(NetworkProcessControl::Shutdown);
        // Join the broker thread for deterministic cleanup (skip during panics).
        if !std::thread::panicking() {
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// NetworkHandle (Renderer / Content thread side)
// ---------------------------------------------------------------------------

/// Test-only: the answers of a mock handle, by URL.
#[cfg(feature = "test-hooks")]
type MockResponses = std::collections::HashMap<String, Result<Response, String>>;

/// Handle held by a content thread for communicating with the Network Process.
///
/// All network operations go through this handle. The content thread never
/// directly accesses `NetClient`, `FetchHandle`, or I/O thread handles.
///
/// Events received during a blocking fetch (WS/SSE messages) are buffered
/// internally and returned by the next call to [`drain_events`](Self::drain_events).
pub struct NetworkHandle {
    /// Unique client identifier for this renderer.
    pub(super) client_id: u64,
    /// The family that this handle gives to its siblings.
    pub(super) family: NetworkFamily,
    /// Dedicated sender returned by the broker at registration.
    pub(super) request_tx: RequestSender,
    /// Control channel for registering sibling handles (e.g., for workers).
    pub(super) control_tx: crossbeam_channel::Sender<NetworkProcessControl>,
    /// Dedicated response channel (Network Process → this renderer).
    pub(super) response_rx: crossbeam_channel::Receiver<NetworkToRenderer>,
    /// Events buffered during blocking fetch (drained by `drain_events()`).
    /// Uses `RefCell` for interior mutability (content thread is single-threaded).
    /// `VecDeque` for O(1) front-pop: the elidex-js VM's `tick_network`
    /// realtime drain pops `batch` events off the FRONT
    /// ([`pop_buffered_front`](Self::pop_buffered_front)); with a `Vec`
    /// each `remove(0)` was O(n), making the drain O(n²) per tick on a
    /// busy WS/SSE stream (Codex R5-F2).
    pub(super) buffered: std::cell::RefCell<VecDeque<NetworkToRenderer>>,
    /// Slot #10.6b: set to `true` once this handle's drain has
    /// observed the [`NetworkToRenderer::RendererUnregistered`]
    /// back-edge.  Sender on the broker side is the
    /// `UnregisterRenderer` / broker `Shutdown` control branch
    /// in `dispatch::handle_control`; reader is every method
    /// that would otherwise enqueue work onto the now-stale
    /// `request_tx` (`fetch_async`, `fetch_blocking`,
    /// `cancel_fetch`, `send`).  Wrapped in `Arc<AtomicBool>`
    /// for forward compatibility: `NetworkHandle` is single-
    /// owner today (no `Clone` impl), but the broker hands the
    /// inner atomic to anything that needs to observe the flag
    /// from another owner — for example a future
    /// `Arc<NetworkHandle>` shared with a Web Worker thread or
    /// a side-table on the broker that cross-references the
    /// flag for diagnostics.  The `Arc` keeps the field correct
    /// under that future even if `NetworkHandle` itself stays
    /// `!Clone`.  Sibling handles
    /// ([`Self::create_sibling_handle`]) and disconnected
    /// handles get their own independent flag because each has
    /// its own response channel and only sees its own cid's
    /// marker.  Ordering: drain stores with `Release`, the
    /// short-circuit reads with `Acquire` — pre-empts the
    /// `SeqCst` review nit (no other shared state needs to be
    /// observed in any particular order relative to this flag).
    pub(super) unregistered: Arc<AtomicBool>,
    /// Slot #10.6b: in-flight [`FetchId`]s that the renderer has
    /// submitted via `fetch_async` / `fetch_blocking` and for
    /// which no terminal `FetchResponse` has yet been observed
    /// on the response channel. A request submitted during removal
    /// can outlive its receiver. When the renderer's
    /// drain observes [`NetworkToRenderer::RendererUnregistered`],
    /// every id still in this set gets a synthetic `Err` reply
    /// pushed onto `buffered` so the renderer-side
    /// `pending_fetches[id]` Promise settles on the very next
    /// drain.  `drain_events` /
    /// `drain_fetch_responses_only` route every observed
    /// `FetchResponse(id, _)` through `process_response` which
    /// removes `id` from this set before forwarding the event.
    /// `RefCell` (not `Mutex`) because the renderer side is
    /// single-threaded today; the borrow regions are short and
    /// non-nested by construction (see `process_response` /
    /// `fetch_async` — each call site borrows once for one
    /// `insert` / `remove` / `drain` and drops the guard
    /// immediately).
    pub(super) outstanding_fetches: std::cell::RefCell<HashSet<FetchId>>,
    /// Test-only: when `Some`, [`Self::fetch_blocking`] reads from the
    /// map instead of going through the broker.  Populated via
    /// [`Self::mock_with_responses`]; absent (`None`) for every
    /// production construction path.  The map keys on the URL
    /// serialisation — callers insert
    /// `(url::Url::parse(...).unwrap(), Ok(response) or Err(msg))`
    /// entries.  Each URL may hold **one** configured response
    /// because the backing store is a `HashMap` (duplicate keys
    /// overwrite at construction); that response is consumed on
    /// the first matching lookup (pop-then-return).  If a test
    /// needs the same URL to answer twice, either (a) use two
    /// distinct URLs, or (b) upgrade the store to
    /// `HashMap<String, VecDeque<...>>` first — R28.2.
    ///
    /// The siblings of a mock handle share this map and the two logs
    /// below; each has its own queue of arrived answers (`buffered`).
    #[cfg(feature = "test-hooks")]
    pub(super) mock_responses: Option<Arc<Mutex<MockResponses>>>,
    /// Test-only: log of every [`Request`] handed to
    /// [`Self::fetch_blocking`] on a mock handle.  Populated only
    /// when `mock_responses` is `Some` (i.e. the handle came from
    /// [`Self::mock_with_responses`]); production handles leave this
    /// `None` so we do not pay for the clone on the hot path.  Read
    /// out via [`Self::drain_recorded_requests`] — long-running
    /// tests should call that periodically because the log is
    /// unbounded.
    #[cfg(feature = "test-hooks")]
    pub(super) recorded_requests: Option<Arc<Mutex<Vec<Request>>>>,
    /// Test-only: log of every [`RendererToNetwork`] message
    /// handed to [`Self::send`] on a mock handle.  Populated only
    /// when `mock_responses` is `Some` (i.e. the handle came from
    /// [`Self::mock_with_responses`]); production handles leave
    /// this `None` so we do not pay for the clone on the
    /// realtime hot path.  Read out via
    /// [`Self::drain_recorded_outgoing`] — useful for asserting
    /// `WebSocketClose` / `EventSourceClose` emit in
    /// `Vm::unbind` teardown tests (D-12 `#11-net-ws-sse`
    /// CRIT-A).  The log is unbounded; tests should drain
    /// periodically.
    ///
    /// `RendererToNetwork` is not `Clone`, so the log stores the
    /// message via debug-printed string snapshots — sufficient for
    /// assertion patterns like "expected `WebSocketClose(0)` to
    /// appear" without dragging a `Clone` impl onto every variant
    /// payload.
    #[cfg(feature = "test-hooks")]
    pub(super) recorded_outgoing: Option<Arc<Mutex<Vec<String>>>>,
}

impl NetworkHandle {
    /// Create a disconnected `NetworkHandle` for tests and contexts where
    /// no Network Process is available (standalone pipelines, OOP iframes
    /// before proper handle wiring).
    ///
    /// `fetch_blocking()` will return an error; WS/SSE opens are silently dropped.
    #[must_use]
    pub fn disconnected() -> Self {
        // Create a channel pair and immediately drop the receiver,
        // making all sends on request_tx fail silently.
        let request_tx = RequestSender::disconnected();
        let (control_tx, _control_rx) = crossbeam_channel::unbounded();
        let (_response_tx, response_rx) = crossbeam_channel::unbounded();
        Self {
            client_id: 0,
            family: NetworkFamily(0),
            request_tx,
            control_tx,
            response_rx,
            buffered: std::cell::RefCell::new(VecDeque::new()),
            // Disconnected handles never see a broker-side
            // marker (the response channel is closed at
            // construction), so the flag stays `false`
            // forever — `send` already fails silently via the
            // dropped `request_rx`, so the short-circuit is a
            // no-op for this path.
            unregistered: Arc::new(AtomicBool::new(false)),
            outstanding_fetches: std::cell::RefCell::new(HashSet::new()),
            #[cfg(feature = "test-hooks")]
            mock_responses: None,
            #[cfg(feature = "test-hooks")]
            recorded_requests: None,
            #[cfg(feature = "test-hooks")]
            recorded_outgoing: None,
        }
    }

    /// Create a sibling handle sharing the same Network Process broker.
    ///
    /// Used to create the handle of each document and of each Web Worker.
    /// Each sibling has its own client ID, request receiver and response
    /// channel. Siblings share the control channel, broker and cookie jar.
    ///
    /// The sibling of a [`disconnected`](Self::disconnected) handle is a
    /// disconnected handle: there is no broker to register it with.
    ///
    /// **Blocks** on the broker's `RegisterRenderer` ack with the
    /// same 500 ms timeout semantics as
    /// [`NetworkProcessHandle::create_renderer_handle`] (slot
    /// #10.6c).  The tight ceiling matters here too: this helper
    /// is called from the JS `new Worker()` constructor (via
    /// `HostBridge::create_sibling_network_handle` →
    /// `globals::worker_constructor`), which the spec expects
    /// to return effectively-immediately — Copilot R1.  If the
    /// parent's `NetworkProcessHandle` is mid-shutdown when this
    /// is called, the ack times out / the channel disconnects
    /// and the sibling is returned in the **pre-unregistered**
    /// state with the same dual-form short-circuit as
    /// [`NetworkProcessHandle::create_renderer_handle`]:
    /// `fetch_async` / `fetch_blocking` synthesise the terminal
    /// `Err("renderer unregistered")`, while `cancel_fetch` /
    /// `send` simply return `false`.  This is the correct
    /// behaviour: panicking would destabilise renderer threads
    /// that legitimately race shutdown.  The helper also emits
    /// a follow-up `UnregisterRenderer` on timeout so a stalled-
    /// but-alive broker cleans up the orphan registration
    /// itself once it resumes draining.
    ///
    /// **Independent lifecycle**: each sibling has its own cid,
    /// response channel, and `unregistered` flag.  The parent's
    /// unregister state does NOT affect a freshly-spawned
    /// sibling — siblings model Web Workers, whose lifecycle is
    /// managed at the JS layer (HTML spec's worker termination
    /// algorithm runs from the document teardown), not at the
    /// network broker layer.  If the parent is mid-teardown
    /// when JS calls `new Worker()`, the embedder is responsible
    /// for short-circuiting at the JS layer; the network broker
    /// will register the sibling normally if the broker itself
    /// is alive.
    ///
    /// The family is shared: [`NetworkProcessHandle::end_family`] ends the
    /// sibling too, and a sibling made after it is pre-unregistered.
    #[must_use]
    pub fn create_sibling_handle(&self) -> Self {
        // Client id 0 is that of every disconnected handle.
        if self.client_id == 0 {
            let sibling = Self::disconnected();
            #[cfg(feature = "test-hooks")]
            let sibling = sibling.with_mock_of(self);
            return sibling;
        }

        let client_id = CLIENT_ID_COUNTER.fetch_add(1, Ordering::Relaxed);
        let (response_tx, response_rx) = crossbeam_channel::unbounded();
        let sender = register_with_ack(
            &self.control_tx,
            client_id,
            self.family,
            response_tx,
            "create_sibling_handle",
        );
        let pre_unregistered = sender.is_none();

        Self {
            client_id,
            family: self.family,
            request_tx: sender.unwrap_or_else(RequestSender::disconnected),
            control_tx: self.control_tx.clone(),
            response_rx,
            buffered: std::cell::RefCell::new(VecDeque::new()),
            // Siblings get fresh flag state.  Each has its own
            // response channel + cid, so the parent's unregister
            // marker is delivered only on the parent's response
            // channel, not here.  The flag is pre-set to `true`
            // only when the slot #10.6c ack handshake itself
            // failed for this sibling (broker hung / gone) so
            // the user-observable error matches a torn-down
            // renderer; otherwise the flag evolves through the
            // sibling's own `process_response` on observing its
            // own marker.
            unregistered: Arc::new(AtomicBool::new(pre_unregistered)),
            outstanding_fetches: std::cell::RefCell::new(HashSet::new()),
            #[cfg(feature = "test-hooks")]
            mock_responses: None,
            #[cfg(feature = "test-hooks")]
            recorded_requests: None,
            #[cfg(feature = "test-hooks")]
            recorded_outgoing: None,
        }
    }

    /// The family of this handle, for [`NetworkProcessHandle::end_family`].
    #[must_use]
    pub fn family(&self) -> NetworkFamily {
        self.family
    }

    /// Get this renderer's client ID.
    #[must_use]
    pub fn client_id(&self) -> u64 {
        self.client_id
    }

    /// This handle, answering from the map of `source` and writing to its
    /// logs if `source` is a mock.
    #[cfg(feature = "test-hooks")]
    fn with_mock_of(mut self, source: &Self) -> Self {
        self.mock_responses.clone_from(&source.mock_responses);
        self.recorded_requests.clone_from(&source.recorded_requests);
        self.recorded_outgoing.clone_from(&source.recorded_outgoing);
        self
    }

    /// Construct a mock handle that answers `fetch_blocking` from a
    /// pre-populated `URL → Result<Response, String>` map.  Intended
    /// for downstream unit tests (the Fetch surface in `elidex-js`)
    /// that need deterministic responses without a live Network
    /// Process.
    ///
    /// Entries are consumed on first match.  A request whose URL is
    /// not in the map resolves to `Err("mock: no response for {url}")`.
    /// The siblings of the handle answer from the same map.
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn mock_with_responses(responses: Vec<(url::Url, Result<Response, String>)>) -> Self {
        let map: std::collections::HashMap<String, Result<Response, String>> = responses
            .into_iter()
            .map(|(u, r)| (u.to_string(), r))
            .collect();
        let mut handle = Self::disconnected();
        handle.mock_responses = Some(Arc::new(Mutex::new(map)));
        handle.recorded_requests = Some(Arc::new(Mutex::new(Vec::new())));
        handle.recorded_outgoing = Some(Arc::new(Mutex::new(Vec::new())));
        handle
    }

    /// Drain and return the [`Request`]s observed by this mock
    /// handle and its siblings since the last drain.  Returns `Vec::new()` for
    /// non-mock handles.  Test-only.
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn drain_recorded_requests(&self) -> Vec<Request> {
        self.recorded_requests
            .as_ref()
            .map(|log| log.lock().unwrap().drain(..).collect())
            .unwrap_or_default()
    }

    /// Drain and return the debug-formatted
    /// [`RendererToNetwork`] messages observed by this mock
    /// handle's [`Self::send`], and by that of its siblings, since the
    /// last drain.  Returns `Vec::new()` for non-mock handles.  Test-only — used by
    /// the elidex-js WebSocket / EventSource teardown tests to
    /// assert `Vm::unbind` emits the per-conn `WebSocketClose` /
    /// `EventSourceClose` messages before clearing side-tables
    /// (D-12 `#11-net-ws-sse` CRIT-A).
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn drain_recorded_outgoing(&self) -> Vec<String> {
        self.recorded_outgoing
            .as_ref()
            .map(|log| log.lock().unwrap().drain(..).collect())
            .unwrap_or_default()
    }

    /// Async dispatch: enqueue a fetch and return its [`FetchId`]
    /// immediately.  The reply arrives via [`Self::drain_events`] as
    /// [`NetworkToRenderer::FetchResponse`] some time later.  Used by
    /// the elidex-js VM's async fetch path (M4-12 PR5) and by any
    /// embedder that drives its own event loop.
    ///
    /// Mock handles short-circuit identically to
    /// [`Self::fetch_blocking`] — the configured response is dropped
    /// onto the internal `buffered` queue under the freshly-allocated
    /// id, so a follow-up [`Self::drain_events`] returns the matching
    /// `FetchResponse(id, ...)`.  Each mock URL still answers exactly
    /// once (the `HashMap` `remove` is consumed on first match).
    ///
    /// Slot #10.6b: when this handle has already observed the
    /// broker's [`NetworkToRenderer::RendererUnregistered`]
    /// back-edge, the call short-circuits — a synthetic
    /// `Err("renderer unregistered")` reply is buffered under
    /// the new id so the renderer-side
    /// `pending_fetches[id]` Promise settles on the next drain
    /// without round-tripping through a broker that no longer
    /// has a `clients` entry for us.  The race window where
    /// the broker has started teardown but the marker has not
    /// yet been observed locally is closed by the private
    /// `outstanding_fetches` tracking — a `Fetch` sent in
    /// that window is dropped by the broker's stale-cid gate,
    /// but the id stays in `outstanding_fetches` until the
    /// marker arrives, at which point the private
    /// `process_response` helper synthesises a terminal
    /// `Err` for it.
    pub fn fetch_async(&self, request: Request) -> FetchId {
        let fetch_id = FetchId::next();

        #[cfg(feature = "test-hooks")]
        if let Some(ref map) = self.mock_responses {
            // Mock short-circuit runs BEFORE the unregister
            // gate so the test-hooks path stays oblivious to
            // the broker-lifecycle layer — mock handles are
            // disconnected() copies whose `unregistered` flag
            // never flips, but skipping the gate altogether
            // keeps this branch a pure deterministic answer.
            if let Some(ref log) = self.recorded_requests {
                log.lock().unwrap().push(request.clone());
            }
            let url_str = request.url.to_string();
            let result = map
                .lock()
                .unwrap()
                .remove(&url_str)
                .unwrap_or_else(|| Err(format!("mock: no response for {url_str}")));
            self.buffered
                .borrow_mut()
                .push_back(NetworkToRenderer::FetchResponse(fetch_id, result));
            return fetch_id;
        }

        // Slot #10.6b layer 1: handles whose drain has already
        // observed `RendererUnregistered` short-circuit here.
        if self.check_unregistered() {
            self.buffered
                .borrow_mut()
                .push_back(NetworkToRenderer::FetchResponse(
                    fetch_id,
                    Err("renderer unregistered".into()),
                ));
            return fetch_id;
        }

        self.submit_async(fetch_id, request);
        fetch_id
    }

    fn submit_async(&self, fetch_id: FetchId, request: Request) {
        self.outstanding_fetches.borrow_mut().insert(fetch_id);
        if self
            .request_tx
            .send(BrokerRequest::Fetch(fetch_id, request))
            .is_err()
        {
            // Removal publishes the marker before retiring the inbox.
            // Drain it with this ID still tracked so all pending replies
            // are emitted once, in submission order.
            if self.check_unregistered() {
                return;
            }
            self.outstanding_fetches.borrow_mut().remove(&fetch_id);
            self.buffered
                .borrow_mut()
                .push_back(NetworkToRenderer::FetchResponse(
                    fetch_id,
                    Err("network process disconnected".into()),
                ));
        }
    }

    /// Cancel an in-flight fetch.  Idempotent: calling on a
    /// completed / unknown id is harmless because the broker
    /// merely posts a synthesised `Err("aborted")` reply for that
    /// id and the renderer's pending-fetch table dedupes late
    /// arrivals (the second `remove` returns `None`).
    ///
    /// Cross-renderer isolation: the broker's cancel-token map is
    /// keyed by `(client_id, FetchId)`, so a renderer cannot
    /// cancel another renderer's in-flight fetch by guessing its
    /// id — a non-owner cancel becomes a no-op against the actual
    /// worker, and the synthetic aborted reply is delivered to
    /// the cancelling renderer where the absent pending-fetch
    /// entry causes it to be silently dropped.
    ///
    /// The broker releases admission capacity before sending its aborted reply.
    /// The worker observes the cancel handle and releases physical capacity on exit.
    ///
    /// Returns `true` if the cancel was queued, `false` if the
    /// broker is disconnected, or `false` once this handle has
    /// observed the broker's
    /// [`NetworkToRenderer::RendererUnregistered`] back-edge —
    /// in that case the renderer-side `pending_fetches[id]`
    /// Promise is already being settled by the synthesised
    /// `Err("renderer unregistered")` reply (slot #10.6b's
    /// straggler synthesis or the broker's
    /// `synthesise_aborted_replies_for_client` step), so a
    /// queued cancel would race the dead broker for no benefit.
    /// The short-circuit is inherited through [`Self::send`] —
    /// duplicating the check here would just double-drain the
    /// response channel on the cancel hot path (Copilot R1
    /// HX2).
    pub fn cancel_fetch(&self, id: FetchId) -> bool {
        self.send(RendererToNetwork::CancelFetch(id))
    }

    /// Send a blocking fetch request.
    ///
    /// The content thread blocks until the fetch completes (or times out
    /// at 30 seconds). Any WS/SSE events received while waiting are
    /// buffered internally and returned by the next [`drain_events`](Self::drain_events)
    /// call.
    ///
    /// Slot #10.6b: short-circuits with
    /// `Err("renderer unregistered")` if the handle has already
    /// observed the broker's
    /// [`NetworkToRenderer::RendererUnregistered`] back-edge.
    /// If the marker arrives mid-blocking-call (the broker tore
    /// us down between `request_tx.send` and the recv loop), the
    /// loop observes it inline, flips the flag, drains stragglers
    /// (every other tracked fetch) into `buffered`, and returns
    /// the unregistered Err for this call's `fetch_id`.  The
    /// buffered stragglers settle on the next `drain_events`,
    /// so no Promise is leaked across the teardown.
    pub fn fetch_blocking(&self, request: Request) -> Result<Response, String> {
        // Test-hooks mock short-circuit: when populated, the map
        // answers directly and the broker is never contacted.  Keeps
        // the blocking-path semantics (sync return) identical to the
        // live path from the caller's perspective.
        #[cfg(feature = "test-hooks")]
        if let Some(ref map) = self.mock_responses {
            // Record the request for later inspection (Referer
            // header verification, etc.).  Cloned because the
            // request itself is consumed below by the URL lookup.
            if let Some(ref log) = self.recorded_requests {
                log.lock().unwrap().push(request.clone());
            }
            let url_str = request.url.to_string();
            return map
                .lock()
                .unwrap()
                .remove(&url_str)
                .unwrap_or_else(|| Err(format!("mock: no response for {url_str}")));
        }

        // Slot #10.6b layer 1: short-circuit a handle whose
        // drain has already observed RendererUnregistered.
        if self.check_unregistered() {
            return Err("renderer unregistered".into());
        }

        let fetch_id = FetchId::next();
        self.submit_blocking(fetch_id, request)
    }

    fn submit_blocking(&self, fetch_id: FetchId, request: Request) -> Result<Response, String> {
        self.outstanding_fetches.borrow_mut().insert(fetch_id);
        if self
            .request_tx
            .send(BrokerRequest::Fetch(fetch_id, request))
            .is_err()
        {
            // This ID settles via the return value. Drain only earlier IDs.
            self.outstanding_fetches.borrow_mut().remove(&fetch_id);
            return Err(if self.check_unregistered() {
                "renderer unregistered".into()
            } else {
                "network process disconnected".into()
            });
        }

        let mut buf = self.buffered.borrow_mut();
        loop {
            match self.response_rx.recv_timeout(Duration::from_secs(30)) {
                Ok(NetworkToRenderer::FetchResponse(id, result)) if id == fetch_id => {
                    self.outstanding_fetches.borrow_mut().remove(&id);
                    return result;
                }
                Ok(NetworkToRenderer::FetchResponse(id, result)) => {
                    // Some other fetch's reply arrived while we
                    // were blocked on ours; route it through
                    // the bookkeeping (drops `id` from
                    // `outstanding_fetches`) and buffer for the
                    // next drain.
                    self.outstanding_fetches.borrow_mut().remove(&id);
                    buf.push_back(NetworkToRenderer::FetchResponse(id, result));
                }
                Ok(NetworkToRenderer::RendererUnregistered) => {
                    // Broker tore us down mid-call.  Flip the
                    // flag + synthesise terminal Err for every
                    // OTHER outstanding fetch (this call's
                    // `fetch_id` is returned directly below; we
                    // skip it in the straggler synthesis to
                    // avoid pushing a duplicate event into
                    // `buffered` when the caller's Promise is
                    // already being settled by our return).
                    self.unregistered.store(true, Ordering::Release);
                    // Sort by ascending `FetchId` (monotonic
                    // submission counter) so the synthetic
                    // straggler tail is deterministic — same
                    // contract as `process_response` (Copilot
                    // R2 HX4).
                    let mut stragglers: Vec<FetchId> =
                        self.outstanding_fetches.borrow_mut().drain().collect();
                    stragglers.sort_unstable_by_key(|id| id.0);
                    for sid in stragglers {
                        if sid == fetch_id {
                            continue;
                        }
                        buf.push_back(NetworkToRenderer::FetchResponse(
                            sid,
                            Err("renderer unregistered".into()),
                        ));
                    }
                    return Err("renderer unregistered".into());
                }
                Ok(other) => buf.push_back(other),
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                    self.outstanding_fetches.borrow_mut().remove(&fetch_id);
                    return Err("fetch timeout (30s)".into());
                }
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                    self.outstanding_fetches.borrow_mut().remove(&fetch_id);
                    return Err("network process disconnected".into());
                }
            }
        }
    }

    /// Send a message to the Network Process without waiting for a response.
    ///
    /// Returns `true` if the message was queued, `false` if the broker is disconnected.
    ///
    /// Slot #10.6b: short-circuits with `false` once this
    /// handle's drain has observed the broker's
    /// [`NetworkToRenderer::RendererUnregistered`] back-edge,
    /// so callers don't enqueue work onto a broker that has
    /// already torn down our `clients` entry.
    pub fn send(&self, msg: RendererToNetwork) -> bool {
        if self.check_unregistered() {
            return false;
        }
        #[cfg(feature = "test-hooks")]
        if let Some(ref log) = self.recorded_outgoing {
            log.lock().unwrap().push(format!("{msg:?}"));
        }
        if let RendererToNetwork::WebSocketOpen { commands, .. } = &msg {
            if !commands.bind(self.client_id) {
                return false;
            }
        }
        self.request_tx.send(BrokerRequest::Message(msg)).is_ok()
    }

    /// Enqueue a script command at the worker boundary, in script order.
    /// The broker can be busy forwarding other requests when the 101 arrives.
    pub fn send_ws_command(
        &self,
        socket: &crate::ws::WsCommandSender,
        cmd: crate::ws::WsCommand,
    ) -> bool {
        !self.check_unregistered() && socket.send(self.client_id, cmd)
    }

    /// Slot #10.6b helper: drain pending events on the response
    /// channel through [`Self::process_response`] and return
    /// whether the renderer-side `unregistered` flag is set.
    /// Exit point for the synchronous short-circuit in
    /// [`Self::fetch_async`] / [`Self::fetch_blocking`] /
    /// [`Self::cancel_fetch`] / [`Self::send`].
    ///
    /// Fast path: if the flag is already `true`, return
    /// immediately without touching the channel — the broker
    /// emits the marker exactly once per cid, so once observed
    /// re-polling can never flip the flag back.
    fn check_unregistered(&self) -> bool {
        if self.unregistered.load(Ordering::Acquire) {
            return true;
        }
        // Drain the channel into `buffered` so a marker that
        // arrived before this call has a chance to flip the
        // flag.  Must hold one borrow of `buffered` for the
        // whole loop because otherwise an interleaved
        // `process_response` straggler-synthesis push would
        // need a fresh borrow per call (RefCell would still
        // allow it — they're sequential — but the single
        // borrow is cheaper).
        let mut buf = self.buffered.borrow_mut();
        while let Ok(evt) = self.response_rx.try_recv() {
            self.process_response(evt, &mut |e| buf.push_back(e));
        }
        drop(buf);
        self.unregistered.load(Ordering::Acquire)
    }

    /// Slot #10.6b helper: route an event through the
    /// `outstanding_fetches` bookkeeping + the
    /// [`NetworkToRenderer::RendererUnregistered`] back-edge.
    /// `emit` receives every event the caller should forward
    /// (i.e. fetch responses, WS events, SSE events); the
    /// marker itself is consumed internally and replaced by
    /// synthetic `FetchResponse(id, Err("renderer unregistered"))`
    /// events for every still-tracked race-window fetch.
    ///
    /// Borrow scope: only `outstanding_fetches` is borrowed
    /// (briefly, for `remove` / `drain`); the caller is free
    /// to hold `buffered` borrowed across the call.
    pub(super) fn process_response<F>(&self, evt: NetworkToRenderer, emit: &mut F)
    where
        F: FnMut(NetworkToRenderer),
    {
        match evt {
            NetworkToRenderer::FetchResponse(id, result) => {
                self.outstanding_fetches.borrow_mut().remove(&id);
                emit(NetworkToRenderer::FetchResponse(id, result));
            }
            NetworkToRenderer::RendererUnregistered => {
                // Release: pairs with the Acquire load in
                // `check_unregistered`.  No other shared state
                // needs to be observed in any particular order
                // relative to the flag, so SeqCst is unnecessary.
                self.unregistered.store(true, Ordering::Release);
                // Drain ids the broker silently dropped via
                // its stale-cid gate (race-window submits
                // between the broker's
                // `synthesise_aborted_replies_for_client` step
                // and `clients.remove`), and emit a terminal
                // `Err` for each so the renderer-side
                // `pending_fetches[id]` Promise settles.
                //
                // Sort the drained ids by ascending `FetchId`
                // before emit so the synthetic tail is
                // deterministic.  `HashSet::drain` order is
                // non-deterministic; without the sort the
                // `drain_events` /
                // `drain_fetch_responses_only` "fetch replies
                // in arrival order" doc contract would be
                // violated for race-window stragglers
                // (Copilot R2 HX4).  `FetchId` is a monotonic
                // counter (`FETCH_ID_COUNTER` in `mod.rs`), so
                // ascending id order matches submission
                // order — the closest deterministic analogue
                // to "arrival order" for events the broker
                // never delivered.
                let mut stragglers: Vec<FetchId> =
                    self.outstanding_fetches.borrow_mut().drain().collect();
                stragglers.sort_unstable_by_key(|id| id.0);
                for id in stragglers {
                    emit(NetworkToRenderer::FetchResponse(
                        id,
                        Err("renderer unregistered".into()),
                    ));
                }
                // The marker itself is internal — never
                // surfaced to JS / embedder code.
            }
            other => emit(other),
        }
    }
}

impl Drop for NetworkHandle {
    fn drop(&mut self) {
        // Unregister from the broker so per-client resources are cleaned up.
        // Disconnected handles (client_id == 0) skip this.
        if self.client_id != 0 {
            let _ = self
                .control_tx
                .send(NetworkProcessControl::UnregisterRenderer {
                    client_id: self.client_id,
                });
        }
    }
}

impl std::fmt::Debug for NetworkHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NetworkHandle")
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

// ---------------------------------------------------------------------------
// Network Process thread spawn
// ---------------------------------------------------------------------------

/// Spawn the Network Process thread.
///
/// Returns a [`NetworkProcessHandle`] for the browser thread to manage
/// renderer registrations and lifecycle. For the start of the browser, which
/// cannot go on without it.
///
/// # Panics
///
/// If the thread cannot be started ([`try_spawn_network_process`]).
#[must_use]
pub fn spawn_network_process(client: NetClient) -> NetworkProcessHandle {
    try_spawn_network_process(client).expect("failed to spawn network process thread")
}

/// Spawn the Network Process thread, or return the error if the thread cannot
/// be started.
pub fn try_spawn_network_process(client: NetClient) -> std::io::Result<NetworkProcessHandle> {
    spawn_network_process_with_limit(client, MAX_CONCURRENT_FETCHES)
}

/// [`try_spawn_network_process`] with an explicit bound on concurrent fetch
/// workers (production uses [`MAX_CONCURRENT_FETCHES`]).
pub(crate) fn spawn_network_process_with_limit(
    client: NetClient,
    max_concurrent_fetches: usize,
) -> std::io::Result<NetworkProcessHandle> {
    let (control_tx, control_rx) = crossbeam_channel::unbounded();

    let cookie_jar = client.cookie_jar_arc();
    let client = Arc::new(client);
    let thread = std::thread::Builder::new()
        .name("elidex-network".into())
        .spawn(move || {
            network_process_main(client, control_rx, max_concurrent_fetches);
        })?;

    Ok(NetworkProcessHandle {
        control_tx,
        thread: Some(thread),
        cookie_jar,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::broker::requests::Requests;

    #[test]
    fn unregister_between_check_and_send_settles_each_fetch_once() {
        for blocking in [false, true] {
            let mut handle = NetworkHandle::disconnected();
            let mut requests = Requests::new();
            handle.request_tx = requests.register(1);
            let (responses, rx) = crossbeam_channel::unbounded();
            handle.response_rx = rx;
            let first = handle.fetch_async(Request::default());
            assert!(!handle.check_unregistered());
            responses
                .send(NetworkToRenderer::RendererUnregistered)
                .unwrap();
            requests.remove(1);
            let last = FetchId::next();
            let mut expected = vec![first];
            if blocking {
                assert_eq!(
                    handle
                        .submit_blocking(last, Request::default())
                        .unwrap_err(),
                    "renderer unregistered"
                );
            } else {
                handle.submit_async(last, Request::default());
                expected.push(last);
            }
            let actual: Vec<_> = handle
                .drain_events()
                .into_iter()
                .map(|event| {
                    let NetworkToRenderer::FetchResponse(id, Err(error)) = event else {
                        panic!("expected a terminal error");
                    };
                    assert_eq!(error, "renderer unregistered");
                    id
                })
                .collect();
            assert_eq!(actual, expected);
            assert!(handle.drain_events().is_empty());
            assert!(handle.outstanding_fetches.borrow().is_empty());
        }
    }
}
