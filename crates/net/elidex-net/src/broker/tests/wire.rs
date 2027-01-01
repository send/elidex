//! Observe serialized requests and the broker's actual reply channels.
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, DuplexStream};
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
    read_request(stream).await.0
}

async fn read_request(stream: &mut DuplexStream) -> (Vec<String>, Vec<u8>) {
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
        let len = head
            .iter()
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            .map_or(0, |(_, value)| value.trim().parse().unwrap());
        let mut body = vec![0; len];
        stream.read_exact(&mut body).await.unwrap();
        (head, body)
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
    requester.process_response(reply);
    let mut delivered = requester.drain_events();
    assert_eq!(delivered.len(), 1);
    let NetworkToRenderer::FetchResponse(received, result) = delivered.pop().unwrap() else {
        panic!("expected fetch response");
    };
    assert_eq!(received, id);
    result.map_err(|failure| failure.to_string())
}

#[tokio::test]
async fn broker_delivers_the_serialized_request_to_its_origin_and_reply_to_its_client() {
    let client = scripted_client();
    let url = Url::parse("https://first.example.test:8443/item?q=1#fragment").unwrap();
    let mut stream = client.transport.script_http1(&url, true).await;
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
        .write_all(b"HTTP/1.1 200 Via broker\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
        .await
        .unwrap();
    assert_eq!(head[0], "GET /item?q=1 HTTP/1.1");
    assert!(head
        .iter()
        .any(|line| line.eq_ignore_ascii_case("host: first.example.test:8443")));
    let response = receive(&requester, id).await.unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.status_message.as_ref(), b"Via broker");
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
    let mut a = client.transport.script_http1(&first, true).await;
    let mut b = client.transport.script_http1(&last, true).await;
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
    let mut stream = client.transport.script_http1(&url, true).await;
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

async fn serve_once(mut peer: DuplexStream, response: String) -> Option<String> {
    let mut first = String::new();
    let mut lines = BufReader::new(&mut peer);
    if lines.read_line(&mut first).await.unwrap() == 0 {
        return None;
    }
    loop {
        let mut line = String::new();
        assert_ne!(lines.read_line(&mut line).await.unwrap(), 0);
        if line == "\r\n" {
            break;
        }
    }
    peer.write_all(response.as_bytes()).await.unwrap();
    Some(first)
}

async fn redirect_case(
    mode: crate::RequestMode,
    redirect: crate::RedirectMode,
    hosts: &[&str],
    allowed: bool,
) {
    redirect_chain(mode, redirect, hosts, allowed, false).await;
}

async fn redirect_chain(
    mode: crate::RequestMode,
    redirect: crate::RedirectMode,
    hosts: &[&str],
    allowed: bool,
    allow_last_redirect: bool,
) {
    let client = scripted_client();
    let urls: Vec<_> = hosts
        .iter()
        .enumerate()
        .map(|(i, host)| Url::parse(&format!("https://{host}.example.test/{i}")).unwrap())
        .collect();
    let mut peers = Vec::new();
    // The HTTP/1 pool takes the last idle connection for each host first.
    for (i, url) in urls.iter().enumerate().rev() {
        let response = if let Some(next) = urls.get(i + 1) {
            let fields = if allow_last_redirect || i + 2 < urls.len() {
                "Access-Control-Allow-Origin: *\r\n"
            } else {
                ""
            };
            format!("HTTP/1.1 302 Found\r\nLocation: {next}\r\n{fields}")
        } else {
            "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\n".to_owned()
        };
        peers.push(tokio::spawn(serve_once(
            client
                .transport
                .script_http1(
                    url,
                    urls[..=i].iter().all(|hop| {
                        hop.origin() == Url::parse("https://a.example.test/").unwrap().origin()
                    }),
                )
                .await,
            format!("{response}Content-Length: 0\r\nConnection: close\r\n\r\n"),
        )));
    }
    let broker = spawn_network_process(client);
    let requester = broker.create_renderer_handle();
    let id = requester.fetch_async(Request {
        url: urls[0].clone(),
        method: "GET".into(),
        mode,
        redirect,
        origin: Some(elidex_plugin::SecurityOrigin::from_url(
            &Url::parse("https://a.example.test/").unwrap(),
        )),
        ..Default::default()
    });
    let result = receive(&requester, id).await;
    broker.shutdown();
    assert_eq!(result.is_ok(), allowed, "{hosts:?}");
    if let Ok(response) = result {
        let sanitized: Vec<_> = urls.iter().map(crate::display_url).collect();
        assert_eq!(response.url_list, sanitized);
        assert_eq!(response.url, *sanitized.last().unwrap());
    }
    for (i, peer) in peers.into_iter().rev().enumerate() {
        let received = tokio::time::timeout(TIMEOUT, peer).await.unwrap().unwrap();
        assert_eq!(
            received.is_some(),
            allowed || i + 1 < hosts.len(),
            "{hosts:?} hop {i}"
        );
    }
}

#[tokio::test]
async fn fetch_redirect_response_tainting() {
    use crate::RedirectMode::Follow;
    use crate::RequestMode::{Cors, NoCors};
    redirect_case(Cors, Follow, &["a", "c"], true).await;
    redirect_chain(Cors, Follow, &["a", "b", "a"], true, true).await;
    redirect_case(NoCors, Follow, &["b", "c"], true).await;
    redirect_case(Cors, Follow, &["b", "c"], false).await;
    redirect_case(Cors, Follow, &["b", "a", "c"], false).await;
}

#[tokio::test]
async fn fetch_redirect_step_9() {
    use crate::RedirectMode::Follow;
    use crate::RequestMode::{Cors, NoCors};
    redirect_chain(Cors, Follow, &["a", "user:secret@a"], true, true).await;
    redirect_chain(NoCors, Follow, &["a", "user@b"], true, true).await;
    redirect_chain(Cors, Follow, &["a", "user@b"], false, true).await;
}

#[tokio::test]
async fn fetch_redirect_step_10() {
    use crate::RedirectMode::Follow;
    use crate::RequestMode::Cors;
    redirect_chain(Cors, Follow, &["b", ":p@a"], false, true).await;
    redirect_chain(Cors, Follow, &["b", "a", "user@a"], false, true).await;
}

#[tokio::test]
async fn fetch_redirect_script_modes() {
    use crate::RequestMode::SameOrigin;
    redirect_case(SameOrigin, crate::RedirectMode::Error, &["a", "a"], false).await;
    redirect_case(SameOrigin, crate::RedirectMode::Follow, &["a", "a"], true).await;
    redirect_case(SameOrigin, crate::RedirectMode::Error, &["a", "b"], false).await;
    redirect_case(SameOrigin, crate::RedirectMode::Follow, &["a", "b"], false).await;
}

#[tokio::test]
async fn fetch_redirect_preflight_entry() {
    let client = scripted_client();
    let first = Url::parse("https://a.example.test/").unwrap();
    let last = Url::parse("https://b.example.test/").unwrap();
    let request = Request {
        url: first.clone(),
        method: "PUT".into(),
        mode: crate::RequestMode::Cors,
        credentials: crate::CredentialsMode::Include,
        origin: Some(elidex_plugin::SecurityOrigin::from_url(&first)),
        ..Default::default()
    };
    let redirect = format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {last}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let options = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\n\
                   Access-Control-Allow-Methods: PUT\r\nConnection: close\r\n\r\n";
    let a = tokio::spawn(serve_once(
        client.transport.script_http1(&first, true).await,
        redirect,
    ));
    let actual = tokio::spawn(serve_once(
        client.transport.script_http1(&last, true).await,
        "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
    ));
    let b = tokio::spawn(serve_once(
        client.transport.script_http1(&last, false).await,
        options.into(),
    ));
    let broker = spawn_network_process(client);
    let requester = broker.create_renderer_handle();
    let id = requester.fetch_async(request);
    let result = receive(&requester, id).await;
    broker.shutdown();
    assert!(a.await.unwrap().unwrap().starts_with("PUT "));
    let second = tokio::time::timeout(TIMEOUT, b).await.unwrap().unwrap();
    assert_eq!(second.as_deref(), Some("OPTIONS / HTTP/1.1\r\n"));
    assert!(tokio::time::timeout(TIMEOUT, actual)
        .await
        .unwrap()
        .unwrap()
        .is_none());
    let error = result.unwrap_err();
    assert!(error.contains("Access-Control-Allow-Origin"), "{error}");
}

#[tokio::test]
async fn fetch_redirect_preflight_lists() {
    let client = scripted_client();
    let first = Url::parse("https://a.example.test/").unwrap();
    let last = Url::parse("https://b.example.test/").unwrap();
    let request = Request {
        url: first.clone(),
        method: "PUT".into(),
        mode: crate::RequestMode::Cors,
        credentials: crate::CredentialsMode::Include,
        origin: Some(elidex_plugin::SecurityOrigin::from_url(&first)),
        ..Default::default()
    };
    let next = Request {
        url: last.clone(),
        credentials: crate::CredentialsMode::Omit,
        ..request.clone()
    };
    let redirect = format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {last}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let fields = "Access-Control-Allow-Origin: https://a.example.test\r\n\
                  Access-Control-Allow-Credentials: true\r\nConnection: close\r\n";
    let options = format!(
        "HTTP/1.1 204 No Content\r\n{fields}Access-Control-Allow-Methods: PUT\r\n\
                           Access-Control-Allow-Headers: *\r\nAccess-Control-Max-Age: 600\r\n\r\n"
    );
    let ok = format!("HTTP/1.1 200 OK\r\n{fields}Content-Length: 0\r\n\r\n");
    for _ in 0..2 {
        let start = tokio::spawn(serve_once(
            client.transport.script_http1(&first, true).await,
            redirect.clone(),
        ));
        let actual = tokio::spawn(serve_once(
            client.transport.script_http1(&last, true).await,
            ok.clone(),
        ));
        let probe = tokio::spawn(serve_once(
            client.transport.script_http1(&last, false).await,
            options.clone(),
        ));
        assert_eq!(
            tokio::time::timeout(TIMEOUT, client.send(request.clone()))
                .await
                .unwrap()
                .unwrap()
                .status,
            200
        );
        assert!(start.await.unwrap().unwrap().starts_with("PUT "));
        assert!(probe.await.unwrap().unwrap().starts_with("OPTIONS "));
        assert!(actual.await.unwrap().unwrap().starts_with("PUT "));
    }
    tokio::time::timeout(TIMEOUT, async {
        let actual = tokio::spawn(serve_once(
            client.transport.script_http1(&last, false).await,
            ok,
        ));
        let probe = tokio::spawn(serve_once(
            client.transport.script_http1(&last, false).await,
            options,
        ));
        assert_eq!(client.send(next).await.unwrap().status, 200);
        assert!(probe.await.unwrap().unwrap().starts_with("OPTIONS "));
        assert!(actual.await.unwrap().unwrap().starts_with("PUT "));
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn fetch_redirect_steps_terminal_response() {
    for allowed in [true, false] {
        let client = scripted_client();
        let first = Url::parse("https://a.example.test/start").unwrap();
        let last = Url::parse("https://b.example.test/end").unwrap();
        let start = tokio::spawn(serve_once(client.transport.script_http1(&first, true).await,
            format!("HTTP/1.1 302 Found\r\nLocation: {last}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")));
        let fields = if allowed {
            "Access-Control-Allow-Origin: *\r\n"
        } else {
            ""
        };
        let end = tokio::spawn(serve_once(
            client.transport.script_http1(&last, false).await,
            format!(
                "HTTP/1.1 302 Found\r\n{fields}Content-Length: 2\r\nConnection: close\r\n\r\nok"
            ),
        ));
        let broker = spawn_network_process(client);
        let requester = broker.create_renderer_handle();
        let id = requester.fetch_async(Request {
            url: first.clone(),
            method: "GET".into(),
            mode: crate::RequestMode::Cors,
            origin: Some(elidex_plugin::SecurityOrigin::from_url(&first)),
            ..Default::default()
        });
        let reply = receive(&requester, id).await;
        broker.shutdown();
        assert!(start.await.unwrap().is_some());
        assert!(end.await.unwrap().is_some());
        if allowed {
            let response = reply.unwrap();
            assert_eq!(response.url_list, [first, last]);
            assert!(response.is_redirect_tainted);
            assert_eq!(response.status, 302);
            assert_eq!(response.body.as_ref(), b"ok");
        } else {
            assert!(reply.is_err());
        }
    }
}

#[tokio::test]
async fn fetch_redirect_steps_method_and_fields() {
    for (status, method, expected) in [
        (303, "GET", "GET"),
        (303, "HEAD", "HEAD"),
        (301, "POST", "GET"),
        (302, "POST", "GET"),
        (303, "POST", "GET"),
        (307, "POST", "POST"),
        (308, "POST", "POST"),
    ] {
        let client = scripted_client();
        let first = Url::parse("https://a.example.test/start").unwrap();
        let last = Url::parse("https://b.example.test/end").unwrap();
        let peer = client.transport.script_http1(&first, true).await;
        let redirect =
            format!("HTTP/1.1 {status} Redirect\r\nLocation: {last}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let start = tokio::spawn(serve_once(peer, redirect));
        let mut end = client.transport.script_http1(&last, false).await;
        let broker = spawn_network_process(client);
        let requester = broker.create_renderer_handle();
        let changed = method != expected;
        let fields = &[
            ("Content-Encoding", "identity"),
            ("content-Type", "text/plain"),
            ("Content-Language", "en"),
            ("Content-Location", "/payload"),
        ];
        // On 303 POST only Content-Location would trigger a preflight.
        let fields = if status == 303 && changed {
            &fields[2..]
        } else {
            &fields[..]
        };
        let id = requester.fetch_async(Request {
            method: method.into(),
            url: first.clone(),
            body: if method == "POST" {
                bytes::Bytes::from_static(b"sample")
            } else {
                bytes::Bytes::new()
            },
            headers: fields
                .iter()
                .map(|&(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
            origin: Some(elidex_plugin::SecurityOrigin::from_url(&first)),
            mode: if changed {
                crate::RequestMode::Cors
            } else {
                crate::RequestMode::NoCors
            },
            ..Default::default()
        });
        let (head, body) = read_request(&mut end).await;
        assert_eq!(
            body,
            if expected == "POST" {
                b"sample".as_slice()
            } else {
                b""
            }
        );
        end.write_all(b"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
        let result = receive(&requester, id).await;
        broker.shutdown();
        assert!(start.await.unwrap().is_some());
        assert_eq!(
            head[0],
            format!("{expected} /end HTTP/1.1"),
            "{status} {method}"
        );
        for (k, v) in fields {
            assert_eq!(
                head.iter()
                    .any(|line| line.eq_ignore_ascii_case(&format!("{k}: {v}"))),
                !changed,
                "{status} {method} {k}"
            );
        }
        assert_eq!(
            head.iter()
                .any(|line| line.eq_ignore_ascii_case("Content-Length: 6")),
            expected == "POST"
        );
        assert_eq!(result.unwrap().status, 200);
    }
}

#[tokio::test]
async fn storage_load_uses_the_client_cookie_policy() {
    for omit in [true, false] {
        let client = if omit {
            NetClient::with_config_credentialless(NetClientConfig {
                transport: TransportConfig {
                    max_total_connections: 0,
                    ..Default::default()
                },
                ..Default::default()
            })
        } else {
            scripted_client()
        };
        let url = Url::parse("https://www.example.com/").unwrap();
        client
            .cookie_jar()
            .store_from_response(&url, &[("Set-Cookie".into(), "old=v".into())]);
        let mut yes = client.transport.script_http1(&url, true).await;
        let mut no = client.transport.script_http1(&url, false).await;
        let server = async {
            let (head, stream, credentials) = tokio::select! {
                h = read_head(&mut yes) => (h, &mut yes, true),
                h = read_head(&mut no) => (h, &mut no, false),
            };
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nSet-Cookie: new=v\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
            (
                head.iter().any(|h| h.eq_ignore_ascii_case("cookie: old=v")),
                credentials,
            )
        };
        let (response, (attached, credentials)) = tokio::join!(client.load(&url), server);
        assert_eq!(response.unwrap().status, 200);
        let saved = client
            .cookie_jar()
            .cookies_for_url(&url)
            .iter()
            .any(|(k, _)| k == "new");
        assert_eq!((attached, saved, credentials), (!omit, !omit, !omit));
    }
}

#[tokio::test]
async fn cors_redirect_uses_original_include_for_connection_selection() {
    let client = scripted_client();
    let first = Url::parse("https://a.example.test/start").unwrap();
    let last = Url::parse("https://b.example.test/end").unwrap();
    let a = client.transport.script_http1(&first, true).await;
    let mut include = client.transport.script_http1(&last, true).await;
    // Make the uncredentialed connection the most recent idle entry.
    let mut omit = client.transport.script_http1(&last, false).await;
    let request = Request {
        method: "GET".into(),
        origin: Some(elidex_plugin::SecurityOrigin::from_url(&first)),
        url: first,
        mode: crate::RequestMode::Cors,
        credentials: crate::CredentialsMode::Include,
        ..Default::default()
    };
    let server = async {
        serve_once(a,format!("HTTP/1.1 302 Found\r\nLocation: {last}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")).await.unwrap();
        let (stream, selected) = tokio::select! {
            _ = read_head(&mut include) => (&mut include, true),
            _ = read_head(&mut omit) => (&mut omit, false),
        };
        stream.write_all(b"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: https://a.example.test\r\nAccess-Control-Allow-Credentials: true\r\nContent-Length: 0\r\n\r\n").await.unwrap();
        selected
    };
    let (result, selected) = tokio::join!(client.send(request), server);
    assert_eq!(result.unwrap().status, 200);
    assert!(selected);
}

mod image_deadlines;

#[tokio::test]
async fn request_preflight_delivery() {
    use crate::preflight_integration_tests::{cors_reply, spawn_scripted_server, test_client};
    let options = cors_reply("204 No Content", "");
    let success = cors_reply("200 OK", "");
    let (port, recorded) =
        spawn_scripted_server(vec![options.clone(), success.clone(), options, success]).await;
    let broker = spawn_network_process(test_client());
    let requester = broker.create_renderer_handle();
    for _ in 0..2 {
        let id = requester.fetch_async(Request {
            url: Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap(),
            method: "POST".into(),
            body: bytes::Bytes::from_static(b"data"),
            mode: crate::RequestMode::Cors,
            origin: Some(elidex_plugin::SecurityOrigin::from_url(
                &Url::parse("https://example.com/").unwrap(),
            )),
            use_cors_preflight: true,
            ..Default::default()
        });
        assert_eq!(receive(&requester, id).await.unwrap().status, 200);
    }
    broker.shutdown();
    let wire = recorded.lock().unwrap();
    assert_eq!(wire.len(), 4);
    for pair in wire.as_chunks::<2>().0 {
        assert!(pair[0].starts_with("OPTIONS "));
        assert!(pair[1].starts_with("POST "));
        assert!(pair[1].ends_with("\r\n\r\ndata"));
    }
}

#[tokio::test]
async fn observed_body_finishes_once_before_the_redirect_reply() {
    use crate::broker::FetchUpdate;
    for status in [303, 307, 308] {
        let client = scripted_client();
        let first = Url::parse("https://a.example.test/start").unwrap();
        let last = Url::parse("https://b.example.test/end").unwrap();
        let mut a = client.transport.return_idle_sender(&first).await;
        let mut b = client.transport.return_idle_sender(&last).await;
        let broker = spawn_network_process(client);
        let h = broker.create_renderer_handle();
        let id = h.fetch_async_with_upload(Request {
            method: "POST".into(),
            url: first,
            body: if status == 303 {
                bytes::Bytes::from(vec![1; 65536])
            } else {
                bytes::Bytes::from_static(b"hello")
            },
            ..Default::default()
        });
        if status != 303 {
            assert_eq!(read_request(&mut a).await.1, b"hello");
        }
        // For 303 leave the 4 KiB pipe full so only a prefix can be consumed.
        let mut sent = 0;
        tokio::time::timeout(TIMEOUT, async {
            while sent == 0 || (status != 303 && sent < 5) {
                h.visit_fetch_updates(|key, update| {
                    assert_eq!(id, key);
                    let FetchUpdate::Upload(p) = update else {
                        panic!()
                    };
                    assert!(p.sent > sent);
                    sent = p.sent;
                    assert_eq!(p.complete, status != 303 && sent == 5);
                    true
                });
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        a.write_all(format!("HTTP/1.1 {status} Redirect\r\nLocation: {last}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
        let (head, body) = read_request(&mut b).await;
        if status == 303 {
            assert_eq!(head[0], "GET /end HTTP/1.1");
            assert!(body.is_empty());
        } else {
            assert_eq!(head[0], "POST /end HTTP/1.1");
            assert_eq!(body, b"hello");
        }
        b.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        tokio::time::timeout(TIMEOUT, async {
            let mut done = false;
            while !done {
                h.visit_fetch_updates(|key, update| {
                    assert_eq!(key, id);
                    assert!(!done);
                    match update {
                        FetchUpdate::Upload(p) => {
                            assert_eq!(status, 303);
                            assert!(!p.complete && p.sent > sent && p.sent <= 4096);
                            sent = p.sent;
                        }
                        FetchUpdate::Response(result) => {
                            assert_eq!(result.unwrap().status, 200);
                            done = true;
                        }
                    }
                    true
                });
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        broker.shutdown();
    }
}

#[tokio::test]
async fn denied_preflight_never_reports_the_empty_options_body() {
    use crate::broker::FetchUpdate;
    use crate::preflight_integration_tests::{cors_reply, spawn_scripted_server, test_client};
    let (port, recorded) = spawn_scripted_server(vec![cors_reply("403 Forbidden", "")]).await;
    let broker = spawn_network_process(test_client());
    let renderer = broker.create_renderer_handle();
    let id = renderer.fetch_async_with_upload(Request {
        url: Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap(),
        method: "POST".into(),
        mode: crate::RequestMode::Cors,
        origin: Some(elidex_plugin::SecurityOrigin::from_url(
            &Url::parse("https://example.com/").unwrap(),
        )),
        use_cors_preflight: true,
        ..Default::default()
    });
    tokio::time::timeout(TIMEOUT, async {
        loop {
            let mut rejected = false;
            renderer.visit_fetch_updates(|key, update| {
                assert_eq!(key, id);
                assert!(matches!(update, FetchUpdate::Response(Err(_))));
                rejected = true;
                true
            });
            if rejected {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    broker.shutdown();
    let wire = recorded.lock().unwrap();
    assert_eq!(wire.len(), 1);
    assert!(wire[0].starts_with("OPTIONS "));
}
