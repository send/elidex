//! Integration-style tests for the WHATWG Fetch §4.8 CORS
//! preflight pipeline (extracted from the inline
//! `#[cfg(test)] mod preflight_integration_tests` to keep the
//! crate root under the 1000-line convention).
//!
//! Each test stands up a scripted TCP server (see
//! [`spawn_scripted_server`]) that records the raw request bytes
//! seen on each connection, so assertions can verify the OPTIONS
//! preflight + actual request shape.  Companion to the unit-style
//! coverage in [`super::tests`].

#![cfg(test)]

use super::*;
use elidex_plugin::SecurityOrigin;
use std::sync::{Arc as StdArc, Mutex as StdMutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use transport::TransportConfig;

/// Stand up a TCP server that answers each accepted
/// connection with the next scripted response, recording the
/// raw request bytes seen on each connection so test
/// assertions can verify the OPTIONS preflight + actual
/// request shape.
///
/// The returned `Arc<Mutex<Vec<String>>>` accumulates request
/// strings (UTF-8-lossy) in accept order.  The function
/// shuts down once `responses.len()` connections have been
/// served.
pub(crate) async fn spawn_scripted_server(
    responses: Vec<Vec<u8>>,
) -> (u16, StdArc<StdMutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    serve_script(listener, responses)
}

fn serve_script(
    listener: TcpListener,
    responses: Vec<Vec<u8>>,
) -> (u16, StdArc<StdMutex<Vec<String>>>) {
    let port = listener.local_addr().unwrap().port();
    let recorded: StdArc<StdMutex<Vec<String>>> = StdArc::new(StdMutex::new(Vec::new()));
    let recorded_clone = StdArc::clone(&recorded);
    // `Vec<u8>` (not `&'static [u8]`) so callers can build
    // dynamically formatted bodies without `Box::leak`'ing for
    // a `'static` upgrade (Copilot R4).  Literal slices use
    // `.to_vec()`; formatted strings use `.into_bytes()`.
    tokio::spawn(async move {
        for body in responses {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut req = String::new();
            let mut reader = tokio::io::BufReader::new(&mut stream);
            while !req.ends_with("\r\n\r\n") {
                assert_ne!(
                    tokio::io::AsyncBufReadExt::read_line(&mut reader, &mut req)
                        .await
                        .unwrap(),
                    0
                );
            }
            let len = req
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))
                .map_or(0, |(_, value)| value.trim().parse::<usize>().unwrap());
            let mut bytes = vec![0; len];
            reader.read_exact(&mut bytes).await.unwrap();
            req.push_str(&String::from_utf8_lossy(&bytes));
            recorded_clone.lock().unwrap().push(req);
            stream
                .write_all(&body)
                .await
                .expect("scripted server write");
        }
    });
    (port, recorded)
}

pub(crate) fn test_client() -> NetClient {
    NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            allow_private_ips: true,
            ..Default::default()
        },
        ..Default::default()
    })
}

fn cors_request(method: &str, port: u16, headers: Vec<(String, String)>) -> Request {
    Request {
        method: method.to_string(),
        url: url::Url::parse(&format!("http://127.0.0.1:{port}/data")).unwrap(),
        headers,
        body: Bytes::new(),
        origin: Some(SecurityOrigin::from_url(
            &url::Url::parse("http://example.com/").unwrap(),
        )),
        mode: RequestMode::Cors,
        credentials: CredentialsMode::SameOrigin,
        redirect: RedirectMode::Follow,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
    }
}

#[tokio::test]
async fn cors_simple_request_skips_preflight() {
    // Single-response server: cross-origin GET with no custom
    // headers → no preflight needed; a single GET round-trip
    // suffices.
    let (port, recorded) = spawn_scripted_server(vec![
        b"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: http://example.com\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_vec(),
    ]).await;

    let client = test_client();
    let request = cors_request("GET", port, vec![]);
    let response = client.send(request).await.unwrap();
    assert_eq!(response.status, 200);
    let recorded = recorded.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert!(recorded[0].starts_with("GET "));
}

#[tokio::test]
async fn cors_custom_header_issues_preflight_first() {
    // Two-response server: OPTIONS (204 with allow headers) → GET (200).
    let (port, recorded) = spawn_scripted_server(vec![
        b"HTTP/1.1 204 No Content\r\n\
          Access-Control-Allow-Origin: http://example.com\r\n\
          Access-Control-Allow-Headers: x-custom\r\n\
          Access-Control-Allow-Methods: GET\r\n\
          Access-Control-Max-Age: 60\r\n\
          Content-Length: 0\r\n\
          Connection: close\r\n\r\n"
            .to_vec(),
        b"HTTP/1.1 200 OK\r\n\
          Access-Control-Allow-Origin: http://example.com\r\n\
          Content-Length: 2\r\nConnection: close\r\n\r\nok"
            .to_vec(),
    ])
    .await;

    let client = test_client();
    let request = cors_request("GET", port, vec![("X-Custom".into(), "1".into())]);
    let response = client.send(request).await.unwrap();
    assert_eq!(response.status, 200);
    let recorded = recorded.lock().unwrap();
    assert_eq!(recorded.len(), 2, "expected OPTIONS + GET");
    assert!(
        recorded[0].starts_with("OPTIONS "),
        "first request should be OPTIONS, got: {}",
        recorded[0]
    );
    assert!(
        recorded[0]
            .to_ascii_lowercase()
            .contains("access-control-request-method: get"),
        "OPTIONS should include ACRM"
    );
    assert!(
        recorded[0]
            .to_ascii_lowercase()
            .contains("access-control-request-headers: x-custom"),
        "OPTIONS should include ACRH"
    );
    assert!(recorded[1].starts_with("GET "));
}

#[tokio::test]
async fn preflight_method_rejection_blocks_request() {
    // OPTIONS responds without listing PUT in ACAM → preflight
    // fails closed; actual PUT is never sent.
    let (port, recorded) = spawn_scripted_server(vec![b"HTTP/1.1 204 No Content\r\n\
          Access-Control-Allow-Origin: http://example.com\r\n\
          Access-Control-Allow-Methods: GET\r\n\
          Content-Length: 0\r\nConnection: close\r\n\r\n"
        .to_vec()])
    .await;
    let client = test_client();
    let request = cors_request("PUT", port, vec![]);
    let err = client.send(request).await.unwrap_err();
    assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    let recorded = recorded.lock().unwrap();
    assert_eq!(recorded.len(), 1, "actual PUT must NOT be dispatched");
    assert!(recorded[0].starts_with("OPTIONS "));
}

#[tokio::test]
async fn preflight_5xx_blocks_request() {
    let (port, recorded) = spawn_scripted_server(vec![
        b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            .to_vec(),
    ])
    .await;
    let client = test_client();
    let request = cors_request("PUT", port, vec![]);
    let err = client.send(request).await.unwrap_err();
    assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    let recorded = recorded.lock().unwrap();
    assert_eq!(recorded.len(), 1);
}

#[tokio::test]
async fn preflight_acao_mismatch_blocks_request() {
    let (port, _recorded) = spawn_scripted_server(vec![b"HTTP/1.1 204 No Content\r\n\
          Access-Control-Allow-Origin: http://attacker.com\r\n\
          Access-Control-Allow-Methods: PUT\r\n\
          Content-Length: 0\r\nConnection: close\r\n\r\n"
        .to_vec()])
    .await;
    let client = test_client();
    let request = cors_request("PUT", port, vec![]);
    let err = client.send(request).await.unwrap_err();
    assert_eq!(err.kind, NetErrorKind::CorsBlocked);
}

// Keep the URL, origin, method and author headers identical. Only
// credentials mode changes between the two requests (Fetch §4.8).
async fn credential_methods(
    first: CredentialsMode,
    second: CredentialsMode,
    first_acac: bool,
) -> Vec<String> {
    let response = |acac: bool| {
        let extra = if acac {
            "Access-Control-Allow-Credentials: true\r\n"
        } else {
            ""
        };
        format!(
            "HTTP/1.1 204 No Content\r\n\
            Access-Control-Allow-Origin: http://example.com\r\n\
            Access-Control-Allow-Methods: PUT\r\n\
            Access-Control-Max-Age: 60\r\n\
            {extra}Connection: close\r\n\r\n"
        )
        .into_bytes()
    };
    let (port, recorded) = spawn_scripted_server(vec![
        response(first_acac),
        response(true),
        response(true),
        response(true),
    ])
    .await;
    let client = test_client();
    for mode in [first, second] {
        let mut request = cors_request("PUT", port, vec![]);
        request.credentials = mode;
        assert_eq!(client.send(request).await.unwrap().status, 204);
    }
    let requests = recorded.lock().unwrap();
    requests
        .iter()
        .map(|raw| raw.split_ascii_whitespace().next().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn credentials_omit_then_include() {
    let methods = credential_methods(CredentialsMode::Omit, CredentialsMode::Include, true).await;
    assert_eq!(methods, ["OPTIONS", "PUT", "OPTIONS", "PUT"]);
}

#[tokio::test]
async fn credentials_same_origin_then_include() {
    let methods =
        credential_methods(CredentialsMode::SameOrigin, CredentialsMode::Include, false).await;
    assert_eq!(methods, ["OPTIONS", "PUT", "OPTIONS", "PUT"]);
}

#[tokio::test]
async fn credentials_wildcard_omit_then_include() {
    let (port, recorded) = spawn_scripted_server(vec![
        b"HTTP/1.1 204 No Content\r\n\
          Access-Control-Allow-Origin: *\r\n\
          Access-Control-Allow-Methods: *\r\n\
          Access-Control-Allow-Credentials: true\r\n\
          Access-Control-Max-Age: 600\r\n\
          Connection: close\r\n\r\n"
            .to_vec(),
        b"HTTP/1.1 204 No Content\r\n\
          Access-Control-Allow-Origin: http://example.com\r\n\
          Connection: close\r\n\r\n"
            .to_vec(),
        b"HTTP/1.1 403 Forbidden\r\n\
          Access-Control-Allow-Origin: http://example.com\r\n\
          Access-Control-Allow-Credentials: true\r\n\
          Access-Control-Allow-Methods: PUT\r\n\
          Content-Length: 0\r\nConnection: close\r\n\r\n"
            .to_vec(),
    ])
    .await;
    let client = test_client();
    let mut request = cors_request("PUT", port, vec![]);
    request.credentials = CredentialsMode::Omit;
    assert_eq!(client.send(request.clone()).await.unwrap().status, 204);
    request.credentials = CredentialsMode::Include;
    let err = client.send(request).await.unwrap_err();
    assert_eq!(err.kind, NetErrorKind::CorsBlocked);

    let requests = recorded.lock().unwrap();
    let methods: Vec<_> = requests
        .iter()
        .map(|raw| raw.split_ascii_whitespace().next().unwrap())
        .collect();
    assert_eq!(methods, ["OPTIONS", "PUT", "OPTIONS"]);
}

#[tokio::test]
async fn credentials_include_then_omit() {
    let methods = credential_methods(CredentialsMode::Include, CredentialsMode::Omit, true).await;
    assert_eq!(methods, ["OPTIONS", "PUT", "OPTIONS", "PUT"]);
}

#[tokio::test]
async fn preflight_fragments_never_reach_http_targets() {
    // The fragment alone exceeds http::Uri's length limit in the last case.
    let long = "x".repeat(65_536);
    let fragments = [None, Some(""), Some("part"), Some(long.as_str())];
    let response = b"HTTP/1.1 204 No Content\r\n\
        Access-Control-Allow-Origin: http://example.com\r\n\
        Access-Control-Allow-Methods: PUT\r\n\
        Access-Control-Max-Age: 60\r\n\
        Connection: close\r\n\r\n";
    let (port, recorded) =
        spawn_scripted_server(vec![response.to_vec(); fragments.len() * 2]).await;
    let client = test_client();
    for fragment in fragments {
        let mut request = cors_request("PUT", port, vec![]);
        request.url.set_query(Some("q=%23"));
        request.url.set_fragment(fragment);
        assert_eq!(build_preflight_request(&request).url, request.url);
        assert_eq!(client.send(request).await.unwrap().status, 204);
    }

    // Each distinct current URL requires OPTIONS. RFC 9110 §7.1 excludes
    // the fragment from both request targets, preserving the encoded '#'.
    let recorded = recorded.lock().unwrap();
    assert_eq!(recorded.len(), fragments.len() * 2);
    for [options, put] in recorded.as_chunks::<2>().0 {
        assert_eq!(options.lines().next(), Some("OPTIONS /data?q=%23 HTTP/1.1"));
        assert_eq!(put.lines().next(), Some("PUT /data?q=%23 HTTP/1.1"));
    }
}

/// Elidex limits the wire and cookie storage mode to SameOrigin
/// after a cross-origin CORS redirect.
#[tokio::test]
async fn cors_redirect_with_include_downgrades_credentials_for_set_cookie_storage() {
    // Server A: returns 302 → server B (cross-origin via
    // different port).  Server B: returns 200 with Set-Cookie.
    let (port_b, _rec_b) = spawn_scripted_server(vec![
        b"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: null\r\nAccess-Control-Allow-Credentials: true\r\nSet-Cookie: leak=cross_origin; Path=/\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_vec(),
    ]).await;
    let location = format!("http://127.0.0.1:{port_b}/landing");
    let response_a = format!(
        "HTTP/1.1 302 Found\r\nLocation: {location}\r\nAccess-Control-Allow-Origin: http://example.com\r\nAccess-Control-Allow-Credentials: true\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let (port_a, _rec_a) = spawn_scripted_server(vec![response_a.into_bytes()]).await;

    let client = test_client();
    let request = Request {
        method: "GET".to_string(),
        url: url::Url::parse(&format!("http://127.0.0.1:{port_a}/start")).unwrap(),
        headers: Vec::new(),
        body: Bytes::new(),
        origin: Some(SecurityOrigin::from_url(
            &url::Url::parse("http://example.com/").unwrap(),
        )),
        mode: RequestMode::Cors,
        credentials: CredentialsMode::Include,
        redirect: RedirectMode::Follow,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
    };
    let response = client.send(request).await.unwrap();
    assert_eq!(response.status, 200);
    assert!(
        client.cookie_jar().is_empty(),
        "cross-origin Set-Cookie must not leak under credentials-downgrade"
    );
}

/// Regression for Copilot R5 finding 2: a SIMPLE cors-mode
/// GET (no preflight needed per §4.4 step 4.1) with `origin=None`
/// must STILL fail closed — pre-R5 the broker entry only
/// gated through `requires_preflight`, so simple cors GET
/// without origin context bypassed the §4.10 CORS check / §4.8
/// preflight fail-closed gate entirely.  Closed at the broker entry now,
/// before middleware / preflight detection / dispatch.
#[tokio::test]
async fn simple_cors_mode_without_origin_fails_closed() {
    let (port, recorded) = spawn_scripted_server(vec![
        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
    ])
    .await;
    let client = test_client();
    let request = Request {
        // Simple safelisted-method request — would NOT trigger
        // preflight under §4.4 step 4.1, so the R2 origin-None gate
        // inside `run_preflight` doesn't catch it.
        method: "GET".to_string(),
        url: url::Url::parse(&format!("http://127.0.0.1:{port}/data")).unwrap(),
        headers: Vec::new(),
        body: Bytes::new(),
        origin: None, // ← the bug condition
        mode: RequestMode::Cors,
        credentials: CredentialsMode::SameOrigin,
        redirect: RedirectMode::Follow,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
    };
    let err = client.send(request).await.unwrap_err();
    assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    let recorded = recorded.lock().unwrap();
    assert!(
        recorded.is_empty(),
        "simple cors-mode without origin must NOT be dispatched"
    );
}

/// Regression for Copilot R2 finding 1: a `mode = Cors`
/// request that reaches the preflight stage but has no
/// origin must fail closed rather than silently bypass the
/// CORS gate.  In normal flow the VM-side fetch path always
/// sets `Request.origin` (see `attach_default_origin`), so
/// reaching this branch means a misconfigured embedder
/// caller — fail closed defensively.
#[tokio::test]
async fn cors_mode_without_origin_fails_closed_at_preflight() {
    // Server should never be hit — preflight must reject
    // before dispatch.
    let (port, recorded) = spawn_scripted_server(vec![
        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
    ])
    .await;
    let client = test_client();
    let request = Request {
        method: "PUT".to_string(),
        url: url::Url::parse(&format!("http://127.0.0.1:{port}/data")).unwrap(),
        headers: Vec::new(),
        body: Bytes::new(),
        origin: None, // ← the bug condition
        mode: RequestMode::Cors,
        credentials: CredentialsMode::SameOrigin,
        redirect: RedirectMode::Follow,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
    };
    let err = client.send(request).await.unwrap_err();
    assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    let recorded = recorded.lock().unwrap();
    assert!(
        recorded.is_empty(),
        "actual request must NOT be dispatched when origin is missing in cors mode"
    );
}

/// PR-cors-redirect-preflight: cross-origin CORS redirects
/// to a non-simple-method target now re-issue the §4.8
/// preflight against the redirect URL, then dispatch the
/// actual request when the second preflight succeeds.
/// Previously this path failed closed with `CorsBlocked`.
#[tokio::test]
async fn cors_redirect_re_preflights_and_succeeds() {
    // Landing server: receives a re-issued preflight at
    // `/dest`, responds with allowance, then receives the
    // PUT and replies 200.  Spawned first so the origin
    // server's 302 can encode the actual landing port.
    let (land_port, land_rec) = spawn_scripted_server(vec![
        b"HTTP/1.1 204 No Content\r\n\
          Access-Control-Allow-Origin: null\r\n\
          Access-Control-Allow-Methods: PUT\r\n\
          Content-Length: 0\r\nConnection: close\r\n\r\n"
            .to_vec(),
        b"HTTP/1.1 200 OK\r\n\
          Access-Control-Allow-Origin: null\r\n\
          Content-Length: 7\r\nConnection: close\r\n\r\nlanding"
            .to_vec(),
    ])
    .await;
    // Origin server: receives the initial PUT preflight
    // (`OPTIONS /start`), responds with allowance, then
    // receives the actual PUT and emits a 302 to the
    // cross-origin landing server.
    let location_header = format!("http://127.0.0.1:{land_port}/dest");
    let redirect_response = format!(
        "HTTP/1.1 302 Found\r\nLocation: {location_header}\r\nAccess-Control-Allow-Origin: http://example.com\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let (origin_port, origin_rec) = spawn_scripted_server(vec![
        b"HTTP/1.1 204 No Content\r\n\
          Access-Control-Allow-Origin: http://example.com\r\n\
          Access-Control-Allow-Methods: PUT\r\n\
          Content-Length: 0\r\nConnection: close\r\n\r\n"
            .to_vec(),
        redirect_response.into_bytes(),
    ])
    .await;

    let client = test_client();
    let request = Request {
        method: "PUT".to_string(),
        url: url::Url::parse(&format!("http://127.0.0.1:{origin_port}/start")).unwrap(),
        headers: Vec::new(),
        body: Bytes::new(),
        origin: Some(SecurityOrigin::from_url(
            &url::Url::parse("http://example.com/").unwrap(),
        )),
        mode: RequestMode::Cors,
        credentials: CredentialsMode::SameOrigin,
        redirect: RedirectMode::Follow,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
    };
    let response = client.send(request).await.unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.body.as_ref(), b"landing");

    // Origin server saw OPTIONS then PUT.  Landing server
    // saw OPTIONS (re-issued preflight) then PUT.  Each
    // server records exactly two requests.
    let origin_reqs = origin_rec.lock().unwrap().clone();
    assert_eq!(origin_reqs.len(), 2);
    assert!(origin_reqs[0].starts_with("OPTIONS "));
    assert!(origin_reqs[1].starts_with("PUT "));
    let land_reqs = land_rec.lock().unwrap().clone();
    assert_eq!(land_reqs.len(), 2);
    assert!(land_reqs[0].starts_with("OPTIONS "));
    assert!(land_reqs[1].starts_with("PUT "));

    // Final response carries the redirect-tainted flag —
    // the chain crossed origin from 127.0.0.1 → 127.0.0.1
    // (different ports = different origins per RFC 6454).
    assert!(
        response.is_redirect_tainted,
        "redirect-tainted flag must be set after a cross-origin redirect"
    );
    // url_list captures both hops.
    assert_eq!(
        response.url_list.len(),
        2,
        "url_list must record both redirect hops"
    );
}

/// Re-preflight failure at the redirect target surfaces
/// `CorsBlocked` (the actual request is never dispatched).
#[tokio::test]
async fn cors_redirect_re_preflight_failure_blocks() {
    // First spawn the landing server with a *failing*
    // preflight response (no ACAO).
    let (land_port, _land_rec) = spawn_scripted_server(vec![
        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
    ])
    .await;
    let location_header = format!("http://127.0.0.1:{land_port}/dest");
    let response_2 = format!(
        "HTTP/1.1 302 Found\r\nLocation: {location_header}\r\nAccess-Control-Allow-Origin: http://example.com\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let (origin_port, _origin_rec) = spawn_scripted_server(vec![
        b"HTTP/1.1 204 No Content\r\n\
          Access-Control-Allow-Origin: http://example.com\r\n\
          Access-Control-Allow-Methods: PUT\r\n\
          Content-Length: 0\r\nConnection: close\r\n\r\n"
            .to_vec(),
        response_2.into_bytes(),
    ])
    .await;

    let client = test_client();
    let request = Request {
        method: "PUT".to_string(),
        url: url::Url::parse(&format!("http://127.0.0.1:{origin_port}/start")).unwrap(),
        headers: Vec::new(),
        body: Bytes::new(),
        origin: Some(SecurityOrigin::from_url(
            &url::Url::parse("http://example.com/").unwrap(),
        )),
        mode: RequestMode::Cors,
        credentials: CredentialsMode::SameOrigin,
        redirect: RedirectMode::Follow,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
    };
    let err = client.send(request).await.unwrap_err();
    assert_eq!(err.kind, NetErrorKind::CorsBlocked);
}

/// Simple-method (`GET`) redirect chain: even when crossing
/// origin, no preflight is required at the redirect target.
/// Sentinel against accidentally re-issuing OPTIONS for
/// every cross-origin GET redirect.
#[tokio::test]
async fn cors_redirect_simple_request_no_re_preflight() {
    // Landing: single GET response (no OPTIONS ahead of it
    // — if the broker mis-issues a preflight, this single-
    // response server hangs and the test times out).
    let (land_port, land_rec) = spawn_scripted_server(vec![b"HTTP/1.1 200 OK\r\n\
          Access-Control-Allow-Origin: null\r\n\
          Content-Length: 4\r\nConnection: close\r\n\r\nland"
        .to_vec()])
    .await;
    let location_header = format!("http://127.0.0.1:{land_port}/dest");
    let response_redirect = format!(
        "HTTP/1.1 302 Found\r\nLocation: {location_header}\r\nAccess-Control-Allow-Origin: http://example.com\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let (origin_port, _origin_rec) =
        spawn_scripted_server(vec![response_redirect.into_bytes()]).await;

    let client = test_client();
    let request = Request {
        method: "GET".to_string(),
        url: url::Url::parse(&format!("http://127.0.0.1:{origin_port}/start")).unwrap(),
        headers: Vec::new(),
        body: Bytes::new(),
        origin: Some(SecurityOrigin::from_url(
            &url::Url::parse("http://example.com/").unwrap(),
        )),
        mode: RequestMode::Cors,
        credentials: CredentialsMode::SameOrigin,
        redirect: RedirectMode::Follow,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
    };
    let response = client.send(request).await.unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.body.as_ref(), b"land");

    // Landing server saw exactly one request (the GET — no
    // preflight).
    let land_reqs = land_rec.lock().unwrap().clone();
    assert_eq!(
        land_reqs.len(),
        1,
        "simple-method redirect must not trigger re-preflight"
    );
    assert!(land_reqs[0].starts_with("GET "));
    // Tainted flag still set (origin differs).
    assert!(response.is_redirect_tainted);
}

#[tokio::test]
async fn cors_redirect_rechecks_landing_request() {
    let options = request_state::reply(
        "204 No Content",
        "null",
        "Access-Control-Allow-Methods: PUT\r\nAccess-Control-Max-Age: 3600\r\n",
    );
    let actual = request_state::reply("200 OK", "null", "");
    let (land_port, land_rec) =
        spawn_scripted_server(vec![options.clone(), actual.clone(), options, actual]).await;
    let location_header = format!("http://127.0.0.1:{land_port}/dest");
    let redirect_response = format!(
        "HTTP/1.1 302 Found\r\nLocation: {location_header}\r\nAccess-Control-Allow-Origin: http://example.com\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let preflight: Vec<u8> = b"HTTP/1.1 204 No Content\r\n\
          Access-Control-Allow-Origin: http://example.com\r\n\
          Access-Control-Allow-Methods: PUT\r\n\
          Access-Control-Max-Age: 3600\r\n\
          Content-Length: 0\r\nConnection: close\r\n\r\n"
        .to_vec();
    let (origin_port, origin_rec) = spawn_scripted_server(vec![
        preflight.clone(),
        redirect_response.clone().into_bytes(),
        preflight,
        redirect_response.into_bytes(),
    ])
    .await;

    let client = test_client();
    let mk_request = |port| Request {
        method: "PUT".to_string(),
        url: url::Url::parse(&format!("http://127.0.0.1:{port}/start")).unwrap(),
        headers: Vec::new(),
        body: Bytes::new(),
        origin: Some(SecurityOrigin::from_url(
            &url::Url::parse("http://example.com/").unwrap(),
        )),
        mode: RequestMode::Cors,
        credentials: CredentialsMode::SameOrigin,
        redirect: RedirectMode::Follow,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
    };
    let first = client.send(mk_request(origin_port)).await.unwrap();
    assert_eq!(first.status, 200);
    let second = client.send(mk_request(origin_port)).await.unwrap();
    assert_eq!(second.status, 200);

    assert!(origin_rec
        .lock()
        .unwrap()
        .iter()
        .map(|s| s.split_ascii_whitespace().next().unwrap())
        .eq(["OPTIONS", "PUT", "OPTIONS", "PUT"]));
    let requests = land_rec.lock().unwrap();
    let methods: Vec<_> = requests
        .iter()
        .map(|raw| raw.split_ascii_whitespace().next().unwrap())
        .collect();
    assert_eq!(methods, ["OPTIONS", "PUT", "OPTIONS", "PUT"]);
}

/// PR-cors-redirect-preflight: cookie storage gate honours
/// the redirect-tainted flag — a chain that crossed origin
/// must not persist `Set-Cookie` from the final response
/// even when the landing URL is back on the initiator
/// origin under `SameOrigin` credentials.
#[tokio::test]
async fn cors_redirect_tainted_chain_blocks_cookie_storage() {
    // Landing server: same origin as initiator (example.com)
    // — but reached through a cross-origin hop, so the chain
    // is tainted.  Set-Cookie on the final response must not
    // be stored.  We can't easily run example.com on
    // 127.0.0.1, so we use a same-origin-with-initiator
    // setup by aligning the request `origin` with the
    // landing port.
    let (land_port, _land_rec) = spawn_scripted_server(vec![
        b"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: null\r\nSet-Cookie: tainted=yes; Path=/\r\nContent-Length: 1\r\nConnection: close\r\n\r\nL".to_vec(),
    ])
    .await;
    let initiator_origin = SecurityOrigin::from_url(
        &url::Url::parse(&format!("http://127.0.0.1:{land_port}/page")).unwrap(),
    );
    // Cross-origin redirector at a *different* port.
    let location_header = format!("http://127.0.0.1:{land_port}/dest");
    let redirect_response = format!(
        "HTTP/1.1 302 Found\r\nLocation: {location_header}\r\nAccess-Control-Allow-Origin: {origin_str}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        origin_str = initiator_origin.serialize(),
    );
    let (origin_port, _origin_rec) =
        spawn_scripted_server(vec![redirect_response.into_bytes()]).await;

    let client = test_client();
    let request = Request {
        method: "GET".to_string(),
        url: url::Url::parse(&format!("http://127.0.0.1:{origin_port}/start")).unwrap(),
        headers: Vec::new(),
        body: Bytes::new(),
        origin: Some(initiator_origin),
        mode: RequestMode::Cors,
        credentials: CredentialsMode::SameOrigin,
        redirect: RedirectMode::Follow,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
    };
    let response = client.send(request).await.unwrap();
    assert_eq!(response.status, 200);
    assert!(
        response.is_redirect_tainted,
        "chain crossed origin (different ports) — must be tainted"
    );

    // Cookie jar must NOT have stored the `tainted=yes`
    // cookie despite the final URL being same-origin with
    // the initiator (same port).  Cookie jar `cookie_header_for_url`
    // returns `None` when no cookies match.
    let landing_url = url::Url::parse(&format!("http://127.0.0.1:{land_port}/page")).unwrap();
    let attached = client.cookie_jar().cookie_header_for_url(&landing_url);
    assert!(
        attached.is_none(),
        "tainted-chain Set-Cookie must not be persisted under SameOrigin"
    );
}

/// Fetch §4.5 resumes HTTP fetch at the new URL even on the same host.
#[tokio::test]
async fn cors_redirect_same_origin_hop_to_different_url_re_preflights() {
    // Cross-origin server hosts both /start and /dest.  /start
    // gets the initial OPTIONS+PUT (PUT responds with 302 →
    // /dest).  /dest gets its own OPTIONS+PUT.  All on the
    // same port (= same origin from the initiator's POV) but
    // different URLs.
    let preflight: Vec<u8> = b"HTTP/1.1 204 No Content\r\n\
          Access-Control-Allow-Origin: http://example.com\r\n\
          Access-Control-Allow-Methods: PUT\r\n\
          Content-Length: 0\r\nConnection: close\r\n\r\n"
        .to_vec();
    // We use a relative `Location: /dest` so the port doesn't
    // need to be pre-known: it resolves against the current
    // request URL.
    let redirect_response: Vec<u8> = b"HTTP/1.1 302 Found\r\n\
          Location: /dest\r\nAccess-Control-Allow-Origin: http://example.com\r\n\
          Content-Length: 0\r\nConnection: close\r\n\r\n"
        .to_vec();
    let final_response: Vec<u8> = b"HTTP/1.1 200 OK\r\n\
          Access-Control-Allow-Origin: http://example.com\r\n\
          Content-Length: 1\r\nConnection: close\r\n\r\nD"
        .to_vec();
    // Server scripted: OPTIONS /start → PUT /start (302) →
    // OPTIONS /dest → PUT /dest (200).
    let (port, recorded) = spawn_scripted_server(vec![
        preflight.clone(),
        redirect_response,
        preflight,
        final_response,
    ])
    .await;

    let client = test_client();
    let request = Request {
        method: "PUT".to_string(),
        url: url::Url::parse(&format!("http://127.0.0.1:{port}/start")).unwrap(),
        headers: Vec::new(),
        body: Bytes::new(),
        origin: Some(SecurityOrigin::from_url(
            &url::Url::parse("http://example.com/").unwrap(),
        )),
        mode: RequestMode::Cors,
        credentials: CredentialsMode::SameOrigin,
        redirect: RedirectMode::Follow,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
    };
    let response = client.send(request).await.unwrap();
    assert_eq!(response.status, 200);

    // Server saw exactly 4 requests: OPTIONS /start, PUT /start,
    // OPTIONS /dest, PUT /dest.  Without the R3 fix, the second
    // OPTIONS would be skipped because `is_same_origin(/start, /dest)`
    // returned true, mis-treating the same-origin hop as
    // "no preflight needed".
    let reqs = recorded.lock().unwrap().clone();
    assert_eq!(reqs.len(), 4, "must see 4 requests (OPTIONS+PUT × 2)");
    assert!(reqs[0].starts_with("OPTIONS /start"));
    assert!(reqs[1].starts_with("PUT /start"));
    assert!(
        reqs[2].starts_with("OPTIONS /dest"),
        "redirect target on same cross-origin server must still be re-preflighted (R3): got {:?}",
        reqs[2].lines().next()
    );
    assert!(reqs[3].starts_with("PUT /dest"));
}

mod encoding;

mod request_state;
mod validation;

pub(crate) fn cors_reply(status: &str, fields: &str) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\nAccess-Control-Allow-Origin: *\r\n{fields}Content-Length: 0\r\nConnection: close\r\n\r\n").into_bytes()
}

#[tokio::test]
async fn request_preflight_response() {
    for (status, fields, allowed) in [
        ("204 No Content", "", true),
        (
            "204 No Content",
            "Access-Control-Allow-Methods: \r\n",
            false,
        ),
        (
            "204 No Content",
            "Access-Control-Allow-Methods: , ,\r\n",
            false,
        ),
        (
            "204 No Content",
            "Access-Control-Allow-Methods: PUT, bad token\r\n",
            false,
        ),
        ("403 Forbidden", "", false),
        ("307 Temporary Redirect", "Location: /next\r\n", false),
    ] {
        let (port, recorded) =
            spawn_scripted_server(vec![cors_reply(status, fields), cors_reply("200 OK", "")]).await;
        let mut request = cors_request("PUT", port, vec![]);
        request.use_cors_preflight = true;
        let result = test_client().send(request).await;
        let wire = recorded.lock().unwrap();
        assert!(wire[0].starts_with("OPTIONS "));
        if allowed {
            assert_eq!(result.unwrap().status, 200);
            assert_eq!(wire.len(), 2);
            assert!(wire[1].starts_with("PUT "));
        } else {
            assert_eq!(result.unwrap_err().kind, NetErrorKind::CorsBlocked);
            assert_eq!(wire.len(), 1);
        }
    }
}

#[tokio::test]
async fn request_preflight_redirects() {
    for (status, method, body) in [
        ("303 See Other", "GET", ""),
        ("307 Temporary Redirect", "POST", "data"),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let start = format!("http://{}", listener.local_addr().unwrap());
        let (other, middle) = spawn_scripted_server(vec![
            cors_reply("204 No Content", ""),
            cors_reply(status, &format!("Location: {start}/end\r\n")),
        ])
        .await;
        let (port, recorded) = serve_script(
            listener,
            vec![
                cors_reply(
                    "307 Temporary Redirect",
                    &format!("Location: http://127.0.0.1:{other}/middle\r\n"),
                ),
                cors_reply("204 No Content", ""),
                cors_reply("200 OK", ""),
            ],
        );
        let mut request = cors_request("POST", port, vec![]);
        request.use_cors_preflight = true;
        request.origin = Some(SecurityOrigin::from_url(&request.url));
        request.body = Bytes::from_static(b"data");
        let response = test_client().send(request).await.unwrap();
        assert_eq!(response.status, 200);
        let wire = recorded.lock().unwrap();
        let middle = middle.lock().unwrap();
        assert_eq!(wire.len(), 3);
        assert_eq!(middle.len(), 2);
        assert!(wire[0].starts_with("POST /data "));
        assert!(middle[1].starts_with("POST /middle "));
        assert!(middle[1].ends_with("\r\n\r\ndata"));
        for (options, path, origin, verb) in [
            (&middle[0], "/middle", start.as_str(), "POST"),
            (&wire[1], "/end", "null", method),
        ] {
            assert!(options.starts_with(&format!("OPTIONS {path} ")));
            assert!(options.ends_with("\r\n\r\n"));
            for field in [
                format!("Origin: {origin}"),
                format!("Access-Control-Request-Method: {verb}"),
            ] {
                assert!(options
                    .lines()
                    .any(|line| line.eq_ignore_ascii_case(&field)));
            }
        }
        assert!(wire[2].starts_with(&format!("{method} /end ")));
        assert!(wire[2].ends_with(&format!("\r\n\r\n{body}")));
    }
}
