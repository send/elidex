//! Observe serialized requests and the broker's actual reply channels.
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};
use url::Url;

use crate::broker::{spawn_network_process, FetchId, NetworkHandle, NetworkToRenderer};
use crate::{NetClient, NetClientConfig, Request, TransportConfig};

const TIMEOUT: Duration = Duration::from_secs(10);

fn scripted_client() -> NetClient {
    NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            max_total_connections: 0,
            ..Default::default()
        },
        ..Default::default()
    })
}

async fn read_head(stream: &mut DuplexStream) -> Vec<String> {
    tokio::time::timeout(TIMEOUT, async {
        let mut stream = BufReader::new(stream);
        let mut head = Vec::new();
        loop {
            let mut line = String::new();
            assert_ne!(stream.read_line(&mut line).await.unwrap(), 0);
            if line == "\r\n" {
                break;
            }
            head.push(line.trim_end().to_owned());
        }
        head
    })
    .await
    .expect("expected an HTTP request")
}

async fn receive(requester: &NetworkHandle, id: FetchId) -> Result<crate::Response, String> {
    let rx = requester.response_rx.clone();
    let reply = tokio::task::spawn_blocking(move || rx.recv_timeout(TIMEOUT))
        .await
        .unwrap()
        .unwrap();
    let mut delivered = Vec::new();
    requester.process_response(reply, &mut |event| delivered.push(event));
    assert_eq!(delivered.len(), 1);
    let NetworkToRenderer::FetchResponse(received, result) = delivered.pop().unwrap() else {
        panic!("expected fetch response");
    };
    assert_eq!(received, id);
    result
}

#[tokio::test]
async fn broker_delivers_the_serialized_request_to_its_origin_and_reply_to_its_client() {
    let client = scripted_client();
    let url = Url::parse("https://first.example.test:8443/item?q=1#fragment").unwrap();
    let mut stream = client.transport.script_http1(&url).await;
    let broker = spawn_network_process(client);
    let requester = broker.create_renderer_handle();
    let other = broker.create_renderer_handle();
    let id = requester.fetch_async(Request {
        method: "GET".into(),
        url,
        ..Default::default()
    });
    let head = read_head(&mut stream).await;
    stream
        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
        .await
        .unwrap();
    assert_eq!(head[0], "GET /item?q=1 HTTP/1.1");
    assert!(head
        .iter()
        .any(|line| line.eq_ignore_ascii_case("host: first.example.test:8443")));
    let response = receive(&requester, id).await.unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.body.as_ref(), b"ok");
    broker.shutdown();
    for handle in [requester, other] {
        assert!(handle.drain_fetch_responses_only().is_empty());
    }
}

#[tokio::test]
async fn redirect_emits_two_requests_and_one_final_reply() {
    let client = scripted_client();
    let first = Url::parse("https://a.example.test/start").unwrap();
    let last = Url::parse("https://b.example.test/end").unwrap();
    let mut a = client.transport.script_http1(&first).await;
    let mut b = client.transport.script_http1(&last).await;
    let broker = spawn_network_process(client);
    let requester = broker.create_renderer_handle();
    let id = requester.fetch_async(Request {
        method: "GET".into(),
        url: first.clone(),
        ..Default::default()
    });
    assert_eq!(read_head(&mut a).await[0], "GET /start HTTP/1.1");
    a.write_all(b"HTTP/1.1 302 Found\r\nLocation: https://b.example.test/end\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
    assert_eq!(read_head(&mut b).await[0], "GET /end HTTP/1.1");
    assert!(requester.response_rx.is_empty());
    b.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndone")
        .await
        .unwrap();
    let response = receive(&requester, id).await.unwrap();
    assert_eq!(response.url_list, [first, last]);
    assert_eq!(response.body.as_ref(), b"done");
    broker.shutdown();
    assert!(requester.drain_fetch_responses_only().is_empty());
}

#[tokio::test]
async fn cancel_after_request_headers_precedes_any_http_response() {
    let client = scripted_client();
    let url = Url::parse("https://first.example.test/pending").unwrap();
    let mut stream = client.transport.script_http1(&url).await;
    let broker = spawn_network_process(client);
    let requester = broker.create_renderer_handle();
    let id = requester.fetch_async(Request {
        method: "GET".into(),
        url,
        ..Default::default()
    });
    assert_eq!(read_head(&mut stream).await[0], "GET /pending HTTP/1.1");
    assert!(requester.cancel_fetch(id));
    assert_eq!(receive(&requester, id).await.unwrap_err(), "aborted");
    broker.shutdown();
    assert!(requester.drain_fetch_responses_only().is_empty());
}
