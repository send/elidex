//! Reuse after disconnect, a stalled response, or a change of credentials.
use super::*;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const OK: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";

async fn setup() -> (HttpTransport, TcpListener, Request) {
    let peer = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let request = Request {
        method: "GET".into(),
        url: format!("http://{}/", peer.local_addr().unwrap())
            .parse()
            .unwrap(),
        ..Default::default()
    };
    let transport = HttpTransport::with_config(TransportConfig {
        allow_private_ips: true,
        request_timeout: Duration::from_secs(5),
        ..Default::default()
    });
    (transport, peer, request)
}

async fn head(stream: &mut (impl AsyncRead + Unpin)) -> Vec<u8> {
    let mut bytes = Vec::new();
    while !bytes.ends_with(b"\r\n\r\n") {
        bytes.push(stream.read_u8().await.unwrap());
    }
    bytes
}

async fn disconnect(method: &str, after_read: bool, partial: bool) {
    let (transport, peer, mut request) = setup().await;
    let retry = !partial && method == "GET";
    let client = async {
        transport.send(&request, None).await.unwrap();
        request.method = method.into();
        transport.send(&request, None).await
    };
    let server = async {
        let (mut first, _) = peer.accept().await.unwrap();
        head(&mut first).await;
        first.write_all(OK).await.unwrap();
        if after_read {
            assert!(head(&mut first).await.starts_with(method.as_bytes()));
            if partial {
                first.write_all(b"HTTP/1.1 ").await.unwrap();
            }
        }
        drop(first);
        if retry {
            let (mut next, _) = peer.accept().await.unwrap();
            assert!(head(&mut next).await.starts_with(b"GET "));
            next.write_all(OK).await.unwrap();
        }
    };
    let (result, ()) = tokio::time::timeout(Duration::from_secs(8), async {
        tokio::join!(client, server)
    })
    .await
    .unwrap();
    if retry {
        assert_eq!(result.unwrap().status, 200);
    } else {
        assert_eq!(result.unwrap_err().kind, NetErrorKind::Other);
        assert!(
            tokio::time::timeout(Duration::from_millis(20), peer.accept())
                .await
                .is_err()
        );
    }
}

#[tokio::test]
async fn stale_keep_alive_retries_only_before_a_response() {
    disconnect("GET", false, false).await;
    disconnect("GET", true, false).await;
    disconnect("GET", true, true).await;
    disconnect("POST", true, false).await;
}

#[tokio::test]
async fn credentials_choose_distinct_connections() {
    let (transport, peer, mut request) = setup().await;
    let client = async {
        for mode in [
            crate::CredentialsMode::Include,
            crate::CredentialsMode::Omit,
            crate::CredentialsMode::SameOrigin,
        ] {
            request.credentials = mode;
            assert_eq!(transport.send(&request, None).await.unwrap().status, 200);
        }
    };
    let server = async {
        let (mut first, _) = peer.accept().await.unwrap();
        head(&mut first).await;
        first.write_all(OK).await.unwrap();
        let (mut second, _) = peer.accept().await.unwrap();
        head(&mut second).await;
        second.write_all(OK).await.unwrap();
        head(&mut first).await;
        first.write_all(OK).await.unwrap();
    };
    tokio::join!(client, server);
}

#[tokio::test]
async fn complete_early_response_does_not_wait_for_upload() {
    let (mut transport, _peer, mut request) = setup().await;
    transport = HttpTransport::with_config(TransportConfig {
        max_total_connections: 0,
        ..transport.config.clone()
    });
    request.method = "POST".into();
    request.body = Bytes::from(vec![1; 1024 * 1024]);
    let mut server = transport.script_http1(&request.url, true).await;
    let reply = async {
        head(&mut server).await;
        server
            .write_all(b"HTTP/1.1 413 Content Too Large\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
    };
    let (response, ()) = tokio::time::timeout(Duration::from_secs(1), async {
        tokio::join!(transport.send(&request, None), reply)
    })
    .await
    .unwrap();
    assert_eq!(response.unwrap().status, 413);
}

#[tokio::test]
async fn timed_out_h2_is_not_reused() {
    let (mut transport, peer, request) = setup().await;
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
    let mut pending = Box::pin(transport.send(&request, None));
    let _stalled = tokio::select! {
        result = &mut pending => panic!("unexpected response {result:?}"),
        connection = async {
            let (stream, _) = peer.accept().await.unwrap();
            let mut conn = h2::server::handshake(stream).await.unwrap();
            let (_, reply) = conn.accept().await.unwrap().unwrap();
            (conn, reply)
        } => connection,
    };
    tokio::time::pause();
    tokio::time::advance(transport.config.request_timeout).await;
    assert_eq!(pending.await.unwrap_err().kind, NetErrorKind::Timeout);
    tokio::time::resume();
    let next = async {
        let (stream, _) = peer.accept().await.unwrap();
        let mut conn = h2::server::handshake(stream).await.unwrap();
        let (_, mut reply) = conn.accept().await.unwrap().unwrap();
        reply.send_response(http::Response::new(()), true).unwrap();
        while let Some(Ok(_)) = conn.accept().await {}
    };
    tokio::select! {
        result = transport.send(&request, None) => assert_eq!(result.unwrap().status, 200),
        () = next => panic!("new driver stopped"),
    }
}

#[tokio::test]
async fn closed_sender_returns_unsent_post() {
    let (transport, _peer, mut request) = setup().await;
    request.method = "POST".into();
    let (client, server) = tokio::io::duplex(4096);
    let (sender, driver) =
        hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(client))
            .await
            .unwrap();
    drop(server);
    drop(driver);
    let task = tokio::spawn(async {});
    let mut guard = SendGuard {
        conn: Some(PooledConnection::H1(crate::pool::H1 {
            sender,
            progress: Arc::default(),
            _driver: crate::pool::Driver::new(&task, None),
        })),
        pool: Arc::clone(&transport.pool),
        url: request.url.clone(),
        credentials: true,
    };
    let (_, retry) = guard
        .send(transport.build_request(&request).unwrap())
        .await
        .unwrap_err();
    assert!(retry);
}

// A raw peer controls GOAWAY's last stream ID and keeps the socket open.
async fn frame(stream: &mut tokio::net::TcpStream) -> std::io::Result<(u8, u32, Vec<u8>)> {
    let mut header = [0; 9];
    stream.read_exact(&mut header).await?;
    let size = u32::from_be_bytes([0, header[0], header[1], header[2]]);
    let mut data = vec![0; usize::try_from(size).unwrap()];
    stream.read_exact(&mut data).await?;
    Ok((
        header[3],
        u32::from_be_bytes(header[5..].try_into().unwrap()),
        data,
    ))
}

async fn headers(stream: &mut tokio::net::TcpStream, expected: u32) {
    loop {
        let (kind, id, _) = frame(stream).await.unwrap();
        if kind == 1 {
            assert_eq!(id, expected);
            return;
        }
    }
}

async fn handshake(peer: &TcpListener) -> tokio::net::TcpStream {
    let (mut stream, _) = peer.accept().await.unwrap();
    let mut preface = [0; 24];
    stream.read_exact(&mut preface).await.unwrap();
    assert_eq!(frame(&mut stream).await.unwrap().0, 4);
    stream
        .write_all(&[0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 4, 1, 0, 0, 0, 0])
        .await
        .unwrap();
    headers(&mut stream, 1).await;
    // HEADERS, END_HEADERS | END_STREAM, HPACK static :status 200.
    stream
        .write_all(&[0, 0, 1, 1, 5, 0, 0, 0, 1, 0x88])
        .await
        .unwrap();
    stream
}

async fn retry_h2(error: &[u8], retry: bool) {
    let (mut transport, peer, mut request) = setup().await;
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
    let client = async {
        transport.send(&request, None).await.unwrap();
        request.method = "POST".into();
        transport.send(&request, None).await
    };
    let server = async {
        let mut old = handshake(&peer).await;
        headers(&mut old, 3).await;
        old.write_all(error).await.unwrap();
        if retry {
            let _next = handshake(&peer).await;
        }
    };
    let (response, ()) = tokio::time::timeout(Duration::from_secs(7), async {
        tokio::join!(client, server)
    })
    .await
    .unwrap();
    if retry {
        assert_eq!(response.unwrap().status, 200);
    } else {
        assert_eq!(response.unwrap_err().kind, NetErrorKind::Other);
    }
}

#[tokio::test]
async fn goaway_retries_only_above_last_stream() {
    for last in [1, 3] {
        retry_h2(
            &[0, 0, 8, 7, 0, 0, 0, 0, 0, 0, 0, 0, last, 0, 0, 0, 0],
            last == 1,
        )
        .await;
    }
}

#[tokio::test]
async fn only_remote_refused_stream_guarantees_non_processing_on_reset() {
    for reason in [7, 8] {
        retry_h2(&[0, 0, 4, 3, 0, 0, 0, 0, 3, 0, 0, 0, reason], reason == 7).await;
    }
}

#[tokio::test]
async fn retired_h2_closes_even_with_a_responsive_peer() {
    let (mut transport, peer, request) = setup().await;
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
    let mut first = Box::pin(transport.send(&request, None));
    let mut old = tokio::select! {
        stream = handshake(&peer) => stream,
        result = &mut first => panic!("early result {result:?}"),
    };
    first.await.unwrap();
    // No new streams can start. Keep answering any PING while waiting for EOF.
    old.write_all(&[0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0])
        .await
        .unwrap();
    while frame(&mut old).await.unwrap().0 != 4 {}
    let mut pending = Box::pin(transport.send(&request, None));
    use futures_util::FutureExt;
    assert!(pending.as_mut().now_or_never().is_none());
    tokio::time::pause();
    tokio::time::advance(transport.config.request_timeout).await;
    assert_eq!(pending.await.unwrap_err().kind, NetErrorKind::Timeout);
    tokio::time::resume();
    tokio::time::timeout(Duration::from_secs(2), async {
        while let Ok((kind, _, data)) = frame(&mut old).await {
            if kind == 6 {
                old.write_all(&[0, 0, 8, 6, 1, 0, 0, 0, 0]).await.unwrap();
                old.write_all(&data).await.unwrap();
            }
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn unfinished_post_retires_before_next_get() {
    let (transport, peer, mut request) = setup().await;
    let client = async {
        request.method = "POST".into();
        request.body = Bytes::from(vec![1; 16 * 1024 * 1024]);
        assert_eq!(transport.send(&request, None).await.unwrap().status, 413);
        request.method = "GET".into();
        request.body = Bytes::new();
        assert_eq!(transport.send(&request, None).await.unwrap().status, 200);
    };
    let server = async {
        let (mut old, _) = peer.accept().await.unwrap();
        assert!(head(&mut old).await.starts_with(b"POST "));
        old.write_all(b"HTTP/1.1 413 Content Too Large\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
        let (mut fresh, _) = peer.accept().await.unwrap();
        assert!(head(&mut fresh).await.starts_with(b"GET "));
        fresh.write_all(OK).await.unwrap();
        let mut buf = [0; 8192];
        let mut drained = 0;
        while let Ok(n) = old.read(&mut buf).await {
            if n == 0 {
                break;
            }
            drained += n;
        }
        assert!(drained < 16 * 1024 * 1024);
    };
    tokio::time::timeout(Duration::from_secs(4), async {
        tokio::join!(client, server)
    })
    .await
    .unwrap();
}
