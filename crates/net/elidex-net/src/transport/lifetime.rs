//! Fetch §2.6. Exercise callers with independent, short-lived runtimes.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn transport(h2: bool) -> Arc<HttpTransport> {
    let mut transport = HttpTransport::with_config(TransportConfig {
        allow_private_ips: true,
        request_timeout: Duration::from_secs(5),
        ..TransportConfig::default()
    });
    transport.reuse_wait = Duration::from_secs(2);
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = h2;
    Arc::new(transport)
}

fn fetch(
    transport: &Arc<HttpTransport>,
    listener: &TcpListener,
) -> tokio::task::JoinHandle<Result<Response, NetError>> {
    let transport = Arc::clone(transport);
    let request = Request {
        method: "GET".into(),
        url: format!("http://{}/", listener.local_addr().unwrap())
            .parse()
            .unwrap(),
        ..Request::default()
    };
    tokio::task::spawn_blocking(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(transport.send(&request, None))
    })
}

#[tokio::test]
async fn h2_stream_survives_the_first_caller() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let transport = transport(true);
    let first = fetch(&transport, &listener);
    tokio::time::timeout(Duration::from_secs(10), async {
        let (stream, _) = listener.accept().await.unwrap();
        let mut connection = h2::server::handshake(stream).await.unwrap();
        let (_, mut a) = connection.accept().await.unwrap().unwrap();
        transport
            .pool
            .test_flow()
            .unwrap()
            .wait_for_multiplexing()
            .await;
        let second = fetch(&transport, &listener);
        let (_, mut b) = connection.accept().await.unwrap().unwrap();
        let driver =
            tokio::spawn(async move { while let Some(Ok(_)) = connection.accept().await {} });
        a.send_response(http::Response::new(()), true).unwrap();
        let first = first.await.unwrap().unwrap();
        assert_eq!(first.status, 200);
        assert!(first.status_message.is_empty());
        // The first runtime is gone. Only now can the second response arrive.
        let _ = b.send_response(http::Response::new(()), true);
        assert_eq!(second.await.unwrap().unwrap().status, 200);
        driver.abort();
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn keep_alive_across_callers() {
    let listener = Arc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
    let accepted = Arc::new(AtomicUsize::new(0));
    let (closed_tx, mut closed_rx) = tokio::sync::mpsc::unbounded_channel();
    let server = {
        let listener = Arc::clone(&listener);
        let count = Arc::clone(&accepted);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                count.fetch_add(1, Ordering::Relaxed);
                let closed = closed_tx.clone();
                tokio::spawn(async move {
                    loop {
                        let mut buf = Vec::new();
                        while !buf.ends_with(b"\r\n\r\n") {
                            if !matches!(stream.read_buf(&mut buf).await, Ok(n) if n > 0) {
                                let _ = closed.send(());
                                return;
                            }
                        }
                        stream
                            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                            .await
                            .unwrap();
                    }
                });
            }
        })
    };
    let transport = transport(false);
    for _ in 0..5 {
        assert_eq!(
            fetch(&transport, &listener).await.unwrap().unwrap().status,
            200
        );
    }
    assert_eq!(accepted.load(Ordering::Relaxed), 1);
    // Releasing the last owner inside an async task shuts down the driver.
    drop(transport);
    tokio::time::timeout(Duration::from_secs(2), closed_rx.recv())
        .await
        .unwrap()
        .unwrap();
    server.abort();
}

#[tokio::test]
async fn credentialless_client_releases_socket_and_table() {
    let peer = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = crate::NetClient::with_config_credentialless(crate::NetClientConfig {
        transport: TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        },
        ..Default::default()
    });
    let req = Request {
        method: "GET".into(),
        url: format!("http://{}/", peer.local_addr().unwrap())
            .parse()
            .unwrap(),
        ..Default::default()
    };
    let server = async {
        let (mut tcp, _) = peer.accept().await.unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(tcp.read_u8().await.unwrap());
        }
        tcp.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
        tcp
    };
    let broker = crate::broker::spawn_network_process(crate::NetClient::default());
    let (owner, root) = broker.create_root();
    let transport = Arc::downgrade(&client.transport);
    let (frame, _held_broker) = root
        .create_frame_network(|| crate::broker::try_spawn_network_process(client))
        .unwrap()
        .unwrap();
    let fetch = tokio::task::spawn_blocking(move || {
        frame.fetch_blocking(req).unwrap();
        frame
    });
    let (result, mut tcp) = tokio::join!(fetch, server);
    let _held_frame = result.unwrap();
    let released = transport.upgrade().unwrap().pool.table_released();
    owner.end();
    tokio::time::timeout(Duration::from_secs(3), async {
        assert_eq!(tcp.read(&mut [0]).await.unwrap(), 0);
        while !released() {
            tokio::task::yield_now().await;
        }
        let other = broker.create_renderer_handle();
        assert!(other.subscribe_fetches(Duration::from_secs(1)).is_ok());
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn h1_status_message() {
    let client = transport(false);
    for (line, expected) in [
        ("200 OK", Some("OK")),
        ("200 Custom", Some("Custom")),
        ("200 A\tB", Some("A\tB")),
        ("200 ", Some("")),
        ("599 Strange", Some("Strange")),
        ("599 ", Some("")),
        ("200 A\0B", None),
    ] {
        let wire = format!("HTTP/1.1 {line}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let (port, _) =
            crate::preflight_integration_tests::spawn_scripted_server(vec![wire.into_bytes()])
                .await;
        let request = Request {
            method: "GET".into(),
            url: format!("http://127.0.0.1:{port}/").parse().unwrap(),
            ..Request::default()
        };
        let response = client.send(&request, None).await;
        if let Some(phrase) = expected {
            assert_eq!(
                response.unwrap().status_message.as_ref(),
                phrase.as_bytes(),
                "{line:?}"
            );
        } else {
            assert!(response.is_err());
        }
    }
}
