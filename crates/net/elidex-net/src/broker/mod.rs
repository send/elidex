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
//!   `NetworkHandle::rebuffer_events` partial-drain helpers.
//! - `register` — slot #10.6c `RegisterRenderer` ack handshake
//!   (`REGISTER_ACK_TIMEOUT` + `register_with_timeout`).  Split out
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
mod delivery;
mod dispatch;
#[cfg(test)]
pub(crate) use dispatch::realtime_tests::{fixture, Reader};
mod handle;
mod issuer;
mod local;
pub use local::LocalData;
pub(crate) use local::LocalOwner;
mod outbox;
pub(crate) mod realtime;
mod register;
mod registry;
mod renderer;
pub use renderer::upload::{FetchUpdate, UploadProgress};
mod requests;
#[cfg(test)]
mod visits;
mod work;

pub use admission::{
    FetchEvent, FetchSubscription, ImageSubscription, PendingSubscription, RegistrationError,
    SendFailed, StartVeto,
};
pub use buffered::RealtimeBatch;
pub use handle::{
    spawn_network_process, try_spawn_network_process, NetworkHandle, NetworkProcessHandle,
};
pub use issuer::{NetworkRoot, RootNavigation};
pub use registry::{NetworkRetirement, RetirementRegistration, RetirementTable};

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
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Ord, PartialOrd)]
pub struct FetchId(u64);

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
    Subscribe(delivery::Publisher),
    Scheduled(
        FetchId,
        Request,
        Option<std::time::Instant>,
        Option<cancel::Blocking>,
        Option<admission::ImageStart>,
        Option<RootNavigation>,
    ),
    Open(RendererToNetwork, Box<realtime::Completion>),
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
    /// The document owning this WebSocket is going away.
    WebSocketClose(u64),
    /// WebSockets §7 garbage collection starts a handshake without a status.
    WebSocketCollected(u64),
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

/// Tasks on the remote event task source during EventSource reconnection.
#[derive(Debug)]
pub enum RetryTask {
    /// Enter CONNECTING and report the recoverable error.
    Error,
    /// Check that the same source is still CONNECTING before retrying.
    Resume,
}

/// Terminal failure of an asynchronous fetch.
#[derive(Debug, Eq, PartialEq)]
pub enum FetchFailure {
    /// The broker cancelled the request before completion.
    Cancelled,
    /// The recipient no longer owns a live network client.
    Retired,
    /// The request failed while the client was live.
    Network(String),
}

impl std::fmt::Display for FetchFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Cancelled | Self::Retired => "aborted",
            Self::Network(message) => message,
        })
    }
}

/// Messages from the Network Process to a Renderer (content thread).
#[derive(Debug)]
pub enum NetworkToRenderer {
    /// HTTP fetch response.
    FetchResponse(FetchId, Result<Response, FetchFailure>),
    /// WebSocket event.
    WebSocketEvent(u64, WsEvent),
    /// SSE event.
    EventSourceEvent(u64, SseEvent),
    /// HTML §9.2.3. Report the retry error, then authorize a new request
    /// in a separate task after both the listener and delay have completed.
    EventSourceRetry(u64, RetryTask, tokio::sync::oneshot::Sender<()>),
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
        work: std::sync::Arc<work::ClientWork>,
        /// Channel to send responses/events to this renderer.
        response_tx: renderer::Output,
        /// One-shot registration reply. Its sender can submit requests
        /// as soon as the renderer receives it.
        ack_tx: crossbeam_channel::Sender<requests::RequestSender>,
    },
    /// Unregister a renderer (content thread shutting down).
    UnregisterRenderer {
        /// Client ID to remove.
        client_id: u64,
    },
    /// Filter stale request notifications after retiring a branch.
    PruneRetired,
    /// Shutdown the Network Process.
    Shutdown,
}

#[cfg(test)]
mod tests;
