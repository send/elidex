//! App mode: a top-level document has no framing check (HTML §7.7 step 1).

use super::test_support::{app_at, base, url};
use crate::net_test_support::{
    page_with_headers, requests_of_resource_page, sent_requests, REFUSING_HEADERS, RESOURCE_PAGE,
};

#[test]
fn top_level_navigation_loads_a_document_that_refuses_framing() {
    let target = url("https://example.com/next");
    let mut app = app_at("<p>old</p>", base());
    let network = page_with_headers(&target, REFUSING_HEADERS, RESOURCE_PAGE);
    app.interactive.as_mut().unwrap().pipeline.network_handle = network.clone();

    assert_eq!(
        app.navigate_to_history_url(&target, None).as_ref(),
        Some(&target)
    );

    let pipeline = &app.interactive.as_ref().unwrap().pipeline;
    assert_eq!(pipeline.url.as_ref(), Some(&target));
    assert!(pipeline.dom.find_by_id(pipeline.document, "x").is_some());
    assert_eq!(sent_requests(&network), requests_of_resource_page(&target));
}
