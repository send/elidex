//! Network Process broker (design doc §5.2, §5.3.3).
//!
//! Implements the Network Process as a singleton coordination thread that owns
//! the shared [`crate::NetClient`], cookie jar, and all WebSocket/SSE I/O loops.
//! Each HTTP fetch is executed on its own OS thread with a per-request tokio
//! runtime (see `dispatch::handle_fetch`).
//!
//! Content threads (Renderers) communicate exclusively through typed channels:
//! - [`RendererToNetwork`]: requests from content thread → Network Process
//! - [`NetworkToRenderer`]: responses/events from Network Process → content thread
//!
//! The broker is spawned once by the browser thread via [`spawn_network_process`].
//! Each content thread receives a [`NetworkHandle`] for IPC. All network access
//! is mediated through the broker — content threads never touch network APIs
//! directly, enabling OS-level sandbox enforcement (seccomp-bpf, etc.).
//!
//! # Cookie sharing
//!
//! The broker owns a single [`crate::NetClient`] (with shared `CookieJar`),
//! fixing the previous design where each content thread had its own
//! `FetchHandle` with an isolated cookie jar (spec violation — cookies must
//! be shared across browsing contexts within a profile).
//!
//! # Module layout
//!
//! Internal submodules (private; types are re-exported here):
//!
//! - `handle` — [`NetworkHandle`] + [`NetworkProcessHandle`] structs and
//!   their lifecycle methods, plus the [`spawn_network_process`] entry point.
//! - `dispatch` — broker thread main loop + per-renderer state machine
//!   (`NetworkProcessState`, `network_process_main`, `handle_fetch` worker
//!   spawn, WS/SSE forwarding).
//! - `cancel` — per-fetch cancellation token map (`CancelMap`) and the
//!   panic-safe RAII guards that keep it bounded.
//! - `buffered` — [`NetworkHandle::drain_events`] /
//!   [`NetworkHandle::drain_fetch_responses_only`] /
//!   [`NetworkHandle::rebuffer_events`] partial-drain helpers.
//! - `register` — slot #10.6c `RegisterRenderer` ack handshake
//!   (`REGISTER_ACK_TIMEOUT` + `register_with_ack`).  Split out
//!   of `handle` once the helper + its unit tests pushed the
//!   parent file past the project's ~1000-line file-split
//!   convention (slot #10.5).

use std::sync::atomic::{AtomicU64, Ordering};

use crate::sse::SseEvent;
use crate::ws::{WsCommandPort, WsEvent};
use crate::{Request, Response};

mod admission;
mod buffered;
mod cancel;
mod dispatch;
mod handle;
mod register;
mod requests;

pub use admission::{FetchEvent, FetchSubscription, RegistrationError, SendFailed};
pub use handle::{
    spawn_network_process, try_spawn_network_process, NetworkHandle, NetworkProcessHandle,
};

// ---------------------------------------------------------------------------
// ID types
// ---------------------------------------------------------------------------

/// Unique fetch request identifier allocated by the network handle.
///
/// ```compile_fail
/// use elidex_net::broker::FetchId;
/// let id = FetchId(1);
/// ```
///
/// ```compile_fail
/// use elidex_net::broker::FetchId;
/// let id = FetchId::next();
/// ```
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct FetchId(u64);

/// The handles that end together: the one that
/// [`NetworkProcessHandle::create_renderer_handle`] made, its siblings, and
/// theirs. [`NetworkProcessHandle::end_family`] ends all of them.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct NetworkFamily(
    /// The client ID of the handle that started the family.
    u64,
);

/// Monotonic counter for renderer client IDs.
pub(super) static CLIENT_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Monotonic counter for fetch request IDs.
static FETCH_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

impl FetchId {
    /// Generate a new unique fetch ID.
    #[must_use]
    fn next() -> Self {
        Self(FETCH_ID_COUNTER.fetch_add(1, Ordering::Relaxed))
    }
}

// ---------------------------------------------------------------------------
// Message types (design doc §5.3.3)
// ---------------------------------------------------------------------------

/// Each connection uses one FIFO for fetch and cancellation.
#[derive(Debug)]
enum BrokerRequest {
    Fetch(FetchId, Request),
    Subscribe(crossbeam_channel::Sender<FetchEvent>),
    Scheduled(FetchId, Request, Option<std::time::Instant>),
    Message(RendererToNetwork),
}

/// Messages a renderer can send directly to the network process.
/// Fetch submission goes through [`NetworkHandle::fetch_async`] or
/// [`NetworkHandle::fetch_blocking`], which allocate a fresh ID.
///
/// ```compile_fail
/// use elidex_net::{broker::{FetchId, NetworkHandle, RendererToNetwork}, Request};
/// fn resubmit(handle: &NetworkHandle, id: FetchId, request: Request) {
///     handle.send(RendererToNetwork::Fetch(id, request));
/// }
/// ```
#[derive(Debug)]
pub enum RendererToNetwork {
    /// Cancel a pending fetch.
    CancelFetch(FetchId),
    /// Open a WebSocket connection.
    WebSocketOpen {
        /// Connection ID (assigned by the renderer).
        conn_id: u64,
        /// WebSocket URL (ws:// or wss://).
        url: url::Url,
        /// Socket command FIFO allocated by the renderer.
        commands: WsCommandPort,
        /// Requested sub-protocols.
        protocols: Vec<String>,
        /// Document origin for the `Origin` header.
        origin: String,
    },
    /// Close a WebSocket connection.
    WebSocketClose(u64),
    /// Open a Server-Sent Events connection.
    EventSourceOpen {
        /// Connection ID (assigned by the renderer).
        conn_id: u64,
        /// HTTP(S) URL for the event stream.
        url: url::Url,
        /// Last event ID for reconnection.
        last_event_id: Option<String>,
        /// Document origin for CORS (None = same-origin).
        origin: Option<String>,
        /// Whether to send credentials (cookies) cross-origin.
        with_credentials: bool,
    },
    /// Close an SSE connection (stop auto-reconnect).
    EventSourceClose(u64),
    /// Shutdown all connections for this renderer.
    Shutdown,
}

/// Messages from the Network Process to a Renderer (content thread).
#[derive(Debug)]
pub enum NetworkToRenderer {
    /// HTTP fetch response.
    FetchResponse(FetchId, Result<Response, String>),
    /// WebSocket event.
    WebSocketEvent(u64, WsEvent),
    /// SSE event.
    EventSourceEvent(u64, SseEvent),
    /// Internal back-edge: the broker has finished tearing down
    /// this renderer's per-client state and is about to drop its
    /// `clients` entry.  Never surfaced to JS / embedder code —
    /// [`NetworkHandle::drain_events`] /
    /// [`NetworkHandle::drain_fetch_responses_only`] consume it
    /// to flip the renderer-side `unregistered` flag and
    /// synthesise terminal `Err` replies for any race-window
    /// fetches that the broker dropped via its `handle_request`
    /// stale-cid gate.  See slot #10.6b
    /// (`m4-12-pr-broker-unregistered-handle-back-edge-plan.md`)
    /// for the layered defence: the back-edge closes the
    /// `synthesise_aborted_replies_for_client → cancel →
    /// clients.remove` race window where a fetch submitted
    /// between steps 1 and 4 had no terminal event delivered.
    RendererUnregistered,
}

/// Control messages from the Browser thread to the Network Process.
///
/// Registration returns a dedicated request sender after both channel
/// directions have been installed.
#[derive(Debug)]
enum NetworkProcessControl {
    /// Register a new renderer (content thread).
    RegisterRenderer {
        /// Unique client identifier.
        client_id: u64,
        /// The family of the handle. The broker registers no client of a family
        /// that has ended: it drops `ack_tx` instead.
        family: NetworkFamily,
        /// Channel to send responses/events to this renderer.
        response_tx: crossbeam_channel::Sender<NetworkToRenderer>,
        /// One-shot registration reply. Its sender can submit requests
        /// as soon as the renderer receives it.
        ack_tx: crossbeam_channel::Sender<requests::RequestSender>,
    },
    /// Unregister a renderer (content thread shutting down).
    UnregisterRenderer {
        /// Client ID to remove.
        client_id: u64,
    },
    /// End every client of a family, and each one that registers later.
    EndFamily(NetworkFamily),
    /// Shutdown the Network Process.
    Shutdown,
}

#[cfg(test)]
mod tests;
