//! Network Process worker thread: main loop, per-renderer state
//! machine, fetch dispatcher, WS/SSE forwarders.
//!
//! [`network_process_main`] runs on the dedicated `elidex-network`
//! OS thread spawned by [`super::handle::spawn_network_process`]
//! and owns the [`NetworkProcessState`] for the broker's lifetime.

use std::collections::HashMap;
use std::sync::Arc;
#[cfg(test)]
use std::time::Duration;
use std::time::Instant;
mod waiting;
use super::FetchEvent;
use waiting::{Pending, Waiting};

use super::requests::{Requests, Turn};
use crossbeam_channel::{self, TryRecvError};

use crate::sse::{SseCommand, SseEvent, SseHandle};
use crate::ws::{WsCommand, WsEvent, WsHandle};
use crate::NetClient;

use super::cancel::{CancelMap, CancelMapEntryGuard, Reply};
use super::{
    BrokerRequest, FamilyId, FetchId, NetworkProcessControl, NetworkToRenderer, RendererToNetwork,
    Request,
};

#[cfg(test)]
mod request_tests;
#[cfg(test)]
mod sse_tests;
mod teardown;
#[cfg(test)]
mod ws_tests;

// ---------------------------------------------------------------------------
// Worker entry point
// ---------------------------------------------------------------------------

/// Main loop of the Network Process thread.
#[allow(clippy::needless_pass_by_value)] // Owned channels consumed by the thread.
pub(super) fn network_process_main(
    client: Arc<NetClient>,
    control_rx: crossbeam_channel::Receiver<NetworkProcessControl>,
    max_concurrent_fetches: usize,
    runtime: &'static tokio::runtime::Handle,
) {
    let mut state = NetworkProcessState::with_runtime(max_concurrent_fetches, runtime);

    #[cfg(test)]
    {
        state.probe = client.probe.clone();
    }
    loop {
        // Event-driven wait: block until ANY channel has data.
        // Uses crossbeam's dynamic `Select` to multiplex control, request,
        // and all WS/SSE event channels. Wakes on any event with near-zero
        // latency; 1-second timeout ensures periodic cleanup when idle.
        if !state.requests.has_backlog() {
            let mut sel = crossbeam_channel::Select::new();
            sel.recv(&state.worker_done_rx);
            sel.recv(&state.released_rx);
            sel.recv(&control_rx);
            state.requests.listen(&mut sel);
            for handle in state.ws_handles.values() {
                sel.recv(&handle.event_rx);
            }
            for handle in state.sse_handles.values() {
                sel.recv(&handle.event_rx);
            }
            // Block until at least one channel is ready, or timeout for
            // periodic cleanup of finished I/O threads.
            // `ready_timeout` returns the index of a ready channel without
            // consuming the operation (unlike `select_timeout`).
            let delay = state.waiting.delay(Instant::now());
            #[cfg(test)]
            let delay = if let Some(probe) = &state.probe {
                if state.parents == 0 && state.active_workers != 0 && !state.waiting.is_empty() {
                    // No cleanup tick can rescue a missing release notification.
                    let _ = probe.send(crate::runtime::Probe::IdleWithChild);
                    Duration::from_secs(60)
                } else {
                    delay
                }
            } else {
                delay
            };
            let _ = sel.ready_timeout(delay);
        }

        // Drain all channels (non-blocking). We don't care which channel
        // woke us — process everything that's available.

        // 1. Control messages first (register/unregister/shutdown).
        while let Ok(ctrl) = control_rx.try_recv() {
            if !state.handle_control(ctrl) {
                #[cfg(test)]
                if let Some(probe) = &state.probe {
                    let _ = probe.send(crate::runtime::Probe::Stopped);
                }
                return;
            }
        }

        // 2. Renderer requests (up to 64 per iteration).
        state.drain_requests(&client);

        state.parents -= state.worker_done_rx.try_iter().count();
        while let Ok(id) = state.released_rx.try_recv() {
            state.release_start(id);
        }
        state.start_waiting_fetches(&client);

        // 3. Forward WS/SSE events from I/O threads to renderers.
        state.forward_ws_events();
        state.forward_sse_events();

        // 4. Clean up finished I/O threads.
        state.cleanup_finished();
    }
}

// ---------------------------------------------------------------------------
// Internal state
// ---------------------------------------------------------------------------

/// Maximum concurrent fetch reservations per registered client.
pub(super) const MAX_CONCURRENT_FETCHES: usize = 64;

/// A registered renderer.
struct Client {
    started: usize,
    family: FamilyId,
    ended: Arc<std::sync::atomic::AtomicBool>,
    response_tx: crossbeam_channel::Sender<NetworkToRenderer>,
}

/// Internal state of the Network Process.
struct NetworkProcessState {
    requests: Requests,
    /// Registered renderer clients, by `client_id`.
    clients: HashMap<u64, Client>,
    /// Active WebSocket connections: `(client_id, conn_id)` → `WsHandle`.
    ws_handles: HashMap<(u64, u64), WsHandle>,
    /// Active SSE connections: `(client_id, conn_id)` → `SseHandle`.
    sse_handles: HashMap<(u64, u64), SseHandle>,
    runtime: &'static tokio::runtime::Handle,
    parents: usize,
    #[cfg(test)]
    probe: Option<crossbeam_channel::Sender<crate::runtime::Probe>>,
    released_tx: crossbeam_channel::Sender<u64>,
    released_rx: crossbeam_channel::Receiver<u64>,
    broker_limit: usize,
    /// Upper bound on active reservations per client.
    max_concurrent_fetches: usize,
    active_workers: usize,
    worker_done_tx: crossbeam_channel::Sender<()>,
    worker_done_rx: crossbeam_channel::Receiver<()>,
    waiting: Waiting,
    subscribers: HashMap<u64, Arc<crossbeam_channel::Sender<FetchEvent>>>,
    /// In-flight fetch cancellation tokens, keyed by
    /// `(client_id, FetchId)` (see [`CancelMap`] for why the
    /// composite key is required for cross-client cancel
    /// isolation).  `Fetch` inserts before spawning the worker;
    /// the worker removes on completion via
    /// [`CancelMapEntryGuard`]; `CancelFetch` looks up the key
    /// pair + triggers + removes (so the worker's later guard
    /// drop is a no-op).
    cancel_tokens: CancelMap,
    /// Background teardown threads spawned by
    /// [`Self::close_all_for_client`].  Each owns a batch of
    /// `(JoinHandle<()>, CancelHandle)` pairs whose grace +
    /// cancel + join sequence runs OFF the broker thread, so a
    /// renderer with slow-to-close realtime sockets cannot
    /// inject the `GRACEFUL_CLOSE_GRACE` window's worth of
    /// latency into fetch dispatch / event forwarding for
    /// other renderers (slot #10.6a Copilot R3 HX14).
    /// `cleanup_finished` reaps finished entries; the broker
    /// `Shutdown` path joins remaining threads before exit so
    /// `NetworkProcessHandle::shutdown` only returns once every
    /// realtime worker is gone.
    pending_teardowns: Vec<std::thread::JoinHandle<()>>,
}

impl NetworkProcessState {
    #[cfg(test)]
    fn new(max_concurrent_fetches: usize) -> Self {
        Self {
            broker_limit: max_concurrent_fetches,
            ..Self::with_runtime(max_concurrent_fetches, crate::runtime::broker().unwrap())
        }
    }

    fn with_runtime(
        max_concurrent_fetches: usize,
        runtime: &'static tokio::runtime::Handle,
    ) -> Self {
        let (worker_done_tx, worker_done_rx) = crossbeam_channel::unbounded();
        let (released_tx, released_rx) = crossbeam_channel::unbounded();
        Self {
            runtime,
            parents: 0,
            #[cfg(test)]
            probe: None,
            released_tx,
            released_rx,
            worker_done_tx,
            worker_done_rx,
            waiting: Waiting::default(),
            subscribers: HashMap::new(),
            broker_limit: crate::transport::DEFAULT_CONNECTION_LIMIT,
            max_concurrent_fetches,
            requests: Requests::new(),
            clients: HashMap::new(),
            ws_handles: HashMap::new(),
            sse_handles: HashMap::new(),
            active_workers: 0,
            cancel_tokens: Arc::new(std::sync::Mutex::new(HashMap::new())),
            pending_teardowns: Vec::new(),
        }
    }

    fn drain_requests(&mut self, client: &Arc<NetClient>) {
        for _ in 0..64 {
            match self.requests.next() {
                Some(Turn::Ready(inbox)) => {
                    let (cid, msg) = inbox.receive();
                    self.handle_request(cid, msg, client);
                }
                Some(Turn::Closed(client_id)) => {
                    self.handle_control(NetworkProcessControl::UnregisterRenderer { client_id });
                }
                Some(Turn::Retired) => {}
                None => break,
            }
        }
    }

    // A family can end after the control queue was drained this turn.
    fn retired(&self, cid: u64) -> bool {
        self.clients
            .get(&cid)
            .is_none_or(|c| c.ended.load(std::sync::atomic::Ordering::Acquire))
    }

    fn handle_request(&mut self, cid: u64, msg: BrokerRequest, client: &Arc<NetClient>) {
        // A stale handle must not consume fetch slots or open WS/SSE
        // connections after its renderer and response sender are gone.
        // Unregistration already cancelled all work for that client.
        //
        // **Layered defence**.  Slot #10.6c's ack handshake
        // (factories block on broker `clients.insert`) makes the
        // legitimate Register-then-Fetch race impossible.  Slot
        // #10.6b's renderer-side `unregistered` flag short-
        // circuits `fetch_async` / `fetch_blocking` /
        // `cancel_fetch` / `send` after the marker is observed,
        // and `outstanding_fetches` synthesises terminal `Err`
        // replies for race-window fetches dropped HERE.  This
        // broker-side gate stays as the **defensive floor** for
        // (a) stale `NetworkHandle` state captured in background
        // threads before its renderer flag has flipped, (b) any
        // caller that posts directly to `request_tx` bypassing
        // the handle helpers, and (c) the
        // synthesise → cancel → `clients.remove` teardown
        // window.  Lesson #134 (slot #10.6b landing memo):
        // when a renderer-side gate overlaps a broker-side
        // gate, document the layering to pre-empt "delete
        // redundant code" reviews.
        if !self.clients.contains_key(&cid) {
            return;
        }
        match msg {
            BrokerRequest::Fetch(fetch_id, request) => {
                self.handle_fetch(cid, fetch_id, request, client);
            }
            BrokerRequest::Subscribe(tx) => {
                self.subscribers.insert(cid, Arc::new(tx));
            }
            BrokerRequest::Scheduled(id, request, deadline) => {
                self.enqueue(
                    Pending {
                        charge: None,
                        client: cid,
                        id,
                        request,
                        deadline,
                    },
                    client,
                );
            }
            BrokerRequest::Message(msg) => self.handle_message(cid, msg, client),
        }
    }

    fn handle_message(&mut self, cid: u64, msg: RendererToNetwork, client: &NetClient) {
        match msg {
            RendererToNetwork::CancelFetch(fetch_id) => {
                self.handle_cancel_fetch(cid, fetch_id);
            }
            RendererToNetwork::WebSocketOpen {
                conn_id,
                url,
                protocols,
                commands,
                origin,
            } => {
                // SSRF validation at the broker boundary — the renderer is
                // sandboxed and cannot be trusted to validate URLs.
                // Convert ws→http / wss→https for validate_url (same as websocket.rs).
                let mut check_url = url.clone();
                let scheme_ok = match check_url.scheme() {
                    "ws" => check_url.set_scheme("http").is_ok(),
                    "wss" => check_url.set_scheme("https").is_ok(),
                    _ => false, // Reject non-WS schemes.
                };
                if !scheme_ok || elidex_plugin::url_security::validate_url(&check_url).is_err() {
                    // Send error + close so JS transitions to CLOSED state.
                    if let Some(client) = self.clients.get(&cid) {
                        let _ = client.response_tx.send(NetworkToRenderer::WebSocketEvent(
                            conn_id,
                            WsEvent::failure(),
                        ));
                    }
                    return;
                }
                if self.retired(cid) {
                    let _ = self.clients[&cid]
                        .response_tx
                        .send(NetworkToRenderer::WebSocketEvent(
                            conn_id,
                            WsEvent::failure(),
                        ));
                    return;
                }
                let handle = crate::ws::spawn_ws_thread_with_port(url, protocols, origin, commands);
                self.ws_handles.insert((cid, conn_id), handle);
            }
            RendererToNetwork::WebSocketClose(conn_id) => {
                // Close with code 1000 (normal). JS-level close() uses
                // the socket's command FIFO directly.
                if let Some(handle) = self.ws_handles.get(&(cid, conn_id)) {
                    let _ = handle
                        .command_tx
                        .send(WsCommand::Close(1000, String::new()));
                }
            }
            RendererToNetwork::EventSourceOpen {
                conn_id,
                url,
                last_event_id,
                origin,
                with_credentials,
            } => {
                // SSRF validation at the broker boundary.
                if elidex_plugin::url_security::validate_url(&url).is_err() {
                    if let Some(client) = self.clients.get(&cid) {
                        let _ = client.response_tx.send(NetworkToRenderer::EventSourceEvent(
                            conn_id,
                            SseEvent::FatalError("SSRF: URL blocked by security policy".into()),
                        ));
                    }
                    return;
                }
                // Preserve EventSource admission and the client-level
                // credentialless policy. The worker selects per URL.
                let cookie_jar = (!client.credentialless && (origin.is_none() || with_credentials))
                    .then(|| client.cookie_jar_arc());
                if self.retired(cid) {
                    let _ =
                        self.clients[&cid]
                            .response_tx
                            .send(NetworkToRenderer::EventSourceEvent(
                                conn_id,
                                SseEvent::FatalError("renderer unregistered".into()),
                            ));
                    return;
                }
                let handle = crate::sse::spawn_sse_thread(
                    url,
                    last_event_id,
                    cookie_jar,
                    origin,
                    with_credentials,
                );
                self.sse_handles.insert((cid, conn_id), handle);
            }
            RendererToNetwork::EventSourceClose(conn_id) => {
                if let Some(handle) = self.sse_handles.get(&(cid, conn_id)) {
                    // The worker polls Close between buffered reads. Wake
                    // read_chunk_with_cancel as well so a silent peer cannot
                    // delay teardown until the read timeout (slot #10.6a).
                    let _ = handle.command_tx.send(SseCommand::Close);
                    handle.cancel.cancel();
                }
            }
            RendererToNetwork::Shutdown => {
                self.close_all_for_client(cid);
            }
        }
    }

    /// A cancellation that loses to completion owns no reply. The
    /// physical worker slot stays occupied until the worker exits.
    fn handle_cancel_fetch(&mut self, cid: u64, fetch_id: FetchId) {
        // Tolerate poison: a worker panic while *holding* the
        // cancel-token lock would poison this mutex; bringing
        // down the broker thread on every subsequent
        // `CancelFetch` would amplify a single worker bug into
        // permanent fetch-cancel breakage.  Match
        // `CancelMapEntryGuard`'s recovery strategy (Copilot R5).
        let queued = self.waiting.remove(cid, fetch_id).is_some();
        let running = {
            let mut tokens = self
                .cancel_tokens
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(token) = tokens.remove(&(cid, fetch_id)) {
                token.cancel();
                true
            } else {
                false
            }
        };
        if !queued && !running {
            return;
        }
        self.fail_fetch(cid, fetch_id, "aborted");
    }

    fn fail_fetch(&self, cid: u64, fetch_id: FetchId, reason: &str) {
        if let Some(events) = self.subscribers.get(&cid) {
            let _ = events.send(FetchEvent::Response(fetch_id, Err(reason.into())));
            return;
        }
        if let Some(client) = self.clients.get(&cid) {
            let _ = client.response_tx.send(NetworkToRenderer::FetchResponse(
                fetch_id,
                Err(reason.into()),
            ));
        }
    }

    fn handle_fetch(
        &mut self,
        cid: u64,
        fetch_id: FetchId,
        request: Request,
        client: &Arc<NetClient>,
    ) {
        self.enqueue(
            Pending {
                charge: None,
                client: cid,
                id: fetch_id,
                request,
                deadline: None,
            },
            client,
        );
    }

    fn enqueue(&mut self, mut item: Pending, client: &Arc<NetClient>) {
        let key = (item.client, item.id);
        if self.waiting.contains(item.client, item.id)
            || self
                .cancel_tokens
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .contains_key(&key)
        {
            tracing::warn!(?key, "discarding duplicate fetch admission");
            return;
        }
        // Reclaim expired entries first. A missed start deadline takes
        // precedence over queue pressure, even for a new arrival.
        let now = Instant::now();
        self.expire_waiting(now);
        if item.deadline.is_some_and(|deadline| now >= deadline) {
            self.not_started(&item);
            return;
        }
        if self.waiting.full(item.client) {
            self.fail_fetch(item.client, item.id, "too many concurrent fetches");
            return;
        }
        let id = item.client;
        item.charge = crate::runtime::budget::PROCESS.admit(id, item.request.body.len() as u64);
        if item.charge.is_none() {
            self.fail_fetch(id, item.id, "too many concurrent fetches");
            return;
        }
        self.waiting.push(item);
        if self.clients[&id].started >= self.max_concurrent_fetches {
            self.waiting.pause(id);
        }
        self.start_waiting_fetches(client);
    }

    fn not_started(&self, item: &Pending) {
        if let Some(events) = self.subscribers.get(&item.client) {
            let _ = events.send(FetchEvent::NotStarted(item.id));
        }
    }

    // The broker processes retirement, cancellation and expiry in order.
    // A cancel processed before the sweep wins even after the deadline.
    fn expire_waiting(&mut self, now: Instant) {
        while let Some(item) = self.waiting.expired(now) {
            self.not_started(&item);
        }
    }

    fn release_start(&mut self, id: u64) {
        self.active_workers -= 1;
        if let Some(client) = self.clients.get_mut(&id) {
            let was_full = client.started == self.max_concurrent_fetches;
            client.started -= 1;
            if was_full {
                self.waiting.resume(id);
            }
        }
    }

    fn start_waiting_fetches(&mut self, client: &Arc<NetClient>) {
        self.expire_waiting(Instant::now());
        while self.active_workers < self.broker_limit {
            let Some(item) = self.waiting.pop() else {
                break;
            };
            let at = Instant::now();
            if item.deadline.is_some_and(|deadline| at >= deadline) {
                self.not_started(&item);
                continue;
            }
            if self.retired(item.client) {
                self.fail_fetch(item.client, item.id, "renderer unregistered");
                continue;
            }
            let registered = self.clients.get_mut(&item.client).expect("live client");
            registered.started += 1;
            if registered.started == self.max_concurrent_fetches {
                self.waiting.pause(item.client);
            }
            self.active_workers += 1;
            self.parents += 1;
            if let Some(events) = self.subscribers.get(&item.client) {
                let _ = events.send(FetchEvent::Started(item.id, at));
            }
            let cancel = crate::CancelHandle::new();
            self.cancel_tokens
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert((item.client, item.id), cancel.clone());
            self.spawn_fetch_worker(item, cancel, Arc::clone(client));
        }
    }

    fn spawn_fetch_worker(
        &self,
        item: Pending,
        cancel: crate::CancelHandle,
        client: Arc<NetClient>,
    ) {
        let Pending {
            client: cid,
            id: fetch_id,
            request,
            charge,
            ..
        } = item;
        let (count, body) = charge.expect("admitted request");
        let reply = match self.subscribers.get(&cid) {
            Some(events) => Reply::Subscriber(Arc::downgrade(events)),
            None => Reply::Renderer(self.clients[&cid].response_tx.clone()),
        };
        let guard = CancelMapEntryGuard {
            token: cancel,
            map: Arc::clone(&self.cancel_tokens),
            key: (cid, fetch_id),
            body: Some(body),
            slot: Some(Arc::new(crate::runtime::Reservation {
                count: Some(count),
                released: self.released_tx.clone(),
                #[cfg(test)]
                probe: self.probe.clone(),
            })),
            done: self.worker_done_tx.clone(),
            reply,
            result: None,
        };
        self.runtime.spawn(async move {
            let mut worker = guard;
            worker.result = Some(
                crate::runtime::scoped(
                    worker.slot.clone(),
                    client.send_cancellable(request, Some(&worker.token)),
                )
                .await
                .map_err(|error| format!("{error:#}")),
            );
        });
    }

    fn handle_control(&mut self, ctrl: NetworkProcessControl) -> bool {
        match ctrl {
            NetworkProcessControl::RegisterRenderer {
                client_id,
                family,
                ended,
                response_tx,
                ack_tx,
            } => {
                // Without the ack, the caller gets a handle that is
                // unregistered from the start.
                if ended.load(std::sync::atomic::Ordering::Acquire) {
                    return true;
                }
                self.clients.insert(
                    client_id,
                    Client {
                        started: 0,
                        family,
                        ended,
                        response_tx,
                    },
                );
                // Install both directions before handing the dedicated
                // sender to the renderer. Dropping an unclaimed sender
                // schedules retirement of this connection alone.
                let _ = ack_tx.send(self.requests.register(client_id));
                true
            }
            NetworkProcessControl::UnregisterRenderer { client_id } => {
                self.unregister_client(client_id);
                true
            }
            NetworkProcessControl::EndFamily(family) => {
                let members: Vec<u64> = self
                    .clients
                    .iter()
                    .filter(|(_, client)| client.family == family)
                    .map(|(&client_id, _)| client_id)
                    .collect();
                for client_id in members {
                    self.unregister_client(client_id);
                }
                self.requests.discard_retired();
                true
            }
            NetworkProcessControl::Shutdown => {
                // Cancel each renderer before waiting for its tasks.
                let client_ids: Vec<u64> = self.clients.keys().copied().collect();
                for cid in client_ids {
                    self.unregister_client(cid);
                }
                // Only parent tasks own responses. An OS lookup may still
                // hold a reservation after its parent finishes.
                for _ in 0..self.parents {
                    #[cfg(test)]
                    if let Some(probe) = &self.probe {
                        let _ = probe.send(crate::runtime::Probe::Joining);
                    }
                    let _ = self.worker_done_rx.recv();
                    #[cfg(test)]
                    if let Some(probe) = &self.probe {
                        let _ = probe.send(crate::runtime::Probe::Joined);
                    }
                }
                // `close_all_for_client` spawns a background
                // teardown thread per renderer so the grace
                // window doesn't block the broker thread (slot
                // #10.6a Copilot R3 HX14).  Before the broker
                // returns from its main loop we join all of
                // those threads so `NetworkProcessHandle::shutdown`
                // only resolves once every realtime worker has
                // fully exited — without this, workers spawned
                // by the renderers above could outlive the
                // broker by `GRACEFUL_CLOSE_GRACE` + cancel
                // propagation.
                for thread in std::mem::take(&mut self.pending_teardowns) {
                    let _ = thread.join();
                }
                false
            }
        }
    }

    fn forward_ws_events(&mut self) {
        let mut remove = Vec::new();
        for (&(cid, conn_id), handle) in &self.ws_handles {
            loop {
                match handle.event_rx.try_recv() {
                    Ok(event) => {
                        if let Some(client) = self.clients.get(&cid) {
                            let _ = client
                                .response_tx
                                .send(NetworkToRenderer::WebSocketEvent(conn_id, event));
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        remove.push((cid, conn_id));
                        break;
                    }
                }
            }
        }
        for key in remove {
            self.ws_handles.remove(&key);
        }
    }

    fn forward_sse_events(&mut self) {
        let mut remove = Vec::new();
        for (&(cid, conn_id), handle) in &self.sse_handles {
            loop {
                match handle.event_rx.try_recv() {
                    Ok(event) => {
                        if let Some(client) = self.clients.get(&cid) {
                            let _ = client
                                .response_tx
                                .send(NetworkToRenderer::EventSourceEvent(conn_id, event));
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        remove.push((cid, conn_id));
                        break;
                    }
                }
            }
        }
        for key in remove {
            self.sse_handles.remove(&key);
        }
    }

    /// Reap teardown threads. The WS and SSE forwarders retire each handle
    /// when its feedback channel is disconnected and its queue is empty.
    fn cleanup_finished(&mut self) {
        self.pending_teardowns.retain(|t| !t.is_finished());
    }
}

#[cfg(test)]
mod tests {
    use super::teardown::join_pending_with_grace_then_cancel;
    use super::*;

    #[test]
    fn admitted_fetch_stays_queued_until_worker_slot_is_released() {
        let mut state = NetworkProcessState::new(1);
        let client = Arc::new(NetClient::default());
        let cid = 1;
        let a = FetchId::next();
        let b = FetchId::next();
        let (tx, _rx) = crossbeam_channel::unbounded();
        state.clients.insert(
            cid,
            Client {
                started: 0,
                family: FamilyId(cid),
                ended: Arc::default(),
                response_tx: tx,
            },
        );

        // The test drives the broker synchronously, so a worker's completion
        // cannot release its charge until the test consumes that notification.
        state.handle_fetch(cid, a, Request::default(), &client);
        state.handle_cancel_fetch(cid, a);
        state.handle_fetch(cid, b, Request::default(), &client);
        assert_eq!(state.active_workers, 1);
        assert_eq!(state.waiting.ids(cid).next(), Some(b));

        state
            .worker_done_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        state
            .released_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        state.parents -= 1;
        state.release_start(cid);
        state.start_waiting_fetches(&client);
        assert_eq!(state.active_workers, 1);
        assert!(state.waiting.is_empty());
        state
            .worker_done_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
    }

    #[test]
    fn duplicate_admission_preserves_the_original_queued_fetch() {
        use std::io::{Read, Write};
        let client = Arc::new(crate::broker::tests::test_client());
        let mut state = NetworkProcessState::new(2);
        // Model two workers winding down with their admission slots released.
        state.active_workers = 2;
        let (tx, rx) = crossbeam_channel::unbounded();
        let cid = 1;
        let id = FetchId::next();
        state.clients.insert(
            cid,
            Client {
                started: 0,
                family: FamilyId(cid),
                ended: Arc::default(),
                response_tx: tx,
            },
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let original = Request {
            method: "GET".into(),
            url: format!("http://{}/original", listener.local_addr().unwrap())
                .parse()
                .unwrap(),
            ..Request::default()
        };
        state.handle_fetch(cid, id, original, &client);
        assert!(state.waiting.contains(cid, id));

        for _ in 0..=MAX_CONCURRENT_FETCHES {
            state.handle_fetch(cid, id, Request::default(), &client);
            assert_eq!(state.waiting.len(), 1);
            assert!(state.waiting.contains(cid, id));
            assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        }

        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0; 1024];
            assert!(stream.read(&mut buf).unwrap() > 0);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .unwrap();
        });
        state.active_workers -= 1;
        state.start_waiting_fetches(&client);
        let reply = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(
            matches!(reply, NetworkToRenderer::FetchResponse(rid, Ok(response)) if rid == id && response.status == 200)
        );
        server.join().unwrap();
    }

    /// Slot #10.6a (Copilot R2 HX10) regression: a single
    /// teardown of N silent realtime handles must NOT compose
    /// to `GRACEFUL_CLOSE_GRACE × N` of broker-thread blocking
    /// — at the 256-connection per-document cap and the
    /// 100 ms grace, that would be ~25 s during which fetch
    /// dispatch and event forwarding for unrelated renderers
    /// are frozen.  [`join_pending_with_grace_then_cancel`]
    /// shares one grace window across the batch + then issues
    /// cancel to ALL still-running threads in parallel, so
    /// the total blocking time scales with the worst-case
    /// individual cancel-propagation latency, not the count.
    ///
    /// We model this by spawning N worker threads that each
    /// poll a [`crate::CancelHandle`] with a 5 ms cadence.
    /// Pre-fix the broker would have spent at least
    /// `GRACEFUL_CLOSE_GRACE × N` (~2 s for N=20) inside the
    /// per-handle grace loops before triggering any cancel.
    /// Post-fix the entire teardown completes well under
    /// `GRACEFUL_CLOSE_GRACE + a few ms` of cancel propagation.
    #[test]
    fn join_pending_bounded_independent_of_count() {
        const N: usize = 20;
        let mut pending: Vec<(std::thread::JoinHandle<()>, crate::CancelHandle)> =
            Vec::with_capacity(N);
        for _ in 0..N {
            let cancel = crate::CancelHandle::new();
            let cancel_for_worker = cancel.clone();
            let thread = std::thread::spawn(move || {
                while !cancel_for_worker.is_cancelled() {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            });
            pending.push((thread, cancel));
        }
        let started = std::time::Instant::now();
        join_pending_with_grace_then_cancel(pending);
        let elapsed = started.elapsed();
        // Pre-fix bound: `N × GRACEFUL_CLOSE_GRACE` = 20 × 100 ms = 2 s.
        // Post-fix bound: ~`GRACEFUL_CLOSE_GRACE` + propagation ≪ 500 ms.
        assert!(
            elapsed < std::time::Duration::from_millis(500),
            "join_pending_with_grace_then_cancel blocked for {elapsed:?} — \
             grace window not shared across the {N}-handle batch (would scale linearly)"
        );
    }

    /// Slot #10.6a sanity: an empty `pending` vector is a no-op
    /// — must not enter the grace loop / cancel pass / join
    /// pass with no work to do.  Keeps
    /// [`NetworkProcessState::close_all_for_client`] cheap when
    /// it's invoked against a renderer with no realtime
    /// handles open (the common case for fetch-only workloads).
    ///
    /// The 50 ms ceiling absorbs scheduler jitter on loaded CI
    /// runners (slot #10.6a Copilot R3 HX13) — the function
    /// itself only does an `is_empty` check + early return, so
    /// even with a fully-loaded test process the wall-clock is
    /// dominated by tokio test harness overhead, not the helper.
    #[test]
    fn join_pending_no_op_on_empty() {
        let started = std::time::Instant::now();
        join_pending_with_grace_then_cancel(Vec::new());
        assert!(
            started.elapsed() < std::time::Duration::from_millis(50),
            "empty-pending teardown took {:?} — should short-circuit",
            started.elapsed()
        );
    }

    /// Slot #10.6a (Copilot R4 HX20) regression: the broker's
    /// [`RendererToNetwork::EventSourceClose`] dispatch must
    /// trigger the per-handle [`crate::CancelHandle`] in
    /// addition to queueing `SseCommand::Close`.  Without the
    /// cancel trigger, a regular JS `eventSource.close()` is
    /// only bounded by the SSE worker's per-attempt 60-second
    /// buffered read timeout — a silent server keeps the socket
    /// alive for up to that full window because `cmd_rx` is
    /// only polled via `try_recv` between read chunks.
    ///
    /// We exercise the dispatch path directly by constructing
    /// a `NetworkProcessState`, registering a stub renderer
    /// client, inserting a real `SseHandle` (the SSRF check
    /// inside `connect_sse_stream` will reject the loopback
    /// URL and the worker will exit on its own — what we care
    /// about is that the cancel signal fires synchronously
    /// inside `handle_request`).  The post-cancel join then
    /// confirms the worker observed cancel; the `is_cancelled`
    /// probe confirms the dispatch site itself fired the
    /// signal.
    #[test]
    fn event_source_close_triggers_cancel() {
        // Spawn an SseHandle pointed at an unreachable port —
        // `connect_sse_stream`'s SSRF check will return Fatal
        // for 127.0.0.1 and the worker exits early, but the
        // cancel field on the handle still observes the
        // dispatch-site `cancel.cancel()` call we're testing.
        let url = url::Url::parse("http://127.0.0.1:1/stream").unwrap();
        let handle = crate::sse::spawn_sse_thread(url, None, None, None, false);
        let observer = handle.cancel.clone();
        assert!(
            !observer.is_cancelled(),
            "cancel handle must start in the un-cancelled state"
        );

        let mut state = NetworkProcessState::new(MAX_CONCURRENT_FETCHES);
        let (resp_tx, _resp_rx) = crossbeam_channel::unbounded::<NetworkToRenderer>();
        let cid = 7_u64;
        let conn_id = 99_u64;
        state.clients.insert(
            cid,
            Client {
                started: 0,
                family: FamilyId(cid),
                ended: Arc::default(),
                response_tx: resp_tx,
            },
        );
        state.sse_handles.insert((cid, conn_id), handle);

        let client = std::sync::Arc::new(crate::NetClient::default());
        state.handle_request(
            cid,
            BrokerRequest::Message(RendererToNetwork::EventSourceClose(conn_id)),
            &client,
        );

        assert!(
            observer.is_cancelled(),
            "EventSourceClose dispatch must trigger cancel on the handle"
        );

        // Drain the worker thread so the test doesn't leak it
        // into subsequent tests' shared process state.  The
        // worker observes cancel and exits; the SSRF Fatal
        // path may also have already returned — either way the
        // join is bounded.
        if let Some(mut handle) = state.sse_handles.remove(&(cid, conn_id)) {
            if let Some(thread) = handle.thread.take() {
                let _ = thread.join();
            }
        }
    }
}
