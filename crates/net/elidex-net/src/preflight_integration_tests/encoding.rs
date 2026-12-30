//! Fetch §4.6 steps 8.19–20 and §4.8. Observe each outgoing request.
use super::*;

fn response(status: &str, extra: &str, corrupt: bool) -> Vec<u8> {
    let mut body = [
        31, 139, 8, 0, 0, 0, 0, 0, 0, 255, 203, 72, 205, 201, 201, 7, 0, 134, 166, 16, 54, 5, 0, 0,
        0,
    ];
    if corrupt {
        body[17] ^= 1; // Only change the gzip CRC32.
    }
    let mut bytes = format!("HTTP/1.1 {status}\r\n{extra}Access-Control-Allow-Origin: http://example.com\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
    bytes.extend_from_slice(&body);
    bytes
}

fn header<'a>(request: &'a str, name: &str) -> Vec<&'a str> {
    request
        .lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
        .collect()
}

#[tokio::test]
async fn range_overrides_internal_encoding_on_each_redirect_hop() {
    for (range, explicit, expected) in [
        (false, false, "gzip, deflate"),
        (false, true, "deflate, gzip"),
        (true, false, "identity"),
        (true, true, "identity"),
    ] {
        let (port, seen) = spawn_scripted_server(vec![
            response("302 Found", "Location: /next\r\n", false),
            response("200 OK", "", false),
        ])
        .await;
        let mut request = cors_request("GET", port, vec![]);
        if explicit {
            request
                .headers
                .push(("AcCePt-EnCoDiNg".into(), "deflate".into()));
        }
        if range {
            request.headers.push(("RaNgE".into(), "bytes=0-".into()));
        }
        if explicit {
            request
                .headers
                .push(("accept-encoding".into(), "gzip".into()));
        }
        let result = test_client().send(request).await.unwrap();
        assert_eq!(result.body, "hello");
        let requests = seen.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].starts_with("GET /data "));
        assert!(requests[1].starts_with("GET /next "));
        for req in requests.iter() {
            assert_eq!(header(req, "accept-encoding"), [expected]);
        }
    }
}

#[tokio::test]
async fn internal_encoding_does_not_change_preflight() {
    let (port, seen) = spawn_scripted_server(vec![
        response("200 OK", "Access-Control-Allow-Headers: x-custom\r\nAccess-Control-Allow-Methods: GET\r\nAccess-Control-Max-Age: 60\r\n", false),
        response("200 OK", "", false),
        response("200 OK", "Access-Control-Allow-Headers: x-custom\r\nAccess-Control-Allow-Methods: GET\r\nAccess-Control-Max-Age: 60\r\n", false),
        response("200 OK", "", false),
    ]).await;
    let client = test_client();
    for explicit in [true, false] {
        let mut request = cors_request("GET", port, vec![("X-Custom".into(), "a".into())]);
        if explicit {
            request
                .headers
                .push(("AcCePt-EnCoDiNg".into(), "deflate".into()));
        }
        assert_eq!(client.send(request).await.unwrap().body, "hello");
    }
    let requests = seen.lock().unwrap();
    assert_eq!(requests.len(), 4);
    for ([options, get], encoding) in requests
        .as_chunks::<2>()
        .0
        .iter()
        .zip(["deflate", "gzip, deflate"])
    {
        assert!(options.starts_with("OPTIONS "));
        assert_eq!(header(options, "accept"), ["*/*"]);
        assert_eq!(
            header(options, "access-control-request-headers"),
            ["x-custom"]
        );
        assert_eq!(header(options, "accept-encoding"), ["gzip, deflate"]);
        assert!(get.starts_with("GET "));
        assert_eq!(header(get, "accept-encoding"), [encoding]);
    }
}

#[tokio::test]
async fn broken_gzip_prevents_redirect_and_preflight_follow_up() {
    for (method, status, extra, first) in [
        ("GET", "302 Found", "Location: /next\r\n", "GET "),
        (
            "PUT",
            "200 OK",
            "Access-Control-Allow-Methods: PUT\r\n",
            "OPTIONS ",
        ),
    ] {
        for corrupt in [false, true] {
            let (port, recorded) = spawn_scripted_server(vec![
                response(status, extra, corrupt),
                response("200 OK", "", false),
            ])
            .await;
            let request = cors_request(method, port, vec![("Range".into(), "bytes=0-".into())]);
            let result = test_client().send(request).await;
            let requests = recorded.lock().unwrap();
            assert!(requests[0].starts_with(first));
            let expected = if first == "OPTIONS " {
                "gzip, deflate"
            } else {
                "identity"
            };
            assert_eq!(header(&requests[0], "accept-encoding"), [expected]);
            if corrupt {
                assert!(matches!(result, Err(e) if e.kind == NetErrorKind::Other));
                assert_eq!(requests.len(), 1);
            } else {
                assert_eq!(result.unwrap().body, "hello");
                assert_eq!(requests.len(), 2);
                assert_eq!(header(&requests[1], "accept-encoding"), ["identity"]);
            }
        }
    }
}

#[tokio::test]
async fn invalid_gzip_prefix_prevents_redirect_and_preflight_follow_up() {
    for (method, status, first) in [("GET", "302 Found", "GET "), ("PUT", "200 OK", "OPTIONS ")] {
        let head = format!("HTTP/1.1 {status}\r\nLocation: /next\r\nAccess-Control-Allow-Origin: http://example.com\r\nAccess-Control-Allow-Methods: PUT\r\nContent-Encoding: gzip\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad");
        let (port, recorded) = spawn_scripted_server(vec![
            head.into_bytes(),
            b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
        ])
        .await;
        let response = test_client().send(cors_request(method, port, vec![])).await;
        assert!(matches!(response, Err(e) if e.kind == NetErrorKind::Other));
        let requests = recorded.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].starts_with(first));
    }
}
