//! Network fixture shared by the content-mode and app-mode test modules: a mock
//! [`NetworkHandle`] that answers a request for the first URL of a redirect chain
//! with an HTML document served at the last one.

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;

/// A mock handle answering a request for `chain[0]` with a 200 HTML response whose
/// final `url` is the last element and whose `url_list` is `chain` — what the
/// network layer returns after following the redirects between them. A one-element
/// chain is an ordinary page; `[A, B, A]` is a chain that returns to its start.
pub(crate) fn redirected_page_handle(chain: &[url::Url], html: &'static str) -> Rc<NetworkHandle> {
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
    Rc::new(NetworkHandle::mock_with_responses(vec![(
        requested.clone(),
        Ok(response),
    )]))
}
