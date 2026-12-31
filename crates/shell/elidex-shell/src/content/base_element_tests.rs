//! The `<base>` element that the parser made (HTML §4.2.3): when it is frozen,
//! and what the page's relative URLs take from it.

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;

use super::error_document_tests::click;
use super::iframe;
use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    build_test_content_state_with_url, eval, probe_body_attr, serve_redirected_page, settle, url,
};
use super::ContentState;
use crate::net_test_support::sent_requests;

const PAGE: &str = "https://example.com/old/p";
const X: &str = "new Request('x').url";

fn page(html: &str) -> ContentState {
    build_test_content_state_with_url(html, url(PAGE)).0
}

/// A page that the loader made, after a redirect from another directory.
fn loaded(html: &'static str) -> ContentState {
    let mut state = page("<p>before</p>");
    let requested = url("https://example.com/asked/for/p");
    state.nav_controller.push(url(PAGE));
    serve_redirected_page(&mut state, &requested, &url(PAGE), html);
    assert!(handle_navigate(
        &mut state,
        &requested,
        HistoryCursorOp::Push,
        None
    ));
    state
}

const MAKERS: [fn(&'static str) -> ContentState; 2] = [page, loaded];

/// Runs `script`, then gives the value of `expression` as a string.
fn after(state: &mut ContentState, script: &str, expression: &str) -> String {
    eval(
        &mut state.pipeline,
        &format!("{script}; document.body.setAttribute('data-r', String({expression}))"),
    );
    probe_body_attr(&state.pipeline, "data-r").unwrap()
}

#[test]
fn a_relative_base_is_frozen_against_the_url_of_the_response() {
    const HTML: &str = "<!DOCTYPE html><html><head><base href=\"b/\"></head><body></body></html>";
    for make in MAKERS {
        let mut state = make(HTML);
        assert_eq!(after(&mut state, "", X), "https://example.com/old/b/x");
        let push = "history.pushState(null, '', 'https://example.com/new/p')";
        assert_eq!(after(&mut state, push, X), "https://example.com/old/b/x");
        assert_eq!(
            after(&mut state, "", "location.href"),
            "https://example.com/new/p"
        );
    }
}

#[test]
fn the_first_base_with_an_href_counts() {
    let mut state = page(
        "<base target=_blank><template><base href=/t/></template>\
         <base href=/b/><base href=/c/><body></body>",
    );
    assert_eq!(after(&mut state, "", X), "https://example.com/b/x");
}

#[test]
fn only_a_change_of_the_href_freezes_again() {
    let mut state = page("<base id=b href=/b/><body></body>");
    let target = "var b = document.getElementById('b'); b.target = '_blank'";
    assert_eq!(after(&mut state, target, X), "https://example.com/b/x");
    let href = "b.href = 'https://other.example/dir/'";
    assert_eq!(after(&mut state, href, X), "https://other.example/dir/x");
}

#[test]
fn frames_and_inline_styles_resolve_against_a_relative_base() {
    let mut state = page(
        "<base href=/b/><body style='background-image:url(i.png)'>\
         <script>document.body.setAttribute('data-first', \
         getComputedStyle(document.body).getPropertyValue('background-image'))</script></body>",
    );
    assert_eq!(
        probe_body_attr(&state.pipeline, "data-first").as_deref(),
        Some("url(\"https://example.com/b/i.png\")")
    );
    let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    state.pipeline.network_handle = Rc::clone(&network);
    eval(
        &mut state.pipeline,
        "var f = document.createElement('iframe'); f.src = 'inner'; document.body.appendChild(f)",
    );
    iframe::rescan_iframes_by_diff(&mut state);
    assert_eq!(sent_requests(&network), ["GET https://example.com/b/inner"]);
}

#[test]
fn a_background_image_is_asked_for_once_below_a_relative_base() {
    let mut state = loaded(
        "<!DOCTYPE html><html><head><base href=\"b/\"></head>\
         <body><div style=\"height:9px;background:url(i.png)\"></div>\
         <script>getComputedStyle(document.body).color</script></body></html>",
    );
    let page = &mut state.pipeline;
    let _ = sent_requests(&page.network_handle);
    let images = page.backgrounds.as_mut().unwrap();
    while images.busy() {
        images.step(&mut page.dom, &page.network_handle);
    }
    assert_eq!(
        sent_requests(&page.network_handle),
        ["GET https://example.com/old/b/i.png"]
    );
}

#[test]
fn a_base_that_becomes_the_first_answers_with_the_present_url() {
    let push = "history.pushState(null, '', 'https://example.com/new/p')";
    let remove = "document.getElementById('a').remove()";
    let mut state = page("<base id=a href=/b/><base href=''><body></body>");
    let script = format!("{push}; {remove}");
    assert_eq!(after(&mut state, &script, X), "https://example.com/new/x");

    let mut state = page("<base id=a href=/b/><base href=https://other.example/c/><body></body>");
    assert_eq!(after(&mut state, remove, X), "https://other.example/c/x");
}

/// The value of the parse belongs to the first element while it is the first.
#[test]
fn a_base_that_was_the_first_does_not_get_its_value_back() {
    let push = "history.pushState(null, '', 'https://example.com/new/p')";
    let html = "<base id=a target=_blank><base id=b href=''><body></body>";
    for before in [
        "var a = document.getElementById('a'); a.href = 'https://example.com/other/'",
        "var a = document.createElement('base'); a.href = 'https://example.com/other/'; \
         document.head.insertBefore(a, document.head.firstChild)",
    ] {
        let mut state = page(html);
        assert_eq!(after(&mut state, before, X), "https://example.com/other/x");
        let script = format!("{push}; a.remove()");
        assert_eq!(after(&mut state, &script, X), "https://example.com/new/x");
    }
}

#[test]
fn a_page_without_a_base_follows_its_url() {
    const HTML: &str = "<!DOCTYPE html><html><head></head><body></body></html>";
    for make in MAKERS {
        let mut state = make(HTML);
        assert_eq!(after(&mut state, "", X), "https://example.com/old/x");
        let push = "history.pushState(null, '', 'https://example.com/new/p')";
        assert_eq!(after(&mut state, push, X), "https://example.com/new/x");
    }
}

#[test]
fn a_base_on_another_origin_does_not_change_the_origin() {
    let mut state = page("<base href=//other.example/b/><body></body>");
    assert_eq!(after(&mut state, "", X), "https://other.example/b/x");
    assert_eq!(
        after(&mut state, "", "location.origin"),
        "https://example.com"
    );
    let push = "function push(url) { \
        try { history.pushState(null, '', url); return location.href; } \
        catch (e) { return e.name; } }";
    assert_eq!(after(&mut state, push, "push('q')"), "SecurityError");
    assert_eq!(
        after(&mut state, push, "push('https://example.com/new/p')"),
        "https://example.com/new/p"
    );
}

/// The requests of a click on the element `t` of a page at [`PAGE`], after `script`.
fn requests_of_click(html: &str, script: &str) -> Vec<String> {
    let mut state = page(html);
    let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    state.pipeline.network_handle = Rc::clone(&network);
    eval(&mut state.pipeline, script);
    click(&mut state, "t");
    settle(&mut state);
    sent_requests(&network)
}

const BLOCK: &str = "id=t style='display:block;height:20px'";

#[test]
fn a_link_resolves_against_the_base_at_the_click() {
    let changes = "var b = document.querySelector('base'); \
        document.getElementById('t').addEventListener('click', \
        () => { b.href = 'https://other.example/d/'; })";
    for (href, script, expected) in [
        ("x", "", "GET https://example.com/b/x"),
        ("#x", "", "GET https://example.com/b/#x"),
        ("x", changes, "GET https://other.example/d/x"),
    ] {
        let html = format!("<base href=/b/><body><a {BLOCK} href='{href}'>a</a></body>");
        assert_eq!(requests_of_click(&html, script), [expected], "{href}");
    }
}

#[test]
fn a_form_resolves_its_action_against_the_base_after_the_submit_event() {
    let changes = "var b = document.querySelector('base'); \
        document.querySelector('form').addEventListener('submit', \
        () => { b.href = 'https://other.example/d/'; })";
    for (action, script, expected) in [
        ("action=x", "", "POST https://example.com/b/x"),
        ("action=x", changes, "POST https://other.example/d/x"),
        ("action=''", "", "POST https://example.com/old/p"),
        ("", "", "POST https://example.com/old/p"),
    ] {
        let html = format!(
            "<base href=/b/><body><form method=post {action}><button {BLOCK}>s</button></form></body>"
        );
        assert_eq!(requests_of_click(&html, script), [expected], "{action}");
    }
}

#[test]
fn a_script_navigation_is_resolved_once_against_the_base() {
    let mut state = page("<base href=/b/><body></body>");
    let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    state.pipeline.network_handle = Rc::clone(&network);
    eval(&mut state.pipeline, "location.href = 'c/x'");
    settle(&mut state);
    assert_eq!(sent_requests(&network), ["GET https://example.com/b/c/x"]);
}

/// The base of a document that is not loaded from a URL is there before its scripts are
/// prepared: a `src` that only the base makes a URL gives no error event.
#[test]
fn a_document_from_a_string_has_its_base_before_its_scripts() {
    let errors = |base: &str| {
        let html = format!(
            "<body><script>var n = 0; addEventListener('error', () => {{ n++; \
             document.body.setAttribute('data-n', n); }}, true)</script>{base}\
             <script src=x></script></body>"
        );
        let mut page = crate::build_pipeline_interactive(&html, "");
        let _ = page.pump_host_turn();
        probe_body_attr(&page, "data-n")
    };
    assert_eq!(errors(""), Some("1".to_owned()));
    assert_eq!(errors("<base href=https://o.test/>"), None);
}
