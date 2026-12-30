//! HTTP transport layer — sends requests via the connection pool.

mod coding;

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::Full;
use hyper::Request as HyperRequest;

use crate::error::{NetError, NetErrorKind};
use crate::pool::{ConnectionPool, PooledConnection};
use crate::{Request, RequestCache, Response};

/// HTTP version of a response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpVersion {
    /// HTTP/1.0 or HTTP/1.1
    H1,
    /// HTTP/2
    H2,
}

/// Configuration for the HTTP transport.
#[derive(Clone, Debug)]
pub struct TransportConfig {
    /// Maximum connections per origin (default: 6).
    pub max_connections_per_origin: usize,
    /// Maximum total connections across all origins (default: 256).
    pub max_total_connections: usize,
    /// TCP connection timeout (default: 10s).
    pub connect_timeout: Duration,
    /// Overall request timeout (default: 30s).
    pub request_timeout: Duration,
    /// Maximum response body size in bytes (default: 50 MB).
    pub max_response_bytes: usize,
    /// Maximum number of redirects (default: 20).
    pub max_redirects: u32,
    /// User-Agent header value.
    pub user_agent: String,
    /// Allow connections to private/reserved IPs (for testing).
    pub allow_private_ips: bool,
}

pub(crate) const DEFAULT_CONNECTION_LIMIT: usize = 256;

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            max_connections_per_origin: 6,
            max_total_connections: DEFAULT_CONNECTION_LIMIT,
            connect_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(30),
            max_response_bytes: 50 * 1024 * 1024,
            max_redirects: 20,
            user_agent: "elidex/0.1".to_string(),
            allow_private_ips: false,
        }
    }
}

/// HTTP transport that sends requests through a connection pool.
pub struct HttpTransport {
    #[cfg(test)]
    checkout_departure: Option<tokio::time::Instant>,
    #[cfg(test)]
    pub(crate) reuse_override: std::sync::OnceLock<Duration>,
    #[cfg(test)]
    pub(crate) deadline_override: std::sync::OnceLock<(url::Url, Duration)>,
    pool: Arc<ConnectionPool>,
    config: TransportConfig,
    reuse_wait: Duration,
}

impl std::fmt::Debug for HttpTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpTransport")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl Default for HttpTransport {
    fn default() -> Self {
        Self::new()
    }
}

// Fetch §4.7 and §2.2.6. hyper 1.10.1 (proto/h1/role.rs)
// omits ReasonPhrase for a canonical match. An explicitly
// empty extension must therefore win over the canonical text.
// #11-h1-reason-phrase-obs-text-lost: httparse 1.10.1
// parse_reason discards the whole phrase on obs-text.
fn take_status_message<B>(
    response: &mut hyper::Response<B>,
    version: HttpVersion,
) -> std::borrow::Cow<'static, [u8]> {
    use std::borrow::Cow;
    match version {
        HttpVersion::H1 => match response
            .extensions_mut()
            .remove::<hyper::ext::ReasonPhrase>()
        {
            Some(phrase) => Cow::Owned(bytes::Bytes::from(phrase).into()),
            None => Cow::Borrowed(
                response
                    .status()
                    .canonical_reason()
                    .unwrap_or_default()
                    .as_bytes(),
            ),
        },
        HttpVersion::H2 => Cow::Borrowed(&[]),
    }
}

impl HttpTransport {
    /// Create a new transport with default configuration.
    pub fn new() -> Self {
        Self::with_config(TransportConfig::default())
    }

    /// Create a new transport with the given configuration.
    pub fn with_config(config: TransportConfig) -> Self {
        let connector =
            crate::connector::Connector::with_config(crate::connector::ConnectorConfig {
                connect_timeout: config.connect_timeout,
                allow_private_ips: config.allow_private_ips,
            });
        let pool = Arc::new(ConnectionPool::with_global_limit(
            connector,
            config.max_connections_per_origin,
            config.max_total_connections,
        ));
        Self {
            pool,
            config,
            reuse_wait: Duration::from_millis(10),
            #[cfg(test)]
            checkout_departure: None,
            #[cfg(test)]
            reuse_override: std::sync::OnceLock::new(),
            #[cfg(test)]
            deadline_override: std::sync::OnceLock::new(),
        }
    }

    /// Access the transport configuration.
    pub fn config(&self) -> &TransportConfig {
        &self.config
    }

    /// Send a single HTTP request (no redirect following).
    ///
    /// `cancel`, when `Some`, lets the caller abort an in-flight
    /// request before its hyper future resolves —
    /// [`crate::CancelHandle::cancel`] drops the future via
    /// `tokio::select!` and the [`crate::FetchHandle`] /
    /// `MAX_CONCURRENT_FETCHES` inflight slot is released
    /// immediately rather than waiting on the underlying network
    /// IO to drain.  Pass the same handle to `run_preflight` and
    /// `follow_redirects` so a single `cancel()` aborts every
    /// hop of a fetch (preflight OPTIONS + main request +
    /// redirect chain).  Pass `None` only for paths that have no
    /// caller-visible abort surface — direct embedder-driven
    /// loads outside the broker fetch dispatcher.
    pub async fn send(
        &self,
        request: &Request,
        cancel: Option<&crate::CancelHandle>,
    ) -> Result<Response, NetError> {
        let credentials = crate::include_credentials(
            request.credentials,
            request.origin.as_ref(),
            &request.url,
            false,
        );
        self.send_with_credentials(request, cancel, credentials)
            .await
    }

    async fn acquire_guard(
        &self,
        url: &url::Url,
        credentials: bool,
        fresh: bool,
        budget: &mut crate::pool::WaitBudget,
        cancel: Option<&crate::CancelHandle>,
    ) -> Result<(SendGuard, bool), NetError> {
        #[cfg(test)]
        if let Some(at) = self.checkout_departure {
            budget.set_wait(Duration::from_secs(1), Some(at));
        }
        let (conn, reused) = self.pool.acquire(url, credentials, fresh, budget).await?;
        let guard = SendGuard {
            conn: Some(conn),
            uploaded: None,
            attempt: None,
            pool: self.pool.clone(),
            url: url.clone(),
            credentials,
        };
        if cancel.is_some_and(crate::CancelHandle::is_cancelled) {
            return Err(NetError::new(
                NetErrorKind::Cancelled,
                "request cancelled before send",
            ));
        }
        // Reuse transfers the reservation directly to the guard. A late
        // timeout must release it even when no send has started.
        budget.leave()?;
        Ok((guard, reused))
    }

    pub(crate) async fn send_with_credentials(
        &self,
        request: &Request,
        cancel: Option<&crate::CancelHandle>,
        credentials: bool,
    ) -> Result<Response, NetError> {
        self.send_observed(request, cancel, credentials, crate::upload::Hop::default())
            .await
    }

    pub(crate) async fn send_observed(
        &self,
        request: &Request,
        cancel: Option<&crate::CancelHandle>,
        credentials: bool,
        hop: crate::upload::Hop<'_>,
    ) -> Result<Response, NetError> {
        let image = hop.image;
        // Fast-path: caller already cancelled before we even
        // entered the transport.  Skip the connection checkout
        // entirely so cancel-spam workloads don't consume pool
        // slots for guaranteed-to-abort fetches.
        if let Some(c) = cancel {
            if c.is_cancelled() {
                return Err(NetError::new(
                    NetErrorKind::Cancelled,
                    "request cancelled before dispatch",
                ));
            }
        }
        // Validate HTTP method
        validate_method(&request.method)?;

        // Ordinary requests have a single deadline for the whole hop.
        // When `cancel` is provided, `tokio::select!` drops the
        // hyper future the moment cancel fires — the connection
        // pool's `SendGuard` then returns the half-used H1
        // socket as "broken" (closed) so the next checkout can't
        // accidentally read a stale response.
        let url = request.url.clone();
        let timeout = self.config.request_timeout;
        #[cfg(test)]
        let timeout = self.timeout_for(&url, timeout);
        let deadline = tokio::time::Instant::now()
            .checked_add(timeout)
            .filter(|_| image.is_none());
        let mut ordinary = crate::pool::WaitBudget::new(deadline);
        let budget = image.unwrap_or(&mut ordinary);
        let send_future = async {
            let mut fresh = false;
            let (mut hyper_resp, version, mut guard) = loop {
                let hyper_req = self.build_request(request)?;
                let (mut guard, reused) = self
                    .acquire_guard(&url, credentials, fresh, budget, cancel)
                    .await?;
                guard.attempt = hop.upload.map(crate::upload::Attempt::new);
                match budget.transfer(guard.send(hyper_req)).await? {
                    Ok((response, version)) => break (response, version, guard),
                    Err((error, retry)) => {
                        if !reused || fresh || !retry {
                            return Err(error);
                        }
                        fresh = true;
                    }
                }
            };

            // Collect response
            let status = hyper_resp.status().as_u16();
            let status_message = take_status_message(&mut hyper_resp, version);
            let headers: Vec<(String, String)> = hyper_resp
                .headers()
                .iter()
                .map(|(k, v)| {
                    (
                        k.as_str().to_string(),
                        String::from_utf8_lossy(v.as_bytes()).into_owned(),
                    )
                })
                .collect();

            // Read body with size limit
            let body = budget
                .transfer(self.read_body(hyper_resp.into_body(), version, &headers))
                .await??;
            let wait = self.reuse_wait;
            #[cfg(test)]
            let wait = self.reuse_override.get().copied().unwrap_or(wait);
            guard.finish(deadline, wait, budget.transfer_end()).await;

            Ok(Response {
                status,
                status_message,
                headers,
                encoded_size: Some(body.encoded),
                body: body.bytes,
                url: request.url.clone(),
                version,
                // WHATWG Fetch §2.2.5 — a request's URL list is
                // always at least one URL (the request URL).  The
                // redirect loop overrides this with the full chain;
                // for direct (non-redirected) sends the single-hop
                // list mirrors the spec contract.
                url_list: vec![request.url.clone()],
                // The transport never sees redirects; only the
                // redirect loop in `redirect::follow_redirects`
                // promotes this to `true` when a chain crosses
                // origin (WHATWG Fetch §4.4 step 14.3).
                is_redirect_tainted: false,
                checked_cors: None,
            })
        };
        let operation = async {
            let Some(cancel) = cancel else {
                return send_future.await;
            };
            tokio::select! {
                biased;
                () = cancel.cancelled() => Err(NetError::new(
                    NetErrorKind::Cancelled,
                    format!("request to {} cancelled", crate::display_url(&url)),
                )),
                response = send_future => response,
            }
        };
        let Some(deadline) = deadline else {
            return operation.await;
        };
        tokio::time::timeout_at(deadline, operation)
            .await
            .map_err(|_| {
                NetError::new(
                    NetErrorKind::Timeout,
                    format!("request to {} timed out", crate::display_url(&url)),
                )
            })?
    }

    #[cfg(test)]
    fn timeout_for(&self, url: &url::Url, default: Duration) -> Duration {
        self.deadline_override
            .get()
            .filter(|(target, _)| target == url)
            .map_or(default, |(_, value)| *value)
    }

    fn build_request(&self, request: &Request) -> Result<HyperRequest<Bytes>, NetError> {
        // Build hyper request
        let authority = build_authority(&request.url)?;
        // RFC 9110 §7.1 excludes the fragment from the HTTP target.
        // Drop it before http::Uri checks the input length.
        let path_and_query = &request.url[url::Position::BeforePath..url::Position::AfterQuery];

        let mut builder = HyperRequest::builder()
            .method(request.method.as_str())
            .uri(path_and_query);

        // Set Host header (including port for non-default ports)
        builder = builder.header("host", &authority);

        // Fetch §4.6 steps 8.19–20. Decide per hop, after preflight.
        // Range takes precedence even over a trusted caller's explicit value.
        let has_header = |name: &str| {
            request
                .headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case(name))
        };
        let range = has_header("range");
        if range {
            builder = builder.header(http::header::ACCEPT_ENCODING, "identity");
        } else {
            // RFC 9110 §5.2: combine repeated list fields in received order.
            let explicit = request
                .headers
                .iter()
                .filter(|(name, _)| name.eq_ignore_ascii_case("accept-encoding"))
                .map(|(_, value)| value.as_str())
                .collect::<Vec<_>>();
            if explicit.is_empty() {
                builder = builder.header(http::header::ACCEPT_ENCODING, coding::accept_encoding());
            } else {
                builder = builder.header(http::header::ACCEPT_ENCODING, explicit.join(", "));
            }
        }

        // Fetch §4.6 steps 8.16–18. Only the outgoing message receives
        // defaults. Author fields still participate in every preflight.
        let mode = if request.cache == RequestCache::Default
            && [
                "if-modified-since",
                "if-none-match",
                "if-unmodified-since",
                "if-match",
                "if-range",
            ]
            .into_iter()
            .any(has_header)
        {
            RequestCache::NoStore
        } else {
            request.cache
        };
        if matches!(mode, RequestCache::NoStore | RequestCache::Reload) {
            if !has_header("pragma") {
                builder = builder.header(http::header::PRAGMA, "no-cache");
            }
            if !has_header("cache-control") {
                builder = builder.header(http::header::CACHE_CONTROL, "no-cache");
            }
        } else if mode == RequestCache::NoCache && !has_header("cache-control") {
            builder = builder.header(http::header::CACHE_CONTROL, "max-age=0");
        }

        // Set User-Agent if not already present
        if !has_header("user-agent") {
            builder = builder.header("user-agent", &self.config.user_agent);
        }

        // Fetch §4.6 HTTP-network-or-cache fetch, steps 8.5–8.9. The transport
        // owns framing even when middleware changed the request body.
        if !request.body.is_empty() || matches!(request.method.as_str(), "POST" | "PUT") {
            builder = builder.header(http::header::CONTENT_LENGTH, request.body.len());
        }
        for (name, value) in &request.headers {
            if name.eq_ignore_ascii_case("accept-encoding") {
                continue;
            }
            if !name.eq_ignore_ascii_case("content-length")
                && !name.eq_ignore_ascii_case("transfer-encoding")
            {
                builder = builder.header(name.as_str(), value.as_str());
            }
        }

        elidex_plugin::tally::count("url-length", &request.url.as_str().len().to_string());
        if let Some(headers) = builder.headers_ref() {
            let length: usize = headers
                .iter()
                .map(|(name, value)| name.as_str().len() + value.len())
                .sum();
            elidex_plugin::tally::count("header-length", &length.to_string());
            elidex_plugin::tally::count("header-pairs", &headers.len().to_string());
        }

        let body = request.body.clone();
        builder
            .body(body)
            .map_err(|e| NetError::with_source(NetErrorKind::Other, "failed to build request", e))
    }

    /// Read and collect response body with size limit.
    async fn read_body(
        &self,
        mut body: hyper::body::Incoming,
        version: HttpVersion,
        headers: &[(String, String)],
    ) -> Result<coding::Body, NetError> {
        use hyper::body::Body;
        let max = self.config.max_response_bytes;
        let mut limited = http_body_util::Limited::new(&mut body, max);
        let mut collector = coding::Collector::new(max);
        while let Some(frame) = std::future::poll_fn(|cx| {
            let next = std::pin::Pin::new(&mut limited).poll_frame(cx);
            if next.is_pending() {
                collector.network_pending();
            }
            next
        })
        .await
        {
            let frame = frame.map_err(|e| {
                if e.is::<http_body_util::LengthLimitError>() {
                    NetError::new(
                        NetErrorKind::ResponseTooLarge,
                        format!("response body exceeded {max} bytes"),
                    )
                } else {
                    NetError::new(
                        NetErrorKind::Other,
                        format!("failed to read response body: {e}"),
                    )
                }
            })?;
            if let Ok(data) = frame.into_data() {
                collector.push(headers, data).await?;
            }
        }
        // Hyper treats RST_STREAM(NO_ERROR) as EOF even before END_STREAM.
        // RFC 9113 §8.1 requires a complete response before this reset.
        if version == HttpVersion::H2 && !body.is_end_stream() {
            return Err(NetError::new(
                NetErrorKind::Other,
                "incomplete HTTP/2 response",
            ));
        }
        collector.finish().await
    }
}

/// Validate that the HTTP method conforms to the token grammar (RFC 9110 §5.6.2).
fn validate_method(method: &str) -> Result<(), NetError> {
    if method.is_empty() {
        return Err(NetError::new(NetErrorKind::Other, "HTTP method is empty"));
    }
    // HTTP token: [!#$%&'*+-.^_`|~0-9A-Za-z]+
    let is_token = method.bytes().all(|b| {
        matches!(b,
            b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' |
            b'^' | b'_' | b'`' | b'|' | b'~' | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z'
        )
    });
    if !is_token {
        return Err(NetError::new(
            NetErrorKind::Other,
            format!("invalid HTTP method: {method:?}"),
        ));
    }
    Ok(())
}

/// Build the Host header authority value including port for non-default ports.
fn build_authority(url: &url::Url) -> Result<String, NetError> {
    let host = url
        .host_str()
        .ok_or_else(|| NetError::new(NetErrorKind::InvalidUrl, "URL has no host"))?;
    // IPv6 addresses contain ':' and need brackets in the authority.
    // url::Url::host_str() may already include brackets for IPv6, so
    // only add them if not already present.
    let host_part = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_string()
    };
    match url.port() {
        Some(port) => {
            let is_default = matches!((url.scheme(), port), ("http", 80) | ("https", 443));
            if is_default {
                Ok(host_part)
            } else {
                Ok(format!("{host_part}:{port}"))
            }
        }
        None => Ok(host_part),
    }
}

/// Keep the sender and its reservation until the entire response is consumed.
///
/// Only a finished exchange can return an H1 sender or an H2 stream slot.
/// If the sender is consumed without sending (e.g. on error), the `active_h1`
/// counter is decremented on drop.
struct SendGuard {
    attempt: Option<crate::upload::Attempt>,
    credentials: bool,
    conn: Option<PooledConnection>,
    uploaded: Option<Arc<std::sync::atomic::AtomicBool>>,
    pool: Arc<ConnectionPool>,
    url: url::Url,
}

impl std::fmt::Debug for SendGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendGuard")
            .field("conn", &self.conn)
            .field("url", &crate::display_url(&self.url))
            .finish_non_exhaustive()
    }
}

// Hyper 1.10.1 unwraps h2 I/O errors into std::io::Error. In particular,
// a stream can report BrokenPipe before the driver publishes EOF.
fn socket_disconnected(error: &hyper::Error) -> bool {
    use std::io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    std::error::Error::source(error)
        .and_then(|e| e.downcast_ref::<std::io::Error>())
        .is_some_and(|e| {
            matches!(
                e.kind(),
                ConnectionReset | ConnectionAborted | BrokenPipe | UnexpectedEof
            )
        })
}

fn h2_disconnected(
    error: &hyper::Error,
    source: Option<&h2::Error>,
    connection: &crate::pool::H2,
) -> bool {
    // The callback can precede shutdown. A stream reset never proves
    // connection loss. DispatchGone closes the sender.
    if source.is_some_and(h2::Error::is_reset) {
        return false;
    }
    socket_disconnected(error)
        || source.is_some_and(|e| e.is_io() || e.is_go_away())
        || error.is_closed()
        || connection.flow.ended()
        || connection.sender.is_closed()
}

impl SendGuard {
    /// Retain the sender until the caller finishes reading the body.
    ///
    /// Drop must still release the pool slot if the send is cancelled mid-await.
    async fn send(
        &mut self,
        req: HyperRequest<Bytes>,
    ) -> Result<(hyper::Response<hyper::body::Incoming>, HttpVersion), (NetError, bool)> {
        let tap = self
            .attempt
            .as_ref()
            .map(crate::upload::Attempt::tap)
            .unwrap_or_default();
        // An explicit empty body has no bytes left to consume at handoff.
        if req.body().is_empty() {
            tap.record(0);
        }
        let idempotent = req.method().is_idempotent();
        let (result, version, empty) = match self.conn.as_mut() {
            Some(PooledConnection::H1(h1)) => {
                h1.progress.begin(req.body().len(), tap);
                let result = h1
                    .sender
                    .try_send_request(req.map(Full::new))
                    .await
                    .map_err(|mut e| (e.take_message().is_some(), e.into_error()));
                (result, HttpVersion::H1, h1.progress.empty())
            }
            Some(PooledConnection::H2(h2)) => {
                let uploaded = Arc::new(std::sync::atomic::AtomicBool::new(req.body().is_empty()));
                self.uploaded = Some(uploaded.clone());
                let req =
                    req.map(|data| Full::new(crate::pool::streams::Upload(data, uploaded, tap)));
                // A SETTINGS reduction racing admission can still allow a cancelled request to be sent later.
                let result = h2
                    .sender
                    .try_send_request(req)
                    .await
                    .map_err(|mut e| (e.take_message().is_some(), e.into_error()));
                (result, HttpVersion::H2, false)
            }
            None => unreachable!("send requires a fresh guard"),
        };
        result
            .map(|resp| (resp, version))
            .map_err(|(unsent, error)| {
                let source = std::error::Error::source(&error);
                let stream_error = source.and_then(|e| e.downcast_ref::<h2::Error>());
                // RFC 9113 §§6.8, 8.7. GOAWAY exposes no per-request last
                // stream ID here. Only a remote refusal proves non-processing.
                let unprocessed = stream_error.is_some_and(|e| {
                    e.is_remote() && e.is_reset() && e.reason() == Some(h2::Reason::REFUSED_STREAM)
                });
                // RFC 9110 §9.2.2. Retry a dispatched request only before the
                // final response headers and only if idempotent or explicitly refused.
                // For H1, even one received byte rules out a loss retry.
                let lost = match self.conn.as_ref() {
                    Some(PooledConnection::H1(_)) => {
                        empty
                            && (error.is_incomplete_message()
                                || error.is_closed()
                                || error.is_shutdown()
                                || socket_disconnected(&error))
                    }
                    Some(PooledConnection::H2(h)) => h2_disconnected(&error, stream_error, h),
                    None => false,
                };
                let retry = unsent || unprocessed || (idempotent && lost);
                (
                    NetError::with_source(
                        NetErrorKind::Other,
                        match version {
                            HttpVersion::H1 => "HTTP/1.1 request failed",
                            HttpVersion::H2 => "HTTP/2 request failed",
                        },
                        error,
                    ),
                    retry,
                )
            })
    }

    /// The driver can finish processing the body on another thread.
    /// Keep the guard armed until it signals readiness or disconnection.
    async fn finish(
        &mut self,
        deadline: Option<tokio::time::Instant>,
        limit: Duration,
        transfer: Option<tokio::time::Instant>,
    ) {
        self.attempt.take();
        if let Some(PooledConnection::H2(h)) = &self.conn {
            if self
                .uploaded
                .as_ref()
                .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Acquire))
            {
                self.pool
                    .finish_h2(&self.url, self.credentials, &h.id, false);
                self.conn.take();
            }
            return;
        }
        let Some(PooledConnection::H1(sender)) = self.conn.as_mut() else {
            return;
        };
        if !sender.progress.complete() {
            return;
        }
        // A complete early response can leave a large upload blocked.
        // Never spend the remaining request deadline on optional reuse.
        let now = tokio::time::Instant::now();
        let wait = deadline
            .or(transfer)
            .map_or(limit, |at| at.saturating_duration_since(now) / 2)
            .min(limit);
        if transfer.is_some() && wait.is_zero() {
            return;
        }
        if !matches!(
            tokio::time::timeout_at(now + wait, sender.sender.ready()).await,
            Ok(Ok(()))
        ) || transfer.is_some_and(|end| tokio::time::Instant::now() >= end)
        {
            return;
        }
        if let Some(PooledConnection::H1(sender)) = self.conn.take() {
            self.pool.checkin(&self.url, sender, self.credentials);
        }
    }
}

impl Drop for SendGuard {
    fn drop(&mut self) {
        self.attempt.take();
        match self.conn.take() {
            Some(PooledConnection::H1(_)) => self.pool.release_h1(&self.url),
            // Cancellation, a discarded body or an unfinished upload does
            // not prove h2 released the stream. Only existing users may finish.
            Some(PooledConnection::H2(h)) => {
                self.pool
                    .finish_h2(&self.url, self.credentials, &h.id, true);
            }
            None => {}
        }
    }
}

#[cfg(test)]
impl HttpTransport {
    pub(crate) fn occupy_dial_slot(&self) {
        self.pool.occupy_dial_slot();
    }

    pub(crate) async fn return_idle_sender(&self, url: &url::Url) -> tokio::io::DuplexStream {
        let (io, server) = tokio::io::duplex(4096);
        self.pool.seed_http1(url, io).await;
        server
    }

    pub(crate) fn waiting(&self) -> usize {
        self.pool.waiting()
    }

    /// Supply one HTTP/1 connection below request serialization. With no
    /// connection permits, an unscripted origin cannot fall back to TCP.
    pub(crate) async fn script_http1(
        &self,
        url: &url::Url,
        credentials: bool,
    ) -> tokio::io::DuplexStream {
        assert_eq!(self.config.max_total_connections, 0);
        let (client, server) = tokio::io::duplex(4096);
        let (mut sender, driver) =
            hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(client))
                .await
                .unwrap();
        let task = tokio::spawn(driver);
        sender.ready().await.unwrap();
        self.pool.checkin(
            url,
            crate::pool::H1 {
                sender,
                progress: Arc::default(),
                _driver: crate::pool::Driver::new(&task, None),
            },
            credentials,
        );
        server
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_config_defaults() {
        let config = TransportConfig::default();
        assert_eq!(config.max_connections_per_origin, 6);
        assert_eq!(config.connect_timeout, Duration::from_secs(10));
        assert_eq!(config.request_timeout, Duration::from_secs(30));
        assert_eq!(config.max_response_bytes, 50 * 1024 * 1024);
        assert_eq!(config.max_redirects, 20);
        assert_eq!(config.user_agent, "elidex/0.1");
        assert!(!config.allow_private_ips);
    }

    #[test]
    fn http_version_eq() {
        assert_eq!(HttpVersion::H1, HttpVersion::H1);
        assert_ne!(HttpVersion::H1, HttpVersion::H2);
    }

    /// Regression for Copilot R1 (transport.rs SendGuard
    /// conn-leak on cancel): when the in-flight `send_request`
    /// future is dropped (cancel/timeout), `SendGuard::Drop` must
    /// still call `pool.release_h1()` so the per-origin
    /// `active_h1` counter is decremented.  Pre-fix the original
    /// `self.conn.take()` ran *before* `await`, so a dropped
    /// future left `self.conn = None` and `Drop` was a no-op,
    /// permanently leaking one slot of the per-origin cap.
    ///
    #[tokio::test]
    async fn send_drop_releases_h1_slot_on_cancel() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: true,
            max_connections_per_origin: 1,
            ..Default::default()
        });
        let request = Request {
            method: "GET".into(),
            url: format!("http://{}/", listener.local_addr().unwrap())
                .parse()
                .unwrap(),
            ..Default::default()
        };
        let cancel = crate::CancelHandle::new();
        let client = async {
            assert_eq!(
                transport
                    .send(&request, Some(&cancel))
                    .await
                    .unwrap_err()
                    .kind,
                NetErrorKind::Cancelled
            );
            assert_eq!(transport.send(&request, None).await.unwrap().status, 200);
        };
        let server = async {
            let (mut first, _) = listener.accept().await.unwrap();
            assert_eq!(first.read_u8().await.unwrap(), b'G');
            cancel.cancel();
            let (mut second, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            while !bytes.ends_with(b"\r\n\r\n") {
                bytes.push(second.read_u8().await.unwrap());
            }
            second
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
        };
        tokio::time::timeout(Duration::from_secs(5), async {
            tokio::join!(client, server)
        })
        .await
        .unwrap();
    }

    /// The text of a timeout reaches the console through the failed navigation; it
    /// names the URL without its username and password.
    #[tokio::test]
    async fn timeout_text_omits_the_credentials() {
        // Never accepted: the request gets no reply.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: true,
            request_timeout: Duration::from_millis(100),
            ..Default::default()
        });
        let request = Request {
            method: "GET".to_string(),
            url: url::Url::parse(&format!("http://user:pw@127.0.0.1:{port}/x")).unwrap(),
            ..Default::default()
        };

        let err = transport.send(&request, None).await.unwrap_err();

        assert_eq!(err.kind, NetErrorKind::Timeout);
        for output in [err.to_string(), format!("{err:?}")] {
            assert!(
                !output.contains("user") && !output.contains("pw@"),
                "{output}"
            );
        }
        assert!(
            err.to_string()
                .contains(&format!("request to http://127.0.0.1:{port}/x timed out")),
            "{err}"
        );
    }

    #[tokio::test]
    async fn send_to_local_server() {
        use tokio::io::AsyncWriteExt;
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        // Spawn a minimal HTTP server
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let _ = tokio::io::AsyncReadExt::read(&mut stream, &mut buf).await;
            let response =
                b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello";
            stream.write_all(response).await.unwrap();
        });

        let transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        });

        let request = Request {
            method: "GET".to_string(),
            url: url::Url::parse(&format!("http://127.0.0.1:{}/", addr.port())).unwrap(),
            headers: Vec::new(),
            body: Bytes::new(),
            ..Default::default()
        };

        let response = transport.send(&request, None).await.unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body.as_ref(), b"hello");
        assert_eq!(response.version, HttpVersion::H1);
    }

    #[test]
    fn build_authority_ipv4() {
        let url = url::Url::parse("http://example.com/path").unwrap();
        assert_eq!(build_authority(&url).unwrap(), "example.com");
    }

    #[test]
    fn build_authority_ipv4_non_default_port() {
        let url = url::Url::parse("http://example.com:8080/path").unwrap();
        assert_eq!(build_authority(&url).unwrap(), "example.com:8080");
    }

    #[test]
    fn build_authority_ipv6() {
        let url = url::Url::parse("http://[::1]:8080/path").unwrap();
        assert_eq!(build_authority(&url).unwrap(), "[::1]:8080");
    }

    #[test]
    fn build_authority_ipv6_default_port() {
        let url = url::Url::parse("http://[::1]/path").unwrap();
        assert_eq!(build_authority(&url).unwrap(), "[::1]");
    }

    #[tokio::test]
    async fn ssrf_blocks_private_ip() {
        let transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: false,
            ..Default::default()
        });

        let request = Request {
            method: "GET".to_string(),
            url: url::Url::parse("http://127.0.0.1:1/").unwrap(),
            headers: Vec::new(),
            body: Bytes::new(),
            ..Default::default()
        };

        let result = transport.send(&request, None).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().kind, NetErrorKind::SsrfBlocked);
    }
}

#[cfg(test)]
mod lifetime;

#[cfg(test)]
mod reuse;
