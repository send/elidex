//! Connection checkout under contention (Fetch §2.6).
use super::*;
use crate::connector::ConnectorConfig;
use bytes::Bytes;
use futures_util::FutureExt;
use http_body_util::Full;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

fn pool(per_origin: usize, total: usize) -> ConnectionPool {
    let connector = Connector::with_config(ConnectorConfig {
        allow_private_ips: true,
        ..ConnectorConfig::default()
    });
    ConnectionPool::with_global_limit(connector, per_origin, total)
}

async fn serve(stream: TcpStream, h2: bool) {
    if h2 {
        let mut connection = h2::server::handshake(stream).await.unwrap();
        while let Some(Ok((_, mut reply))) = connection.accept().await {
            reply.send_response(http::Response::new(()), true).unwrap();
        }
    } else {
        let mut stream = stream;
        let mut buf = Vec::new();
        while !buf.ends_with(b"\r\n\r\n") {
            if stream.read_buf(&mut buf).await.unwrap() == 0 {
                return;
            }
        }
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
    }
}

async fn burst(h2: bool, total: usize) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let mut pool = pool(6, total);
    pool.loopback_h2 = h2;
    let peer = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(serve(stream, h2));
        }
    });
    let request = || {
        Box::pin(async {
            let conn = pool.checkout(&url).await.unwrap();
            let req = http::Request::get(url.as_str())
                .body(Full::new(Bytes::new()))
                .unwrap();
            let response = match conn {
                PooledConnection::H1(mut sender) => {
                    assert!(!h2);
                    let response = sender.sender.send_request(req).await.unwrap();
                    pool.release_h1(&url);
                    response
                }
                PooledConnection::H2(mut sender) => {
                    assert!(h2);
                    sender.sender.send_request(req).await.unwrap()
                }
            };
            assert_eq!(response.status(), 200);
        })
    };
    // The current-thread runtime polls all ten checkouts before the
    // server can accept a connection or complete a handshake.
    tokio::time::timeout(Duration::from_secs(10), async {
        tokio::join!(
            request(),
            request(),
            request(),
            request(),
            request(),
            request(),
            request(),
            request(),
            request(),
            request()
        );
    })
    .await
    .unwrap();
    peer.abort();
}

#[tokio::test]
async fn ten_http1_requests_at_one_origin() {
    burst(false, 256).await;
}

#[tokio::test]
async fn ten_http2_requests_before_handshake() {
    burst(true, 256).await;
}

#[tokio::test]
async fn ten_requests_with_one_global_creation_permit() {
    burst(false, 1).await;
}

#[tokio::test]
async fn return_during_global_wait_reuses_the_sender_in_order() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::task::{Context, Wake, Waker};
    #[derive(Default)]
    struct Signal(AtomicBool);
    impl Wake for Signal {
        fn wake(self: Arc<Self>) {
            self.0.store(true, Ordering::Relaxed);
        }
    }

    let pool = pool(2, 1);
    let url = url::Url::parse("http://localhost/").unwrap();
    let _permit = pool.global_semaphore.acquire().await.unwrap();
    let (stream, _peer) = tokio::io::duplex(4096);
    let (mut sender, driver) = http1::handshake(TokioIo::new(stream)).await.unwrap();
    let task = tokio::spawn(driver);
    sender.ready().await.unwrap();
    let sender = H1 {
        sender,
        progress: Arc::default(),
        _driver: crate::pool::Driver::new(&task, None),
    };
    let mut first = Box::pin(pool.checkout(&url));
    let mut second = Box::pin(pool.checkout(&url));
    let signal = Arc::new(Signal::default());
    let waker = Waker::from(Arc::clone(&signal));
    assert!(
        std::future::Future::poll(first.as_mut(), &mut Context::from_waker(&waker)).is_pending()
    );
    assert!(!signal.0.load(Ordering::Relaxed));
    assert!(second.as_mut().now_or_never().is_none());
    pool.checkin(&url, sender, true);
    assert!(signal.0.load(Ordering::Relaxed));
    assert!(second.as_mut().now_or_never().is_none());
    let PooledConnection::H1(sender) = tokio::time::timeout(Duration::from_secs(2), first)
        .await
        .unwrap()
        .unwrap()
    else {
        panic!("expected HTTP/1")
    };
    pool.checkin(&url, sender, true);
    let _reused = tokio::time::timeout(Duration::from_secs(2), second)
        .await
        .unwrap()
        .unwrap();
    pool.release_h1(&url);
}

#[tokio::test]
async fn release_and_cancellation_handoff_the_same_slot() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let pool = pool(1, 1);
    let held = pool.checkout(&url).await.unwrap();
    let mut first = Box::pin(pool.checkout(&url));
    let mut next = Box::pin(pool.checkout(&url));
    assert!(first.as_mut().now_or_never().is_none());
    assert!(next.as_mut().now_or_never().is_none());
    drop(held);
    pool.release_h1(&url);
    drop(first);
    let _conn = tokio::time::timeout(Duration::from_secs(2), next)
        .await
        .unwrap()
        .unwrap();
    pool.release_h1(&url);
    assert_eq!(pool.global_semaphore.available_permits(), 1);
    assert_eq!(
        pool.pools.lock().unwrap()[&OriginKey::from_url(&url).unwrap()].active_h1,
        0
    );
}

#[tokio::test]
async fn cancelled_global_wait_releases_the_empty_origin() {
    let pool = pool(1, 1);
    let _permit = pool.global_semaphore.acquire().await.unwrap();
    let url = url::Url::parse("http://localhost/").unwrap();
    let mut waiter = Box::pin(pool.checkout(&url));
    assert!(waiter.as_mut().now_or_never().is_none());
    drop(waiter);
    assert!(pool.pools.lock().unwrap().is_empty());
}

#[tokio::test]
async fn cancelling_tls_handshake_closes_socket_and_releases_capacity() {
    for expire in [false, true] {
        interrupt_handshake(expire).await;
    }
}

async fn interrupt_handshake(expire: bool) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = url::Url::parse(&format!("https://{}/", listener.local_addr().unwrap())).unwrap();
    let pool = pool(1, 1);
    let deadline = Duration::from_secs(30);
    let mut pending = Box::pin(tokio::time::timeout(deadline, pool.checkout(&url)));
    let mut peer = tokio::select! {
        result = &mut pending => panic!("unexpected TLS result {result:?}"),
        result = tokio::time::timeout(Duration::from_secs(5), async {
            let (mut peer, _) = listener.accept().await.unwrap();
            // Observe ClientHello, then leave the handshake pending.
            peer.read_u8().await.unwrap();
            peer
        }) => result.unwrap(),
    };
    if expire {
        tokio::time::pause();
        tokio::time::advance(deadline).await;
        assert!(pending.await.is_err());
        tokio::time::resume();
    } else {
        drop(pending);
    }
    assert_eq!(pool.global_semaphore.available_permits(), 1);
    assert!(pool.pools.lock().unwrap().is_empty());
    tokio::time::timeout(Duration::from_secs(2), peer.read_to_end(&mut Vec::new()))
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn credential_modes_share_the_same_capacity() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let pool = pool(1, 1);
    for credentials in [true, false, true] {
        let (conn, reused) = pool.acquire(&url, credentials, false).await.unwrap();
        assert!(!reused);
        let PooledConnection::H1(mut h1) = conn else {
            panic!("expected HTTP/1")
        };
        h1.sender.ready().await.unwrap();
        pool.checkin(&url, h1, credentials);
        let pools = pool.pools.lock().unwrap();
        let state = &pools[&OriginKey::from_url(&url).unwrap()];
        assert_eq!(state.idle_h1.len(), 1);
        assert_eq!(state.idle_h1[0].credentials, credentials);
    }
}
