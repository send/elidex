//! The controls whose entries a submission sends.

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;

use super::error_document_tests::click;
use super::test_support::{build_test_content_state_with_url, eval, probe_body_attr, settle, url};
use crate::net_test_support::sent_requests;

/// HTML §4.10.22.3 step 7: the entry list is made after the `submit` event, from the
/// controls that the form owns then. They are not validated again.
#[test]
fn a_submission_sends_the_controls_after_the_submit_event() {
    let html = "<body><input name=x value=0 form=f>\
         <form id=f action=/go><input id=a name=a value=1>\
         <button id=go style='display:block;height:20px'>Go</button></form>\
         <form id=g></form></body>";
    let (mut state, _browser) =
        build_test_content_state_with_url(html, url("https://example.com/p"));
    let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    state.pipeline.network_handle = Rc::clone(&network);
    settle(&mut state);
    eval(
        &mut state.pipeline,
        "document.getElementById('f').addEventListener('submit', function() { \
            document.getElementById('a').setAttribute('form', 'g'); \
            var n = document.createElement('input'); n.name = 'n'; n.required = true; \
            n.addEventListener('invalid', function() { \
                document.body.setAttribute('data-invalid', ''); }); \
            n.setAttribute('form', 'f'); document.body.appendChild(n); })",
    );
    click(&mut state, "go");
    settle(&mut state);
    assert_eq!(probe_body_attr(&state.pipeline, "data-invalid"), None);
    assert_eq!(
        sent_requests(&network),
        ["GET https://example.com/go?x=0&n="]
    );
}
