//! Network fixtures shared by the content-mode and app-mode test modules: the pages
//! and redirect pairs of the redirect tests, and a mock [`NetworkHandle`] that answers
//! a request for the first URL of a redirect chain with an HTML document served at
//! the last one.

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;
use elidex_net::{NetClient, NetClientConfig, TransportConfig};

/// Records the initial script's view of `location.href` on `#x`.
pub(crate) const HREF_PAGE: &str = r#"<div id="x"></div><script>document.getElementById('x').setAttribute('boot', location.href);</script>"#;

/// Calls `pushState` from an initial script.
pub(crate) const PUSH_STATE_PAGE: &str =
    r#"<div id="x"></div><script>history.pushState(null, '', '/pushed');</script>"#;

fn pair(requested: &str, landed: &str) -> (url::Url, url::Url) {
    (
        url::Url::parse(requested).unwrap(),
        url::Url::parse(landed).unwrap(),
    )
}

/// `(requested, landed)` of a redirect within one origin.
pub(crate) fn same_origin_redirect() -> (url::Url, url::Url) {
    pair("https://example.com/old", "https://example.com/new")
}

/// `(requested, landed)` of a redirect to another origin.
pub(crate) fn cross_origin_redirect() -> (url::Url, url::Url) {
    pair("https://example.com/old", "https://other.example/new")
}

/// `(requested, landed)` of a redirect that changes the fragment.
pub(crate) fn fragment_redirect() -> (url::Url, url::Url) {
    pair("https://example.com/old#s", "https://example.com/new#t")
}

/// `(requested, landed)` of a redirect to a URL with a username and a password.
pub(crate) fn credentialed_redirect() -> (url::Url, url::Url) {
    pair("https://example.com/old", "https://user:pw@example.com/new")
}

/// Has an external style sheet, a script and an image, in this order.
pub(crate) const RESOURCE_PAGE: &str = r#"<link rel="stylesheet" href="/a.css"><script src="/a.js"></script><img src="/a.png"><div id="x"></div>"#;

/// Header lines that each refuse every frame.
pub(crate) const REFUSING_HEADERS: &[(&str, &str)] = &[
    ("content-security-policy", "frame-ancestors 'none'"),
    ("x-frame-options", "DENY"),
];

/// The requests for a [`RESOURCE_PAGE`] at `page` and for its resources.
pub(crate) fn requests_of_resource_page(page: &url::Url) -> Vec<String> {
    ["", "/a.css", "/a.js", "/a.png"]
        .iter()
        .map(|path| format!("GET {}", page.join(path).unwrap()))
        .collect()
}

/// Method and URL of each request `handle` got since the last call, in order.
pub(crate) fn sent_requests(handle: &NetworkHandle) -> Vec<String> {
    handle
        .drain_recorded_requests()
        .iter()
        .map(|request| format!("{} {}", request.method, request.url))
        .collect()
}

/// A mock handle that answers `url` once with an HTML document and these header
/// lines, and every other request with an error.
pub(crate) fn page_with_headers(
    url: &url::Url,
    headers: &[(&str, &str)],
    html: &'static str,
) -> Rc<NetworkHandle> {
    status_handle(200, url, headers, html)
}

/// A mock handle that answers `url` once with `status`, these header lines and `html`.
pub(crate) fn status_handle(
    status: u16,
    url: &url::Url,
    headers: &[(&str, &str)],
    html: &'static str,
) -> Rc<NetworkHandle> {
    let mut response = html_response(std::slice::from_ref(url), html);
    response.status = status;
    response.headers.extend(
        headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
    );
    Rc::new(NetworkHandle::mock_with_responses(vec![(
        url.clone(),
        Ok(response),
    )]))
}

/// A 200 HTML response at the end of a redirect chain.
fn html_response(chain: &[url::Url], html: &'static str) -> elidex_net::Response {
    elidex_net::Response {
        status: 200,
        headers: vec![("content-type".into(), "text/html".into())],
        body: html.into(),
        url: chain
            .last()
            .expect("a redirect chain has a last URL")
            .clone(),
        version: elidex_net::HttpVersion::H1,
        url_list: chain.to_vec(),
        encoded_size: None,
        status_message: std::borrow::Cow::Borrowed(&[]),
        is_redirect_tainted: false,
        checked_cors: None,
    }
}

/// A mock handle answering a request for `chain[0]` with a 200 HTML response whose
/// final `url` is the last element and whose `url_list` is `chain` — what the
/// network layer returns after following the redirects between them. A one-element
/// chain is an ordinary page; `[A, B, A]` is a chain that returns to its start.
pub(crate) fn redirected_page_handle(chain: &[url::Url], html: &'static str) -> Rc<NetworkHandle> {
    pages_handle(&[chain], html)
}

/// A mock handle that answers each of `chains` once, as [`redirected_page_handle`]
/// does for one, with the same document.
pub(crate) fn pages_handle(chains: &[&[url::Url]], html: &'static str) -> Rc<NetworkHandle> {
    let responses = chains
        .iter()
        .map(|chain| {
            let requested = chain.first().expect("a redirect chain has a first URL");
            (requested.clone(), Ok(html_response(chain, html)))
        })
        .collect();
    Rc::new(NetworkHandle::mock_with_responses(responses))
}

/// A label, the bytes of `あ` in that encoding, and their percent-encoded form.
pub(crate) const LEGACY_ENCODINGS: [(&str, &[u8], &str); 2] = [
    ("Shift_JIS", b"\x82\xa0", "%82%A0"),
    ("EUC-JP", b"\xa4\xa2", "%A4%A2"),
];

/// `html` as bytes, with `kana` for each `あ`. The rest of it is ASCII.
pub(crate) fn with_kana(html: &str, kana: &[u8]) -> Vec<u8> {
    let parts: Vec<&[u8]> = html.split('あ').map(str::as_bytes).collect();
    parts.join(kana)
}

/// A mock handle that answers `url` once with `body` and this `Content-Type`, and every
/// other request with an error.
pub(crate) fn bytes_handle(url: &url::Url, content_type: &str, body: Vec<u8>) -> Rc<NetworkHandle> {
    let mut response = html_response(std::slice::from_ref(url), "");
    response.headers[0].1 = content_type.into();
    response.body = body.into();
    Rc::new(NetworkHandle::mock_with_responses(vec![(
        url.clone(),
        Ok(response),
    )]))
}

/// A client for a real network process, which may reach local addresses or not.
pub(crate) fn client(allow_private_ips: bool) -> NetClient {
    NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            allow_private_ips,
            ..Default::default()
        },
        ..Default::default()
    })
}
