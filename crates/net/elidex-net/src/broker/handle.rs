//! Handle types — [`NetworkProcessHandle`] (browser side) and
//! [`NetworkHandle`] (renderer / content thread side) — plus the
//! [`spawn_network_process`] entry point that boots the dedicated
//! Network Process thread.
//!
//! `NetworkHandle` is the only API surface a content thread sees;
//! all network access is mediated through one of its methods so
//! the renderer can run in an OS-level sandbox without direct IO
//! capability.

use super::renderer::{Notice, Pending};
#[cfg(any(test, doc))]
use super::NetworkToRenderer;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(feature = "test-hooks")]
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::{NetClient, Request, Response};

use super::dispatch::{network_process_main, MAX_CONCURRENT_FETCHES};
use super::issuer::Scope;
use super::issuer::{BrokerExit, BrokerLifetime};
#[cfg(feature = "test-hooks")]
use super::registry::ClientRegistry;
use super::requests::RequestSender;
use super::{BrokerRequest, FetchId, NetworkProcessControl, NetworkRoot, RendererToNetwork};

// ---------------------------------------------------------------------------
// NetworkProcessHandle (Browser side)
// ---------------------------------------------------------------------------

/// Handle held by the browser thread to control the Network Process.
///
/// Creates [`NetworkHandle`]s for content threads and manages the Network
/// Process lifecycle.
pub struct NetworkProcessHandle {
    lifetime: BrokerLifetime,
    control_tx: Arc<crossbeam_channel::Sender<NetworkProcessControl>>,
    thread: Option<JoinHandle<()>>,
    /// Shared cookie jar from the `NetClient` (for `document.cookie` access).
    cookie_jar: Arc<crate::CookieJar>,
}

impl NetworkProcessHandle {
    /// Create a renderer whose branch lasts until its last handle is dropped.
    /// The standalone window moves to [`Self::create_root`] in preparation for
    /// stage 4 and the service worker in stage 7. Remove this entry then.
    #[must_use]
    pub fn create_renderer_handle(&self) -> NetworkHandle {
        self.lifetime
            .scope()
            .child()
            .first_renderer(&self.control_tx)
    }

    /// Get a reference to the shared cookie jar (for `document.cookie`).
    #[must_use]
    pub fn cookie_jar(&self) -> &Arc<crate::CookieJar> {
        &self.cookie_jar
    }

    /// Create a retirement authority and its first renderer. Keep the root
    /// on the browser side. Dropping it also retires the renderer and its
    /// descendants. Registration waits at most 500 ms for a broker reply.
    pub fn create_root(&self) -> (NetworkRoot, NetworkHandle) {
        self.lifetime.scope().create_root(&self.control_tx)
    }

    #[cfg(test)]
    pub(super) fn unregister_renderer(&self, id: u64) {
        self.lifetime.scope().retire(id);
    }

    /// Stop the broker. Network workers cannot synchronously join a
    /// broker that may be waiting for their own completion.
    pub fn shutdown(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        if let Some(thread) = self.thread.take() {
            self.lifetime.close();
            let _ = self.control_tx.send(NetworkProcessControl::Shutdown);
            if !std::thread::panicking() && !crate::runtime::on_worker() {
                let _ = thread.join();
            }
        }
    }
}

impl Drop for NetworkProcessHandle {
    fn drop(&mut self) {
        self.stop();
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
/// Events arriving during a blocking fetch stay on the renderer channel
/// until the next drain, such as [`drain_events`](Self::drain_events).
pub struct NetworkHandle {
    /// Unique client identifier for this renderer.
    pub(super) client_id: u64,
    // A renderer can keep this handle across multiple documents.
    pub(super) next_ws: std::cell::Cell<u64>,
    pub(super) next_sse: std::cell::Cell<u64>,
    /// The scope that this handle gives to its siblings.
    pub(super) scope: Scope,
    /// Dedicated sender returned by the broker at registration.
    pub(super) request_tx: RequestSender,
    /// Control channel for registering sibling handles (e.g., for workers).
    pub(super) control_tx: Arc<crossbeam_channel::Sender<NetworkProcessControl>>,
    /// Dedicated response channel (Network Process → this renderer).
    pub(super) local_output: Option<super::renderer::Output>,
    pub(super) response_rx: crossbeam_channel::Receiver<Notice>,
    /// Number of realtime positions removed from the shared buffer by all drains.
    pub(super) realtime_consumed: std::cell::Cell<u64>,
    /// A callback may collect new arrivals while the current prefix is being
    /// dispatched. Keep the unconsumed events visible to GC and pop in O(1).
    pub(super) buffered: std::cell::RefCell<VecDeque<Notice>>,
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
    /// One row per async fetch, from submission until consumption.
    pub(super) pending: Pending,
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
    #[cfg(feature = "test-hooks")]
    pub(super) mock_streams:
        std::cell::RefCell<std::collections::HashMap<super::work::Operation, BrokerRequest>>,
}

impl NetworkHandle {
    /// Allocate the next WebSocket ID for this client across document changes.
    pub fn alloc_ws_conn_id(&self) -> u64 {
        let id = self.next_ws.get();
        self.next_ws.set(id + 1);
        id
    }

    /// Allocate the next EventSource ID in this client's independent SSE sequence.
    pub fn alloc_sse_conn_id(&self) -> u64 {
        let id = self.next_sse.get();
        self.next_sse.set(id + 1);
        id
    }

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
        let pending = super::renderer::Pending::default();
        let (output, response_rx) = pending.channel();
        Self {
            client_id: 0,
            next_ws: std::cell::Cell::default(),
            next_sse: std::cell::Cell::default(),
            scope: Scope::unavailable(true),
            request_tx,
            control_tx: Arc::new(control_tx),
            local_output: Some(output),
            response_rx,
            realtime_consumed: std::cell::Cell::default(),
            buffered: std::cell::RefCell::new(VecDeque::new()),
            // No broker marker. The local output still carries failed opens.
            unregistered: Arc::new(AtomicBool::new(false)),
            pending,
            #[cfg(feature = "test-hooks")]
            mock_responses: None,
            #[cfg(feature = "test-hooks")]
            recorded_requests: None,
            #[cfg(feature = "test-hooks")]
            recorded_outgoing: None,
            #[cfg(feature = "test-hooks")]
            mock_streams: std::cell::RefCell::default(),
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
    /// Ending the tree via [`NetworkRoot::end`] ends the
    /// sibling too, and a sibling made after it is pre-unregistered.
    #[must_use]
    pub fn create_sibling_handle(&self) -> Self {
        self.register_sibling(super::register::REGISTER_ACK_TIMEOUT)
            .0
    }

    /// Register a new client, or return `None` for an intentionally offline source.
    ///
    /// # Errors
    /// Returns the broker's registration failure without exposing the rejected client.
    pub fn try_create_sibling_handle(&self) -> Result<Option<Self>, super::RegistrationError> {
        if self.scope.offline() {
            return Ok(None);
        }
        let (handle, result) = self.register_sibling(super::register::REGISTER_ACK_TIMEOUT);
        result.map(|()| Some(handle))
    }

    pub(super) fn register_sibling(
        &self,
        timeout: Duration,
    ) -> (Self, Result<(), super::RegistrationError>) {
        self.register_endpoint(None, timeout)
    }

    pub(super) fn register_endpoint(
        &self,
        parent: Option<u64>,
        timeout: Duration,
    ) -> (Self, Result<(), super::RegistrationError>) {
        let deadline =
            std::time::Instant::now() + timeout.min(super::register::REGISTER_ACK_TIMEOUT);
        // Failed registration keeps a live scope for a later retry.
        if self.client_id == 0 && !self.scope.live() {
            return (
                Self::disconnected(),
                Err(super::RegistrationError::Disconnected),
            );
        }
        #[cfg(feature = "test-hooks")]
        if self.mock_responses.is_some() {
            let mut handle = Self::disconnected().with_mock_of(self);
            return if self.scope.mock_client(&mut handle, parent) {
                (handle, Ok(()))
            } else {
                (
                    Self::disconnected(),
                    Err(super::RegistrationError::Disconnected),
                )
            };
        }

        self.scope
            .issue_until(&self.control_tx, parent, "create_sibling_handle", deadline)
    }

    /// Start an isolated broker and return its first registered client.
    /// A retired tree has no frame network.
    ///
    /// # Errors
    /// Returns an error on spawn or registration failure in a live tree.
    pub fn create_frame_network(
        &self,
        spawn: impl FnOnce() -> std::io::Result<NetworkProcessHandle>,
    ) -> std::io::Result<Option<(Self, NetworkProcessHandle)>> {
        if !self.scope.live() {
            return Ok(None);
        }
        let broker = spawn()?;
        let (handle, registered) = self.scope.attach(&broker.control_tx, &broker.lifetime);
        if !self.scope.live() {
            return Ok(None);
        }
        registered.map_err(|e| std::io::Error::other(format!("frame registration: {e:?}")))?;
        Ok(Some((handle, broker)))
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
        if !Scope::new(ClientRegistry::default()).mock_client(&mut handle, None) {
            return Self::disconnected();
        }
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
    /// Mocks and failed submissions queue one local result. Once the
    /// registration ends, the registry settles outstanding fetches,
    /// including requests the broker has not read yet.
    pub fn fetch_async(&self, request: Request) -> FetchId {
        let fetch_id = FetchId::next();

        #[cfg(feature = "test-hooks")]
        if self.mock_responses.is_some() {
            let result = self
                .fetch_blocking(request)
                .map_err(super::FetchFailure::Network);
            let batch = self
                .scope
                .registry()
                .with_client(self.client_id, |_| self.stage_local(fetch_id, result));
            match batch {
                Some(batch) => {
                    let _ = super::outbox::flush(batch);
                }
                None => self.local_reply(
                    fetch_id,
                    Err(super::FetchFailure::Network("renderer unregistered".into())),
                ),
            }
            return fetch_id;
        }

        // Slot #10.6b layer 1: handles whose drain has already
        // observed `RendererUnregistered` short-circuit here.
        if self.check_unregistered() {
            self.local_reply(
                fetch_id,
                Err(super::FetchFailure::Network("renderer unregistered".into())),
            );
            return fetch_id;
        }

        self.submit_async(fetch_id, request);
        fetch_id
    }

    fn submit_async(&self, fetch_id: FetchId, request: Request) {
        let submit = || {
            self.pending.reserve(fetch_id);
            self.request_tx
                .send(BrokerRequest::Fetch(fetch_id, request))
        };
        if self.client_id == 0 {
            if submit().is_err() {
                self.local_reply(
                    fetch_id,
                    Err(super::FetchFailure::Network(
                        "network process disconnected".into(),
                    )),
                );
            }
        } else {
            let batch = self.scope.registry().with_client(self.client_id, |_| {
                let rejected = submit().err();
                let batch = rejected.as_ref().and_then(|_| {
                    self.stage_local(
                        fetch_id,
                        Err(super::FetchFailure::Network(
                            "network process disconnected".into(),
                        )),
                    )
                });
                (batch, rejected)
            });
            match batch {
                Some((batch, _rejected)) => {
                    let _ = super::outbox::flush(batch);
                }
                None => self.local_reply(
                    fetch_id,
                    Err(super::FetchFailure::Network("renderer unregistered".into())),
                ),
            }
        }
    }

    /// Cancel a waiting or active fetch. Only the owner gets an aborted
    /// reply, and only if cancellation wins the race with completion.
    /// Returns whether the cancellation was queued.
    pub fn cancel_fetch(&self, id: FetchId) -> bool {
        self.send(RendererToNetwork::CancelFetch(id))
    }

    /// Send a blocking fetch request.
    ///
    /// Wait up to 30 seconds on a private reply channel. Unrelated fetch
    /// and realtime events stay in their original queue during the wait.
    /// Retirement drops unread requests and aborts admitted ones.
    pub fn fetch_blocking(&self, request: Request) -> Result<Response, String> {
        // Test-hooks mock short-circuit: when populated, the map
        // answers directly and the broker is never contacted.  Keeps
        // the blocking-path semantics (sync return) identical to the
        // live path from the caller's perspective.
        #[cfg(feature = "test-hooks")]
        if let Some(ref map) = self.mock_responses {
            return self
                .scope
                .registry()
                .with_client(self.client_id, |_| {
                    if let Some(ref log) = self.recorded_requests {
                        log.lock().unwrap().push(request.clone());
                    }
                    let url_str = request.url.to_string();
                    map.lock()
                        .unwrap()
                        .remove(&url_str)
                        .unwrap_or_else(|| Err(format!("mock: no response for {url_str}")))
                })
                .unwrap_or_else(|| Err("renderer unregistered".into()));
        }

        // Slot #10.6b layer 1: short-circuit a handle whose
        // drain has already observed RendererUnregistered.
        if self.check_unregistered() {
            return Err("renderer unregistered".into());
        }

        let fetch_id = FetchId::next();
        self.submit_blocking(fetch_id, request, Duration::from_secs(30))
    }

    pub(super) fn submit_blocking(
        &self,
        fetch_id: FetchId,
        request: Request,
        timeout: Duration,
    ) -> Result<Response, String> {
        if crate::runtime::on_worker() {
            return Err("blocking fetch from network worker".into());
        }
        let deadline = std::time::Instant::now() + timeout;
        let (tx, rx) = crossbeam_channel::bounded(1);
        let submit = || {
            self.request_tx.send(BrokerRequest::Scheduled(
                fetch_id,
                request,
                Some(deadline),
                Some(tx.clone()),
                None,
            ))
        };
        let accepted = if self.client_id == 0 {
            submit().is_ok()
        } else {
            self.scope
                .registry()
                .with_client(self.client_id, |dest| {
                    dest.blocking.insert(fetch_id, tx.clone());
                    submit().inspect_err(|_| {
                        dest.blocking.remove(&fetch_id);
                    })
                })
                // The registration can be gone before the broker sends its marker.
                // Only a failed send on a live registration needs channel diagnosis.
                .ok_or("renderer unregistered")?
                .is_ok()
        };
        drop(tx);
        if !accepted {
            return Err(self.blocking_disconnect());
        }
        self.wait_for_fetch(fetch_id, deadline, rx)
    }

    fn blocking_disconnect(&self) -> String {
        if self.check_unregistered() {
            "renderer unregistered".into()
        } else {
            "network process disconnected".into()
        }
    }

    pub(super) fn wait_for_fetch(
        &self,
        fetch_id: FetchId,
        deadline: std::time::Instant,
        rx: crossbeam_channel::Receiver<Result<Response, String>>,
    ) -> Result<Response, String> {
        // A ready value can win recv_deadline even past the deadline.
        // Check before consuming it, including after the blocking wait.
        let result = rx.recv_deadline(deadline);
        let active = self.client_id == 0
            || self
                .scope
                .registry()
                .with_client(self.client_id, |dest| dest.blocking.remove(&fetch_id))
                .flatten()
                .is_some();
        if std::time::Instant::now() >= deadline
            || matches!(result, Err(crossbeam_channel::RecvTimeoutError::Timeout))
        {
            drop(rx);
            drop(result);
            let _ = self
                .request_tx
                .send(BrokerRequest::Message(RendererToNetwork::CancelFetch(
                    fetch_id,
                )));
            return Err("fetch timeout (30s)".into());
        }
        match result.map_err(|_| self.blocking_disconnect())? {
            Ok(_) if !active => Err("aborted".into()),
            other => other,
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
        use super::work::Operation;
        #[cfg(feature = "test-hooks")]
        if let Some(ref log) = self.recorded_outgoing {
            log.lock().unwrap().push(format!("{msg:?}"));
        }
        match &msg {
            RendererToNetwork::WebSocketOpen {
                conn_id, commands, ..
            } => {
                if !commands.bind(self.client_id) {
                    return false;
                }
                return self.open_stream(Operation::WebSocket(*conn_id), msg);
            }
            RendererToNetwork::EventSourceOpen { conn_id, .. } => {
                return self.open_stream(Operation::EventSource(*conn_id), msg);
            }
            RendererToNetwork::WebSocketClose(id) | RendererToNetwork::WebSocketCollected(id) => {
                self.abandon(Some(Operation::WebSocket(*id)));
            }
            RendererToNetwork::EventSourceClose(id) => {
                self.abandon(Some(Operation::EventSource(*id)));
            }
            RendererToNetwork::Shutdown => self.abandon(None),
            RendererToNetwork::CancelFetch(_) => {}
        }
        if self.check_unregistered() {
            return false;
        }
        let submit = || self.request_tx.send(BrokerRequest::Message(msg));
        if self.client_id == 0 {
            submit().is_ok()
        } else {
            self.scope
                .registry()
                .with_client(self.client_id, |_| submit())
                .is_some_and(|result| result.is_ok())
        }
    }

    /// Enqueue a script command at the worker boundary, in script order.
    /// The broker can be busy forwarding other requests when the 101 arrives.
    pub fn send_ws_command(
        &self,
        socket: &crate::ws::WsCommandSender,
        cmd: crate::ws::WsCommand,
    ) -> bool {
        // Retirement and enqueue share one ordering point. A rejected
        // payload returns across the registry lock before being dropped.
        self.scope
            .registry()
            .with_client(self.client_id, |_| socket.send(self.client_id, cmd))
            .is_some_and(|result| result.is_ok())
    }

    fn check_unregistered(&self) -> bool {
        if !self.unregistered.load(Ordering::Acquire) {
            self.collect_arrivals();
        }
        self.unregistered.load(Ordering::Acquire)
    }
}

impl Drop for NetworkHandle {
    fn drop(&mut self) {
        // Unregister from the broker so per-client resources are cleaned up.
        // Disconnected handles (client_id == 0) skip this.
        if self.client_id != 0 {
            self.scope.retire(self.client_id);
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
/// workers per client (production uses [`MAX_CONCURRENT_FETCHES`]).
pub(crate) fn spawn_network_process_with_limit(
    client: NetClient,
    max_concurrent_fetches: usize,
) -> std::io::Result<NetworkProcessHandle> {
    let (control_tx, control_rx) = crossbeam_channel::unbounded();

    let runtime = crate::runtime::broker()?;
    let cookie_jar = client.cookie_jar_arc();
    let client = Arc::new(client);
    let lifetime = BrokerLifetime::default();
    let guard = BrokerExit(lifetime.clone());
    let thread = std::thread::Builder::new()
        .name("elidex-network".into())
        .spawn(move || {
            let _exit = guard;
            network_process_main(client, control_rx, max_concurrent_fetches, runtime);
        })?;

    Ok(NetworkProcessHandle {
        lifetime,
        control_tx: Arc::new(control_tx),
        thread: Some(thread),
        cookie_jar,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_completion_cannot_settle_a_timed_out_call_again() {
        let handle = NetworkHandle::disconnected();
        let (tx, rx) = crossbeam_channel::bounded(1);
        tx.try_send(Err("completed".into())).unwrap();
        assert!(handle
            .wait_for_fetch(FetchId::next(), std::time::Instant::now(), rx)
            .unwrap_err()
            .contains("timeout"));
        assert!(tx
            .try_send(Err("late".into()))
            .unwrap_err()
            .is_disconnected());
        assert!(handle.drain_events().is_empty());
    }

    #[test]
    fn unregister_between_check_and_send_settles_each_fetch_once() {
        for blocking in [false, true] {
            let broker = spawn_network_process(NetClient::default());
            let (owner, handle) = broker.create_root();
            let first = FetchId::next();
            handle.pending.reserve(first);
            assert!(!handle.check_unregistered());
            owner.end();
            let last = FetchId::next();
            let mut expected = vec![first];
            if blocking {
                assert_eq!(
                    handle
                        .submit_blocking(last, Request::default(), Duration::from_secs(30))
                        .unwrap_err(),
                    "renderer unregistered"
                );
            } else {
                handle.submit_async(last, Request::default());
                expected.push(last);
            }
            // The unregister marker's sender may still be flushing the local reply.
            broker.shutdown();
            let actual: Vec<_> = handle
                .drain_events()
                .into_iter()
                .map(|event| {
                    let NetworkToRenderer::FetchResponse(id, Err(error)) = event else {
                        panic!("expected a terminal error");
                    };
                    assert_eq!(error, crate::broker::FetchFailure::Retired);
                    id
                })
                .collect();
            assert_eq!(actual, expected);
            assert!(handle.drain_events().is_empty());
            assert!(handle.pending.is_empty());
        }
    }

    #[test]
    fn a_frame_network_requires_the_first_registration_to_finish() {
        let process = spawn_network_process(NetClient::default());
        let root = process.create_renderer_handle();
        let (tx, rx) = crossbeam_channel::unbounded();
        let client = Arc::new(NetClient::new_credentialless());
        let (done, finished) = crossbeam_channel::bounded(1);
        let thread = std::thread::spawn(move || {
            let receive = || rx.recv_timeout(Duration::from_secs(3)).unwrap();
            let NetworkProcessControl::RegisterRenderer {
                client_id, ack_tx, ..
            } = receive()
            else {
                panic!("expected registration");
            };
            // The withdrawal proves the deadline passed without a scheduling assumption.
            assert!(
                matches!(receive(), NetworkProcessControl::UnregisterRenderer { client_id: withdrawn } if withdrawn == client_id)
            );
            assert!(matches!(receive(), NetworkProcessControl::Shutdown));
            let mut requests = crate::broker::requests::Requests::new();
            assert!(ack_tx.send(requests.register(client_id)).is_err());
            done.send(()).unwrap();
        });
        let result = root.create_frame_network(|| {
            Ok(NetworkProcessHandle {
                lifetime: BrokerLifetime::default(),
                control_tx: Arc::new(tx),
                cookie_jar: client.cookie_jar_arc(),
                thread: Some(thread),
            })
        });
        assert!(result.is_err());
        finished.try_recv().unwrap();
        assert!(!root.retirement().retired());
    }

    #[test]
    fn retired_frame_broker_exits_while_the_parent_keeps_its_handle() {
        let process = spawn_network_process(NetClient::default());
        let root = process.create_renderer_handle();
        let (_frame, mut dedicated) = root
            .create_frame_network(|| Ok(spawn_network_process(NetClient::default())))
            .unwrap()
            .unwrap();
        let thread = dedicated.thread.take().unwrap();
        let (done, rx) = crossbeam_channel::bounded(1);
        std::thread::spawn(move || {
            let _ = done.send(thread.join().is_ok());
        });
        root.scope.end();
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)), Ok(true));
        assert_ne!(process.create_renderer_handle().client_id(), 0);
    }

    #[test]
    fn offline_and_retired_sources_have_distinct_registration_results() {
        assert!(matches!(
            NetworkHandle::disconnected().try_create_sibling_handle(),
            Ok(None)
        ));
        let process = spawn_network_process(NetClient::default());
        let (owner, source) = process.create_root();
        let child = source.try_create_sibling_handle().unwrap().unwrap();
        assert_ne!(child.client_id(), source.client_id());
        let retirement = child.retirement();
        drop(child);
        assert!(retirement.retired());
        assert!(!source.retirement().retired());
        owner.end();
        assert!(matches!(
            source.try_create_sibling_handle(),
            Err(super::super::RegistrationError::Disconnected)
        ));
    }

    #[cfg(feature = "test-hooks")]
    #[test]
    fn retired_mock_refuses_registration() {
        let root = NetworkHandle::mock_with_responses(Vec::new());
        root.scope.end();
        assert!(root.create_sibling_handle().mock_responses.is_none());
        assert!(matches!(
            root.subscribe_fetches(Duration::from_secs(1)),
            Err(super::super::RegistrationError::Disconnected)
        ));
    }
}

#[cfg(test)]
mod ordering_tests {
    use super::*;

    #[test]
    fn gate_local_rejection_follows_an_earlier_abort() {
        let broker = spawn_network_process(NetClient::default());
        let (root, handle) = broker.create_root();
        let first = FetchId::next();
        handle.pending.reserve(first);
        assert!(!handle.check_unregistered());
        root.end();
        let second = FetchId::next();
        handle.submit_async(second, Request::default());
        // Join the broker in case it claimed the outbox while sending the marker.
        broker.shutdown();
        let replies = handle.drain_fetch_responses_only();
        assert!(
            matches!(replies.as_slice(), [(a, Err(_)),(b, Err(_))] if *a == first && *b == second),
            "{replies:?}"
        );
    }
}
