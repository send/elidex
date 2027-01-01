//! A press whose submission or navigation replaces the document acts on the document that it
//! was made in, and on no other.

use std::rc::Rc;
use std::sync::Arc;

use elidex_net::broker::NetworkHandle;

use super::error_document_tests::click;
use super::focus::set_focus;
use super::test_support::{
    build_test_content_state_with_url, drain_browser, entity, eval, event_log, sent, settle, url,
    user_key, Browser,
};
use super::ContentState;
use crate::net_test_support::{redirected_page_handle, sent_requests, status_handle};

const AT: &str = "https://example.com/p";

/// Logs the events of the whole page in the attribute `data-log` of the body.
macro_rules! page {
    ($body:literal) => {
        concat!(
            "<body><input type=checkbox id=c>",
            $body,
            "<script>var log = [];\
             ['click', 'input', 'change', 'focusin'].forEach(function(t) {\
                 document.addEventListener(t, function(e) { log.push(t + ' ' + e.target.id);\
                     document.body.setAttribute('data-log', log.join()); }, true); });</script>\
             </body>"
        )
    };
}

const IN_A_LABEL: &str = page!(
    "<form action=/go><label for=c><button id=go name=s value=1 \
     style='display:block;height:20px'>Go</button></label></form>"
);
const IN_A_LINK: &str = page!(
    "<form action=/go><a id=l href=/other><button id=go name=s value=1 \
     style='display:block;height:20px'>Go</button></a></form>"
);
const POST_IN_BOTH: &str = page!(
    "<form action=/go method=post><a id=l href=/other><label for=c><button id=go name=s value=1 \
     style='display:block;height:20px'>Go</button></label></a></form>"
);
const FIELD_IN_BOTH: &str = page!(
    "<form action=/go><a id=l href=/other><label for=c>\
     <input id=go name=s value=1></label></a></form>"
);

/// The page `html`, and a network that answers the submission with the same markup, so that
/// the elements of the two documents have the same numbers.
fn page(html: &'static str, answers: &str) -> (ContentState, Browser, Rc<NetworkHandle>) {
    let (mut state, browser) = build_test_content_state_with_url(html, url(AT));
    let network = redirected_page_handle(&[url(answers)], html);
    state.pipeline.network_handle = Rc::clone(&network);
    settle(&mut state);
    (state, browser, network)
}

fn checked(state: &ContentState) -> bool {
    elidex_form::is_checked(&state.pipeline.dom, entity(state, "c"))
}

/// Press the element `go` and expect that the submission replaces the document and that the
/// new one gets nothing of the press.
fn expect_no_effect(
    html: &'static str,
    answers: &str,
    request: &str,
    press: fn(&mut ContentState),
) {
    let (mut state, _browser, network) = page(html, answers);
    let (button, document) = (
        entity(&state, "go"),
        state.pipeline.scoped(entity(&state, "go")),
    );
    press(&mut state);
    assert_eq!(state.pipeline.resolve(document), None, "{html}");
    assert_eq!(entity(&state, "go"), button, "{html}");
    settle(&mut state);
    assert_eq!(event_log(&state.pipeline), "", "{html}");
    assert!(!checked(&state), "{html}");
    assert_eq!(sent_requests(&network), [request], "{html}");
}

fn press_by_mouse(state: &mut ContentState) {
    click(state, "go");
}

fn press_key(state: &mut ContentState, key: &str) {
    let target = entity(state, "go");
    set_focus(&mut state.pipeline, target);
    user_key(state, key);
}

/// HTML §4.10.22.3: the navigation of the form replaces the document. The label and the link
/// around the button were of the old one.
#[test]
fn a_press_does_nothing_in_the_document_that_replaces_its_own() {
    let get = (
        "https://example.com/go?s=1",
        "GET https://example.com/go?s=1",
    );
    let post = ("https://example.com/go", "POST https://example.com/go");
    for (html, (answers, request)) in [(IN_A_LABEL, get), (IN_A_LINK, get), (POST_IN_BOTH, post)] {
        expect_no_effect(html, answers, request, press_by_mouse);
        expect_no_effect(html, answers, request, |state| press_key(state, " "));
    }
    expect_no_effect(FIELD_IN_BOTH, get.0, get.1, |state| {
        press_key(state, "Enter");
    });
}

/// The navigation sends the picture of the new document, and the end of the turn the one that
/// its update made.
#[test]
fn the_turn_ends_with_the_picture_of_the_new_document() {
    let (mut state, browser, _network) = page(IN_A_LABEL, "https://example.com/go?s=1");
    drain_browser(&browser);
    click(&mut state, "go");
    let pages: Vec<_> = sent(&browser).into_iter().filter_map(|p| p.page).collect();
    assert_eq!(pages.len(), 2);
    assert!(Arc::ptr_eq(&pages[1], &state.pipeline.display_list));
}

/// An answer with status 204 replaces nothing (HTML §7.4.5 step 5.6): the label and the link
/// around the button act.
#[test]
fn a_submission_that_replaces_no_document_leaves_the_label_and_the_link() {
    let (mut state, _browser, _) = page(POST_IN_BOTH, AT);
    let network = status_handle(204, &url("https://example.com/go"), &[], "");
    state.pipeline.network_handle = Rc::clone(&network);
    let document = state.pipeline.scoped(entity(&state, "go"));
    click(&mut state, "go");
    assert_eq!(
        sent_requests(&network),
        [
            "POST https://example.com/go",
            "GET https://example.com/other"
        ]
    );
    // No answer came for the link: an error document is there now.
    assert_eq!(state.pipeline.resolve(document), None);
    let (mut state, _browser, _) = page(IN_A_LABEL, AT);
    state.pipeline.network_handle = status_handle(204, &url("https://example.com/go?s=1"), &[], "");
    click(&mut state, "go");
    assert!(checked(&state));
}

/// The navigation that a listener asks for is the one of the turn, not the one of the link.
#[test]
fn a_listener_of_a_link_that_navigates_wins_over_the_link() {
    let (mut state, _browser, network) = page(
        page!("<a id=l href=/other style='display:block;height:20px'>L</a>"),
        "https://example.com/mine",
    );
    eval(
        &mut state.pipeline,
        "document.getElementById('l').addEventListener('click', function() { \
            location.href = '/mine'; })",
    );
    click(&mut state, "l");
    settle(&mut state);
    assert_eq!(sent_requests(&network), ["GET https://example.com/mine"]);
}

/// What the scripts of the new document ask for while it loads runs in the same turn.
#[test]
fn a_navigation_of_the_new_document_runs_at_the_end_of_the_press() {
    let (mut state, _browser) = build_test_content_state_with_url(IN_A_LABEL, url(AT));
    let network = redirected_page_handle(
        &[url("https://example.com/go?s=1")],
        "<body><script>location.href = '/next';</script></body>",
    );
    state.pipeline.network_handle = Rc::clone(&network);
    settle(&mut state);
    click(&mut state, "go");
    assert_eq!(
        sent_requests(&network),
        [
            "GET https://example.com/go?s=1",
            "GET https://example.com/next"
        ]
    );
}
