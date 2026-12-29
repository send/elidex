use super::*;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use url::Url;

fn set(client: &NetClient, url: &Url, value: &str) {
    client
        .cookie_jar()
        .store_from_response(url, &[("Set-Cookie".into(), value.into())]);
}

async fn run(
    client: NetClient,
    chain: &[Url],
    origin: Option<&str>,
    include: bool,
) -> Vec<Vec<String>> {
    let mut peers = Vec::new();
    for (i, url) in chain.iter().enumerate() {
        let mut peer = crate::sse::test_io::register(url);
        let response = if let Some(next) = chain.get(i + 1) {
            let fields=origin.map(|o| format!("Access-Control-Allow-Origin: {o}\r\nAccess-Control-Allow-Credentials: true\r\n")).unwrap_or_default();
            format!("HTTP/1.1 302 Found\r\nLocation: {next}\r\n{fields}\r\n")
        } else {
            "HTTP/1.1 204 No Content\r\n\r\n".to_owned()
        };
        peer.write_all(response.as_bytes()).await.unwrap();
        peers.push(peer);
    }
    let client = Arc::new(client);
    let mut state = NetworkProcessState::new(1);
    let (renderer, _control) = super::request_tests::registered_renderer(&mut state);
    let cid = renderer.client_id();
    assert!(renderer.send(RendererToNetwork::EventSourceOpen {
        conn_id: 7,
        url: chain[0].clone(),
        last_event_id: Some("42".to_owned()),
        origin: origin.map(str::to_owned),
        with_credentials: include,
    }));
    state.drain_requests(&client);
    let mut results = Vec::new();
    for (peer, url) in peers.into_iter().zip(chain) {
        let mut lines = BufReader::new(peer).lines();
        let mut fields = Vec::new();
        while let Some(line) = tokio::time::timeout(Duration::from_secs(5), lines.next_line())
            .await
            .unwrap()
            .unwrap()
        {
            if line.is_empty() {
                break;
            }
            fields.push(line);
        }
        assert_eq!(fields[0], format!("GET {} HTTP/1.1", url.path()));
        assert!(fields.iter().any(|line| line == "Last-Event-ID: 42"));
        assert_eq!(
            fields
                .iter()
                .filter(|line| *line == "Accept-Encoding: identity")
                .count(),
            1
        );
        results.push(
            fields
                .into_iter()
                .filter_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("cookie")
                        .then(|| value.trim().to_owned())
                })
                .collect(),
        );
    }
    let mut handle = state.sse_handles.remove(&(cid, 7)).unwrap();
    handle.cancel.cancel();
    handle.thread.take().unwrap().join().unwrap();
    results
}

#[tokio::test]
async fn event_stream_selects_current_path_until_origin_changes() {
    let a = Url::parse("https://path.sse-wire.test/a").unwrap();
    let b = a.join("/b").unwrap();
    let other = Url::parse("https://other.sse-wire.test/b").unwrap();
    let client = NetClient::new();
    set(&client, &a, "a=1; Path=/a; Secure; HttpOnly");
    set(&client, &b, "b=2; Path=/b");
    set(&client, &other, "other=3; Path=/");
    let chain = [a.clone(), b, a.join("/empty").unwrap(), other, a];
    let got = run(client, &chain, Some("https://page.example"), true).await;
    assert_eq!(got, [vec!["a=1"], vec!["b=2"], vec![], vec![], vec![]]);
}

#[tokio::test]
async fn event_stream_selects_after_empty_first_path() {
    let a = Url::parse("https://empty.sse-wire.test/a").unwrap();
    let b = a.join("/b").unwrap();
    let client = NetClient::new();
    set(&client, &b, "b=2; Path=/b");
    let got = run(client, &[a, b], None, false).await;
    assert_eq!(got, [vec![], vec!["b=2"]]);
}

#[tokio::test]
async fn event_stream_respects_broker_cookie_policy() {
    let url = Url::parse("https://policy.sse-wire.test/events").unwrap();
    for (client, include) in [
        (NetClient::new(), false),
        (NetClient::new_credentialless(), true),
    ] {
        set(&client, &url, "a=1; Path=/");
        let got = run(
            client,
            std::slice::from_ref(&url),
            Some("https://page.example"),
            include,
        )
        .await;
        assert_eq!(got, [Vec::<String>::new()]);
    }
}

#[tokio::test]
async fn retry_get_waits_for_the_renderer_and_preserves_the_last_id() {
    use crate::broker::RetryTask;
    use NetworkToRenderer::{EventSourceEvent, EventSourceRetry};
    for stop in ["close", "retire", "resume"] {
        let url = Url::parse(&format!("https://retry-{stop}.sse-wire.test/events")).unwrap();
        let mut first = crate::sse::test_io::register(&url);
        let mut next = crate::sse::test_io::register(&url);
        first.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\nretry: 1\nid: 41\ndata: ok\n\nid: 42\n\nid: 43\n").await.unwrap();
        first.shutdown().await.unwrap();
        next.write_all(b"HTTP/1.1 204 No Content\r\n\r\n")
            .await
            .unwrap();
        let mut state = NetworkProcessState::new(1);
        let (renderer, _control) = request_tests::registered_renderer(&mut state);
        assert!(renderer.send(RendererToNetwork::EventSourceOpen {
            conn_id: 1,
            url: url.clone(),
            last_event_id: None,
            origin: None,
            with_credentials: false
        }));
        state.drain_requests(&Arc::new(NetClient::default()));
        let key = (renderer.client_id(), 1);
        let mut worker = state.sse_handles.remove(&key).unwrap();
        let ready = worker.event_rx.clone();
        let receive = || {
            ready.recv_timeout(Duration::from_secs(4)).unwrap();
            state.clients[&key.0]
                .response_tx
                .advance(Operation::EventSource(1), false);
            renderer.drain_events().pop().unwrap()
        };
        assert!(matches!(
            receive(),
            EventSourceEvent(1, SseEvent::Connected { .. })
        ));
        assert!(matches!(
            receive(),
            EventSourceEvent(1, SseEvent::Event { last_event_id, .. }) if last_event_id == "41"
        ));
        let EventSourceRetry(1, RetryTask::Error, error) = receive() else {
            panic!("expected error")
        };
        let mut request = Vec::new();
        tokio::time::timeout(Duration::from_secs(2), first.read_to_end(&mut request))
            .await
            .unwrap()
            .unwrap();
        assert!(request.starts_with(b"GET /events "));
        tokio::time::sleep(Duration::from_millis(5)).await;
        assert!(ready.is_empty());
        error.send(()).unwrap();
        let EventSourceRetry(1, RetryTask::Resume, resume) = receive() else {
            panic!("expected resume")
        };
        match stop {
            "close" => assert!(renderer.send(RendererToNetwork::EventSourceClose(1))),
            "retire" => renderer.scope.end(),
            _ => {
                resume.send(()).unwrap();
                assert!(matches!(
                    receive(),
                    EventSourceEvent(1, SseEvent::FatalError(_))
                ));
            }
        }
        let thread = worker.thread.take().unwrap();
        let deadline = Instant::now() + Duration::from_secs(4);
        while !thread.is_finished() {
            assert!(Instant::now() < deadline, "retry did not stop");
            std::thread::yield_now();
        }
        thread.join().unwrap();
        if stop == "resume" {
            let mut lines = BufReader::new(next).lines();
            assert_eq!(
                lines.next_line().await.unwrap().unwrap(),
                "GET /events HTTP/1.1"
            );
            let mut identities = 0;
            let mut found = false;
            while let Some(line) = lines.next_line().await.unwrap() {
                if line.is_empty() {
                    break;
                }
                identities += usize::from(line == "Accept-Encoding: identity");
                found |= line == "Last-Event-ID: 42";
            }
            assert!(found);
            assert_eq!(identities, 1);
        } else {
            assert!(crate::sse::test_io::remove(&url).is_some());
        }
    }
}

#[tokio::test]
async fn encoded_event_stream_fails_before_open_or_redirect() {
    for (i, field) in [
        "unknown",
        "identity, gzip",
        "identity\r\nContent-Encoding: gzip",
        "gzip",
    ]
    .iter()
    .enumerate()
    {
        let url = Url::parse(&format!("https://coding-{i}.sse-wire.test/events")).unwrap();
        let next = url.join("/next").unwrap();
        let mut first = crate::sse::test_io::register(&url);
        let _target = crate::sse::test_io::register(&next);
        let _retry = crate::sse::test_io::register(&url);
        let status = if i == 3 { "302 Found" } else { "200 OK" };
        let response = format!("HTTP/1.1 {status}\r\nLocation: {next}\r\nContent-Type: text/event-stream\r\nAccess-Control-Allow-Origin: *\r\nContent-Encoding: {field}\r\n\r\n");
        first.write_all(response.as_bytes()).await.unwrap();
        let mut state = NetworkProcessState::new(1);
        let (renderer, _control) = request_tests::registered_renderer(&mut state);
        assert!(renderer.send(RendererToNetwork::EventSourceOpen {
            conn_id: 1,
            url: url.clone(),
            last_event_id: None,
            origin: Some("https://page.example".into()),
            with_credentials: false
        }));
        state.drain_requests(&Arc::new(NetClient::default()));
        let cid = renderer.client_id();
        let mut worker = state.sse_handles.remove(&(cid, 1)).unwrap();
        worker
            .event_rx
            .recv_timeout(Duration::from_secs(4))
            .unwrap();
        state.clients[&cid]
            .response_tx
            .advance(Operation::EventSource(1), false);
        assert!(matches!(renderer.drain_events().as_slice(),
            [NetworkToRenderer::EventSourceEvent(1, SseEvent::FatalError(reason))] if reason.contains("content encoding")));
        worker.thread.take().unwrap().join().unwrap();
        assert!(crate::sse::test_io::remove(&next).is_some());
        assert!(crate::sse::test_io::remove(&url).is_some());
    }
}
