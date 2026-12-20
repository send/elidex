use super::*;

// --- Cross-layer regressions (API/VM boundary) ---------------------------
//
// Case-insensitive Forms/Images, cloneNode rev_version contract,
// querySelectorAll Snapshot semantics, post-unbind silent-read.

#[test]
fn forms_uppercase_tag_seen_via_document_forms() {
    // The HTML parser lowercases tags, but the `EcsDom` creators
    // tolerate uppercase from non-parser paths. The Forms filter
    // must match `<FORM>` via `eq_ignore_ascii_case` so document.forms
    // is parser-input independent.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    let body = dom
        .first_child_with_tag(dom.first_child_with_tag(doc, "html").unwrap(), "body")
        .unwrap();
    let upper_form = dom.create_element_ownerless_fixture("FORM", Attributes::default());
    let lower_form = dom.create_element_ownerless_fixture("form", Attributes::default());
    assert!(dom.append_child(body, upper_form));
    assert!(dom.append_child(body, lower_form));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval("document.forms.length;").unwrap();
    assert!(matches!(result, JsValue::Number(n) if (n - 2.0).abs() < 1e-9));
    vm.unbind();
}

#[test]
fn get_elements_by_class_name_tokenizes_on_ascii_whitespace() {
    // The DOM §1.2 ordered set parser splits the §4.4 class-name query on
    // ASCII whitespace. U+00A0 stays in one class name. U+0020 separates two.
    let out = run("var el = document.createElement('div'); \
         el.className = 'foo\\xa0bar'; \
         document.body.appendChild(el); \
         var byNbsp = document.getElementsByClassName('foo\\xa0bar').length; \
         var byAscii = document.getElementsByClassName('foo bar').length; \
         (byNbsp === 1 && byAscii === 0) ? 'ok' : 'fail:' + byNbsp + '/' + byAscii;");
    assert_eq!(out, "ok");
}

#[test]
fn get_elements_by_tag_name_matches_uppercase_element_via_ascii_ci() {
    // Regression: pre-hoist VM walker matched ASCII case-insensitive,
    // post-hoist API stub had drifted to exact-match — silently
    // dropping `getElementsByTagName('div')` matches against
    // `EcsDom::create_element_ownerless_fixture("DIV", ...)`. WHATWG DOM §4.2.6.2
    // mandates ASCII-CI for HTML documents.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    let body = dom
        .first_child_with_tag(dom.first_child_with_tag(doc, "html").unwrap(), "body")
        .unwrap();
    let upper = dom.create_element_ownerless_fixture("DIV", Attributes::default());
    let lower = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mixed = dom.create_element_ownerless_fixture("Div", Attributes::default());
    assert!(dom.append_child(body, upper));
    assert!(dom.append_child(body, lower));
    assert!(dom.append_child(body, mixed));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm
        .eval("document.getElementsByTagName('div').length;")
        .unwrap();
    assert!(matches!(result, JsValue::Number(n) if (n - 3.0).abs() < 1e-9));
    vm.unbind();
}

#[test]
fn images_uppercase_tag_seen_via_document_images() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    let body = dom
        .first_child_with_tag(dom.first_child_with_tag(doc, "html").unwrap(), "body")
        .unwrap();
    let upper_img = dom.create_element_ownerless_fixture("IMG", Attributes::default());
    let mixed_img = dom.create_element_ownerless_fixture("Img", Attributes::default());
    assert!(dom.append_child(body, upper_img));
    assert!(dom.append_child(body, mixed_img));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval("document.images.length;").unwrap();
    assert!(matches!(result, JsValue::Number(n) if (n - 2.0).abs() < 1e-9));
    vm.unbind();
}

#[test]
fn live_collection_unchanged_by_unrelated_clone() {
    // cloning an unrelated subtree does NOT bump rev_version on a
    // live collection's root, so a cached length read stays stable.
    let out = run("var target = document.createElement('div'); \
         target.appendChild(document.createElement('span')); \
         document.body.appendChild(target); \
         var source = document.createElement('section'); \
         source.appendChild(document.createElement('span')); \
         document.body.appendChild(source); \
         var coll = target.getElementsByTagName('span'); \
         var pre = coll.length; \
         var clone = source.cloneNode(true); \
         var post = coll.length; \
         (pre === 1 && post === 1) ? 'ok' : 'fail:' + pre + '/' + post;");
    assert_eq!(out, "ok");
}

#[test]
fn live_collection_includes_appended_clone_descendants() {
    // After attaching a clone under a live-collection's root, the
    // clone's descendants surface on the next read (rev_version
    // bumped by appendChild).
    let out = run("var source = document.createElement('section'); \
         source.appendChild(document.createElement('span')); \
         document.body.appendChild(source); \
         var target = document.createElement('div'); \
         document.body.appendChild(target); \
         var coll = target.getElementsByTagName('span'); \
         var pre = coll.length; \
         target.appendChild(source.cloneNode(true)); \
         var post = coll.length; \
         (pre === 0 && post === 1) ? 'ok' : 'fail:' + pre + '/' + post;");
    assert_eq!(out, "ok");
}

#[test]
fn query_selector_all_static_after_dom_mutation() {
    // querySelectorAll returns a non-live NodeList (WHATWG §4.2.6).
    // Subsequent DOM mutations do not affect the captured snapshot.
    let out = run("var p = document.createElement('div'); \
         p.appendChild(document.createElement('span')); \
         document.body.appendChild(p); \
         var snap = p.querySelectorAll('span'); \
         var pre = snap.length; \
         p.appendChild(document.createElement('span')); \
         var post = snap.length; \
         (pre === 1 && post === 1) ? 'ok' : 'fail:' + pre + '/' + post;");
    assert_eq!(out, "ok");
}

#[test]
fn query_selector_all_indexed_access_returns_captured_entity() {
    // Snapshot indexed access should return the captured entity
    // even if the DOM has since been mutated.
    let out = run("var p = document.createElement('div'); \
         var first = document.createElement('span'); first.id = 'a'; \
         p.appendChild(first); \
         document.body.appendChild(p); \
         var snap = p.querySelectorAll('span'); \
         p.removeChild(first); \
         (snap[0] !== null && snap[0].id === 'a') ? 'ok' : 'fail';");
    assert_eq!(out, "ok");
}

#[test]
fn live_collection_construction_then_dom_mutation_visible() {
    // Mirror of `children_is_live` but targeting getElementsByClassName,
    // which runs through the same engine-independent walker as the
    // ChildNodes / ElementChildren paths.
    let out = run("var p = document.createElement('div'); \
         document.body.appendChild(p); \
         var coll = p.getElementsByClassName('hot'); \
         var pre = coll.length; \
         var hit = document.createElement('span'); hit.className = 'hot'; \
         p.appendChild(hit); \
         var post = coll.length; \
         (pre === 0 && post === 1) ? 'ok' : 'fail:' + pre + '/' + post;");
    assert_eq!(out, "ok");
}

#[test]
fn live_collection_post_unbind_silent() {
    // A wrapper retained across unbind() must read 0/null silently —
    // `dom_and_collection_states_if_bound` returns None when unbound,
    // short-circuiting reads to a safe default.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis._coll = document.getElementsByTagName('div'); \
         var p = document.createElement('div'); document.body.appendChild(p);",
    )
    .unwrap();
    let pre = vm.eval("globalThis._coll.length;").unwrap();
    assert!(matches!(pre, JsValue::Number(n) if (n - 1.0).abs() < 1e-9));
    vm.unbind();

    // Re-bind a different DOM instance with a `<div>` already in
    // place. If the retained wrapper accidentally reads from the
    // new DOM, `length` would surface 1 (not 0); a fresh DOM with
    // no matching elements would mask the bug. The mutation makes
    // the leak observable.
    let mut fresh_dom = EcsDom::new();
    let fresh_root = build_doc(&mut fresh_dom);
    let fresh_body = fresh_dom
        .first_child_with_tag(
            fresh_dom.first_child_with_tag(fresh_root, "html").unwrap(),
            "body",
        )
        .unwrap();
    let fresh_div = fresh_dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(fresh_dom.append_child(fresh_body, fresh_div));
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut fresh_dom, fresh_root);
    }
    let result = vm
        .eval("globalThis._coll === undefined ? 'gone' : (globalThis._coll.length === 0 ? 'silent' : 'leaked');")
        .unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    assert!(out == "silent" || out == "gone", "got {out}");
    vm.unbind();
}

#[test]
fn named_item_sees_both_ends_of_wide_collections() {
    let out = run_with_setup(
        r"
        var p = document.body;
        var first = p.firstChild;
        var last = p.lastChild;
        var all = p.getElementsByTagName('div');
        [p.children.namedItem('last') === last, all.namedItem('dup') === first].join(',');
    ",
        |dom, doc| {
            let html = dom.first_child_with_tag(doc, "html").unwrap();
            let body = dom.first_child_with_tag(html, "body").unwrap();
            let last = dom.create_element_ownerless_fixture("div", Attributes::default());
            dom.set_attribute(last, "id", "last");
            dom.set_attribute(last, "name", "dup");
            assert!(dom.append_child(body, last));
            let mut front = last;
            for _ in 0..10_000 {
                let element = dom.create_element_ownerless_fixture("div", Attributes::default());
                assert!(dom.insert_before(body, element, front));
                front = element;
            }
            dom.set_attribute(front, "name", "dup");
        },
    );
    assert_eq!(out, "true,true");
}

#[test]
fn options_length_shrink_adjusts_range_in_last_wide_option() {
    let out = run(r"
        var select = document.createElement('select');
        document.body.appendChild(select);
        select.options.length = 10002;
        var range = document.createRange();
        range.setStart(select.options.item(10001), 0);
        range.collapse(true);
        select.options.length = 10001;
        [range.startContainer === select, range.startOffset].join(',');
    ");
    assert_eq!(out, "true,10001");
}

#[test]
fn child_nodes_ends_track_removal_through_saved_and_fresh_lists() {
    let result = run(r"
        var p=document.body, saved=p.childNodes, log='';
        for (var i=0;i<4;i++) p.appendChild(document.createTextNode(''+i));
        while (saved.length) {
            var first=saved[0], last=p.childNodes[p.childNodes.length-1];
            if(first!==p.firstChild || last!==p.lastChild || saved.item(saved.length-1)!==last)
                throw Error('endpoints disagree');
            log+=p.removeChild(saved.length%2 ? first : last).data;
        }
        log+':'+saved[0]+':'+saved.item(0);
    ");
    assert_eq!(result, "3021:undefined:null");
}
