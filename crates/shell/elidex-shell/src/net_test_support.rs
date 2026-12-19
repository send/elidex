//! Network fixtures shared by the content-mode and app-mode test modules: the pages
//! and redirect pairs of the redirect tests, and a mock [`NetworkHandle`] that answers
//! a request for the first URL of a redirect chain with an HTML document served at
//! the last one.

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;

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
            let (requested, landed) = (
                chain.first().expect("a redirect chain has a first URL"),
                chain.last().expect("a redirect chain has a last URL"),
            );
            let response = elidex_net::Response {
                status: 200,
                headers: vec![("content-type".into(), "text/html".into())],
                body: html.into(),
                url: landed.clone(),
                version: elidex_net::HttpVersion::H1,
                url_list: chain.to_vec(),
                is_redirect_tainted: false,
                credentialed_network: false,
            };
            (requested.clone(), Ok(response))
        })
        .collect();
    Rc::new(NetworkHandle::mock_with_responses(responses))
}
