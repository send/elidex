//! Observe serialized requests and the broker's actual reply channels.
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};
use url::Url;

use crate::broker::{spawn_network_process, NetworkToRenderer};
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

async fn exchange(stream: DuplexStream, response: &[u8]) -> Vec<String> {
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
        stream.write_all(response).await.unwrap();
        head
    })
    .await
    .expect("expected an HTTP request")
}

#[tokio::test]
async fn broker_delivers_the_serialized_request_to_its_origin_and_reply_to_its_client() {
    let client = scripted_client();
    let url = Url::parse("https://first.example.test:8443/item?q=1#fragment").unwrap();
    let stream = client.transport.script_http1(&url).await;
    let broker = spawn_network_process(client);
    let requester = broker.create_renderer_handle();
    let other = broker.create_renderer_handle();
    let id = requester.fetch_async(Request {
        method: "GET".into(),
        url,
        ..Default::default()
    });
    let head = exchange(
        stream,
        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
    )
    .await;
    assert_eq!(head[0], "GET /item?q=1 HTTP/1.1");
    assert!(head
        .iter()
        .any(|line| line.eq_ignore_ascii_case("host: first.example.test:8443")));
    let rx = requester.response_rx.clone();
    let reply = tokio::task::spawn_blocking(move || rx.recv_timeout(TIMEOUT))
        .await
        .unwrap()
        .unwrap();
    let mut delivered = Vec::new();
    requester.process_response(reply, &mut |event| delivered.push(event));
    let [NetworkToRenderer::FetchResponse(received, Ok(response))] = delivered.as_slice() else {
        panic!("expected successful fetch");
    };
    assert_eq!(*received, id);
    assert_eq!(response.status, 200);
    assert_eq!(response.body.as_ref(), b"ok");
    broker.shutdown();
    for handle in [requester, other] {
        assert!(handle.drain_fetch_responses_only().is_empty());
    }
}
