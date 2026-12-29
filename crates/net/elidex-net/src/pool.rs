//! Connection pooling per origin (scheme + host + port).
//!
//! - HTTP/1.1: up to N idle connections per origin (default: 6)
//! - HTTP/2: one shared sender per origin and credentials flag

use std::collections::HashMap;
mod budget;
pub(crate) use budget::WaitBudget;
mod connection;
pub(crate) mod streams;
mod wait;
pub(crate) use connection::{Driver, Progress, H1, H2};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hyper::client::conn::{http1, http2};

use hyper_util::rt::TokioIo;

use crate::connector::{Connector, StreamWrapper};
use crate::error::{NetError, NetErrorKind};

/// Idle connection timeout (90 seconds).
const IDLE_TIMEOUT: Duration = Duration::from_secs(90);

/// Origin key for connection pooling.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct OriginKey {
    scheme: String,
    host: String,
    port: u16,
}

impl OriginKey {
    fn from_url(url: &url::Url) -> Result<Self, NetError> {
        let scheme = url.scheme().to_ascii_lowercase();
        let host = url
            .host_str()
            .ok_or_else(|| NetError::new(NetErrorKind::InvalidUrl, "URL has no host"))?
            .to_ascii_lowercase();
        let default_port = match scheme.as_str() {
            "https" => 443,
            "http" => 80,
            _ => {
                return Err(NetError::new(
                    NetErrorKind::InvalidUrl,
                    format!("unsupported scheme: {scheme}"),
                ));
            }
        };
        let port = url.port().unwrap_or(default_port);
        Ok(Self { scheme, host, port })
    }

    fn use_tls(&self) -> bool {
        self.scheme == "https"
    }
}

/// A connection that can send HTTP requests.
///
/// H1 and H2 senders are opaque to external code; `Debug` shows the variant only.
pub enum PooledConnection {
    /// HTTP/1.1 connection.
    H1(H1),
    /// HTTP/2 connection (clone of a shared sender).
    H2(H2),
}

impl std::fmt::Debug for PooledConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::H1(_) => f.write_str("PooledConnection::H1(..)"),
            Self::H2(_) => f.write_str("PooledConnection::H2(..)"),
        }
    }
}

/// An idle HTTP/1.1 connection with timestamp.
struct IdleH1 {
    connection: H1,
    credentials: bool,
    idle_since: Instant,
}
struct OriginPool {
    wait: wait::Queue,
    opening: [Vec<Arc<Driver>>; 2],
    idle_h1: Vec<IdleH1>,
    active_h1: usize,
    h2_sender: [Option<H2>; 2],
}

impl OriginPool {
    fn new() -> Self {
        Self {
            wait: wait::Queue::default(),
            opening: Default::default(),
            idle_h1: Vec::new(),
            active_h1: 0,
            h2_sender: [None, None],
        }
    }

    fn unused(&self) -> bool {
        self.wait.is_empty()
            && self.opening.iter().all(Vec::is_empty)
            && self.active_h1 == 0
            && self.idle_h1.is_empty()
            && self.h2_sender.iter().all(Option::is_none)
    }

    /// Evict idle connections older than `IDLE_TIMEOUT` and dead H2 senders.
    fn evict_stale(&mut self) {
        let now = Instant::now();
        let before = self.idle_h1.len();
        self.idle_h1.retain(|c| {
            c.connection.sender.is_ready() && now.duration_since(c.idle_since) < IDLE_TIMEOUT
        });
        let mut changed = before != self.idle_h1.len();
        for slot in &mut self.h2_sender {
            if slot.as_ref().is_some_and(|h2| {
                h2.flow.ended()
                    || !h2.sender.is_ready()
                    || (Arc::strong_count(&h2.id) == 1
                        && now.duration_since(h2.last_used) >= IDLE_TIMEOUT)
            }) {
                *slot = None;
                changed = true;
            }
        }
        if changed {
            self.wait.changed();
        }
    }

    fn release_slot(&mut self) {
        self.active_h1 = self.active_h1.saturating_sub(1);
    }
}

/// Connection pool managing HTTP/1.1 and HTTP/2 connections per origin.
pub struct ConnectionPool {
    connectors: [Arc<Connector>; 2],
    cleanup: std::sync::OnceLock<AbortConnect>,
    max_per_origin: usize,
    pools: Arc<Mutex<HashMap<OriginKey, OriginPool>>>,
    global_semaphore: tokio::sync::Semaphore,
    #[cfg(test)]
    wait_for_zero_once: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    pub(crate) loopback_h2: bool,
    #[cfg(test)]
    pub(crate) connect_gate: Option<Arc<tokio::sync::Semaphore>>,
}

impl std::fmt::Debug for ConnectionPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let pool_count = self.pools.lock().map_or(0, |p| p.len());
        f.debug_struct("ConnectionPool")
            .field("max_per_origin", &self.max_per_origin)
            .field("origins", &pool_count)
            .finish_non_exhaustive()
    }
}

impl ConnectionPool {
    /// Create a new pool with explicit global connection limit.
    pub fn with_global_limit(
        connector: Connector,
        max_per_origin: usize,
        max_total: usize,
    ) -> Self {
        let global_semaphore = tokio::sync::Semaphore::new(max_total);
        // Zero disables new connections but still allows preloaded senders.
        if max_total == 0 || max_per_origin == 0 {
            global_semaphore.close();
        }
        Self {
            connectors: [Arc::new(connector.separate_sessions()), Arc::new(connector)],
            cleanup: std::sync::OnceLock::new(),
            #[cfg(test)]
            wait_for_zero_once: false.into(),
            #[cfg(test)]
            loopback_h2: false,
            #[cfg(test)]
            connect_gate: None,
            max_per_origin,
            pools: Arc::default(),
            global_semaphore,
        }
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.pools.lock().unwrap().is_empty()
    }

    #[cfg(test)]
    pub(crate) fn table_released(&self) -> impl Fn() -> bool + use<> {
        let table = Arc::downgrade(&self.pools);
        move || table.upgrade().is_none()
    }

    #[cfg(test)]
    pub(crate) fn test_driver(&self) -> Arc<Driver> {
        self.pools
            .lock()
            .unwrap()
            .values()
            .flat_map(|pool| pool.h2_sender.iter().flatten())
            .next()
            .unwrap()
            .id
            .clone()
    }

    #[cfg(test)]
    pub(crate) fn test_flow(&self) -> Option<Arc<streams::Flow>> {
        self.pools
            .lock()
            .unwrap()
            .values()
            .flat_map(|pool| pool.h2_sender.iter().flatten())
            .next()
            .map(|h| Arc::clone(&h.flow))
    }

    #[cfg(test)]
    pub(crate) async fn unbounded(
        &self,
        url: &url::Url,
        credentials: bool,
        fresh: bool,
    ) -> Result<(PooledConnection, bool), NetError> {
        self.acquire(url, credentials, fresh, &mut WaitBudget::new(None))
            .await
    }

    /// Checkout a connection for the given URL.
    ///
    /// Returns a reused idle connection if available, or creates a new one.
    /// Respects both per-origin and global connection limits.
    pub async fn acquire(
        &self,
        url: &url::Url,
        credentials: bool,
        fresh: bool,
        budget: &mut WaitBudget,
    ) -> Result<(PooledConnection, bool), NetError> {
        let key = OriginKey::from_url(url)?;

        self.checkout(&key, credentials, fresh, budget).await
    }

    /// Return an HTTP/1.1 connection to the pool for reuse.
    pub fn checkin(&self, url: &url::Url, sender: H1, credentials: bool) {
        let Ok(key) = OriginKey::from_url(url) else {
            return;
        };
        let mut pools = self
            .pools
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let pool = pools.entry(key.clone()).or_insert_with(OriginPool::new);
        pool.release_slot();

        // Only store if the connection is still usable
        if sender.sender.is_ready() {
            pool.idle_h1.push(IdleH1 {
                credentials,
                connection: sender,
                idle_since: Instant::now(),
            });
        }
        pool.wait.changed();
        if pool.unused() {
            pools.remove(&key);
        }
    }

    /// Decrement `active_h1` for an origin without returning a connection.
    ///
    /// Used when a connection is dropped without being returned to the pool
    /// (e.g. on error).
    pub fn release_h1(&self, url: &url::Url) {
        let Ok(key) = OriginKey::from_url(url) else {
            return;
        };
        self.update(&key, OriginPool::release_slot);
    }

    /// A late timeout must not retire a newer connection for this origin.
    pub fn finish_h2(&self, url: &url::Url, credentials: bool, id: &Arc<Driver>, retire: bool) {
        let Ok(key) = OriginKey::from_url(url) else {
            return;
        };
        self.update(&key, |pool| {
            let slot = &mut pool.h2_sender[usize::from(credentials)];
            if let Some(h2) = slot.as_mut().filter(|h| Arc::ptr_eq(&h.id, id)) {
                if retire {
                    *slot = None;
                } else {
                    h2.flow.release();
                    h2.last_used = Instant::now();
                }
            }
        });
    }

    async fn create_connection(
        &self,
        key: &OriginKey,
        credentials: bool,
        mut slot: SpeculativeSlotGuard<'_>,
        permit: tokio::sync::SemaphorePermit<'_>,
        budget: &mut WaitBudget,
    ) -> Result<PooledConnection, NetError> {
        let connection = budget.transfer(self.dial(key, credentials)).await??;
        if let PooledConnection::H2(sender) = &connection {
            #[cfg(test)]
            if self
                .wait_for_zero_once
                .swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                sender.flow.wait_for_zero().await;
            }
            let _opening =
                wait::Opening::begin(self, key, credentials, sender.id.clone(), &mut slot, permit);
            sender.flow.first(budget).await?;
            self.update(key, |pool| {
                pool.h2_sender[usize::from(credentials)] = Some(sender.clone());
            });
        } else {
            slot.disarm();
        }
        Ok(connection)
    }

    async fn dial(&self, key: &OriginKey, credentials: bool) -> Result<PooledConnection, NetError> {
        let runtime = crate::runtime::acquire().await?;
        self.cleanup.get_or_init(|| {
            // A quiet origin might never be checked out again. Stop
            // keep-alive traffic and release idle sockets even then.
            let pools = Arc::clone(&self.pools);
            let cleanup = runtime.spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    pools
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .retain(|_, origin| {
                            origin.evict_stale();
                            !origin.unused()
                        });
                }
            });
            AbortConnect(cleanup.abort_handle())
        });
        let connector = Arc::clone(&self.connectors[usize::from(credentials)]);
        let origin = key.clone();
        #[cfg(test)]
        let loopback_h2 = self.loopback_h2;
        #[cfg(test)]
        let gate = self.connect_gate.clone();
        let task = runtime.spawn(crate::runtime::scoped(
            crate::runtime::current_slot(),
            async move {
                let stream = connector
                    .connect(&origin.host, origin.port, origin.use_tls())
                    .await?;
                #[cfg(test)]
                if let Some(gate) = gate {
                    gate.acquire().await.unwrap().forget();
                }
                let is_h2 = stream.is_h2();
                #[cfg(test)]
                let is_h2 = is_h2 || loopback_h2;
                Self::handshake(stream, is_h2).await
            },
        ));
        let _abort = AbortConnect(task.abort_handle());
        task.await.map_err(|e| {
            NetError::with_source(NetErrorKind::Other, "HTTP connection task failed", e)
        })?
    }

    #[cfg(test)]
    pub(crate) fn occupy_dial_slot(&self) {
        self.global_semaphore.try_acquire().unwrap().forget();
    }

    #[cfg(test)]
    pub(crate) async fn seed_http1(&self, url: &url::Url, io: tokio::io::DuplexStream) {
        let stream = crate::connector::ConnectedStream::Duplex(io);
        let PooledConnection::H1(mut h1) = Self::handshake(stream, false).await.unwrap() else {
            unreachable!()
        };
        h1.sender.ready().await.unwrap();
        self.checkin(url, h1, true);
    }

    #[cfg(test)]
    pub(crate) async fn seed_http2(&self, url: &url::Url, io: tokio::io::DuplexStream) {
        let stream = crate::connector::ConnectedStream::Duplex(io);
        let PooledConnection::H2(mut h2) = Self::handshake(stream, true).await.unwrap() else {
            unreachable!()
        };
        h2.sender.ready().await.unwrap();
        let mut origin = OriginPool::new();
        origin.h2_sender[1] = Some(h2);
        self.pools
            .lock()
            .unwrap()
            .insert(OriginKey::from_url(url).unwrap(), origin);
    }

    async fn handshake(
        stream: crate::connector::ConnectedStream,
        is_h2: bool,
    ) -> Result<PooledConnection, NetError> {
        if is_h2 {
            // HTTP/2: create multiplexed connection
            let (stop, stopped) = tokio::sync::watch::channel(());
            let flow = Arc::new(streams::Flow::new());
            let executor = connection::Executor(stopped, flow.clone());
            let (sender, mut conn) = http2::Builder::new(executor)
                .initial_max_send_streams(1)
                .timer(hyper_util::rt::TokioTimer::new())
                .keep_alive_interval(Duration::from_secs(30))
                .keep_alive_timeout(Duration::from_secs(10))
                .keep_alive_while_idle(true)
                .handshake(TokioIo::new(StreamWrapper(stream, None)))
                .await
                .map_err(|e| {
                    NetError::with_source(NetErrorKind::Other, "HTTP/2 handshake failed", e)
                })?;

            let observer = streams::Observer(flow.clone());
            let task = tokio::spawn(async move {
                use std::future::{poll_fn, Future};
                let result = poll_fn(|cx| {
                    observer.0.waker.register(cx.waker());
                    let result = std::pin::Pin::new(&mut conn).poll(cx);
                    observer
                        .0
                        .publish(conn.current_max_send_streams(), result.is_ready());
                    result
                })
                .await;
                if let Err(e) = result {
                    tracing::debug!("H2 connection driver error: {e}");
                }
            });
            Ok(PooledConnection::H2(H2 {
                sender,
                id: Arc::new(Driver::new(&task, Some(stop))),
                flow,
                last_used: Instant::now(),
            }))
        } else {
            // HTTP/1.1: slot already reserved speculatively
            let progress = Arc::new(Progress::default());
            let io = TokioIo::new(StreamWrapper(stream, Some(Arc::clone(&progress))));
            let (sender, conn) = http1::handshake(io).await.map_err(|e| {
                NetError::with_source(NetErrorKind::Other, "HTTP/1.1 handshake failed", e)
            })?;

            // Drive connection in background
            let task = tokio::spawn(async move {
                if let Err(e) = conn.await {
                    tracing::debug!("H1 connection driver error: {e}");
                }
            });

            Ok(PooledConnection::H1(H1 {
                sender,
                progress,
                _driver: Driver::new(&task, None),
            }))
        }
    }
}

/// Dropping a JoinHandle alone detaches an in-progress connect or handshake.
struct AbortConnect(tokio::task::AbortHandle);

impl Drop for AbortConnect {
    fn drop(&mut self) {
        self.0.abort();
    }
}
/// RAII guard for the speculative `active_h1` reservation made
/// inside [`ConnectionPool::create_connection`].  When armed,
/// `Drop` decrements the per-origin counter — covering early-
/// returns from `?`, panics, *and* cancellation drops of the
/// containing future (Copilot R5).
///
/// Successful paths call [`Self::disarm`] to hand the slot off
/// to the caller's `PooledConnection` lifecycle (`release_h1` on
/// guarded send-failure or `checkin` on success); after disarm
/// the guard's `Drop` is a no-op.
///
/// Borrows the pool by reference: the guard's lifetime is bound
/// to a single `create_connection` invocation, and `&self`
/// survives for the entire async call (including cancel-drop of
/// the future), so a borrow is sufficient and avoids forcing
/// the pool to be `Arc`-wrapped.
struct SpeculativeSlotGuard<'a> {
    pool: &'a ConnectionPool,
    key: Option<OriginKey>,
}

impl<'a> SpeculativeSlotGuard<'a> {
    fn new(pool: &'a ConnectionPool, key: OriginKey) -> Self {
        Self {
            pool,
            key: Some(key),
        }
    }

    /// Mark the slot as handed off — `Drop` will not decrement.
    fn disarm(&mut self) {
        self.key = None;
    }
}

impl Drop for SpeculativeSlotGuard<'_> {
    fn drop(&mut self) {
        let Some(key) = self.key.take() else {
            return;
        };
        self.pool.update(&key, OriginPool::release_slot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_key_from_url_https() {
        let url = url::Url::parse("https://Example.Com/path").unwrap();
        let key = OriginKey::from_url(&url).unwrap();
        assert_eq!(key.scheme, "https");
        assert_eq!(key.host, "example.com");
        assert_eq!(key.port, 443);
        assert!(key.use_tls());
    }

    #[test]
    fn origin_key_from_url_http_with_port() {
        let url = url::Url::parse("http://localhost:8080/").unwrap();
        let key = OriginKey::from_url(&url).unwrap();
        assert_eq!(key.scheme, "http");
        assert_eq!(key.host, "localhost");
        assert_eq!(key.port, 8080);
        assert!(!key.use_tls());
    }

    #[test]
    fn origin_key_equality() {
        let url1 = url::Url::parse("https://example.com/a").unwrap();
        let url2 = url::Url::parse("https://example.com/b").unwrap();
        let url3 = url::Url::parse("http://example.com/a").unwrap();
        assert_eq!(
            OriginKey::from_url(&url1).unwrap(),
            OriginKey::from_url(&url2).unwrap()
        );
        assert_ne!(
            OriginKey::from_url(&url1).unwrap(),
            OriginKey::from_url(&url3).unwrap()
        );
    }

    #[test]
    fn origin_key_unsupported_scheme() {
        let url = url::Url::parse("ftp://example.com/").unwrap();
        assert!(OriginKey::from_url(&url).is_err());
    }

    #[test]
    fn origin_pool_evict_stale() {
        let mut pool = OriginPool::new();
        // Creating real hyper SendRequests requires a full connection
        // handshake, so this test only verifies eviction on an empty pool.
        // Real eviction behavior is exercised by integration tests in
        // transport.rs (send_to_local_server) where connections are
        // checked out and returned.
        pool.evict_stale();
        assert!(pool.idle_h1.is_empty());
        assert!(pool.h2_sender.iter().all(Option::is_none));
    }

    /// Helper: build a `ConnectionPool` instance suitable for
    /// guard-only tests (no real connect required).  We need a
    /// `Connector` to construct one — use a `tokio::net::TcpStream`
    /// connector pointing at an unused port; the connector is never
    /// actually invoked by these tests.
    fn empty_pool_for_guard_tests() -> ConnectionPool {
        ConnectionPool::with_global_limit(Connector::new(), 4, 16)
    }

    /// Regression for Copilot R5 (pool.rs SpeculativeSlotGuard):
    /// the guard must release the speculatively reserved
    /// `active_h1` slot when the containing future is dropped
    /// (cancel/timeout) mid-connect/handshake.  Pre-fix, the
    /// in-line `release_speculative` calls only ran on the `Err`
    /// arm of the explicit `match`, so a future-drop during the
    /// `connect()` or `handshake()` `await` left the slot
    /// permanently bumped.
    ///
    /// We test the guard itself: simulate the speculative
    /// reserve, drop the guard via panic + `catch_unwind`, then
    /// verify the per-origin counter is back to zero.
    #[test]
    fn speculative_slot_guard_releases_on_drop() {
        let pool = empty_pool_for_guard_tests();
        let url = url::Url::parse("http://example.test/").unwrap();
        let key = OriginKey::from_url(&url).unwrap();

        // Manually mimic the create_connection setup: speculative
        // increment under the lock, then construct the guard.
        {
            let mut pools = pool.pools.lock().unwrap();
            pools
                .entry(key.clone())
                .or_insert_with(OriginPool::new)
                .active_h1 += 1;
        }
        assert_eq!(
            pool.pools.lock().unwrap().get(&key).unwrap().active_h1,
            1,
            "precondition: slot reserved"
        );

        // Drop the guard via a panic-inside-scope: covers the
        // future-cancellation Drop path.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _slot = SpeculativeSlotGuard::new(&pool, key.clone());
            panic!("simulated mid-connect cancellation");
        }));
        assert!(result.is_err(), "panic was caught");
        assert_eq!(
            pool.pools.lock().unwrap().len(),
            0,
            "SpeculativeSlotGuard leaked the speculative slot on Drop"
        );
    }

    /// Sibling assertion: a disarmed guard is a no-op on Drop —
    /// the success path hands ownership of the slot to the
    /// caller's `PooledConnection` lifecycle and must not
    /// double-release.
    #[test]
    fn speculative_slot_guard_disarmed_does_not_release() {
        let pool = empty_pool_for_guard_tests();
        let url = url::Url::parse("http://example.test/").unwrap();
        let key = OriginKey::from_url(&url).unwrap();

        {
            let mut pools = pool.pools.lock().unwrap();
            pools
                .entry(key.clone())
                .or_insert_with(OriginPool::new)
                .active_h1 += 1;
        }
        {
            let mut slot = SpeculativeSlotGuard::new(&pool, key.clone());
            slot.disarm();
            // Drop happens at end of block.
        }
        assert_eq!(
            pool.pools.lock().unwrap().get(&key).unwrap().active_h1,
            1,
            "disarmed guard erroneously decremented the slot"
        );
    }
    #[tokio::test]
    async fn credential_modes_share_the_same_capacity() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
        let connector = Connector::with_config(crate::connector::ConnectorConfig {
            allow_private_ips: true,
            ..Default::default()
        });
        let pool = ConnectionPool::with_global_limit(connector, 1, 1);
        let mut peers = Vec::new();
        for credentials in [true, false, true] {
            let PooledConnection::H1(mut sender) =
                pool.unbounded(&url, credentials, false).await.unwrap().0
            else {
                panic!("expected HTTP/1")
            };
            peers.push(
                tokio::time::timeout(std::time::Duration::from_secs(3), listener.accept())
                    .await
                    .unwrap()
                    .unwrap(),
            );
            sender.sender.ready().await.unwrap();
            pool.checkin(&url, sender, credentials);
            let pools = pool.pools.lock().unwrap();
            let state = &pools[&OriginKey::from_url(&url).unwrap()];
            assert_eq!(state.idle_h1.len(), 1);
            assert_eq!(state.idle_h1[0].credentials, credentials);
        }
    }

    #[tokio::test]
    async fn other_credentials_wait_for_h1_capacity_even_with_live_h2() {
        use futures_util::FutureExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
        let connector = Connector::with_config(crate::connector::ConnectorConfig {
            allow_private_ips: true,
            ..Default::default()
        });
        let pool = ConnectionPool::with_global_limit(connector, 1, 1);
        let (io, _peer) = tokio::io::duplex(4096);
        let (sender, driver) =
            http2::handshake(hyper_util::rt::TokioExecutor::new(), TokioIo::new(io))
                .await
                .unwrap();
        let task = tokio::spawn(driver);
        let mut origin = OriginPool::new();
        origin.active_h1 = 1;
        origin.h2_sender[0] = Some(H2 {
            sender,
            id: Arc::new(Driver::new(&task, None)),
            last_used: Instant::now(),
            flow: Arc::new(streams::Flow::new()),
        });
        let key = OriginKey::from_url(&url).unwrap();
        pool.pools.lock().unwrap().insert(key.clone(), origin);
        let mut next = Box::pin(pool.unbounded(&url, true, false));
        assert!(next.as_mut().now_or_never().is_none());
        pool.release_h1(&url);
        let conn = tokio::time::timeout(Duration::from_secs(3), next)
            .await
            .unwrap()
            .unwrap()
            .0;
        assert!(matches!(conn, PooledConnection::H1(_)));
        pool.release_h1(&url);
        assert_eq!(pool.pools.lock().unwrap()[&key].active_h1, 0);
    }
}

#[cfg(test)]
mod capacity_tests;
