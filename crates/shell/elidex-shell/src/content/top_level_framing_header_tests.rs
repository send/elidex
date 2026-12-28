//! A top-level document has no framing check: a response whose headers refuse every
//! frame loads (HTML §7.7 step 1; CSP3 §6.4.2.1 walks the ancestors, and there are none).

use std::rc::Rc;

use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{base, build_test_content_state_with_url, test_web_storage, url};
use crate::document_activation::{prepare_url_with_handle, UrlLoadTarget};
use crate::ipc::{BrowserToContent, ContentToBrowser};
use crate::net_test_support::{
    page_with_headers, requests_of_resource_page, sent_requests, REFUSING_HEADERS, RESOURCE_PAGE,
};

fn default_viewport() -> elidex_plugin::Size {
    elidex_plugin::Size::new(
        crate::DEFAULT_VIEWPORT_WIDTH,
        crate::DEFAULT_VIEWPORT_HEIGHT,
    )
}

#[track_caller]
fn assert_loaded(pipeline: &crate::PipelineResult, page: &url::Url) {
    assert_eq!(pipeline.url.as_ref(), Some(page));
    assert!(pipeline.dom.find_by_id(pipeline.document, "x").is_some());
}

#[test]
fn first_document_of_a_tab_loads() {
    let page = url("https://example.com/page");
    let network = page_with_headers(&page, REFUSING_HEADERS, RESOURCE_PAGE);
    let (_browser, content) = crate::ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let state = super::load_initial_document(
        crate::content::BrowserChannel::new(content, Box::new(|| {})),
        Rc::clone(&network),
        std::sync::Arc::new(elidex_net::CookieJar::new()),
        test_web_storage(),
        &page,
        crate::ipc::ViewportCell::new(default_viewport()),
    )
    .expect("the document loads");
    assert_loaded(&state.pipeline, &page);
    assert_eq!(sent_requests(&network), requests_of_resource_page(&page));
}

#[test]
fn post_navigation_loads_and_keeps_its_request() {
    let page = url("https://example.com/submit");
    let content_type = (
        "Content-Type".to_owned(),
        "application/x-www-form-urlencoded".to_owned(),
    );
    let (mut state, _browser) = build_test_content_state_with_url("<p>old</p>", base());
    let network = page_with_headers(&page, REFUSING_HEADERS, RESOURCE_PAGE);
    state.pipeline.network_handle = Rc::clone(&network);
    let request = elidex_net::Request {
        method: "POST".to_owned(),
        url: page.clone(),
        headers: vec![content_type.clone()],
        body: "a=1&b=2".into(),
        ..Default::default()
    };

    assert!(handle_navigate(
        &mut state,
        &page,
        HistoryCursorOp::Push,
        Some(request)
    ));

    assert_loaded(&state.pipeline, &page);
    let requests = network.drain_recorded_requests();
    let urls: Vec<_> = requests.iter().map(|r| r.url.path()).collect();
    assert_eq!(urls, ["/submit", "/a.css", "/a.js", "/a.png"]);
    let sent = &requests[0];
    assert_eq!(sent.method, "POST");
    assert_eq!(sent.headers, [content_type]);
    assert_eq!(sent.body.as_ref(), b"a=1&b=2");
}

#[test]
fn standalone_document_loads() {
    let page = url("https://example.com/page");
    let network = page_with_headers(&page, REFUSING_HEADERS, RESOURCE_PAGE);
    let pipeline = prepare_url_with_handle(
        &page,
        default_viewport(),
        crate::DocumentActivation::new(true),
        UrlLoadTarget::TopLevel,
        Rc::clone(&network),
        std::sync::Arc::default(),
        Some(crate::content::test_support::test_web_storage()),
    )
    .expect("the page loads")
    .expect("the answer makes a document")();
    assert_loaded(&pipeline, &page);
    assert_eq!(sent_requests(&network), requests_of_resource_page(&page));
}
