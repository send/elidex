//! Connection checkout under contention (Fetch §2.6).
use super::*;
use crate::connector::ConnectorConfig;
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
    let request = || async {
        let conn = pool.checkout(&url).await.unwrap();
        let req = http::Request::get(url.as_str())
            .body(Full::new(Bytes::new()))
            .unwrap();
        let response = match conn {
            PooledConnection::H1(mut sender) => {
                assert!(!h2);
                let response = sender.send_request(req).await.unwrap();
                pool.release_h1(&url);
                response
            }
            PooledConnection::H2(mut sender) => {
                assert!(h2);
                sender.send_request(req).await.unwrap()
            }
        };
        assert_eq!(response.status(), 200);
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
