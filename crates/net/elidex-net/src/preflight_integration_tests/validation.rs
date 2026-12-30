use super::request_state::reply;
use super::*;

const ORIGIN: &str = "http://example.com";
const ALLOW: &str = "Access-Control-Allow-Methods: PUT\r\n";

#[tokio::test]
async fn request_sequence() {
    for accepted in [true, false] {
        let options = reply(
            "204 No Content",
            ORIGIN,
            &format!("{ALLOW}Access-Control-Max-Age: 60\r\n"),
        );
        let actual = reply("200 OK", ORIGIN, "");
        let second = if accepted {
            options.clone()
        } else {
            reply("403 Forbidden", ORIGIN, "")
        };
        let (port, recorded) =
            spawn_scripted_server(vec![options, actual.clone(), second, actual]).await;
        let client = test_client();
        let request = cors_request("PUT", port, vec![]);
        assert_eq!(client.send(request.clone()).await.unwrap().status, 200);
        let result = client.send(request).await;
        let expected: &[&str] = if accepted {
            assert_eq!(result.unwrap().status, 200);
            &["OPTIONS", "PUT", "OPTIONS", "PUT"]
        } else {
            assert_eq!(result.unwrap_err().kind, NetErrorKind::CorsBlocked);
            &["OPTIONS", "PUT", "OPTIONS"]
        };
        let sent = recorded.lock().unwrap();
        assert!(sent
            .iter()
            .map(|s| s.split_ascii_whitespace().next().unwrap())
            .eq(expected.iter().copied()));
    }
}

#[tokio::test]
async fn response_fields() {
    for age in [
        "",
        "0",
        "invalid",
        "60,120",
        "60\r\nAccess-Control-Max-Age: 120",
    ] {
        let field = if age.is_empty() {
            String::new()
        } else {
            format!("Access-Control-Max-Age: {age}\r\n")
        };
        let (port, recorded) = spawn_scripted_server(vec![
            reply("204 No Content", ORIGIN, &format!("{ALLOW}{field}")),
            reply("200 OK", ORIGIN, ""),
        ])
        .await;
        let response = test_client()
            .send(cors_request("PUT", port, vec![]))
            .await
            .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(recorded.lock().unwrap().len(), 2);
    }
}

#[tokio::test]
async fn response_lists() {
    for (methods, headers) in [
        ("PUT", "x-one"),
        ("PUT, bad/name", "x-one, x-two"),
        ("PUT", "x-one, x-two, bad/name"),
    ] {
        let fields = format!("Access-Control-Allow-Methods: {methods}\r\nAccess-Control-Allow-Headers: {headers}\r\nAccess-Control-Max-Age: 60\r\nAccess-Control-Max-Age: 120\r\n");
        let (port, seen) = spawn_scripted_server(vec![
            reply("204 No Content", ORIGIN, &fields),
            reply("200 OK", ORIGIN, ""),
        ])
        .await;
        let request = cors_request(
            "PUT",
            port,
            vec![("X-One".into(), "1".into()), ("X-Two".into(), "2".into())],
        );
        assert_eq!(
            test_client().send(request).await.unwrap_err().kind,
            NetErrorKind::CorsBlocked
        );
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert!(seen[0].starts_with("OPTIONS "));
    }
}

#[tokio::test]
async fn options_redirect() {
    let (target, received) =
        spawn_scripted_server(vec![reply("204 No Content", ORIGIN, ALLOW)]).await;
    let fields = format!("{ALLOW}Location: http://127.0.0.1:{target}/end\r\n");
    let (port, sent) = spawn_scripted_server(vec![
        reply("307 Temporary Redirect", ORIGIN, &fields),
        reply("200 OK", ORIGIN, ""),
    ])
    .await;
    let result = test_client().send(cors_request("PUT", port, vec![])).await;
    assert_eq!(result.unwrap_err().kind, NetErrorKind::CorsBlocked);
    assert!(received.lock().unwrap().is_empty());
    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].starts_with("OPTIONS "));
}

#[tokio::test]
async fn origin_context() {
    let (port, sent) = spawn_scripted_server(vec![reply("200 OK", ORIGIN, "")]).await;
    let mut request = cors_request("GET", port, vec![]);
    request.origin = None;
    let result = run_preflight(&test_client().transport, &request, None).await;
    assert_eq!(result.unwrap_err().kind, NetErrorKind::CorsBlocked);
    assert!(sent.lock().unwrap().is_empty());
}
