use super::*;

pub(super) fn reply(status: &str, origin: &str, extra: &str) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\nAccess-Control-Allow-Origin: {origin}\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n").into_bytes()
}

const PUT: &str = "Access-Control-Allow-Methods: PUT\r\n";

fn check_request(raw: &str, method: &str, origin: &str) {
    let (head, body) = raw.split_once("\r\n\r\n").unwrap();
    assert!(head.starts_with(&format!("{method} ")));
    let origins: Vec<_> = head
        .lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("origin"))
        .map(|(_, value)| value.trim())
        .collect();
    assert_eq!(origins, [origin]);
    assert_eq!(
        body,
        if matches!(method, "PUT" | "POST") {
            "data"
        } else {
            ""
        }
    );
}

async fn redirected_put(target: u16, origin: &str) -> (Result<Response, NetError>, Vec<String>) {
    let location = format!("Location: http://127.0.0.1:{target}/end\r\n");
    let (start, sent) = spawn_scripted_server(vec![
        reply("204 No Content", origin, PUT),
        reply("307 Temporary Redirect", origin, &location),
    ])
    .await;
    let mut request = cors_request("PUT", start, vec![]);
    request.origin = Some(SecurityOrigin::from_url(&url::Url::parse(origin).unwrap()));
    request.body = Bytes::from_static(b"data");
    let result = test_client().send(request).await;
    let requests = sent.lock().unwrap().clone();
    (result, requests)
}

#[tokio::test]
async fn request_sequence_on_return() {
    let (target, got) = spawn_scripted_server(vec![
        reply("403 Forbidden", "null", ""),
        reply("200 OK", "null", ""),
    ])
    .await;
    let origin = format!("http://127.0.0.1:{target}");
    let (result, sent) = redirected_put(target, &origin).await;
    let got = got.lock().unwrap();
    assert_eq!(got.len(), 1);
    check_request(&got[0], "OPTIONS", "null");
    assert_eq!(result.unwrap_err().kind, NetErrorKind::CorsBlocked);
    check_request(&sent[0], "OPTIONS", &origin);
    check_request(&sent[1], "PUT", &origin);
}

#[tokio::test]
async fn request_sequence_on_follow() {
    let (target, got) = spawn_scripted_server(vec![
        reply("204 No Content", "null", PUT),
        reply("200 OK", "null", ""),
    ])
    .await;
    let (result, sent) = redirected_put(target, "http://example.com").await;
    let response = result.unwrap();
    assert_eq!(response.status, 200);
    assert!(response.checked_cors.unwrap().cross_origin());
    let got = got.lock().unwrap();
    assert_eq!(got.len(), 2);
    check_request(&got[0], "OPTIONS", "null");
    check_request(&got[1], "PUT", "null");
    check_request(&sent[0], "OPTIONS", "http://example.com");
    check_request(&sent[1], "PUT", "http://example.com");
}

#[tokio::test]
async fn author_header_permission_is_checked_before_sending() {
    let origin = "http://example.com";
    let mut repeated = vec![("Accept".to_owned(), "a".repeat(128)); 8];
    repeated.push(("Content-Language".into(), "x".into()));
    let mut cases = vec![(repeated, "accept,content-language", "")];
    for (name, value) in [
        ("user-agent", "example"),
        ("save-data", "on"),
        ("accept-language", "en_US"),
        ("content-language", "ja/JP"),
        ("range", "bytes=11-010"),
    ] {
        cases.push((vec![(name.into(), value.into())], name, ""));
    }
    for malformed in [
        "Access-Control-Allow-Headers: user-agent\r\nAccess-Control-Allow-Methods: bad method\r\n",
        "Access-Control-Allow-Headers: user-agent, bad/name\r\n",
    ] {
        cases.push((
            vec![("User-Agent".into(), "example".into())],
            "user-agent",
            malformed,
        ));
    }
    for (headers, names, denied) in cases {
        let allow = format!("Access-Control-Allow-Headers: {names}\r\n");
        let (port, sent) = spawn_scripted_server(vec![
            reply("204 No Content", origin, denied),
            reply("204 No Content", origin, &allow),
            reply("200 OK", origin, ""),
        ])
        .await;
        let client = test_client();
        let request = cors_request("GET", port, headers);
        assert_eq!(
            client.send(request.clone()).await.unwrap_err().kind,
            NetErrorKind::CorsBlocked
        );
        assert_eq!(sent.lock().unwrap().len(), 1);
        assert_eq!(client.send(request).await.unwrap().status, 200);
        let requests = sent.lock().unwrap();
        assert_eq!(requests.len(), 3);
        for raw in &requests[..2] {
            check_request(raw, "OPTIONS", origin);
            assert!(raw
                .to_ascii_lowercase()
                .lines()
                .any(|line| line.strip_prefix("access-control-request-headers: ") == Some(names)));
        }
        check_request(&requests[2], "GET", origin);
    }
}

#[tokio::test]
async fn final_response_requires_permission() {
    let (port, sent) = spawn_scripted_server(vec![reply("200 OK", "http://other.test", "")]).await;
    let result = test_client().send(cors_request("GET", port, vec![])).await;
    assert_eq!(result.unwrap_err().kind, NetErrorKind::CorsBlocked);
    check_request(&sent.lock().unwrap()[0], "GET", "http://example.com");
}

#[tokio::test]
async fn repeat_after_final_response_error() {
    let origin = "http://example.com";
    let (target, received) = spawn_scripted_server(vec![
        reply(
            "204 No Content",
            "null",
            &format!("{PUT}Access-Control-Max-Age: 60\r\n"),
        ),
        reply("200 OK", origin, ""),
        reply("403 Forbidden", "null", ""),
        reply("200 OK", "null", ""),
    ])
    .await;
    let location = format!("Location: http://127.0.0.1:{target}/end\r\n");
    let redirect = reply("307 Temporary Redirect", origin, &location);
    let options = reply(
        "204 No Content",
        origin,
        &format!("{PUT}Access-Control-Max-Age: 60\r\n"),
    );
    let (start, sent) =
        spawn_scripted_server(vec![options.clone(), redirect.clone(), options, redirect]).await;
    let mut request = cors_request("PUT", start, vec![]);
    request.body = Bytes::from_static(b"data");
    let client = test_client();
    for _ in 0..2 {
        assert_eq!(
            client.send(request.clone()).await.unwrap_err().kind,
            NetErrorKind::CorsBlocked
        );
    }
    assert!(sent
        .lock()
        .unwrap()
        .iter()
        .map(|s| s.split_ascii_whitespace().next().unwrap())
        .eq(["OPTIONS", "PUT", "OPTIONS", "PUT"]));
    let received = received.lock().unwrap();
    assert_eq!(received.len(), 3);
    check_request(&received[0], "OPTIONS", "null");
    check_request(&received[1], "PUT", "null");
    check_request(&received[2], "OPTIONS", "null");
}

#[tokio::test]
async fn same_origin_method_change() {
    let (port, sent) = spawn_scripted_server(vec![
        reply("303 See Other", "*", "Location: /end\r\n"),
        reply("200 OK", "*", ""),
    ])
    .await;
    let mut request = cors_request(
        "POST",
        port,
        vec![("Origin".into(), "http://example.com".into())],
    );
    request.origin = Some(SecurityOrigin::from_url(&request.url));
    request.body = Bytes::from_static(b"data");
    let response = test_client().send(request).await.unwrap();
    assert_eq!(response.status, 200);
    assert!(!response.checked_cors.unwrap().cross_origin());
    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 2);
    check_request(&sent[0], "POST", &format!("http://127.0.0.1:{port}"));
    assert!(sent[1].starts_with("GET /end "));
    assert!(sent[1].ends_with("\r\n\r\n"));
    assert!(!sent[1].to_ascii_lowercase().contains("\r\norigin:"));
}

#[tokio::test]
async fn cache_mode_headers_on_the_wire() {
    use crate::RequestCache;
    for (cache, expected) in [
        (RequestCache::NoStore, "no-cache"),
        (RequestCache::Reload, "no-cache"),
        (RequestCache::NoCache, "max-age=0"),
    ] {
        let (port, sent) = spawn_scripted_server(vec![reply("200 OK", "*", "")]).await;
        let mut request = cors_request("GET", port, vec![]);
        request.cache = cache;
        assert_eq!(test_client().send(request).await.unwrap().status, 200);
        let sent = sent.lock().unwrap();
        assert_eq!(sent.len(), 1);
        let raw = sent[0].to_ascii_lowercase();
        assert!(raw.starts_with("get "));
        assert!(raw.contains(&format!("\r\ncache-control: {expected}\r\n")));
        assert_eq!(
            raw.contains("\r\npragma: no-cache\r\n"),
            cache != RequestCache::NoCache
        );
    }
}

#[tokio::test]
async fn cache_mode_field_defaults() {
    for field in [
        "If-Modified-Since",
        "If-None-Match",
        "If-Unmodified-Since",
        "If-Match",
        "If-Range",
    ] {
        for (name, value, control, pragma) in [
            ("Cache-Control", "private", "private", "no-cache"),
            ("Pragma", "example", "no-cache", "example"),
        ] {
            let (port, sent) = spawn_scripted_server(vec![reply("200 OK", "*", "")]).await;
            let mut request = cors_request(
                "GET",
                port,
                vec![(field.into(), "1".into()), (name.into(), value.into())],
            );
            request.origin = Some(SecurityOrigin::from_url(&request.url));
            assert_eq!(test_client().send(request).await.unwrap().status, 200);
            let raw = sent.lock().unwrap()[0].to_ascii_lowercase();
            for (key, expected) in [("cache-control", control), ("pragma", pragma)] {
                let values: Vec<_> = raw
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .filter(|(k, _)| *k == key)
                    .map(|(_, v)| v.trim())
                    .collect();
                assert_eq!(values, [expected]);
            }
        }
    }
}
