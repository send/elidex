//! What script asks of the owner of its navigable waits on the document until the phase of
//! the turn that takes it.

use std::rc::Rc;

use elidex_navigation::DrainCoordinator;
use elidex_script_session::{take_script_request, take_window_opens, HostDriver};

use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, drain_browser, eval, eval_request, requests_wait,
    serve_page, url,
};
use super::window_open_tests::drain_open_new_tabs;
use crate::net_test_support::sent_requests;
use crate::PipelineResult;

/// Takes one kind of work and says how many there were.
type Take = fn(&mut PipelineResult) -> usize;

/// The question of the drain loop is true for each kind of work alone. Asking takes
/// nothing, and the take of that kind makes it false.
#[test]
fn work_of_each_kind_is_staged_until_it_is_taken() {
    let navigation: Take =
        |page| usize::from(take_script_request(&mut page.dom, page.document).is_some());
    let opens: Take = |page| take_window_opens(&mut page.dom, page.document).len();
    let history: Take = |page| page.runtime.take_pending_history().len();
    for (script, take) in [
        ("location.assign('/x')", navigation),
        ("location.reload()", navigation),
        ("window.open('/x', '_self')", navigation),
        ("window.open('/x')", opens),
        ("window.open('/x', 'name')", opens),
        ("history.pushState(null, '', '/x')", history),
        ("history.back()", history),
    ] {
        let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", base());
        let page = &mut state.pipeline;
        assert!(!page.has_staged_navigation_work(), "{script}");
        eval(page, script);
        assert!(page.has_staged_navigation_work(), "{script}");
        assert!(page.has_staged_navigation_work(), "{script}: asked again");
        assert_eq!(take(page), 1, "{script}");
        assert!(!page.has_staged_navigation_work(), "{script}: taken");
    }
}

/// A request goes with the document that made it. The owner finds only those of the
/// document that is there.
#[test]
fn a_new_document_has_only_its_own_requests() {
    let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", base());
    eval_request(
        &mut state.pipeline,
        "window.open('/tab-of-old'); location.assign('/of-old')",
    );
    let old = state.pipeline.generation;

    let next = url("https://example.com/next");
    serve_page(&mut state, &next, "<p>next</p>");
    assert!(handle_navigate(
        &mut state,
        &next,
        HistoryCursorOp::Push,
        None
    ));
    assert_ne!(state.pipeline.generation, old);
    assert_eq!(state.pipeline.url.as_ref(), Some(&next));
    assert!(!requests_wait(&state.pipeline));

    eval_request(&mut state.pipeline, "location.assign('/of-new')");
    let page = &mut state.pipeline;
    assert!(take_window_opens(&mut page.dom, page.document).is_empty());
    let asked = take_script_request(&mut page.dom, page.document).expect("a navigation");
    assert_eq!(asked.url, "https://example.com/of-new");
    assert!(!requests_wait(page));
}

/// A listener asks for a navigation and then for a window. The step that hands on the
/// opens leaves the navigation, which the navigation phase performs.
#[test]
fn an_open_is_handed_on_while_the_navigation_before_it_waits() {
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", base());
    let next = url("https://example.com/next");
    serve_page(&mut state, &next, "<p>next</p>");
    let network = Rc::clone(&state.pipeline.network_handle);
    eval_request(
        &mut state.pipeline,
        "addEventListener('go', () => { location.assign('/next'); window.open('/tab'); }); \
         dispatchEvent(new Event('go'));",
    );
    drain_browser(&browser);

    state.hand_on_requests();
    assert_eq!(
        drain_open_new_tabs(&browser),
        [url("https://example.com/tab")]
    );
    assert!(sent_requests(&network).is_empty());
    assert!(requests_wait(&state.pipeline), "the navigation waits");

    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert_eq!(sent_requests(&network), ["GET https://example.com/next"]);
    assert_eq!(state.pipeline.url.as_ref(), Some(&next));
    assert!(drain_open_new_tabs(&browser).is_empty());
    assert!(!requests_wait(&state.pipeline));
}
