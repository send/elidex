use super::*;
use crate::upload::{Hop, Observer};

fn capture() -> (Observer, tokio::sync::mpsc::UnboundedReceiver<usize>) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    (
        Arc::new(move |left| {
            tx.send(left).unwrap();
            None
        }),
        rx,
    )
}

#[tokio::test]
async fn upload_http1() {
    for length in [0, 8192] {
        let (transport, _peer, mut request) = setup().await;
        let (io, mut peer) = tokio::io::duplex(512);
        transport.pool.seed_http1(&request.url, io).await;
        request.method = "POST".into();
        request.body = Bytes::from(vec![1; length]);
        let (observer, mut rx) = capture();
        let send = transport.send_observed(
            &request,
            None,
            true,
            Hop {
                image: None,
                upload: Some(&observer),
            },
        );
        let server = async {
            head(&mut peer).await;
            if length != 0 {
                let first = rx.recv().await.unwrap();
                assert!(first > 0 && first < length);
                peer.read_exact(&mut vec![0; length]).await.unwrap();
            }
            while rx.recv().await.unwrap() != 0 {}
            peer.write_all(OK).await.unwrap();
        };
        let (response, ()) =
            tokio::time::timeout(Duration::from_secs(3), async { tokio::join!(send, server) })
                .await
                .unwrap();
        response.unwrap();
        assert!(rx.try_recv().is_err());
    }
}

#[tokio::test]
async fn upload_http2() {
    let (mut transport, peer, mut request) = setup().await;
    Arc::get_mut(&mut transport.pool).unwrap().loopback_h2 = true;
    request.method = "POST".into();
    request.body = Bytes::from(vec![1; 65536]);
    let (observer, mut rx) = capture();
    let send = transport.send_observed(
        &request,
        None,
        true,
        Hop {
            image: None,
            upload: Some(&observer),
        },
    );
    let server = async {
        let (mut s, _) = peer.accept().await.unwrap();
        s.read_exact(&mut [0; 24]).await.unwrap();
        s.write_all(&[0, 0, 0, 4, 0, 0, 0, 0, 0]).await.unwrap();
        headers(&mut s, 1).await;
        let mut received = 0;
        while received < 65535 {
            let (kind, _, data) = frame(&mut s).await.unwrap();
            if kind == 0 {
                received += data.len();
            }
        }
        assert_eq!(received, 65535);
        let mut left = rx.recv().await.unwrap();
        while left > 1 {
            left = rx.recv().await.unwrap();
        }
        assert_eq!(left, 1);
        assert!(rx.try_recv().is_err());
        for id in [0, 1] {
            s.write_all(&[0, 0, 4, 8, 0, 0, 0, 0, id, 0, 0, 0, 1])
                .await
                .unwrap();
        }
        assert_eq!(rx.recv().await, Some(0));
        s.write_all(&[0, 0, 1, 1, 5, 0, 0, 0, 1, 0x88])
            .await
            .unwrap();
        s
    };
    let (response, _socket) =
        tokio::time::timeout(Duration::from_secs(4), async { tokio::join!(send, server) })
            .await
            .unwrap();
    response.unwrap();
}

#[test]
fn partial_write_and_late_data_from_a_closed_attempt() {
    use crate::upload::Attempt;
    use bytes::Buf;
    let (observer, mut rx) = capture();
    let first = Attempt::new(&observer);
    let progress = crate::pool::Progress::default();
    progress.begin(5, first.tap());
    progress.written(b"PUT / HTTP/1.1\r\nContent-Length: 5\r\n\r");
    assert!(rx.try_recv().is_err());
    progress.written(b"\nabc");
    assert_eq!(rx.try_recv(), Ok(2));
    drop(first);
    progress.written(b"de");
    assert!(rx.try_recv().is_err());

    let second = Attempt::new(&observer);
    let mut data =
        crate::pool::streams::Upload(Bytes::from_static(b"abcde"), Arc::default(), second.tap());
    data.advance(2);
    assert_eq!(rx.try_recv(), Ok(3));
    drop(second);
    data.advance(3);
    assert!(rx.try_recv().is_err());
}
