//! TCP + TLS connection establishment with DNS resolution and SSRF protection.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

use crate::error::{NetError, NetErrorKind};
use crate::tls;

/// A connected stream, either plain TCP or TLS-wrapped.
#[derive(Debug)]
pub enum ConnectedStream {
    /// Plain TCP (HTTP).
    Plain(TcpStream),
    /// Bounded HTTP/1 test stream with the same progress tracking as TCP.
    #[cfg(test)]
    Duplex(tokio::io::DuplexStream),
    /// TLS-wrapped TCP (HTTPS). The `bool` is `true` if ALPN negotiated `h2`.
    Tls(Box<tokio_rustls::client::TlsStream<TcpStream>>, bool),
}

impl ConnectedStream {
    /// Returns `true` if ALPN negotiated HTTP/2.
    ///
    /// Plain TCP connections always return `false` — HTTP/2 over cleartext
    /// (h2c) is intentionally not supported, matching browser behavior.
    pub fn is_h2(&self) -> bool {
        match self {
            Self::Plain(_) => false,
            #[cfg(test)]
            Self::Duplex(_) => false,
            Self::Tls(_, h2) => *h2,
        }
    }
}

/// Configuration for the connector.
#[derive(Clone, Debug)]
pub struct ConnectorConfig {
    /// Connection timeout.
    pub connect_timeout: Duration,
    /// Allow connections to private/reserved IPs (for testing).
    pub allow_private_ips: bool,
}

impl Default for ConnectorConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            allow_private_ips: false,
        }
    }
}

/// Establishes TCP (+TLS) connections with DNS-level SSRF protection.
pub struct Connector {
    tls_config: Arc<rustls::ClientConfig>,
    config: ConnectorConfig,
}

impl std::fmt::Debug for Connector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Connector")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl Default for Connector {
    fn default() -> Self {
        Self::new()
    }
}

impl Connector {
    /// Create a new `Connector` with default settings.
    pub fn new() -> Self {
        Self::with_config(ConnectorConfig::default())
    }

    /// Create a new `Connector` with the given configuration.
    pub fn with_config(config: ConnectorConfig) -> Self {
        Self {
            tls_config: tls::build_tls_config(),
            config,
        }
    }

    /// Keep TLS session tickets separate across credential modes (Fetch §2.6).
    pub(crate) fn separate_sessions(&self) -> Self {
        let mut config = (*self.tls_config).clone();
        config.resumption = rustls::client::Resumption::default();
        Self {
            tls_config: Arc::new(config),
            config: self.config.clone(),
        }
    }

    /// Connect to the given host and port.
    ///
    /// Resolves DNS, validates all resolved IPs against SSRF rules,
    /// then establishes a TCP connection. For HTTPS (port 443 or explicit),
    /// performs TLS handshake with ALPN negotiation.
    pub async fn connect(
        &self,
        host: &str,
        port: u16,
        use_tls: bool,
    ) -> Result<ConnectedStream, NetError> {
        let stream = TcpDial::http(&self.config).connect(host, port).await?;
        stream.set_nodelay(true).ok();

        if use_tls {
            self.tls_handshake(stream, host, crate::runtime::https_ready())
                .await
        } else {
            Ok(ConnectedStream::Plain(stream))
        }
    }

    /// Perform TLS handshake over an established TCP connection.
    ///
    /// The handshake is wrapped in `connect_timeout` to prevent stalling.
    async fn tls_handshake(
        &self,
        stream: TcpStream,
        host: &str,
        ready: impl std::future::Future<Output = Result<(), NetError>>,
    ) -> Result<ConnectedStream, NetError> {
        let server_name = tls::server_name(host)?;
        let connector = TlsConnector::from(self.tls_config.clone());

        let start = tokio::time::Instant::now();
        let timeout = || {
            NetError::new(
                NetErrorKind::Timeout,
                format!("TLS handshake timed out for {host}"),
            )
        };
        let tls_stream = tokio::time::timeout(self.config.connect_timeout, async {
            let prepared = ready.await;
            if start.elapsed() >= self.config.connect_timeout {
                return Err(timeout());
            }
            prepared?;
            connector.connect(server_name, stream).await.map_err(|e| {
                NetError::with_source(
                    NetErrorKind::TlsFailure,
                    format!("TLS handshake failed for {host}"),
                    e,
                )
            })
        })
        .await
        .map_err(|_| timeout())??;

        // Check ALPN negotiated protocol
        let is_h2 = tls_stream
            .get_ref()
            .1
            .alpn_protocol()
            .is_some_and(|p| p == b"h2");

        Ok(ConnectedStream::Tls(Box::new(tls_stream), is_h2))
    }
}

/// HTTP sets a budget per phase. Streaming clients already wrap the whole
/// operation in their cancellation and timeout handling.
#[derive(Clone, Copy)]
pub(crate) struct TcpDial {
    timeout: Option<Duration>,
    allow_private: bool,
    #[cfg(test)]
    loopback: bool,
}

struct CheckedAddrs(Vec<SocketAddr>);

impl TcpDial {
    pub(crate) const STREAM: Self = Self {
        timeout: None,
        allow_private: false,
        #[cfg(test)]
        loopback: false,
    };

    #[cfg(test)]
    pub(crate) const LOOPBACK: Self = Self {
        loopback: true,
        ..Self::STREAM
    };

    fn http(config: &ConnectorConfig) -> Self {
        Self {
            timeout: Some(config.connect_timeout),
            allow_private: config.allow_private_ips,
            #[cfg(test)]
            loopback: false,
        }
    }

    fn check(self, host: &str, addresses: Vec<SocketAddr>) -> Result<CheckedAddrs, NetError> {
        if addresses.is_empty() {
            return Err(NetError::new(
                NetErrorKind::DnsFailure,
                format!("no addresses found for {host}"),
            ));
        }
        if !self.allow_private {
            for addr in &addresses {
                #[cfg(test)]
                if self.loopback && addr.ip().is_loopback() {
                    continue;
                }
                if elidex_plugin::url_security::is_private_ip(addr.ip()) {
                    return Err(NetError::ssrf_blocked(format!(
                        "{host} resolved to a private address"
                    )));
                }
            }
        }
        Ok(CheckedAddrs(addresses))
    }

    async fn phase<T>(
        self,
        operation: impl std::future::Future<Output = std::io::Result<T>>,
        message: impl FnOnce() -> String,
    ) -> Result<std::io::Result<T>, NetError> {
        if let Some(limit) = self.timeout {
            tokio::time::timeout(limit, operation)
                .await
                .map_err(|_| NetError::new(NetErrorKind::Timeout, message()))
        } else {
            Ok(operation.await)
        }
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "Only this connector resolves names and dials the checked socket address list"
    )]
    pub(crate) async fn connect(self, host: &str, port: u16) -> Result<TcpStream, NetError> {
        self.connect_with(
            host,
            port,
            async {
                if self.timeout.is_some() {
                    use std::net::ToSocketAddrs;
                    let name = host.to_owned();
                    crate::resolve::run(move || {
                        (name.as_str(), port)
                            .to_socket_addrs()
                            .map(Iterator::collect)
                    })
                    .await
                } else {
                    tokio::net::lookup_host((host, port))
                        .await
                        .map(Iterator::collect)
                }
            },
            |CheckedAddrs(addrs)| async move { TcpStream::connect(addrs.as_slice()).await },
        )
        .await
    }

    async fn connect_with<T, F: std::future::Future<Output = std::io::Result<T>>>(
        self,
        host: &str,
        port: u16,
        resolve: impl std::future::Future<Output = std::io::Result<Vec<SocketAddr>>>,
        dial: impl FnOnce(CheckedAddrs) -> F,
    ) -> Result<T, NetError> {
        // URL serialization brackets IPv6 literals. Keep the original
        // authority for the application protocol and TLS.
        let literal = host
            .strip_prefix('[')
            .and_then(|v| v.strip_suffix(']'))
            .unwrap_or(host);
        let addresses = if let Ok(ip) = literal.parse() {
            vec![SocketAddr::new(ip, port)]
        } else {
            self.phase(resolve, || format!("DNS resolution for {host} timed out"))
                .await?
                .map_err(|e| {
                    NetError::with_source(
                        NetErrorKind::DnsFailure,
                        format!("DNS resolution failed for {host}"),
                        e,
                    )
                })?
        };
        let checked = self.check(host, addresses)?;
        self.phase(dial(checked), || {
            format!("connection to {host}:{port} timed out")
        })
        .await?
        .map_err(|e| {
            let kind = if e.kind() == std::io::ErrorKind::ConnectionRefused {
                NetErrorKind::ConnectionRefused
            } else {
                NetErrorKind::Other
            };
            NetError::with_source(kind, format!("failed to connect to {host}:{port}"), e)
        })
    }
}

/// Wrapper to provide `AsyncRead + AsyncWrite` over `ConnectedStream`.
///
/// hyper requires a single type implementing both traits.
pub struct StreamWrapper(pub ConnectedStream, pub Option<Arc<crate::pool::Progress>>);

impl AsyncRead for StreamWrapper {
    fn poll_read(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let this = self.get_mut();
        let before = buf.filled().len();
        let result = match &mut this.0 {
            ConnectedStream::Plain(s) => std::pin::Pin::new(s).poll_read(cx, buf),
            #[cfg(test)]
            ConnectedStream::Duplex(s) => std::pin::Pin::new(s).poll_read(cx, buf),
            ConnectedStream::Tls(s, _) => std::pin::Pin::new(s.as_mut()).poll_read(cx, buf),
        };
        // Even a partial HTTP/1 status line rules out a transparent retry.
        if buf.filled().len() > before {
            if let Some(read) = &this.1 {
                read.received();
            }
        }
        result
    }
}

impl AsyncWrite for StreamWrapper {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        let this = self.get_mut();
        let result = match &mut this.0 {
            ConnectedStream::Plain(s) => std::pin::Pin::new(s).poll_write(cx, buf),
            #[cfg(test)]
            ConnectedStream::Duplex(s) => std::pin::Pin::new(s).poll_write(cx, buf),
            ConnectedStream::Tls(s, _) => std::pin::Pin::new(s.as_mut()).poll_write(cx, buf),
        };
        if let (Some(progress), std::task::Poll::Ready(Ok(n))) = (&this.1, &result) {
            progress.written(&buf[..*n]);
        }
        result
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let this = self.get_mut();
        let result = match &mut this.0 {
            ConnectedStream::Plain(s) => std::pin::Pin::new(s).poll_flush(cx),
            #[cfg(test)]
            ConnectedStream::Duplex(s) => std::pin::Pin::new(s).poll_flush(cx),
            ConnectedStream::Tls(s, _) => std::pin::Pin::new(s.as_mut()).poll_flush(cx),
        };
        if let (Some(progress), std::task::Poll::Ready(Ok(()))) = (&this.1, &result) {
            progress.flushed();
        }
        result
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        match &mut self.get_mut().0 {
            ConnectedStream::Plain(s) => std::pin::Pin::new(s).poll_shutdown(cx),
            #[cfg(test)]
            ConnectedStream::Duplex(s) => std::pin::Pin::new(s).poll_shutdown(cx),
            ConnectedStream::Tls(s, _) => std::pin::Pin::new(s.as_mut()).poll_shutdown(cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn tls_wait_cancels_or_expires_before_sending() {
        use tokio::io::AsyncReadExt;
        for outcome in [
            None,
            Some(Ok(())),
            Some(Err(NetError::new(NetErrorKind::TlsFailure, "probe"))),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let stream = TcpDial::LOOPBACK
                .connect("127.0.0.1", listener.local_addr().unwrap().port())
                .await
                .unwrap();
            let (mut peer, _) = listener.accept().await.unwrap();
            let connector = Connector::new();
            let (tx, rx) = tokio::sync::oneshot::channel();
            let mut work =
                Box::pin(connector.tls_handshake(stream, "localhost", async { rx.await.unwrap() }));
            assert!(std::future::Future::poll(
                work.as_mut(),
                &mut std::task::Context::from_waker(std::task::Waker::noop())
            )
            .is_pending());
            if let Some(result) = outcome {
                tokio::time::advance(connector.config.connect_timeout).await;
                tx.send(result).unwrap();
                assert!(matches!(
                    work.await.unwrap_err().kind,
                    NetErrorKind::Timeout
                ));
            } else {
                drop(work);
                assert!(tx.send(Ok(())).is_err());
            }
            assert_eq!(peer.read(&mut [0; 1]).await.unwrap(), 0);
        }
    }

    fn addr(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    #[tokio::test]
    async fn selection_finishes_before_any_dial() {
        let public = addr("93.184.216.34:81");
        for blocked in [
            addr("127.0.0.1:81"),
            addr("[::ffff:192.168.1.4]:81"),
            addr("[::1]:81"),
        ] {
            for list in [vec![public, blocked], vec![blocked, public]] {
                let err = TcpDial::STREAM
                    .connect_with(
                        "example.org",
                        81,
                        async { Ok(list) },
                        |_| -> std::future::Ready<std::io::Result<()>> {
                            panic!("unexpected dial")
                        },
                    )
                    .await
                    .unwrap_err();
                assert_eq!(err.kind, NetErrorKind::SsrfBlocked);
                assert_eq!(err.message, "example.org resolved to a private address");
            }
        }
        let err = TcpDial::STREAM.check("example.org", vec![]).err().unwrap();
        assert_eq!(err.kind, NetErrorKind::DnsFailure);
        assert_eq!(err.message, "no addresses found for example.org");
        let other = addr("[2606:4700:4700::1111]:81");
        let selected = TcpDial::STREAM
            .connect_with(
                "example.org",
                81,
                async { Ok(vec![public, other]) },
                |CheckedAddrs(addrs)| async move { Ok(addrs) },
            )
            .await
            .unwrap();
        assert_eq!(selected, [public, other]);
    }

    #[tokio::test]
    async fn literals_skip_resolution_and_keep_the_port() {
        for ip in [
            "93.184.216.34",
            "[2606:4700:4700::1111]",
            "[::ffff:93.184.216.34]",
            "[::1]",
            "127.0.0.1",
        ] {
            let expected = addr(&format!("{ip}:9876"));
            let result = TcpDial::STREAM
                .connect_with(
                    ip,
                    9876,
                    async { panic!("unexpected resolution") },
                    |CheckedAddrs(addrs)| async move { Ok(addrs) },
                )
                .await;
            if elidex_plugin::url_security::is_private_ip(expected.ip()) {
                assert_eq!(result.unwrap_err().kind, NetErrorKind::SsrfBlocked);
            } else {
                assert_eq!(result.unwrap(), [expected]);
            }
        }
        assert!(TcpDial::LOOPBACK
            .check("example.org", vec![addr("10.0.0.1:80")])
            .is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn http_limits_each_phase_once_for_all_candidates() {
        let config = ConnectorConfig::default();
        let dial = TcpDial::http(&config);
        let dns = dial
            .connect_with("example.org", 80, std::future::pending(), |_| {
                std::future::ready(Ok(()))
            })
            .await
            .unwrap_err();
        assert_eq!(dns.kind, NetErrorKind::Timeout);
        assert_eq!(dns.message, "DNS resolution for example.org timed out");
        let start = tokio::time::Instant::now();
        let err = dial
            .connect_with(
                "example.org",
                80,
                async {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    Ok(vec![addr("93.184.216.34:80"), addr("93.184.216.35:80")])
                },
                |_| std::future::pending::<std::io::Result<()>>(),
            )
            .await
            .unwrap_err();
        assert_eq!(err.kind, NetErrorKind::Timeout);
        assert_eq!(err.message, "connection to example.org:80 timed out");
        assert_eq!(
            start.elapsed(),
            config.connect_timeout + Duration::from_secs(1)
        );
    }

    #[tokio::test]
    async fn ssrf_blocks_private_resolved_ip() {
        let connector = Connector::with_config(ConnectorConfig {
            allow_private_ips: false,
            ..Default::default()
        });
        // localhost resolves to 127.0.0.1 — should be blocked
        let result = connector.connect("localhost", 80, false).await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind, NetErrorKind::SsrfBlocked);
    }

    #[tokio::test]
    async fn connect_timeout_on_unreachable() {
        let connector = Connector::with_config(ConnectorConfig {
            connect_timeout: Duration::from_millis(100),
            allow_private_ips: true,
        });
        // Connect to a port unlikely to be open
        let result = connector.connect("127.0.0.1", 1, false).await;
        assert!(result.is_err());
    }

    #[test]
    fn connector_config_defaults() {
        let config = ConnectorConfig::default();
        assert_eq!(config.connect_timeout, Duration::from_secs(10));
        assert!(!config.allow_private_ips);
    }
}
