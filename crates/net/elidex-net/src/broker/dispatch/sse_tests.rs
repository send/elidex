use super::*;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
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
    let (tx, _rx) = crossbeam_channel::unbounded();
    state.clients.insert(
        1,
        Client {
            started: 0,
            family: FamilyId(1),
            ended: Arc::default(),
            response_tx: tx.into(),
        },
    );
    state.handle_request(
        1,
        BrokerRequest::Message(RendererToNetwork::EventSourceOpen {
            conn_id: 7,
            url: chain[0].clone(),
            last_event_id: Some("42".to_owned()),
            origin: origin.map(str::to_owned),
            with_credentials: include,
        }),
        &client,
    );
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
    let mut handle = state.sse_handles.remove(&(1, 7)).unwrap();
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
