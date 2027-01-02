//! T3 (`docs/plans/2026-10-eh-attrs-t3-target-determination.md` §6.1): *determine
//! the target of an event handler* (WHATWG HTML §8.1.8.1), and the times at which
//! an event handler content attribute is processed, driven through real JS.
//!
//! Every cell asserts the memo's *T3 (= spec)* column. "red" cells fail before
//! T3's fix; "guard" cells pass before and after it. The ids after the kind are
//! the memo's rows. T-37 is in `tests_worker.rs`, T-E1 in `elidex-shell`.
//!
//! `el`, `fn`, `fnRan`, `dp` and `r` come from `test_helpers` (`setup_page`,
//! `PRELUDE`). Events dispatched at an element do not bubble, so a Window's
//! handler does not run for them.

#![cfg(feature = "engine")]

use super::super::test_helpers::{
    parsed_page_cell, run, with_page, with_page_and_foreign_bodies, PRELUDE,
};

/// A cell on a [`with_page`] page.
fn cell(script: &str) -> String {
    let mut out = String::new();
    with_page(|vm| out = run(vm, script));
    out
}

/// A cell on a page with the foreign `svgBody`.
fn foreign_body_cell(script: &str) -> String {
    let mut out = String::new();
    with_page_and_foreign_bodies(|vm| out = run(vm, script));
    out
}

/// A cell on a conforming document whose body holds `body`, parsed before the
/// bind, with `tpl` its `#p` template: the results of the strict and of the
/// tolerant parser.
fn page(body: &str, script: &str) -> [String; 2] {
    let html = format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>");
    let script = format!("var tpl = document.getElementById('p'); {script}");
    [true, false].map(|strict| parsed_page_cell(strict, &html, PRELUDE, &script))
}

// ==== Steps 1 to 4: class, name, active document, global ====

// ---- T-1: red (WD-5, IDL) ----
#[test]
fn t1_domparser_body_idl_write_has_null_target() {
    let got = cell(
        r"
        var dd = new DOMParser().parseFromString('<body></body>', 'text/html');
        dd.body.onhashchange = fn;
        r.push(window.onhashchange === null, dd.body.onhashchange === null);",
    );
    assert_eq!(got, "true,true", "T-1");
}

// ---- T-2: red (WD-5, attribute) ----
#[test]
fn t2_domparser_body_attribute_has_null_target() {
    let got = cell(
        r"
        var dd = new DOMParser().parseFromString('<body></body>', 'text/html');
        dd.body.setAttribute('onhashchange', 'window.hit = 1');
        window.dispatchEvent(new Event('hashchange'));
        r.push(window.onhashchange === null, window.hit === undefined);",
    );
    assert_eq!(got, "true,true", "T-2");
}

// ---- T-3: red (WD-8) ----
#[test]
fn t3_insertion_into_other_document_keeps_window_handler() {
    let got = cell(
        r"
        var b = document.createElement('body');
        b.setAttribute('onhashchange', 'window.hit = 1');
        window.onhashchange = fn;
        dp.body.append(b);
        r.push(window.onhashchange === fn);",
    );
    assert_eq!(got, "true", "T-3");
}

// ---- T-4: red (WD-4, attribute) ----
#[test]
fn t4_body_reflecting_attribute_targets_window() {
    let got = cell(
        r"
        document.body.setAttribute('onload', 'window.hit = 1');
        r.push(typeof window.onload === 'function', document.body.onload === window.onload);
        window.dispatchEvent(new Event('load'));
        r.push(window.hit === 1);",
    );
    assert_eq!(got, "true,true,true", "T-4");
}

// ---- T-5: red (WD-4, IDL through `HTMLElement.prototype`) ----
#[test]
fn t5_body_reflecting_idl_write_targets_window() {
    let got = cell(
        r"
        document.body.onfocus = fn;
        r.push(window.onfocus === fn, document.body.onfocus === fn);
        window.dispatchEvent(new Event('focus'));
        r.push(fnRan === 1);",
    );
    assert_eq!(got, "true,true,true", "T-5");
}

// ---- T-6: red (facet 3) ----
#[test]
fn t6_frameset_attribute_targets_window() {
    let got = cell(
        r"
        var f = document.createElement('frameset');
        f.setAttribute('onhashchange', 'window.hit = 1');
        window.dispatchEvent(new Event('hashchange'));
        r.push(window.hit === 1);",
    );
    assert_eq!(got, "true", "T-6");
}

// ---- T-6b: guard (facet 3, a DOMParser document) ----
#[test]
fn t6b_domparser_frameset_attribute_has_null_target() {
    let got = cell(
        r"
        var dd = new DOMParser().parseFromString('<frameset></frameset>', 'text/html');
        dd.body.setAttribute('onhashchange', 'window.hit = 1');
        r.push(window.onhashchange === null, dd.body.tagName === 'FRAMESET');",
    );
    assert_eq!(got, "true,true", "T-6b");
}

// ---- T-7: red (facets 3 and 4, IDL) ----
#[test]
fn t7_frameset_idl_write_targets_window() {
    let got = cell(
        r"
        var f = document.createElement('frameset');
        f.onload = fn;
        r.push(window.onload === fn, f.onload === fn);",
    );
    assert_eq!(got, "true,true", "T-7");
}

// ---- T-8a: guard (step 3's note) ----
#[test]
fn t8a_unconnected_body_idl_write_targets_window() {
    let got = cell(
        r"
        var b = document.createElement('body');
        b.onhashchange = fn;
        r.push(window.onhashchange === fn);",
    );
    assert_eq!(got, "true", "T-8a");
}

// ---- T-8b: red (step 3's note, reflecting set) ----
#[test]
fn t8b_unconnected_body_reflecting_attribute_targets_window() {
    let got = cell(
        r"
        var b = document.createElement('body');
        b.setAttribute('onresize', 'window.hit = 1');
        r.push(typeof window.onresize === 'function');",
    );
    assert_eq!(got, "true", "T-8b");
}

// ---- T-9: red (FN-2) ----
#[test]
fn t9_svg_body_window_name_targets_the_element() {
    let got = foreign_body_cell(
        r"
        svgBody.setAttribute('onhashchange', 'window.hit = 1');
        r.push(window.onhashchange === null);
        svgBody.dispatchEvent(new Event('hashchange'));
        r.push(window.hit === 1);",
    );
    assert_eq!(got, "true,true", "T-9");
}

// ---- T-9b: guard (FN-1; kills a tag-only class test) ----
#[test]
fn t9b_svg_body_reflecting_name_leaves_window_alone() {
    let got = foreign_body_cell(
        r"
        svgBody.setAttribute('onfocus', 'window.hit = 1');
        r.push(window.onfocus === null);",
    );
    assert_eq!(got, "true", "T-9b");
}

// ---- T-23: red (step 3's note: never connected) ----
#[test]
fn t23_never_connected_body_and_frameset_target_window() {
    let got = cell(
        r"
        var b = document.createElement('body');
        b.setAttribute('onfocus', '1');
        b.setAttribute('onhashchange', '1');
        var f = document.createElement('frameset');
        f.setAttribute('onresize', '1');
        f.setAttribute('onpopstate', '1');
        r.push(typeof window.onfocus === 'function', typeof window.onhashchange === 'function',
               typeof window.onresize === 'function', typeof window.onpopstate === 'function');",
    );
    assert_eq!(got, "true,true,true,true", "T-23");
}

// ---- T-24: red (step 3's note: disconnected) ----
#[test]
fn t24_disconnected_body_targets_window() {
    let got = cell(
        r"
        var b = document.body;
        b.remove();
        b.setAttribute('onfocus', 'window.a = 1');
        b.setAttribute('onhashchange', 'window.b = 1');
        r.push(typeof window.onfocus === 'function', typeof window.onhashchange === 'function',
               b.onfocus === window.onfocus);",
    );
    assert_eq!(got, "true,true,true", "T-24");
}

// ---- T-31: guard (SQ-3; a deactivation removes the entry) ----
#[test]
fn t31_removed_attribute_gives_up_its_listener_position() {
    let got = cell(
        r#"
        document.body.setAttribute('onresize', 'window.o += "H"');
        document.body.removeAttribute('onresize');
        window.o = '';
        window.addEventListener('resize', () => { window.o += 'L' });
        window.onresize = () => { window.o += 'F' };
        window.dispatchEvent(new Event('resize'));
        r.push(window.o);"#,
    );
    assert_eq!(got, "LF", "T-31");
}

// ---- T-32: red (SQ-4; D-T14: *get the current value of the event handler* step 3.9) ----
#[test]
fn t32_window_onerror_attribute_has_five_parameters() {
    let got = cell(
        r"
        document.body.setAttribute('onerror', 'window.got = [event, source, lineno, colno, error].join()');
        var h = window.onerror;
        r.push(h ? h.length : -1);
        if (h) {
            r.push(h.toString() === 'function onerror(event, source, lineno, colno, error) {\nwindow.got = [event, source, lineno, colno, error].join()\n}');
            h.call(window, 1, 2, 3, 4, 5);
            r.push(window.got === '1,2,3,4,5');
        }
        el.setAttribute('onerror', '1');
        r.push(el.onerror.length, el.onerror.toString() === 'function onerror(event) {\n1\n}');",
    );
    assert_eq!(got, "5,true,true,1,true", "T-32");
}

// ---- T-32b: the handler of an attribute that was never read (*the event handler processing
// algorithm* steps 5 to 7: five arguments for an ErrorEvent, one for another event) ----
#[test]
fn t32b_unread_window_onerror_attribute_runs_with_its_arguments() {
    let got = cell(
        r"
        window.a = [];
        document.body.setAttribute('onerror', 'window.a.push(arguments.length)');
        window.dispatchEvent(new ErrorEvent('error'));
        window.dispatchEvent(new Event('error'));
        r.push(window.a.join('/'));",
    );
    assert_eq!(got, "5/1", "T-32b");
}

// ---- T-48: a borrowed WindowEventHandlers accessor (Web IDL §3.7.6 Attributes) ----
#[test]
fn t48_borrowed_window_accessors_reject_other_elements() {
    let got = cell(
        r"
        window.onhashchange = fn;
        window.onmessage = fn;
        var refused = (f) => { try { f(); return false } catch (e) { return e instanceof TypeError } };
        for (var [owner, name] of [[window, 'onhashchange'], [SVGSVGElement.prototype, 'onhashchange'],
                                   [Worker.prototype, 'onmessage']]) {
            var d = Object.getOwnPropertyDescriptor(owner, name);
            for (var node of [document.body, document.createElement('frameset'), el, document]) {
                r.push(refused(() => d.get.call(node)) && refused(() => d.set.call(node, null)));
            }
        }
        r.push(window.onhashchange === fn, window.onmessage === fn);",
    );
    assert_eq!(got, ["true"; 14].join(","), "T-48");
}

// ---- T-48b: the elements that have the accessors keep them ----
#[test]
fn t48b_window_accessors_accept_their_own_elements() {
    let got = cell(
        r"
        el.innerHTML = '<svg></svg>';
        var svg = el.firstChild;
        var d = Object.getOwnPropertyDescriptor(SVGSVGElement.prototype, 'onhashchange');
        d.set.call(svg, fn);
        r.push(d.get.call(svg) === fn, window.onhashchange === null);
        var b = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(document.body), 'onhashchange');
        b.set.call(document.body, fn);
        r.push(b.get.call(document.body) === fn, window.onhashchange === fn);",
    );
    assert_eq!(got, "true,true,true,true", "T-48b");
}

// ---- T-36: red (WD-5; SQ-6's rule on a removal and on null) ----
#[test]
fn t36_domparser_body_removal_and_null_keep_window_handler() {
    let got = cell(
        r#"
        var dd = new DOMParser().parseFromString('<body onhashchange="1"></body>', 'text/html');
        window.onhashchange = fn;
        dd.body.removeAttribute('onhashchange');
        r.push(window.onhashchange === fn);
        window.onhashchange = fn;
        dd.body.onhashchange = null;
        r.push(window.onhashchange === fn);"#,
    );
    assert_eq!(got, "true,true", "T-36");
}

// ==== Insertion delivers no Window-delegating pair (D-T7) ====

// ---- T-14: red (WD-4, WD-9) ----
#[test]
fn t14_move_keeps_window_handler() {
    let got = cell(
        r"
        document.body.setAttribute('onresize', 'window.hit = 1');
        r.push(typeof window.onresize === 'function');
        window.onresize = fn;
        document.documentElement.append(document.body);
        r.push(window.onresize === fn);",
    );
    assert_eq!(got, "true,true", "T-14");
}

// ---- T-15: red (WD-6, WD-9) ----
#[test]
fn t15_domparser_body_moved_into_page_is_not_delivered() {
    let got = cell(
        r"
        var dd = new DOMParser().parseFromString('<body></body>', 'text/html');
        var b = dd.body;
        b.setAttribute('onscroll', 'window.hit = 1');
        r.push(window.onscroll === null);
        document.documentElement.append(b);
        r.push(window.onscroll === null, b.onscroll === null);",
    );
    assert_eq!(got, "true,true,true", "T-15");
}

// ---- T-15b: red (WD-13; kills the ordinary once rule for this class) ----
#[test]
fn t15b_parsed_domparser_body_moved_into_page_is_not_delivered() {
    let got = cell(
        r#"
        var dd = new DOMParser().parseFromString('<body onscroll="window.hit = 1"></body>', 'text/html');
        var b = dd.body;
        document.documentElement.append(b);
        r.push(window.onscroll === null, b.onscroll === null);"#,
    );
    assert_eq!(got, "true,true", "T-15b");
}

// ---- T-17: red (WD-6, the inert document) ----
#[test]
fn t17_template_contents_body_has_null_target() {
    let got = cell(
        r"
        var b = document.createElement('body');
        var tpl = document.createElement('template');
        tpl.content.append(b);
        b.setAttribute('onfocus', 'window.hit = 1');
        r.push(window.onfocus === null);
        document.body.append(b);
        r.push(b.onfocus === null, window.onfocus === null);",
    );
    assert_eq!(got, "true,true,true", "T-17");
}

// ---- T-18: guard (the insertion's adoption) ----
#[test]
fn t18_adopted_body_targets_window() {
    let got = cell(
        r"
        var p = document.createElement('div');
        var dd = new DOMParser().parseFromString('<body></body>', 'text/html');
        var b = dd.body;
        p.append(b);
        b.setAttribute('onhashchange', 'window.hit = 1');
        r.push(typeof window.onhashchange === 'function');",
    );
    assert_eq!(got, "true", "T-18");
}

// ---- T-30: red (SQ-2) ----
#[test]
fn t30_adopted_clone_insertion_adds_no_window_handler() {
    let got = cell(
        r#"
        var dd = new DOMParser().parseFromString('<body onafterprint="window.o += \'H\'"></body>', 'text/html');
        var b = dd.body;
        document.adoptNode(b);
        var c = b.cloneNode();
        window.o = '';
        window.addEventListener('afterprint', () => { window.o += 'L' });
        window.onafterprint = () => { window.o += 'F' };
        el.append(c);
        window.dispatchEvent(new Event('afterprint'));
        r.push(window.o);"#,
    );
    assert_eq!(got, "FL", "T-30");
}

// ==== Creation by clone (DOM §4.4 *clone a single node* step 2.6) ====

// ---- T-16: red (WD-10; SQ-8) ----
#[test]
fn t16_cloned_body_writes_window_at_creation() {
    let got = cell(
        r"
        var b = document.createElement('body');
        b.setAttribute('onfocus', 'window.hit = 1');
        window.onfocus = fn;
        var c = b.cloneNode();
        r.push(window.onfocus === fn, c.onfocus === window.onfocus);
        el.append(c);
        r.push(window.onfocus === fn);",
    );
    assert_eq!(got, "false,true,false", "T-16");
}

// ---- T-16b: red (the clone walk's order; SQ-9) ----
#[test]
fn t16b_clone_walk_visits_light_before_shadow() {
    let got = cell(
        r#"
        var h = document.createElement('div');
        h.attachShadow({mode: 'open', clonable: true}).append(document.createElement('body'));
        h.append(document.createElement('body'));
        h.shadowRoot.firstChild.setAttribute('onfocus', 'window.w = "shadow"');
        h.firstChild.setAttribute('onfocus', 'window.w = "light"');
        window.onfocus = fn;
        h.cloneNode(true);
        window.onfocus();
        r.push(window.w);"#,
    );
    assert_eq!(got, "shadow", "T-16b");
}

// ---- T-16c: red (both writers run: the internal insertion, then the creation) ----
#[test]
fn t16c_clone_child_entry_is_reused_at_creation() {
    let got = cell(
        r"
        var p = document.createElement('div');
        var b = document.createElement('body');
        b.setAttribute('onfocus', 'window.hit = 1');
        var s = document.createElement('span');
        s.setAttribute('onclick', 'window.n = (window.n || 0) + 1');
        p.append(b, s);
        window.onfocus = fn;
        var c = p.cloneNode(true);
        r.push(window.onfocus !== fn && typeof window.onfocus === 'function');
        c.firstChild.dispatchEvent(new Event('focus'));
        r.push(window.hit === undefined);
        c.lastChild.dispatchEvent(new Event('click'));
        r.push(window.n === 1);",
    );
    assert_eq!(got, "true,true,true", "T-16c");
}

// ---- T-16d: guard (WD-10 for a clone element that is not the root) ----
#[test]
fn t16d_cloned_descendant_body_writes_window() {
    let got = cell(
        r"
        var p = document.createElement('div');
        var q = document.createElement('div');
        var b = document.createElement('body');
        b.setAttribute('onhashchange', 'window.n = (window.n || 0) + 1');
        q.append(b);
        p.append(q);
        window.onhashchange = fn;
        var c = p.cloneNode(true);
        r.push(window.onhashchange !== fn && typeof window.onhashchange === 'function');
        window.dispatchEvent(new Event('hashchange'));
        r.push(window.n === 1);",
    );
    assert_eq!(got, "true,true", "T-16d");
}

// ---- T-20: red (OR-2) ----
#[test]
fn t20_clone_reads_and_runs_its_handler_before_insertion() {
    let got = cell(
        r"
        var t = document.createElement('div');
        t.setAttribute('onclick', 'globalThis.a = 1');
        var c = t.cloneNode();
        r.push(typeof c.onclick === 'function');
        c.dispatchEvent(new Event('click'));
        r.push(globalThis.a === 1);",
    );
    assert_eq!(got, "true,true", "T-20");
}

// ---- T-20b: red (WD-10, a WindowEventHandlers name) ----
#[test]
fn t20b_cloned_body_window_name_writes_window() {
    let got = cell(
        r"
        var b = document.createElement('body');
        b.setAttribute('onhashchange', 'window.hit = 1');
        window.onhashchange = fn;
        var c = b.cloneNode();
        r.push(window.onhashchange === fn);",
    );
    assert_eq!(got, "false", "T-20b");
}

// ---- T-38: red (OR-2; SQ-14) ----
#[test]
fn t38_clone_idl_write_survives_first_insertion() {
    let got = cell(
        r"
        var d = document.createElement('div');
        d.setAttribute('onclick', 'window.hit = 1');
        d.setAttribute('onfocus', '1');
        var c = d.cloneNode();
        c.onclick = fn;
        el.append(c);
        c.dispatchEvent(new Event('click'));
        r.push(fnRan === 1, window.hit === undefined);",
    );
    assert_eq!(got, "true,true", "T-38");
}

// ---- T-40: guard (SQ-23; the foreign accessors after a creation) ----
#[test]
fn t40_foreign_clone_idl_write_replaces_handler() {
    let got = cell(
        r#"
        el.innerHTML = '<svg><rect onclick="window.hit = 1"></rect></svg><math><mi onclick="window.hit = 1"></mi></math>';
        for (const e of [el.firstChild.firstChild, el.lastChild.firstChild]) {
            const c = e.cloneNode();
            c.onclick = fn;
            c.dispatchEvent(new Event('click'));
        }
        r.push(fnRan === 2, window.hit === undefined);"#,
    );
    assert_eq!(got, "true,true", "T-40");
}

// ---- T-41: guard (SQ-25; `SVGSVGElement` has the WindowEventHandlers accessors) ----
#[test]
fn t41_svg_clone_window_name_idl_write_replaces_handler() {
    let got = cell(
        r#"
        el.innerHTML = '<svg onhashchange="window.hit = 1"></svg>';
        var c = el.firstChild.cloneNode();
        c.onhashchange = fn;
        c.dispatchEvent(new Event('hashchange'));
        r.push(fnRan === 1, window.hit === undefined);"#,
    );
    assert_eq!(got, "true,true", "T-41");
}

// ==== Creation by a fragment parse (HTML §13.2.6.1 *create an element for a token* step 25) ====

// ---- T-22: red (WD-12) ----
#[test]
fn t22_fragment_parsed_body_writes_window() {
    let got = cell(
        r#"
        window.onfocus = fn;
        window.onhashchange = fn;
        document.documentElement.innerHTML = '<body onfocus="window.a = 1" onhashchange="window.b = 1">';
        r.push(typeof window.onfocus === 'function' && window.onfocus !== fn,
               typeof window.onhashchange === 'function' && window.onhashchange !== fn,
               document.body.onfocus === window.onfocus);"#,
    );
    assert_eq!(got, "true,true,true", "T-22");
}

// ---- T-22b: red (WD-12, `frameset`) ----
#[test]
fn t22b_fragment_parsed_frameset_writes_window() {
    let got = cell(
        r#"
        window.onfocus = fn;
        document.documentElement.innerHTML = '<frameset onfocus="window.a = 1" onhashchange="window.b = 1"></frameset>';
        r.push(typeof window.onfocus === 'function' && window.onfocus !== fn,
               typeof window.onhashchange === 'function');"#,
    );
    assert_eq!(got, "true,true", "T-22b");
}

// ---- T-22c: red (WD-13, WD-8) ----
#[test]
fn t22c_fragment_parse_in_domparser_document_leaves_window_alone() {
    let got = cell(
        r#"
        window.onfocus = fn;
        var dd = new DOMParser().parseFromString('<body onfocus="window.a = 1" onhashchange="window.b = 1"></body>', 'text/html');
        r.push(window.onfocus === fn, window.onhashchange === null);
        dd.documentElement.innerHTML = '<body onfocus="window.a = 1" onhashchange="window.b = 1">';
        r.push(window.onfocus === fn, window.onhashchange === null);"#,
    );
    assert_eq!(got, "true,true,true,true", "T-22c");
}

// ---- T-22d: red (SQ-1: an unconnected context; the getter) ----
#[test]
fn t22d_fragment_parsed_body_in_unconnected_context_targets_window() {
    let got = cell(
        r#"
        var h = document.createElement('html');
        h.innerHTML = '<body onfocus="void 0">';
        var b = h.lastChild;
        r.push(typeof b.onfocus === 'function', b.onfocus === window.onfocus);"#,
    );
    assert_eq!(got, "true,true", "T-22d");
}

// ---- T-25: guard (OR-3 under a shadow root; it does not detect a missed creation) ----
#[test]
fn t25_shadow_root_inner_html_handler_runs() {
    let got = cell(
        r#"
        var h = document.createElement('div');
        el.append(h);
        var s = h.attachShadow({mode: 'open'});
        s.innerHTML = '<p onclick="window.c = 1"></p>';
        s.firstChild.dispatchEvent(new Event('click'));
        r.push(window.c === 1);"#,
    );
    assert_eq!(got, "true", "T-25");
}

// ---- T-27: red (OR-5; `setHTMLUnsafe`'s declarative shadow content) ----
#[test]
fn t27_declarative_shadow_content_handler_runs() {
    let got = cell(
        r#"
        var h = document.createElement('div');
        el.append(h);
        h.setHTMLUnsafe('<div><template shadowrootmode="open"><p onclick="window.c = 1"></p></template></div>');
        h.firstChild.shadowRoot.firstChild.dispatchEvent(new Event('click'));
        r.push(window.c === 1);"#,
    );
    assert_eq!(got, "true", "T-27");
}

// ---- T-28: red (OR-6; `innerHTML`'s template contents) ----
#[test]
fn t28_fragment_template_contents_idl_write_survives_insertion() {
    let got = cell(
        r#"
        el.innerHTML = '<template><p onclick="window.c = 1" onfocus="window.d = 1"></p></template>';
        var p = el.firstChild.content.firstChild;
        r.push(p.onclick === null);
        p.onclick = fn;
        document.body.append(p);
        p.dispatchEvent(new Event('click'));
        r.push(fnRan === 1, window.c === undefined);"#,
    );
    assert_eq!(got, "true,true,true", "T-28");
}

// ---- T-29: red (§4.5 *Visit order*; SQ-10) ----
#[test]
fn t29_nested_framesets_write_window_in_creation_order() {
    let got = cell(
        r#"
        window.onfocus = fn;
        document.documentElement.innerHTML = '<frameset onfocus="window.w = 1"><frameset onfocus="window.w = 2"></frameset></frameset>';
        r.push(typeof window.onfocus === 'function' && window.onfocus !== fn);
        window.onfocus();
        r.push(window.w);"#,
    );
    assert_eq!(got, "true,2", "T-29");
}

// ---- T-39: red (FN-1, FN-7; a foreign `frameset` made by the parser; SQ-16, SQ-17, SQ-19, SQ-24) ----
#[test]
fn t39_svg_frameset_is_an_ordinary_element() {
    let got = cell(
        r#"
        el.innerHTML = '<svg><frameset onfocus="window.n = (window.n || 0) + 1" onhashchange="window.m = 1"></frameset></svg>';
        var f = el.firstChild.firstChild;
        r.push(window.onfocus === null, window.onhashchange === null);
        f.dispatchEvent(new Event('focus'));
        document.body.append(f);
        f.dispatchEvent(new Event('focus'));
        f.dispatchEvent(new Event('hashchange'));
        r.push(window.n === 2, window.m === 1);
        f.cloneNode().dispatchEvent(new Event('focus'));
        r.push(window.n === 3);
        f.onfocus = fn;
        el.append(f);
        f.dispatchEvent(new Event('focus'));
        r.push(fnRan === 1);"#,
    );
    assert_eq!(got, "true,true,true,true,true,true", "T-39");
}

// ==== Creation by DOMParser's build ====

// ---- T-26: red (OR-4; DOMParser's build) ----
#[test]
fn t26_domparser_idl_write_survives_insertion() {
    let got = cell(
        r#"
        var dd = new DOMParser().parseFromString('<p onclick="window.c = 1" onfocus="window.d = 1"></p>', 'text/html');
        var p = dd.querySelector('p');
        r.push(p.onclick === null);
        p.dispatchEvent(new Event('click'));
        r.push(window.c === undefined);
        p.onclick = fn;
        document.body.append(p);
        p.dispatchEvent(new Event('click'));
        r.push(fnRan === 1, window.c === undefined);"#,
    );
    assert_eq!(got, "true,true,true,true", "T-26");
}

// ---- T-26b: guard (D-T13's raw write) ----
#[test]
fn t26b_domparser_handler_runs_after_the_move() {
    let got = cell(
        r#"
        var dd = new DOMParser().parseFromString('<p onclick="window.c = 1" onfocus="window.d = 1"></p>', 'text/html');
        var p = dd.querySelector('p');
        document.body.append(p);
        p.dispatchEvent(new Event('click'));
        r.push(window.c === 1);"#,
    );
    assert_eq!(got, "true", "T-26b");
}

// ---- T-34: red (OR-6; DOMParser's template contents) ----
#[test]
fn t34_domparser_template_contents_idl_write_survives_insertion() {
    let got = cell(
        r#"
        var dd = new DOMParser().parseFromString('<template><p onclick="window.c = 1" onfocus="window.d = 1"></p></template>', 'text/html');
        var p = dd.querySelector('template').content.firstChild;
        p.onclick = fn;
        document.body.append(p);
        p.dispatchEvent(new Event('click'));
        r.push(fnRan === 1, window.c === undefined);"#,
    );
    assert_eq!(got, "true,true", "T-34");
}

// ==== The bind pass visits the initial document's template contents (D-T15) ====

// ---- T-42: guard (SQ-26) ----
#[test]
fn t42_bind_svg_frameset_in_contents_idl_write_survives() {
    let got = page(
        r#"<template id=p><svg><frameset onfocus="1" onclick="window.hit = 1"></frameset></svg></template>"#,
        r"
        var f = tpl.content.firstChild.firstChild;
        f.onclick = fn;
        document.body.append(f);
        f.dispatchEvent(new Event('click'));
        r.push(fnRan === 1, window.hit === undefined);",
    );
    assert_eq!(got, ["true,true"; 2], "T-42: [strict, tolerant]");
}

// ---- T-43: red (SQ-27; OR-7) ----
#[test]
fn t43_bind_contents_idl_write_survives_insertion() {
    let got = page(
        r#"<template id=p><b onfocus="1" onclick="window.hit = 1"></b></template>"#,
        r"
        var b = tpl.content.firstChild;
        b.onclick = fn;
        document.body.append(b);
        b.dispatchEvent(new Event('click'));
        r.push(fnRan === 1, window.hit === undefined);",
    );
    assert_eq!(got, ["true,true"; 2], "T-43: [strict, tolerant]");
}

// ---- T-44: red (OR-7; a nested template, and a declarative shadow tree in the contents) ----
#[test]
fn t44_bind_reaches_nested_contents_and_their_shadow_trees() {
    let got = page(
        r#"<template id=p><div><template><b onfocus="1" onclick="window.hit = 1"></b></template></div><div><template shadowrootmode="open"><b onfocus="1" onclick="window.hit = 1"></b><i onclick="window.n = 1"></i></template></div></template>"#,
        r"
        var a = tpl.content.firstChild.firstChild.content.firstChild;
        var h = tpl.content.lastChild;
        var s = h.shadowRoot.firstChild;
        var i = h.shadowRoot.lastChild;
        i.dispatchEvent(new Event('click'));
        r.push(a.onclick === null, i.onclick === null, window.n === undefined);
        a.onclick = fn;
        s.onclick = fn;
        document.body.append(a, s, h);
        for (const e of [a, s, i]) e.dispatchEvent(new Event('click'));
        r.push(fnRan === 2, window.hit === undefined, window.n === 1);",
    );
    assert_eq!(
        got, ["true,true,true,true,true,true"; 2],
        "T-44: [strict, tolerant]"
    );
}

// ---- T-45: guard (OR-7; null and silent in the contents, runs after the move, unwritten) ----
#[test]
fn t45_bind_contents_handler_is_silent_until_moved() {
    let got = page(
        r#"<template id=p><b onclick="window.n = (window.n || 0) + 1"></b></template>"#,
        r"
        var b = tpl.content.firstChild;
        r.push(b.onclick === null);
        b.dispatchEvent(new Event('click'));
        r.push(window.n === undefined);
        document.body.append(b);
        b.dispatchEvent(new Event('click'));
        r.push(window.n === 1);",
    );
    assert_eq!(got, ["true,true,true"; 2], "T-45: [strict, tolerant]");
}

// ---- T-46: red (SQ-28; the position) ----
#[test]
fn t46_bind_contents_handler_precedes_later_listeners() {
    let got = page(
        r#"<template id=p><b onclick="window.o += 'H'"></b></template>"#,
        r"
        window.o = '';
        var b = tpl.content.firstChild;
        b.addEventListener('click', () => { window.o += 'L' });
        document.body.append(b);
        b.dispatchEvent(new Event('click'));
        r.push(window.o);",
    );
    assert_eq!(got, ["HL"; 2], "T-46: [strict, tolerant]");
}

// ---- T-47: red (OR-7; adopted, not inserted) ----
#[test]
fn t47_bind_contents_handler_runs_when_adopted() {
    let got = page(
        r#"<template id=p><b onclick="window.n = (window.n || 0) + 1"></b><i onclick="window.m = 1"></i></template>"#,
        r"
        var b = tpl.content.firstChild;
        var i = tpl.content.lastChild;
        document.adoptNode(i);
        r.push(typeof i.onclick === 'function');
        document.adoptNode(tpl.content);
        r.push(typeof b.onclick === 'function');
        for (const e of [i, b]) e.dispatchEvent(new Event('click'));
        r.push(window.m === 1, window.n === 1);",
    );
    assert_eq!(got, ["true,true,true,true"; 2], "T-47: [strict, tolerant]");
}

#[test]
fn dom_parser_processes_the_html_elements_handler_only_on_the_accepted_tree() {
    for tail in ["", "</bad>"] {
        let got = cell(&format!(
            r#"
            var parsed = new DOMParser().parseFromString(
                '<!DOCTYPE html><html lang="ja" onclick="window.hit = 1"><head></head><body></body></html>{tail}',
                'text/html');
            var html = parsed.documentElement;
            r.push(html.getAttribute('lang') === 'ja', html.onclick === null);
            document.body.append(html);
            html.dispatchEvent(new Event('click'));
            r.push(window.hit === 1);
        "#
        ));
        assert_eq!(got, "true,true,true");
    }
}

#[test]
fn full_document_parse_preserves_the_bound_page_and_its_selection() {
    for tail in ["", "</bad>"] {
        let got = cell(&format!(
            r#"
            var target = document.createElement('p');
            target.id = 'same';
            target.textContent = 'hello';
            document.body.append(target);
            var range = document.createRange();
            range.setStart(target.firstChild, 1);
            range.setEnd(target.firstChild, 3);
            getSelection().addRange(range);
            var page = document.documentElement;
            var base = document.baseURI;
            var url = document.URL;
            var encoding = document.characterSet;
            var observer = new MutationObserver(function() {{}});
            observer.observe(document, {{childList:true, attributes:true, subtree:true}});
            var parsed = new DOMParser().parseFromString(
                '<!DOCTYPE html><html lang="ja"><head><base href="https://example.test/"><link rel="stylesheet" href="test.css"></head>' +
                '<body><noscript><b id="same">x</b></noscript><input value="v"><img src="i"><iframe src="f"></iframe>' +
                '<script src="s"></script><script>window.ran = 1</script></body></html>{tail}', 'text/html');
            r.push(parsed.doctype.nodeType === 10, parsed.documentElement.getAttribute('lang') === 'ja',
                parsed.getElementById('same').parentNode.tagName === 'NOSCRIPT',
                parsed.querySelector('input').value === 'v', parsed.baseURI === 'https://example.test/',
                window.ran === undefined, parsed.readyState === 'interactive',
                document.documentElement === page, document.getElementById('same') === target,
                document.baseURI === base, document.URL === url, document.characterSet === encoding,
                getSelection().toString() === 'el', observer.takeRecords().length === 0);
        "#
        ));
        assert_eq!(got, ["true"; 14].join(","));
    }
}
