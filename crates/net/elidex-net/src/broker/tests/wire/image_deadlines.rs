use super::{read_head, scripted_client, DuplexStream, Duration, NetClient, Request, Url};
use crate::{NetError, NetErrorKind, Response};
use futures_util::FutureExt;
use tokio::io::AsyncWriteExt;
use tokio::time::{advance, Instant};

fn occupied() -> NetClient {
    let client = NetClient::with_config(crate::NetClientConfig {
        transport: crate::TransportConfig {
            max_total_connections: 1,
            ..Default::default()
        },
        ..Default::default()
    });
    client.transport.occupy_dial_slot();
    client
}

fn get() -> Request {
    Request {
        url: Url::parse("https://images.example.test/one").unwrap(),
        method: "GET".into(),
        credentials: crate::CredentialsMode::Include,
        ..Default::default()
    }
}

async fn image(client: &NetClient, request: Request, at: Instant) -> Result<Response, NetError> {
    client
        .send_assigned(request, None, Some(at.into_std()), None)
        .await
}

async fn sent<F: std::future::Future<Output = Result<Response, NetError>>>(
    pending: &mut std::pin::Pin<Box<F>>,
    stream: &mut DuplexStream,
    method: &str,
) {
    tokio::select! {
        result = pending => panic!("unexpected completion {result:?}"),
        head = read_head(stream) => assert!(head[0].starts_with(method), "{head:?}"),
    }
}

fn expired(result: Option<Result<Response, NetError>>) {
    assert!(matches!(result, Some(Err(e)) if e.kind == NetErrorKind::Timeout));
}

#[tokio::test(start_paused = true)]
async fn assignment_includes_time_before_the_first_poll() {
    let client = scripted_client();
    let mut stream = client.transport.script_http1(&get().url, true).await;
    let at = Instant::now();
    advance(Duration::from_secs(12)).await;
    let mut pending = Box::pin(image(&client, get(), at));
    sent(&mut pending, &mut stream, "GET ").await;
    advance(Duration::from_secs(18)).await;
    expired(pending.now_or_never());
    expired(image(&client, get(), at).now_or_never());
    assert_eq!(client.transport.waiting(), 0);
}

#[tokio::test(start_paused = true)]
async fn waiting_for_a_connection_preserves_transfer_time() {
    for respond in [true, false] {
        let client = occupied();
        let mut pending = Box::pin(image(&client, get(), Instant::now()));
        assert!(pending.as_mut().now_or_never().is_none());
        assert_eq!(client.transport.waiting(), 1);
        advance(Duration::from_secs(16)).await;
        let mut stream = client.transport.return_idle_sender(&get().url).await;
        sent(&mut pending, &mut stream, "GET ").await;
        advance(Duration::from_secs(15)).await;
        assert!(pending.as_mut().now_or_never().is_none());
        if respond {
            advance(Duration::from_secs(1)).await;
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .await
                .unwrap();
            assert_eq!(pending.await.unwrap().body, "ok");
        } else {
            advance(Duration::from_secs(15)).await;
            expired(pending.now_or_never());
        }
    }
}

#[tokio::test(start_paused = true)]
async fn redirects_share_transfer_time() {
    let client = scripted_client();
    let mut first = client.transport.script_http1(&get().url, true).await;
    let last = Url::parse("https://last.example.test/").unwrap();
    let mut second = client.transport.script_http1(&last, true).await;
    let mut pending = Box::pin(image(&client, get(), Instant::now()));
    sent(&mut pending, &mut first, "GET ").await;
    advance(Duration::from_secs(20)).await;
    first.write_all(format!("HTTP/1.1 302 Found\r\nLocation: {last}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
    sent(&mut pending, &mut second, "GET ").await;
    advance(Duration::from_secs(11)).await;
    expired(pending.now_or_never());
}

#[tokio::test(start_paused = true)]
async fn redirect_waits_share_one_allowance() {
    let client = occupied();
    let mut pending = Box::pin(image(&client, get(), Instant::now()));
    assert!(pending.as_mut().now_or_never().is_none());
    advance(Duration::from_secs(20)).await;
    let mut first = client.transport.return_idle_sender(&get().url).await;
    sent(&mut pending, &mut first, "GET ").await;
    advance(Duration::from_secs(4)).await;
    first.write_all(b"HTTP/1.1 302 Found\r\nLocation: https://other.test/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
    for _ in 0..20 {
        assert!(pending.as_mut().now_or_never().is_none());
        if client.transport.waiting() == 1 {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert_eq!(client.transport.waiting(), 1);
    advance(Duration::from_secs(10)).await;
    expired(pending.now_or_never());
    assert_eq!(client.transport.waiting(), 0);
}

#[tokio::test(start_paused = true)]
async fn options_and_redirects_share_transfer_time() {
    let client = scripted_client();
    let mut request = get();
    request.mode = crate::RequestMode::Cors;
    request.method = "PUT".into();
    request.credentials = crate::CredentialsMode::Omit;
    let origin = Url::parse("https://source.test/").unwrap();
    request.origin = Some(elidex_plugin::SecurityOrigin::from_url(&origin));
    for redirected in [false, true] {
        let mut actual = client.transport.script_http1(&request.url, false).await;
        let mut options = client.transport.script_http1(&request.url, false).await;
        let mut probe = request.clone();
        let mut start = if redirected {
            probe.url = origin.clone();
            Some(client.transport.script_http1(&origin, false).await)
        } else {
            None
        };
        let mut pending = Box::pin(image(&client, probe, Instant::now()));
        if let Some(start) = &mut start {
            sent(&mut pending, start, "PUT ").await;
        } else {
            sent(&mut pending, &mut options, "OPTIONS ").await;
        }
        advance(Duration::from_secs(20)).await;
        if let Some(mut start) = start {
            start.write_all(format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", request.url).as_bytes()).await.unwrap();
            sent(&mut pending, &mut options, "OPTIONS ").await;
        }
        options.write_all(b"HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: PUT\r\nAccess-Control-Max-Age: 600\r\nConnection: close\r\n\r\n").await.unwrap();
        sent(&mut pending, &mut actual, "PUT ").await;
        advance(Duration::from_secs(11)).await;
        expired(pending.now_or_never());
    }
}

#[tokio::test(start_paused = true)]
async fn fragments_do_not_restart_transfer_and_cancellation_wins_a_tie() {
    for cancel in [true, false] {
        let client = scripted_client();
        let token = crate::CancelHandle::new();
        let mut stream = client.transport.script_http1(&get().url, true).await;
        let mut pending = Box::pin(client.send_assigned(
            get(),
            Some(&token),
            Some(Instant::now().into_std()),
            None,
        ));
        sent(&mut pending, &mut stream, "GET ").await;
        advance(Duration::from_secs(20)).await;
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\na")
            .await
            .unwrap();
        tokio::task::yield_now().await;
        assert!(pending.as_mut().now_or_never().is_none());
        advance(Duration::from_secs(10)).await;
        if cancel {
            token.cancel();
        }
        assert_eq!(
            pending.now_or_never().unwrap().unwrap_err().kind,
            if cancel {
                NetErrorKind::Cancelled
            } else {
                NetErrorKind::Timeout
            }
        );
    }
}
