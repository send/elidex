//! Reuse after disconnect, a stalled response, or a change of credentials.
use super::*;
use futures_util::FutureExt;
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
    let mut transport = HttpTransport::with_config(TransportConfig {
        allow_private_ips: true,
        request_timeout: Duration::from_secs(5),
        ..Default::default()
    });
    transport.reuse_wait = Duration::from_secs(2);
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
            return Some(next);
        }
        None
    };
    let (result, _peer) = tokio::time::timeout(Duration::from_secs(8), async {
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
        (first, second)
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
        uploaded: None,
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

async fn retry_h2(method: &str, error: &[u8], retry: bool) {
    let (mut transport, peer, mut request) = setup().await;
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
    let client = async {
        transport.send(&request, None).await.unwrap();
        request.method = method.into();
        let result = transport.send(&request, None).await;
        if retry {
            assert!(result.is_ok(), "{method} {result:?}");
        }
        result
    };
    let server = async {
        let mut old = handshake(&peer).await;
        headers(&mut old, 3).await;
        old.write_all(error).await.unwrap();
        let keep_alive = (error.get(3) == Some(&3)).then_some(old);
        // Let the client finish dispatching the response before closing
        // the retry socket. Only the first peer simulates a disconnect.
        let next = if retry {
            Some(handshake(&peer).await)
        } else {
            None
        };
        (keep_alive, next)
    };
    let (response, _peers) = tokio::time::timeout(Duration::from_secs(7), async {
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
async fn goaway_retries_only_idempotent_requests() {
    for last in [1, 3] {
        retry_h2(
            "GET",
            &[0, 0, 8, 7, 0, 0, 0, 0, 0, 0, 0, 0, last, 0, 0, 0, 0],
            true,
        )
        .await;
        retry_h2(
            "POST",
            &[0, 0, 8, 7, 0, 0, 0, 0, 0, 0, 0, 0, last, 0, 0, 0, 0],
            false,
        )
        .await;
    }
}

#[tokio::test]
async fn only_remote_refused_stream_guarantees_non_processing_on_reset() {
    retry_h2("GET", &[0, 0, 4, 3, 0, 0, 0, 0, 3, 0, 0, 0, 8], false).await;
    for reason in [7, 8] {
        retry_h2(
            "POST",
            &[0, 0, 4, 3, 0, 0, 0, 0, 3, 0, 0, 0, reason],
            reason == 7,
        )
        .await;
    }
}

#[tokio::test]
async fn unfinished_post_retires_before_next_get() {
    // Even after reading the prefix, the rest cannot fit in the pipe.
    // Keep the peer open without draining until the GET reaches a fresh TCP socket.
    const CAPACITY: usize = 4096;
    const PREFIX: usize = 8192;
    const BODY: usize = PREFIX + CAPACITY + 1;
    let (transport, peer, mut request) = setup().await;
    let (io, mut old) = tokio::io::duplex(CAPACITY);
    transport.pool.seed_http1(&request.url, io).await;
    let client = async {
        request.method = "POST".into();
        request.body = Bytes::from(vec![1; BODY]);
        assert_eq!(transport.send(&request, None).await.unwrap().status, 413);
        request.method = "GET".into();
        request.body = Bytes::new();
        assert_eq!(transport.send(&request, None).await.unwrap().status, 200);
    };
    let server = async {
        assert!(head(&mut old).await.starts_with(b"POST "));
        let mut prefix = vec![0; PREFIX];
        old.read_exact(&mut prefix).await.unwrap();
        assert!(prefix.iter().all(|&byte| byte == 1));
        old.write_all(b"HTTP/1.1 413 Content Too Large\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
        let (mut fresh, _) = peer.accept().await.unwrap();
        assert!(head(&mut fresh).await.starts_with(b"GET "));
        fresh.write_all(OK).await.unwrap();
        let mut buf = vec![0; 8192];
        let mut drained = prefix.len();
        while let Ok(n) = old.read(&mut buf).await {
            if n == 0 {
                break;
            }
            drained += n;
        }
        assert!(drained <= PREFIX + CAPACITY);
        fresh
    };
    tokio::time::timeout(Duration::from_secs(4), async {
        tokio::join!(client, server)
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn reused_h2_disconnect_before_response_retries_only_idempotent_requests() {
    retry_h2("POST", &[], false).await;
    retry_h2("GET", &[], true).await;
}
#[tokio::test]
async fn full_connection_waits_for_the_next_stream() {
    let (mut transport, peer, req) = setup().await;
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
    tokio::time::timeout(Duration::from_secs(3), async {
        let mut first = std::pin::pin!(transport.send(&req, None));
        let mut stream = tokio::select! {
            r = &mut first => panic!("{r:?}"),
            s = async {
                let (mut s,_) = peer.accept().await.unwrap();
                let mut preface = [0;24];
                s.read_exact(&mut preface).await.unwrap();
                s.write_all(&[0,0,6,4,0,0,0,0,0,0,3,0,0,0,1]).await.unwrap();
                headers(&mut s,1).await;
                s
            } => s
        };
        let mut short = req.clone();
        short.url.set_path("/short");
        transport
            .deadline_override
            .set((short.url.clone(), Duration::from_millis(100)))
            .unwrap();
        let cancel = crate::CancelHandle::new();
        let mut cancelled = Box::pin(transport.send(&req, Some(&cancel)));
        let mut expired = Box::pin(transport.send(&short, None));
        assert!(cancelled.as_mut().now_or_never().is_none());
        assert!(expired.as_mut().now_or_never().is_none());
        assert_eq!(transport.waiting(), 2);
        cancel.cancel();
        assert_eq!(cancelled.await.unwrap_err().kind, NetErrorKind::Cancelled);
        assert_eq!(expired.await.unwrap_err().kind, NetErrorKind::Timeout);
        assert_eq!(transport.waiting(), 0);
        // Stream 3 still belongs to the first surviving request.
        let mut second = Box::pin(transport.send(&req, None));
        assert!(second.as_mut().now_or_never().is_none());
        assert_eq!(transport.pool.waiting(), 1);
        stream
            .write_all(&[0, 0, 1, 1, 5, 0, 0, 0, 1, 0x88])
            .await
            .unwrap();
        first.await.unwrap();
        let next = async {
            headers(&mut stream, 3).await;
            stream
                .write_all(&[0, 0, 1, 1, 5, 0, 0, 0, 3, 0x88])
                .await
                .unwrap();
        };
        let (result, ()) = tokio::join!(second, next);
        result.unwrap();
        assert!(peer.accept().now_or_never().is_none());
    })
    .await
    .unwrap();
}

async fn put(stream: &mut tokio::net::TcpStream, path: &str) {
    let line = head(stream).await;
    assert!(line.starts_with(format!("PUT {path} HTTP/1.1").as_bytes()));
    let mut body = [0; 5];
    stream.read_exact(&mut body).await.unwrap();
    assert_eq!(&body, b"hello");
}

#[tokio::test]
async fn redirected_put_retries_only_the_current_hop_once() {
    #[derive(Clone, Copy)]
    enum Outcome {
        Success,
        Lost,
        Abort,
        Expire,
    }
    for outcome in [
        Outcome::Success,
        Outcome::Lost,
        Outcome::Abort,
        Outcome::Expire,
    ] {
        let (mut transport, peer, mut request) = setup().await;
        let gate = Arc::new(tokio::sync::Semaphore::new(1));
        Arc::get_mut(&mut transport.pool).unwrap().connect_gate = Some(gate.clone());
        request.method = "PUT".into();
        request.credentials = crate::CredentialsMode::Omit;
        request.body = Bytes::from_static(b"hello");
        let cancel = crate::CancelHandle::new();
        let client = async {
            let result = crate::redirect::follow_redirects(
                &transport,
                request.clone(),
                4,
                None,
                Some(&cancel),
                true,
            )
            .await;
            if matches!(outcome, Outcome::Success) {
                assert_eq!(result.as_ref().unwrap().0.url.path(), "/next");
                // The fresh retry must have returned the socket to the Omit pool.
                transport.send(&request, None).await.unwrap();
            }
            result
        };
        let server = async {
            let (mut first, _) = peer.accept().await.unwrap();
            put(&mut first, "/").await;
            first.write_all(b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /next\r\nContent-Length: 0\r\n\r\n").await.unwrap();
            put(&mut first, "/next").await;
            if matches!(outcome, Outcome::Expire) {
                tokio::time::pause();
                tokio::time::advance(transport.config.request_timeout / 2).await;
                tokio::time::resume();
            }
            drop(first);
            let (mut retry, _) = peer.accept().await.unwrap();
            match outcome {
                Outcome::Abort => cancel.cancel(),
                Outcome::Expire => {
                    tokio::time::pause();
                    tokio::time::advance(transport.config.request_timeout / 2).await;
                    tokio::time::resume();
                }
                Outcome::Success | Outcome::Lost => {
                    gate.add_permits(1);
                    put(&mut retry, "/next").await;
                    if matches!(outcome, Outcome::Success) {
                        retry.write_all(OK).await.unwrap();
                        put(&mut retry, "/").await;
                        retry.write_all(OK).await.unwrap();
                        return Some(retry);
                    }
                    return None;
                }
            }
            assert_eq!(retry.read(&mut [0]).await.unwrap(), 0);
            None
        };
        let (result, _peer) = tokio::time::timeout(Duration::from_secs(9), async {
            tokio::join!(client, server)
        })
        .await
        .unwrap();
        let expected = match outcome {
            Outcome::Success => continue,
            Outcome::Lost => NetErrorKind::Other,
            Outcome::Abort => NetErrorKind::Cancelled,
            Outcome::Expire => NetErrorKind::Timeout,
        };
        assert_eq!(result.unwrap_err().kind, expected);
        assert!(peer.accept().now_or_never().is_none());
    }
}

#[tokio::test]
async fn early_h2_response_does_not_return_a_blocked_upload_slot() {
    let (mut transport, peer, mut request) = setup().await;
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
    let client = async {
        request.method = "POST".into();
        request.body = Bytes::from(vec![1; 256 * 1024]);
        assert_eq!(transport.send(&request, None).await.unwrap().status, 413);
        assert!(transport.pool.test_flow().is_none());
        request.method = "GET".into();
        request.body = Bytes::new();
        transport.send(&request, None).await.unwrap();
    };
    let server = async {
        let (mut s, _) = peer.accept().await.unwrap();
        s.read_exact(&mut [0; 24]).await.unwrap();
        s.write_all(&[0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 1])
            .await
            .unwrap();
        headers(&mut s, 1).await;
        while frame(&mut s).await.unwrap().0 != 0 {}
        // HPACK literal :status 413. Do not replenish the upload window.
        s.write_all(&[0, 0, 5, 1, 5, 0, 0, 0, 1, 0x08, 3, b'4', b'1', b'3'])
            .await
            .unwrap();
        handshake(&peer).await
    };
    tokio::time::timeout(Duration::from_secs(7), async {
        tokio::join!(client, server)
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn cancelling_one_h2_stream_leaves_its_sibling_alive() {
    let (mut transport, peer, request) = setup().await;
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
    let cancel = crate::CancelHandle::new();
    let server = async {
        let mut s = handshake(&peer).await;
        headers(&mut s, 3).await;
        headers(&mut s, 5).await;
        cancel.cancel();
        while frame(&mut s).await.unwrap().0 != 3 {}
        s.write_all(&[0, 0, 1, 1, 5, 0, 0, 0, 5, 0x88])
            .await
            .unwrap();
        s
    };
    let client = async {
        transport.send(&request, None).await.unwrap();
        // The first response can arrive before the pool observes SETTINGS.
        // Both siblings must fit on the connection accepted by the peer.
        let flow = transport.pool.test_flow().unwrap();
        flow.wait_for_multiplexing().await;
        let (a, b) = tokio::join!(biased;transport.send(&request,Some(&cancel)),transport.send(&request,None));
        assert_eq!(a.unwrap_err().kind, NetErrorKind::Cancelled);
        b.unwrap();
    };
    tokio::time::timeout(Duration::from_secs(7), async {
        tokio::join!(Box::pin(client), server)
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn completed_h2_upload_returns_its_slot() {
    let (mut transport, peer, mut request) = setup().await;
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
    request.method = "PUT".into();
    request.body = Bytes::from_static(b"hello");
    let server = async {
        let (mut tcp, _) = peer.accept().await.unwrap();
        tcp.read_exact(&mut [0; 24]).await.unwrap();
        tcp.write_all(&[0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 1])
            .await
            .unwrap();
        for id in [1u8, 3] {
            headers(&mut tcp, u32::from(id)).await;
            loop {
                let (kind, stream, data) = frame(&mut tcp).await.unwrap();
                if kind == 0 {
                    assert_eq!(stream, u32::from(id));
                    assert_eq!(data, b"hello");
                    break;
                }
            }
            tcp.write_all(&[0, 0, 1, 1, 5, 0, 0, 0, id, 0x88])
                .await
                .unwrap();
        }
        tcp
    };
    let client = async {
        for _ in 0..2 {
            transport.send(&request, None).await.unwrap();
        }
    };
    tokio::time::timeout(Duration::from_secs(7), async {
        tokio::join!(client, server)
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn transport_owns_framing_across_reuse() {
    let (transport, peer, mut req) = setup().await;
    req.method = "POST".into();
    req.headers.push(("coNTent-length".into(), "100".into()));
    let client = async {
        assert_eq!(transport.send(&req, None).await.unwrap().status, 413);
        req.method = "PUT".into();
        req.headers
            .push(("Transfer-Encoding".into(), "chunked".into()));
        req.body = Bytes::from_static(b"abc");
        transport.send(&req, None).await.unwrap();
    };
    let server = async {
        let (mut tcp, _) = peer.accept().await.unwrap();
        let bytes = head(&mut tcp).await;
        let post = String::from_utf8(bytes).unwrap().to_ascii_lowercase();
        assert!(post.contains("\r\ncontent-length: 0\r\n"), "{post}");
        tcp.write_all(b"HTTP/1.1 413 Content Too Large\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
        let put = String::from_utf8(head(&mut tcp).await)
            .unwrap()
            .to_ascii_lowercase();
        assert!(put.starts_with("put ") && put.contains("\r\ncontent-length: 3\r\n"));
        assert!(!put.contains("transfer-encoding"));
        let mut body = [0; 3];
        tcp.read_exact(&mut body).await.unwrap();
        assert_eq!(&body, b"abc");
        tcp.write_all(OK).await.unwrap();
        tcp
    };
    tokio::time::timeout(Duration::from_secs(7), async {
        tokio::join!(client, server)
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn overflowing_timeout_allows_a_response() {
    let (mut transport, peer, req) = setup().await;
    transport.config.request_timeout = Duration::MAX;
    let server = async {
        let (mut tcp, _) = peer.accept().await.unwrap();
        head(&mut tcp).await;
        tcp.write_all(OK).await.unwrap();
        tcp
    };
    let (response, _peer) = tokio::join!(transport.send(&req, None), server);
    assert_eq!(response.unwrap().status, 200);
}

#[tokio::test]
async fn h2_no_error_reset_requires_end_stream() {
    for (ended, length) in [(true, false), (false, true), (false, false)] {
        let (mut transport, peer, req) = setup().await;
        Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
        let client = async {
            transport.send(&req, None).await.unwrap();
            transport.send(&req, None).await
        };
        let server = async {
            let mut tcp = handshake(&peer).await;
            headers(&mut tcp, 3).await;
            let mut frames = vec![0, 0, if length { 5 } else { 1 }, 1, 4, 0, 0, 0, 3, 0x88];
            if length {
                // HPACK literal with indexed name 28 (Content-Length).
                frames.extend_from_slice(&[0x5c, 2, b'1', b'0']);
            }
            frames.extend_from_slice(&[0, 0, 3, 0, u8::from(ended), 0, 0, 0, 3, b'a', b'b', b'c']);
            frames.extend_from_slice(&[0, 0, 4, 3, 0, 0, 0, 0, 3, 0, 0, 0, 0]);
            tcp.write_all(&frames).await.unwrap();
            tcp
        };
        let (result, _tcp) = tokio::time::timeout(Duration::from_secs(7), async {
            tokio::join!(client, server)
        })
        .await
        .unwrap();
        if ended {
            assert_eq!(result.unwrap().body.as_ref(), b"abc");
        } else {
            assert_eq!(result.unwrap_err().kind, NetErrorKind::Other);
            assert!(transport.pool.test_flow().is_none());
        }
    }
}

#[tokio::test]
async fn split_h1_delimiter_counts_only_body_bytes_and_requires_flush() {
    use crate::connector::{ConnectedStream, StreamWrapper, TcpDial};
    let peer = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tcp = TcpDial::LOOPBACK
        .connect("127.0.0.1", peer.local_addr().unwrap().port())
        .await
        .unwrap();
    let (_other, _) = peer.accept().await.unwrap();
    let progress = Arc::new(crate::pool::Progress::default());
    let mut stream = StreamWrapper(ConnectedStream::Plain(tcp), Some(progress.clone()));
    progress.begin(3);
    for part in [
        b"PUT / HTTP/1.1\r\nContent-Length: 3\r".as_slice(),
        b"\n",
        b"\r",
        b"\nab",
    ] {
        stream.write_all(part).await.unwrap();
        stream.flush().await.unwrap();
        assert!(!progress.complete());
    }
    stream.write_all(b"c").await.unwrap();
    assert!(!progress.complete());
    stream.flush().await.unwrap();
    assert!(progress.complete());
}

#[tokio::test]
async fn fresh_retry_waits_behind_an_earlier_dial_after_eof() {
    for outcome in [
        NetErrorKind::Cancelled,
        NetErrorKind::Timeout,
        NetErrorKind::Other,
    ] {
        let (_, peer, request) = setup().await;
        let mut transport = HttpTransport::with_config(TransportConfig {
            allow_private_ips: true,
            max_connections_per_origin: 1,
            request_timeout: Duration::from_secs(4),
            ..Default::default()
        });
        transport.reuse_wait = Duration::from_secs(2);
        let registered = std::cell::Cell::new(false);
        let cancel = crate::CancelHandle::new();
        let client = async {
            transport.send(&request, None).await.unwrap();
            let result = transport.send(&request, Some(&cancel)).await;
            assert!(
                registered.get(),
                "retry ended before registration: {result:?}"
            );
            result.unwrap_err().kind
        };
        let server = async {
            let (mut first, _) = peer.accept().await.unwrap();
            head(&mut first).await;
            first.write_all(OK).await.unwrap();
            assert!(head(&mut first).await.starts_with(b"GET "));
            // Queue the competing dial before EOF releases the only slot.
            let mut dial = Box::pin(transport.pool.unbounded(&request.url, false, true));
            assert!(dial.as_mut().now_or_never().is_none());
            drop(first);
            let held = dial.await.unwrap();
            let (_competitor, _) = peer.accept().await.unwrap();
            while transport.waiting() != 1 {
                tokio::task::yield_now().await;
            }
            registered.set(true);
            if outcome == NetErrorKind::Cancelled {
                cancel.cancel();
            }
            if outcome != NetErrorKind::Other {
                while transport.waiting() != 0 {
                    tokio::task::yield_now().await;
                }
            }
            drop(held);
            transport.pool.release_h1(&request.url);
            if outcome == NetErrorKind::Other {
                let (mut retry, _) = peer.accept().await.unwrap();
                assert!(head(&mut retry).await.starts_with(b"GET "));
                // This case checks the retry count. The redirect test checks
                // credentials by reusing a successful retry for the next PUT.
                drop(retry);
            }
        };
        let (kind, ()) = tokio::time::timeout(Duration::from_secs(8), async {
            tokio::join!(client, server)
        })
        .await
        .unwrap();
        assert_eq!(kind, outcome);
        assert_eq!(transport.waiting(), 0);
        assert!(peer.accept().now_or_never().is_none());
    }
}

#[tokio::test]
async fn cancelled_waiter_wins_over_deadline_and_stream_changes() {
    for ended in [false, true] {
        for cancelled in [true, false] {
            tokio::time::timeout(Duration::from_secs(6), async {
                let (mut transport, peer, request) = setup().await;
                Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
                let mut first = Box::pin(transport.send(&request, None));
                let mut tcp = tokio::select! {
                    r = &mut first => panic!("{r:?}"),
                    s = async {
                        let (mut s, _) = peer.accept().await.unwrap();
                        s.read_exact(&mut [0;24]).await.unwrap();
                        s.write_all(&[0,0,6,4,0,0,0,0,0,0,3,0,0,0,1]).await.unwrap();
                        headers(&mut s, 1).await;
                        s
                    } => s
                };
                let flow = transport.pool.test_flow().unwrap();
                let mut short = request.clone();
                short.url.set_path("/waiting");
                let limit = Duration::from_secs(2);
                transport
                    .deadline_override
                    .set((short.url.clone(), limit))
                    .unwrap();
                let cancel = crate::CancelHandle::new();
                let mut waiting = Box::pin(transport.send(&short, Some(&cancel)));
                tokio::time::pause();
                assert!(waiting.as_mut().now_or_never().is_none());
                assert_eq!(transport.waiting(), 1);
                tokio::time::advance(limit).await;
                tokio::time::resume();
                // Do not poll the waiter until every competing event is ready.
                let live = if ended {
                    drop(tcp);
                    while !flow.ended() {
                        tokio::task::yield_now().await;
                    }
                    None
                } else {
                    tcp.write_all(&[0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 2])
                        .await
                        .unwrap();
                    flow.wait_for_multiplexing().await;
                    Some(tcp)
                };
                if cancelled {
                    cancel.cancel();
                }
                let expected = if cancelled {
                    NetErrorKind::Cancelled
                } else {
                    NetErrorKind::Timeout
                };
                assert_eq!(waiting.await.unwrap_err().kind, expected);
                assert_eq!(transport.waiting(), 0);
                drop(first);
                if let Some(mut peer) = live {
                    while let Ok((kind, _, _)) = frame(&mut peer).await {
                        assert_ne!(kind, 1, "expired request sent HEADERS");
                    }
                }
            })
            .await
            .unwrap();
        }
    }
}

#[tokio::test(start_paused = true)]
async fn pool_deadline_after_reservation_stops_before_send() {
    let (_transport, _peer, request) = setup().await;
    let mut transport = HttpTransport::with_config(TransportConfig {
        max_connections_per_origin: 1,
        ..Default::default()
    });
    transport.checkout_departure = Some(tokio::time::Instant::now() + Duration::from_secs(1));
    let pool = &transport.pool;
    let (io, _server) = tokio::io::duplex(4096);
    pool.seed_http1(&request.url, io).await;
    let (PooledConnection::H1(h), true) = pool.unbounded(&request.url, true, false).await.unwrap()
    else {
        panic!()
    };
    let mut next = Box::pin(transport.send_with_credentials(&request, None, true));
    assert!(next.as_mut().now_or_never().is_none());
    assert_eq!(pool.waiting(), 1);
    pool.checkin(&request.url, h, true);
    let result = next.now_or_never();
    assert!(matches!(result, Some(Err(e)) if e.kind == NetErrorKind::Timeout));
    assert!(pool.is_empty());
    let (io, _second) = tokio::io::duplex(4096);
    pool.seed_http1(&request.url, io).await;
    assert!(
        pool.unbounded(&request.url, true, false)
            .now_or_never()
            .unwrap()
            .unwrap()
            .1
    );
    pool.release_h1(&request.url);
}

#[tokio::test]
async fn pool_deadline_retires_reuse_but_finishes_the_h2_sibling() {
    let (mut transport, peer, request) = setup().await;
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
    let expiring = HttpTransport {
        pool: transport.pool.clone(),
        checkout_departure: Some(tokio::time::Instant::now() + Duration::from_secs(4)),
        ..HttpTransport::new()
    };
    let server = async {
        let (mut socket, _) = peer.accept().await.unwrap();
        socket.read_exact(&mut [0; 24]).await.unwrap();
        assert_eq!(frame(&mut socket).await.unwrap().0, 4);
        socket
            .write_all(&[
                0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 1, 0, 0, 0, 4, 1, 0, 0, 0, 0,
            ])
            .await
            .unwrap();
        headers(&mut socket, 1).await;
        while transport.pool.waiting() == 0 {
            tokio::task::yield_now().await;
        }
        socket
            .write_all(&[0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 2])
            .await
            .unwrap();
        while transport.pool.test_flow().is_some() {
            tokio::task::yield_now().await;
        }
        socket
            .write_all(&[0, 0, 1, 1, 5, 0, 0, 0, 1, 0x88])
            .await
            .unwrap();
        handshake(&peer).await
    };
    let client = async {
        let mut sibling = Box::pin(transport.send_with_credentials(&request, None, true));
        let blocked = async {
            while transport.pool.test_flow().is_none() {
                tokio::task::yield_now().await;
            }
            let old = Arc::downgrade(&transport.pool.test_driver());
            let err = expiring
                .send_with_credentials(&request, None, true)
                .await
                .unwrap_err();
            assert_eq!(err.kind, NetErrorKind::Timeout);
            assert!(transport.pool.test_flow().is_none());
            old
        };
        let old = tokio::select! {
            old = blocked => old,
            _ = &mut sibling => panic!("sibling finished before retirement"),
        };
        assert_eq!(sibling.await.unwrap().status, 200);
        assert_eq!(
            transport
                .send_with_credentials(&request, None, true)
                .await
                .unwrap()
                .status,
            200
        );
        assert!(!old.ptr_eq(&Arc::downgrade(&transport.pool.test_driver())));
    };
    tokio::time::timeout(Duration::from_secs(7), async {
        tokio::join!(Box::pin(client), server)
    })
    .await
    .unwrap();
}

#[tokio::test(start_paused = true)]
async fn image_deadlines_six_slots_with_an_unrelated_request() {
    use tokio::time::{advance, Instant};
    const SECOND: Duration = Duration::from_secs(1);
    for respond in [true, false] {
        let (_, _peer, request) = setup().await;
        let transport = HttpTransport::with_config(TransportConfig {
            max_connections_per_origin: 6,
            ..Default::default()
        });
        let mut sockets = Vec::new();
        for _ in 0..6 {
            let (io, server) = tokio::io::duplex(4096);
            transport.pool.seed_http1(&request.url, io).await;
            sockets.push(server);
        }
        let mut other = Box::pin(transport.send_with_credentials(&request, None, true));
        let mut held = sockets.pop().unwrap();
        tokio::select! {
            result = &mut other => panic!("{result:?}"),
            _ = head(&mut held) => {}
        }
        let image = || {
            Box::pin(async {
                let mut budget = crate::pool::WaitBudget::image(Instant::now().into_std());
                transport
                    .send_timed(&request, None, true, Some(&mut budget))
                    .await
            })
        };
        let mut images = Vec::new();
        for server in sockets.iter_mut().rev() {
            let mut pending = image();
            tokio::select! {
                result = &mut pending => panic!("{result:?}"),
                _ = head(server) => {}
            }
            images.push(pending);
        }
        let mut sixth = image();
        assert!(sixth.as_mut().now_or_never().is_none());
        assert_eq!(transport.pool.waiting(), 1);
        advance(16 * SECOND).await;
        for (server, pending) in sockets.iter_mut().rev().zip(images) {
            server.write_all(OK).await.unwrap();
            assert_eq!(pending.await.unwrap().status, 200);
        }
        let mut seventh = image();
        tokio::select! {
            result = &mut sixth => panic!("{result:?}"),
            _ = head(&mut sockets[0]) => {}
        }
        tokio::select! {
            result = &mut seventh => panic!("{result:?}"),
            _ = head(&mut sockets[1]) => {}
        }
        advance(4 * SECOND).await;
        held.write_all(OK).await.unwrap();
        assert_eq!(other.await.unwrap().status, 200);
        advance(11 * SECOND).await;
        assert!(sixth.as_mut().now_or_never().is_none());
        advance(SECOND).await;
        sockets[1].write_all(OK).await.unwrap();
        assert_eq!(seventh.await.unwrap().status, 200);
        if respond {
            sockets[0].write_all(OK).await.unwrap();
            assert_eq!(sixth.await.unwrap().status, 200);
        } else {
            advance(14 * SECOND).await;
            assert_eq!(
                sixth.now_or_never().unwrap().unwrap_err().kind,
                NetErrorKind::Timeout
            );
        }
        assert_eq!(transport.pool.waiting(), 0);
    }
}

#[tokio::test(start_paused = true)]
async fn image_deadlines_final_bytes_ready_at_expiry_win() {
    use tokio::time::{advance, Instant};
    let (transport, _listener, request) = setup().await;
    let (io, mut peer) = tokio::io::duplex(4096);
    transport.pool.seed_http1(&request.url, io).await;
    let start = Instant::now();
    let mut budget = crate::pool::WaitBudget::image(start.into_std());
    let mut pending = Box::pin(transport.send_timed(&request, None, true, Some(&mut budget)));
    tokio::select! {
        result = &mut pending => panic!("{result:?}"),
        _ = head(&mut peer) => {}
    }
    peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\na")
        .await
        .unwrap();
    tokio::select! {
        result = &mut pending => panic!("{result:?}"),
        () = tokio::time::sleep(Duration::from_secs(1)) => {}
    }
    // Let the H1 driver deliver the final byte without polling the reader.
    peer.write_all(b"b").await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let end = start + Duration::from_secs(30);
    advance(end - Instant::now()).await;
    assert_eq!(Instant::now(), end);
    assert_eq!(pending.now_or_never().unwrap().unwrap().body, "ab");
    assert!(transport.pool.is_empty());
}

#[tokio::test(start_paused = true)]
async fn image_deadlines_retry_keeps_transfer_time_but_excludes_pool_wait() {
    use tokio::time::{advance, Instant};
    const SECOND: Duration = Duration::from_secs(1);
    let (_, peer, request) = setup().await;
    let transport = HttpTransport::with_config(TransportConfig {
        max_connections_per_origin: 1,
        allow_private_ips: true,
        ..Default::default()
    });
    let (io, mut first) = tokio::io::duplex(4096);
    transport.pool.seed_http1(&request.url, io).await;
    let (PooledConnection::H1(sender), true) = transport
        .pool
        .unbounded(&request.url, true, false)
        .await
        .unwrap()
    else {
        panic!()
    };
    let start = Instant::now();
    let mut budget = crate::pool::WaitBudget::image(start.into_std());
    let mut pending = Box::pin(transport.send_timed(&request, None, true, Some(&mut budget)));
    assert!(pending.as_mut().now_or_never().is_none());
    assert_eq!(transport.waiting(), 1);
    advance(5 * SECOND).await;
    transport.pool.checkin(&request.url, sender, true);
    tokio::select! {
        result = &mut pending => panic!("{result:?}"),
        _ = head(&mut first) => {}
    }
    advance(20 * SECOND).await;
    drop(first);
    // Keep the runtime runnable while the real socket connects so that
    // paused time cannot jump to the transfer deadline during TCP I/O.
    let _retry = tokio::select! {
        result = &mut pending => panic!("{result:?}"),
        socket = async {
            let (mut socket, _) = peer.accept().await.unwrap();
            head(&mut socket).await;
            socket
        } => socket,
        () = async {
            let until = std::time::Instant::now() + 10 * SECOND;
            while std::time::Instant::now() < until {
                tokio::task::yield_now().await;
            }
        } => panic!("retry did not reach the server"),
    };
    advance(start + 31 * SECOND - Instant::now()).await;
    assert_eq!(Instant::now(), start + 31 * SECOND);
    assert!(pending.as_mut().now_or_never().is_none());
    let end = start + 35 * SECOND;
    let result = tokio::time::timeout_at(end + Duration::from_millis(2), pending)
        .await
        .expect("retry exceeded its original transfer allowance");
    assert!(Instant::now() >= end);
    assert_eq!(result.unwrap_err().kind, NetErrorKind::Timeout);
    assert!(transport.pool.is_empty());
}
