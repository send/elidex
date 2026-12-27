//! EH-attrs-at-creation slice a: VM cells C8, C17, C18, C19, C19b, C19c,
//! C20 (i), C20 (ii) and plan cell P3 (umbrella §6.1; plan §4.2, §4.5) —
//! Window-delegating pairs. The expected values are T3's
//! (`docs/plans/2026-10-eh-attrs-t3-target-determination.md` §5.2): the target
//! is the Window when the element's node document is the active document, else
//! null, and an insertion never writes a handler.
//!
//! Every cell gets its own VM, session and DOM (`with_page`); C20 (i) and
//! C20 (ii) are separate tests so (ii) does not inherit (i)'s
//! `window.onhashchange` (plan §0.5).

#![cfg(feature = "engine")]

use super::super::test_helpers::{run, with_page};

// ---- C8: moving a <body> leaves the Window's handler alone (DOM §4.2.3 *insert* sets no handler) ----
#[test]
fn c8_moved_body_keeps_window_handler() {
    with_page(|vm| {
        let got = run(
            vm,
            "var b = document.createElement('body'); \
             el.append(b); \
             b.setAttribute('onhashchange', 'window.hit = 1'); \
             window.onhashchange = fn; \
             var p = document.createElement('div'); \
             document.body.append(p); \
             p.append(b); \
             r.push(typeof window.onhashchange === 'function', window.onhashchange !== fn);",
        );
        assert_eq!(
            got, "true,false",
            "C8: after the move window.onhashchange is still fn"
        );
    });
}

// ---- C17: DOMParser <body onhashchange>, IDL write, append ----
#[test]
fn c17_domparser_body_weh_idl_write_then_append() {
    with_page(|vm| {
        let got = run(
            vm,
            "var dd = new DOMParser().parseFromString('<body onhashchange=\"window.hit = 1\"></body>', 'text/html'); \
             var b = dd.body; \
             r.push(window.onhashchange === null); \
             b.onhashchange = fn; \
             r.push(window.onhashchange === fn); \
             el.append(b); \
             r.push(typeof window.onhashchange === 'function', window.onhashchange !== fn); \
             window.dispatchEvent(new Event('hashchange')); \
             r.push(window.hit === 1, fnRan === 0);",
        );
        // The target is null in the DOMParser document, so the IDL write sets
        // nothing, and the insertion writes nothing: `window.onhashchange` is null
        // throughout and nothing runs.
        assert_eq!(
            got, "true,false,false,true,false,true",
            "C17: the Window has no handler at any step"
        );
    });
}

// ---- C18: <body> in template contents, then into the document ----
#[test]
fn c18_template_contents_body_weh_then_append() {
    with_page(|vm| {
        let got = run(
            vm,
            "var b = document.createElement('body'); \
             var tpl = document.createElement('template'); \
             tpl.content.append(b); \
             b.setAttribute('onhashchange', 'window.hit = 1'); \
             b.onhashchange = fn; \
             r.push(window.onhashchange === fn); \
             document.body.append(b); \
             r.push(typeof window.onhashchange === 'function', window.onhashchange !== fn); \
             window.dispatchEvent(new Event('hashchange')); \
             r.push(window.hit === 1, fnRan === 0);",
        );
        // The contents' node document is inert, so the attribute change and the IDL
        // write have a null target (HTML §8.1.8.1 *determine the target of an event
        // handler* step 3), and the move out writes nothing.
        assert_eq!(
            got, "false,false,true,false,true",
            "C18: window.onhashchange stays null"
        );
    });
}

// ---- C19 (guard): an IDL write in a DOMParser document does not replace the Window's handler ----
// The attribute change in the active document wrote the Window; the setter has a
// null target in `dp`; the insertion writes nothing.
#[test]
fn c19_marked_body_weh_pair_keeps_window_handler() {
    with_page(|vm| {
        let got = run(
            vm,
            "var b = document.createElement('body'); \
             b.setAttribute('onclick', 'globalThis.a = 1'); \
             b.setAttribute('onhashchange', 'window.hit = 1'); \
             dp.body.append(b); \
             b.onhashchange = fn; \
             el.append(b); \
             r.push(typeof window.onhashchange === 'function', window.onhashchange !== fn); \
             window.dispatchEvent(new Event('hashchange')); \
             r.push(window.hit === 1);",
        );
        assert_eq!(
            got, "true,true,true",
            "C19: the Window keeps the attribute's handler"
        );
    });
}

/// C19b / C19c shape on `tag`: a marked element with a reflecting-set pair.
fn reflecting_pair_shape(tag: &str) -> String {
    format!(
        "var b = document.createElement('{tag}'); \
         b.setAttribute('onclick', 'globalThis.a = 1'); \
         b.setAttribute('onfocus', 'window.hit = 1'); \
         dp.body.append(b); \
         b.onfocus = fn; \
         el.append(b); \
         r.push(typeof b.onfocus === 'function', b.onfocus !== fn); \
         b.dispatchEvent(new Event('focus')); \
         r.push(window.hit === 1, fnRan === 0);"
    )
}

// ---- C19b: the reflecting set targets the Window ----
// The getter reads the Window's function; a non-bubbling `focus` at the element
// runs no Window handler.
#[test]
fn c19b_body_reflecting_pair_targets_window() {
    with_page(|vm| {
        let got = run(vm, &reflecting_pair_shape("body"));
        assert_eq!(
            got, "true,true,false,true",
            "C19b: the handler is the Window's"
        );
    });
}

// ---- C19c: C19b on <frameset> ----
#[test]
fn c19c_frameset_reflecting_pair_targets_window() {
    with_page(|vm| {
        let got = run(vm, &reflecting_pair_shape("frameset"));
        assert_eq!(
            got, "true,true,false,true",
            "C19c: the handler is the Window's"
        );
    });
}

// ---- C20 (i) (guard, X-W at T-a3, mixed element) ----
#[test]
fn c20_i_mixed_body_write_leaves_window_handler() {
    with_page(|vm| {
        let got = run(
            vm,
            "var b = document.createElement('body'); \
             b.setAttribute('onhashchange', 'window.hit = 1'); \
             window.onhashchange = fn; \
             b.setAttribute('onclick', 'globalThis.a = 1'); \
             r.push(window.onhashchange === fn);",
        );
        assert_eq!(got, "true", "C20 (i): window.onhashchange === fn");
    });
}

// ---- C20 (ii) (guard, mixed DOMParser element; fresh VM) ----
// The pair's target is null in the DOMParser document at the element's creation,
// and the write to `onclick` concerns that pair only.
#[test]
fn c20_ii_mixed_domparser_body_write_leaves_window_null() {
    with_page(|vm| {
        let got = run(
            vm,
            "var dd = new DOMParser().parseFromString('<body onclick=\"globalThis.a = 1\" onhashchange=\"window.hit = 1\"></body>', 'text/html'); \
             dd.body.setAttribute('onclick', 'globalThis.b = 1'); \
             r.push(window.onhashchange === null);",
        );
        assert_eq!(got, "true", "C20 (ii): window.onhashchange === null");
    });
}

// ---- P3 (red, plan §4.5): a clone-sourced <frameset onclick onhashchange> ----
#[test]
fn p3_frameset_clone_classified_by_tag_and_name() {
    with_page(|vm| {
        let got = run(
            vm,
            "var src = document.createElement('frameset'); \
             src.setAttribute('onclick', 'globalThis.a = 1'); \
             src.setAttribute('onhashchange', 'window.h = 1'); \
             var f = src.cloneNode(); \
             f.setAttribute('onclick', 'globalThis.b = 1'); \
             f.onclick = fn; \
             el.append(f); \
             r.push(f.onclick === fn); \
             f.dispatchEvent(new Event('hashchange')); \
             r.push(window.h === 1);",
        );
        // `onhashchange` on a <frameset> is the Window's, so the event at `f` runs nothing.
        assert_eq!(
            got, "true,false",
            "P3: f.onclick === fn; hashchange at f runs nothing"
        );
    });
}
