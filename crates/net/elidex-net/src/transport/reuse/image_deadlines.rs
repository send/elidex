//! Image transfer deadlines across connection waits and retries.
use super::*;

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
                    .send_observed(
                        &request,
                        None,
                        true,
                        crate::upload::Hop {
                            image: Some(&mut budget),
                            upload: None,
                        },
                    )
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
    let mut pending = Box::pin(transport.send_observed(
        &request,
        None,
        true,
        crate::upload::Hop {
            image: Some(&mut budget),
            upload: None,
        },
    ));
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
    let mut pending = Box::pin(transport.send_observed(
        &request,
        None,
        true,
        crate::upload::Hop {
            image: Some(&mut budget),
            upload: None,
        },
    ));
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
