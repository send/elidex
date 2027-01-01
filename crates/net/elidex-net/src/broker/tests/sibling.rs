//! The siblings of a handle that has no broker: disconnected and mock handles.

use crate::broker::NetworkHandle;

#[test]
fn the_sibling_of_a_disconnected_handle_is_disconnected() {
    let sibling = NetworkHandle::disconnected().create_sibling_handle();
    assert_eq!(sibling.client_id(), 0);
    let answer = sibling.fetch_blocking(crate::Request::default());
    assert_eq!(answer.unwrap_err(), "network process disconnected");
}

/// The answers and the logs are those of all siblings; what has arrived is the
/// handle's own.
#[cfg(feature = "test-hooks")]
#[test]
fn siblings_of_a_mock_share_its_answers_and_logs_but_not_its_arrivals() {
    use crate::broker::{NetworkToRenderer, RendererToNetwork};

    let url = |path: &str| url::Url::parse(&format!("https://example.com{path}")).unwrap();
    let get = |path: &str| crate::Request {
        method: "GET".to_owned(),
        url: url(path),
        ..Default::default()
    };
    let answer = |text: &str| Err(text.to_owned());
    let mock = NetworkHandle::mock_with_responses(vec![
        (url("/a"), answer("a")),
        (url("/b"), answer("b")),
    ]);
    let first = mock.create_sibling_handle();
    let second = first.create_sibling_handle();

    let id = first.fetch_async(get("/a"));
    assert_eq!(second.fetch_blocking(get("/b")).unwrap_err(), "b");
    // Each entry of the map answers one request, whichever handle sent it.
    assert_eq!(
        mock.fetch_blocking(get("/b")).unwrap_err(),
        "mock: no response for https://example.com/b"
    );
    assert!(mock.drain_events().is_empty());
    assert!(second.drain_events().is_empty());
    let arrived = first.drain_events();
    assert!(
        matches!(&arrived[..], [NetworkToRenderer::FetchResponse(got, Err(text))]
            if *got == id && *text == crate::broker::FetchFailure::Network("a".into())),
        "{arrived:?}"
    );

    let paths: Vec<_> = second
        .drain_recorded_requests()
        .iter()
        .map(|request| request.url.path().to_owned())
        .collect();
    assert_eq!(paths, ["/a", "/b", "/b"]);
    assert!(mock.drain_recorded_requests().is_empty());

    first.send(RendererToNetwork::WebSocketClose(1));
    second.send(RendererToNetwork::WebSocketClose(2));
    assert_eq!(
        mock.drain_recorded_outgoing(),
        ["WebSocketClose(1)", "WebSocketClose(2)"]
    );
}
