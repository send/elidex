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
