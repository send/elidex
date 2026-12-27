//! The function of an event handler attribute is compiled with LegacySemantics
//! not installed, whatever the realm has: an assignment to a name that nothing
//! binds stays a ReferenceError there, and no property appears on the Window.
//!
//! Each script writes `window.ran` first, so a test does not pass because no
//! handler was called. The error is told apart from any other by a catch
//! in the handler's body, which throws it on to be reported.

#![cfg(all(feature = "engine", feature = "compat-webapi"))]

use super::super::error::report_count::count as count_reports;
use super::super::test_helpers::{parsed_page_cell, run, with_page};

/// What `script` leaves in `r` on a page, and how many errors were reported.
fn cell(script: &str) -> (String, u32) {
    let mut out = String::new();
    let ((), reports) = count_reports(|| with_page(|vm| out = run(vm, script)));
    (out, reports)
}

/// [`cell`] on a page whose document is parsed from `body`.
fn parsed_cell(body: &str, script: &str) -> (String, u32) {
    let html = format!("<!DOCTYPE html><html><head></head>{body}</html>");
    count_reports(|| parsed_page_cell(true, &html, "globalThis.r = [];", script))
}

/// The body of a handler that runs `statement`, which writes to an undeclared
/// name. It has no double quote, so it can stand in an HTML attribute.
fn body_of(statement: &str) -> String {
    format!("window.ran = true; try {{ {statement} }} catch (e) {{ window.caught = e; throw e }}")
}

/// The handler ran, `name` was not made, and what its write threw is a
/// ReferenceError that names it: `r` is then `true,false,true`.
fn outcome(name: &str) -> String {
    format!(
        "r.push(window.ran === true, '{name}' in window,
             window.caught instanceof ReferenceError && window.caught.message.includes('{name}'));"
    )
}

fn assert_refused_in_the_handler((got, reports): (String, u32)) {
    assert_eq!((got.as_str(), reports), ("true,false,true", 1));
}

#[test]
fn a_handler_from_the_parser_keeps_the_error() {
    assert_refused_in_the_handler(parsed_cell(
        &format!(
            r#"<body><div id="d" onclick="{}"></div></body>"#,
            body_of("fromParser = 1")
        ),
        &format!(
            "document.getElementById('d').dispatchEvent(new Event('click')); {}",
            outcome("fromParser")
        ),
    ));
}

#[test]
fn a_handler_from_set_attribute_keeps_the_error() {
    assert_refused_in_the_handler(cell(&format!(
        "el.setAttribute('onclick', '{}');
         el.dispatchEvent(new Event('click')); {}",
        body_of("fromSetAttribute = 1"),
        outcome("fromSetAttribute")
    )));
}

#[test]
fn a_handler_from_inner_html_keeps_the_error() {
    assert_refused_in_the_handler(cell(&format!(
        r#"el.innerHTML = '<button onclick="{}">x</button>';
         el.firstChild.dispatchEvent(new Event('click')); {}"#,
        body_of("fromInnerHtml = 1"),
        outcome("fromInnerHtml")
    )));
}

#[test]
fn a_handler_of_a_clone_keeps_the_error() {
    assert_refused_in_the_handler(cell(&format!(
        "el.setAttribute('onclick', '{}');
         el.cloneNode(true).dispatchEvent(new Event('click')); {}",
        body_of("fromClone = 1"),
        outcome("fromClone")
    )));
}

#[test]
fn a_function_inside_a_handler_keeps_the_error() {
    assert_refused_in_the_handler(cell(&format!(
        "el.setAttribute('onclick', '{}');
         el.dispatchEvent(new Event('click')); {}",
        body_of("(function () { fromNested = 1 })()"),
        outcome("fromNested")
    )));
}

#[test]
fn a_window_handler_on_body_keeps_the_error() {
    assert_refused_in_the_handler(cell(&format!(
        "document.body.setAttribute('onhashchange', '{}');
         window.dispatchEvent(new Event('hashchange')); {}",
        body_of("fromBody = 1"),
        outcome("fromBody")
    )));
}

/// The Window's `onerror` attribute has five parameters (HTML §8.1.8.1).
#[test]
fn the_onerror_attribute_keeps_the_error() {
    let got = parsed_cell(
        r#"<body onerror="window.seen = [event, source, lineno, colno, error].join();
             try { fromAttribute = event } catch (e) { window.caught = e; throw e }"></body>"#,
        "window.dispatchEvent(new ErrorEvent('error',
             { message: 'boom', filename: 'f.js', lineno: 2, colno: 3, error: 7 }));
         r.push(window.seen, 'fromAttribute' in window,
             window.caught instanceof ReferenceError && window.caught.message.includes('fromAttribute'));",
    );
    assert_eq!(got, ("boom,f.js,2,3,7,false,true".to_string(), 1));
}

/// A handler that a script assigns is a function of that script.
#[test]
fn a_handler_that_a_script_assigns_has_the_options_of_the_script() {
    let got = cell(
        "onerror = function (message, source, lineno, colno, error) { lastMessage = message };
         window.dispatchEvent(new ErrorEvent('error', { message: 'boom' }));
         r.push(window.lastMessage);",
    );
    assert_eq!(got, ("boom".to_string(), 0));
}
