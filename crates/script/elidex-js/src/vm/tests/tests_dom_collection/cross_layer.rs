use super::*;

// --- Cross-layer regressions (API/VM boundary) ---------------------------
//
// Exact HTML names in forms/images, cloneNode rev_version contract,
// querySelectorAll Snapshot semantics, post-unbind silent-read.

#[test]
fn document_forms_requires_the_exact_html_form_name() {
    // The parser normally lowercases names. An uppercase local name
    // supplied directly to ECS does not make an HTML form element.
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
    let result = vm
        .eval("document.forms.length === 1 && document.forms[0] === document.body.lastChild")
        .unwrap();
    assert!(matches!(result, JsValue::Boolean(true)));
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
fn document_images_requires_the_exact_html_img_name() {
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
    let image = dom.create_element_ownerless_fixture("img", Attributes::default());
    assert!(dom.append_child(body, image));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm
        .eval("document.images.length === 1 && document.images[0] === document.body.lastChild")
        .unwrap();
    assert!(matches!(result, JsValue::Boolean(true)));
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

#[test]
fn html_collection_dot_and_computed_reads_share_named_visibility() {
    let out = run(r"
        var p=document.createElement('div'), a=document.createElement('input'),
            b=document.createElement('b'), key='shared', list=p.children;
        a.setAttribute('name',key); b.id=key; p.append(a,b);
        var first=list.shared===a && list[key]===a;
        a.remove();
        var second=list.shared===b && list[key]===b;
        b.id='item';
        (first && second && list.shared===undefined && list[key]===undefined &&
            typeof list.item==='function' && list.namedItem('item')===b) ? 'ok' : 'fail';
    ");
    assert_eq!(out, "ok");
}

#[test]
fn conversion_children_negative_key_uses_named_property() {
    // Set the ID outside JS so the VM has not interned its spelling.
    let result = run_with_setup(
        "var list = document.body.children;
         [list[-12345] === list[0], list[-0] === list[0]].join(',');",
        |dom, doc| {
            let html = dom.first_child_with_tag(doc, "html").unwrap();
            let body = dom.first_child_with_tag(html, "body").unwrap();
            let child = dom.create_element_ownerless_fixture("span", Attributes::default());
            dom.set_attribute(child, "id", "-12345");
            assert!(dom.append_child(body, child));
        },
    );
    assert_eq!(result, "true,true");
}

#[test]
fn conversion_numeric_collection_misses_do_not_grow_the_string_pool() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    for expr in [
        "document.body.children",
        "document.body.childNodes",
        "document.body.attributes",
        "Object.create(document.body.children)",
    ] {
        let list = vm.eval(expr).unwrap();
        vm.inner.get_element(list, JsValue::Number(-1.5)).unwrap();
        let before = vm.inner.strings.len();
        for i in 0..512 {
            let key = JsValue::Number(-1_000_000_000.125 - f64::from(i));
            assert!(matches!(
                vm.inner.get_element(list, key).unwrap(),
                JsValue::Undefined
            ));
        }
        assert_eq!(vm.inner.strings.len(), before, "{expr}");
    }
    vm.unbind();
}

#[test]
fn conversion_inherited_collection_numeric_name() {
    let result = run_with_setup(
        "var list = document.body.children;
         var barrier = Object.setPrototypeOf(new Uint8Array(0), list);
         var blocked = Object.create(barrier);
         var derived = Object.create(list);
         var hidden = blocked[-1.5] === undefined;
         String(hidden && derived[-1.5] === list[0]);",
        |dom, doc| {
            let html = dom.first_child_with_tag(doc, "html").unwrap();
            let body = dom.first_child_with_tag(html, "body").unwrap();
            let child = dom.create_element_ownerless_fixture("span", Attributes::default());
            dom.set_attribute(child, "id", "-1.5");
            assert!(dom.append_child(body, child));
        },
    );
    assert_eq!(result, "true");
}
