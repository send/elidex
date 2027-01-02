//! The navigation that a submitted form asks for, from a press to the network and the
//! session history.

use std::mem::discriminant;
use std::rc::Rc;

use elidex_net::broker::NetworkHandle;
use elidex_script_session::{NavigationRequest, NavigationType};

use super::activation_host::perform_form_request;
use super::document_network_tests::text_response;
use super::error_document_tests::click;
use super::navigation::HistoryCursorOp;
use super::test_support::{
    base, build_test_content_state_with_url, entity, eval, probe_body_attr, requests_wait, send,
    settle, url, Browser,
};
use super::ContentState;
use crate::ipc::BrowserToContent;
use crate::net_test_support::sent_requests;

const PAGE: &str = "https://example.com/p";

/// A page at [`PAGE`] that is loaded, and the handle that gets its requests. Its `#go` can
/// be clicked.
fn page(form: &str, kind: &str) -> (ContentState, Browser, Rc<NetworkHandle>) {
    let html = format!(
        "<body><form id=f {form}><input id=a name=a value=1>\
         <button type={kind} id=go style='display:block;height:20px'>Go</button></form></body>"
    );
    let (mut state, browser) = build_test_content_state_with_url(&html, url(PAGE));
    let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    state.pipeline.network_handle = Rc::clone(&network);
    settle(&mut state);
    (state, browser, network)
}

fn listen(state: &mut ContentState, event: &str, body: &str) {
    eval(
        &mut state.pipeline,
        &format!(
            "document.getElementById('f').addEventListener('{event}', function(e) {{ {body} }})"
        ),
    );
}

/// HTML §4.10.22.3 step 5.8.
#[test]
fn a_press_sends_the_form_unless_its_submit_event_is_canceled() {
    for (method, request) in [
        ("get", "GET https://example.com/go?a=1"),
        ("post", "POST https://example.com/go"),
    ] {
        for canceled in [false, true] {
            let form = format!("method={method} action=/go");
            let (mut state, _browser, network) = page(&form, "submit");
            let cancel = if canceled { "e.preventDefault();" } else { "" };
            let listener = format!("{cancel} window.fired = true;");
            listen(&mut state, "submit", &listener);
            click(&mut state, "go");
            if canceled {
                eval(
                    &mut state.pipeline,
                    "document.body.setAttribute('data-fired', window.fired)",
                );
                let fired = probe_body_attr(&state.pipeline, "data-fired");
                assert_eq!(fired.as_deref(), Some("true"));
                assert!(sent_requests(&network).is_empty(), "{method}");
            } else {
                assert_eq!(sent_requests(&network), [request]);
            }
            assert!(!requests_wait(&state.pipeline), "{method} {canceled}");
        }
    }
}

#[test]
fn a_post_sends_the_entries_with_their_content_type() {
    let (mut state, _browser, network) = page("method=post action=/go", "submit");
    click(&mut state, "go");
    let requests = network.drain_recorded_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(&requests[0].body[..], b"a=1");
    let content_type = requests[0]
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-type"));
    assert_eq!(
        content_type.map(|(_, value)| value.as_str()),
        Some("application/x-www-form-urlencoded")
    );
}

/// HTML §4.10.23 step 2.
#[test]
fn a_press_resets_the_form_unless_its_reset_event_is_canceled() {
    for (listener, value) in [("", "1"), ("e.preventDefault()", "typed")] {
        let (mut state, _browser, network) = page("action=/go", "reset");
        listen(&mut state, "reset", listener);
        eval(
            &mut state.pipeline,
            "document.getElementById('a').value = 'typed'",
        );
        click(&mut state, "go");
        eval(
            &mut state.pipeline,
            "document.body.setAttribute('data-value', document.getElementById('a').value)",
        );
        let shown = probe_body_attr(&state.pipeline, "data-value");
        assert_eq!(shown.as_deref(), Some(value), "{listener}");
        assert!(sent_requests(&network).is_empty());
    }
}

/// HTML §4.10.22.3 step 13: the URL of the document when the step runs.
#[test]
fn an_empty_action_is_the_url_that_a_submit_listener_pushed() {
    for (listener, request) in [
        ("", "GET https://example.com/p?a=1"),
        (
            "history.pushState(null, '', '/pushed')",
            "GET https://example.com/pushed?a=1",
        ),
    ] {
        let (mut state, _browser, network) = page("", "submit");
        listen(&mut state, "submit", listener);
        click(&mut state, "go");
        assert_eq!(sent_requests(&network), [request]);
    }
}

#[test]
fn a_form_with_a_refused_scheme_sends_and_leaves_nothing() {
    for method in ["get", "post"] {
        let form = format!("method={method} action='javascript:void(0)'");
        let (mut state, _browser, network) = page(&form, "submit");
        click(&mut state, "go");
        assert!(sent_requests(&network).is_empty(), "{method}");
        assert!(!requests_wait(&state.pipeline), "{method}");
        assert_eq!(state.pipeline.url, Some(url(PAGE)), "{method}");
    }
}

/// HTML §4.10.22.3 step 25 is decided when the form is submitted: what the document is when
/// the request is performed does not count.
#[test]
fn a_form_submitted_during_load_replaces_when_it_is_performed_after_it() {
    let [page, script] = ["/page", "/wait.js"].map(|path| base().join(path).unwrap());
    let go = base().join("/go?q=1").unwrap();
    let html = "<!DOCTYPE html><body><form action=/go><input name=q value=1>\
                <button id=b>Go</button></form><script async src='/wait.js'></script>";
    for (submitted_during_load, added) in [(true, 0), (false, 1)] {
        let (mut state, _browser) = build_test_content_state_with_url("", base());
        state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
            (page.clone(), Ok(text_response(&page, html))),
            (script.clone(), Ok(text_response(&script, ""))),
            (go.clone(), Ok(text_response(&go, "<!DOCTYPE html><body>"))),
        ]));
        send(&mut state, BrowserToContent::Navigate(page.clone()));
        // Without the answer of the async script the load does not end.
        let answers = state.pipeline.network_handle.drain_events();
        assert_eq!(answers.len(), 1);
        assert!(!is_loaded(&state));
        let length = state.nav_controller.len();
        let button = entity(&state, "b");
        if submitted_during_load {
            elidex_html_interaction::activate_button(&mut state, button);
            assert!(requests_wait(&state.pipeline));
        }

        state.pipeline.network_handle.rebuffer_events(answers);
        for _ in 0..3 {
            let _ = state.pipeline.pump_host_turn();
        }
        assert!(is_loaded(&state));
        if !submitted_during_load {
            elidex_html_interaction::activate_button(&mut state, button);
        }
        assert!(requests_wait(&state.pipeline));
        assert_eq!(state.pipeline.url.as_ref(), Some(&page));

        perform_form_request(&mut state);
        assert_eq!(state.pipeline.url.as_ref(), Some(&go));
        assert_eq!(
            state.nav_controller.len(),
            length + added,
            "{submitted_during_load}"
        );
    }
}

fn is_loaded(state: &ContentState) -> bool {
    let page = &state.pipeline;
    page.dom.is_completely_loaded(page.document)
}

/// A request that is performed while the document still has the URL of the submission gets
/// the history handling that a navigation decided at once has (HTML §7.4.2.2 step 14).
#[test]
fn a_request_performed_at_once_has_the_history_handling_of_a_direct_navigation() {
    use HistoryCursorOp::{Push, Replace};
    for document_url in ["https://example.com/p?a=1", "https://example.com/p?a=1#x"] {
        let document_url = url(document_url);
        for target in ["/p?a=1", "/p?a=1#x", "/p?a=1#y", "/p?a=2", "/go#x"] {
            let target = document_url.join(target).unwrap();
            for requested in [NavigationType::Push, NavigationType::Replace] {
                let direct = HistoryCursorOp::for_request(requested, &target, Some(&document_url));
                let request = NavigationRequest {
                    url: target.to_string(),
                    document_url: document_url.clone(),
                    nav_type: requested,
                };
                let now = Some(document_url.clone());
                let handling = elidex_navigation::script_history_handling(&request, &target, now);
                let performed = HistoryCursorOp::of_resolved(handling);
                let replaces = requested == NavigationType::Replace || target == document_url;
                let expected = if replaces { Replace } else { Push };
                let case = format!("{requested:?} {document_url} -> {target}");
                assert_eq!(discriminant(&direct), discriminant(&expected), "{case}");
                assert_eq!(discriminant(&performed), discriminant(&expected), "{case}");
            }
        }
    }
}
