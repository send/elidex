use super::*;

fn with_page(run: impl FnOnce(&mut Vm, &elidex_net::broker::NetworkHandle)) {
    with_setup(None, false, run);
}

#[allow(unsafe_code)]
fn with_setup(
    setup: Option<&str>,
    rebind: bool,
    run: impl FnOnce(&mut Vm, &elidex_net::broker::NetworkHandle),
) {
    use crate::vm::test_helpers::bind_vm;
    use elidex_ecs::EcsDom;
    use elidex_script_session::SessionCore;
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let page = dom.create_document_root();
    let mut vm = Vm::new();
    vm.inner.navigation.current_url = URL.parse().unwrap();
    let response = ok_response(URL, "ok");
    let handle = std::rc::Rc::new(elidex_net::broker::NetworkHandle::mock_with_responses(
        vec![(response.url.clone(), Ok(response))],
    ));
    vm.install_network_handle(handle.clone());
    // SAFETY: session and dom outlive this binding and are accessed only through vm.
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, page) };
    if let Some(source) = setup {
        vm.eval(source).unwrap();
        if rebind {
            vm.unbind();
            // SAFETY: the same live session and DOM are exclusively borrowed again.
            unsafe { bind_vm(&mut vm, &mut session, &mut dom, page) };
        } else {
            vm.inner.collect_garbage();
        }
    }
    run(&mut vm, &handle);
    vm.unbind();
}

#[test]
fn xhr_document_post_snapshot() {
    with_page(|vm, handle| {
        assert!(eval_bool(
            vm,
            r#"
        var parser = new DOMParser(), starts = 0, error = "";
        var xml = parser.parseFromString("<root/>", "application/xml");
        var doc = parser.parseFromString("<!doctype html><!--a--><html><head></head><body><p>é&amp;😀</p><br></body></html>", "text/html");
        var x = new XMLHttpRequest();
        x.open("POST", "/resource");
        x.setRequestHeader("X-Test", "kept");
        x.onloadstart = () => { starts++; doc.body.textContent = "changed"; };
        try { x.send(xml); } catch (e) { error = e.name; }
        error === "NotSupportedError" && starts === 0 && x.readyState === 1
    "#
        ));
        assert!(handle.drain_recorded_requests().is_empty());
        vm.eval("x.send(doc)")
            .expect("HTML POST after XML rejection");
        assert!(eval_bool(
            vm,
            r#"starts === 1 && doc.body.textContent === "changed""#
        ));
        finish(vm);

        let requests = handle.drain_recorded_requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        let expected =
            "<!DOCTYPE html><!--a--><html><head></head><body><p>é&amp;😀</p><br></body></html>";
        assert_eq!(request.body.as_ref(), expected.as_bytes());
        for (key, value) in [
            ("content-type", "text/html;charset=UTF-8"),
            ("x-test", "kept"),
        ] {
            assert!(request
                .headers
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case(key) && v == value));
        }
    });
}

#[test]
fn document_limit_failure_keeps_headers_and_state() {
    with_page(|vm, handle| {
        vm.inner.xhr.document_limit = Some(47);
        assert!(eval_bool(
            vm,
            r#"
            var doc=new DOMParser().parseFromString("<p></p>", "text/html");
            doc.body.textContent="😀&";
            var x=new XMLHttpRequest(), starts=0, error="";
            x.open("POST","/resource");
            x.setRequestHeader("X-Test","kept");
            x.onloadstart=()=>starts++;
            try {x.send(doc)} catch(e) {error=e.name}
            error==="RangeError" && x.readyState===1 && starts===0
        "#
        ));
        assert!(handle.drain_recorded_requests().is_empty());
        vm.inner.xhr.document_limit = Some(48);
        vm.eval("x.send(doc)").unwrap();
        finish(vm);
        let requests = handle.drain_recorded_requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].body.as_ref(),
            "<html><head></head><body>😀&amp;</body></html>".as_bytes()
        );
        assert!(requests[0]
            .headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("x-test") && v == "kept"));
        assert!(eval_bool(vm, "starts===1"));
    });
}

#[test]
fn document_method_and_upload() {
    for (method, value, expected) in [
        ("GET", "xml", None),
        ("GET", "doc", None),
        ("HEAD", "xml", None),
        ("HEAD", "doc", None),
        ("POST", "doc.cloneNode(false)", Some("")),
        ("POST", "owner.cloneNode(false)", Some("")),
        ("POST", "owner.cloneNode(true)", Some("")),
        (
            "POST",
            "doc.cloneNode(true)",
            Some("<html><head></head><body>é</body></html>"),
        ),
        ("POST", "owner", Some("")),
    ] {
        with_page(|vm, handle| {
            vm.eval(&format!(r#"
                var parser=new DOMParser(),doc=parser.parseFromString("é","text/html"),xml=parser.parseFromString("<x/>","application/xml");
                var owner=doc.createElement("template").content.ownerDocument;
                var x=new XMLHttpRequest(), totals=[];
                x.upload.onloadstart=e=>totals.push(e.total);
                x.open("{method}","/resource");
                globalThis.sentDocument={value};
                x.send(sentDocument);
            "#)).unwrap();
            if value.starts_with("owner") {
                let sent = vm.get_global("sentDocument").unwrap();
                let node = crate::vm::test_helpers::entity_of(vm, sent);
                let dom = vm.host_data().unwrap().dom_shared();
                let mime = dom
                    .world()
                    .get::<&elidex_ecs::DocumentContentType>(node)
                    .unwrap();
                assert_eq!(mime.0.as_ref(), "application/xml", "{value}");
                assert_eq!(
                    dom.document_kind(node),
                    Some(elidex_ecs::DocumentKind::Html),
                    "{value}"
                );
            }
            finish(vm);
            let requests = handle.drain_recorded_requests();
            assert_eq!(requests.len(), 1, "{value}");
            let req = &requests[0];
            assert_eq!(
                req.body.as_ref(),
                expected.unwrap_or_default().as_bytes(),
                "{value}"
            );
            assert_eq!(req.use_cors_preflight, expected.is_some(), "{value}");
            let totals = expected.map_or_else(String::new, |body| body.len().to_string());
            assert!(
                eval_bool(vm, &format!("totals.join() === '{totals}'")),
                "{value}"
            );
        });
    }
}

#[test]
fn document_content_type() {
    for (input, expected) in [
        ("text/plain", "text/plain"),
        ("text/plain; charset=utf-8", "text/plain; charset=utf-8"),
        ("text/plain;charset=latin1", "text/plain;charset=UTF-8"),
        ("bad;charset=latin1", "bad;charset=latin1"),
    ] {
        with_page(|vm, handle| {
            vm.eval(&format!(
                r#"
                var doc=new DOMParser().parseFromString("é","text/html"),x=new XMLHttpRequest();
                x.open("POST","/resource");
                x.setRequestHeader("Content-Type","{input}");
                x.send(doc);
            "#
            ))
            .unwrap();
            finish(vm);
            let requests = handle.drain_recorded_requests();
            assert_eq!(requests.len(), 1);
            assert!(!requests[0].use_cors_preflight);
            assert!(
                requests[0]
                    .headers
                    .iter()
                    .any(|(k, v)| k.eq_ignore_ascii_case("content-type") && v == expected),
                "{input}"
            );
        });
    }
}

#[test]
fn retained_document_kind_across_gc_and_rebind() {
    for rebind in [false, true] {
        for child in [false, true] {
            let setup = format!(
                r#"
                function keep(mime) {{
                    let doc=new DOMParser().parseFromString("<p>ok</p>",mime);
                    return {child} ? doc.createElement("div") : doc;
                }}
                var h=keep("text/html"), z=keep("application/xml");
            "#
            );
            with_setup(Some(&setup), rebind, |vm, handle| {
                assert!(eval_bool(
                    vm,
                    r#"
                    var html=h.ownerDocument||h,xml=z.ownerDocument||z;
                    var x=new XMLHttpRequest(),error="";
                    x.open("POST","/resource");
                    try {x.send(xml.cloneNode(true))} catch(e) {error=e.name}
                    error==="NotSupportedError" && html.documentElement.ownerDocument===html
                "#
                ));
                vm.eval("x.send(html)").unwrap();
                finish(vm);
                let reqs = handle.drain_recorded_requests();
                assert_eq!(reqs.len(), 1);
                assert_eq!(
                    reqs[0].body.as_ref(),
                    b"<html><head></head><body><p>ok</p></body></html>"
                );
            });
        }
    }
}

#[test]
fn document_state_and_reopen_during_loadstart() {
    with_page(|vm, handle| {
        assert!(eval_bool(
            vm,
            r#"
            var x=new XMLHttpRequest(), doc=new DOMParser().parseFromString("one","text/html"),error="";
            try {x.send(doc)} catch(e) {error=e.name}
            x.open("POST","/resource");
            x.onloadstart=()=>{ doc.body.textContent='two'; x.onloadstart=null; x.open("POST","/resource"); };
            x.send(doc);
            error==="InvalidStateError" && x.readyState===1
        "#
        ));
        assert!(handle.drain_recorded_requests().is_empty());
        vm.eval("x.send(doc)").unwrap();
        finish(vm);
        let requests = handle.drain_recorded_requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].body.as_ref(),
            b"<html><head></head><body>two</body></html>"
        );
    });
}

#[test]
fn document_template_and_shadow() {
    with_page(|vm, handle| {
        vm.eval(r#"
            var doc=new DOMParser().parseFromString("<!doctype html><body><div><template><br></template></div>","text/html");
            doc.body.firstChild.attachShadow({mode:"open",serializable:true}).textContent="hidden";
            var x=new XMLHttpRequest();
            x.open("POST","/resource"); x.send(doc);
        "#).unwrap();
        finish(vm);
        let requests = handle.drain_recorded_requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].body.as_ref(),b"<!DOCTYPE html><html><head></head><body><div><template><br></template></div></body></html>");
    });
}

#[test]
fn document_noscript_uses_the_text_parents_document() {
    for (source, expected) in [
        ("document", "<noscript><b>&</noscript>"),
        (
            "new DOMParser().parseFromString('', 'text/html')",
            "<html><head></head><body><noscript>&lt;b&gt;&amp;</noscript></body></html>",
        ),
    ] {
        with_page(|vm, handle| {
            vm.eval(&format!(
                r#"
                var doc={source}, n=doc.createElement("noscript");
                n.textContent="<b>&";
                (doc.body || doc).appendChild(n);
                var x=new XMLHttpRequest();
                x.open("POST","/resource");
                x.send(doc);
            "#
            ))
            .unwrap();
            finish(vm);
            let requests = handle.drain_recorded_requests();
            assert_eq!(requests.len(), 1);
            assert_eq!(requests[0].body.as_ref(), expected.as_bytes(), "{source}");
        });
    }
}

#[test]
fn document_cross_origin_listener_flag_and_network_failure() {
    for listening in [false, true] {
        with_page(|vm, handle| {
            // The mock has no response at this URL. Inspect the request at
            // the broker boundary before the asynchronous error is delivered.
            vm.eval(&format!(
                r#"
                var doc=new DOMParser().parseFromString("é","text/html");
                var x=new XMLHttpRequest(), events=[], totals=[];
                x.open("POST","http://elsewhere.example/item");
                x.onerror=()=>events.push("error");
                x.onloadend=()=>events.push("end");
                if ({listening}) x.upload.onloadstart=e=>totals.push(e.total);
                x.send(doc);
            "#
            ))
            .unwrap();
            let requests = handle.drain_recorded_requests();
            assert_eq!(requests.len(), 1);
            let req = &requests[0];
            assert_eq!(req.use_cors_preflight, listening);
            assert_eq!(
                req.body.as_ref(),
                "<html><head></head><body>é</body></html>".as_bytes()
            );
            finish(vm);
            assert!(eval_bool(vm, "events.join()==='error,end' && x.status===0"));
            let expected = if listening {
                req.body.len().to_string()
            } else {
                String::new()
            };
            assert!(eval_bool(vm, &format!("totals.join()==='{expected}'")));
        });
    }
}

#[test]
fn document_upload_counts_utf8_across_text_nodes() {
    with_page(|vm, handle| {
        vm.eval(
            r#"
            var doc=new DOMParser().parseFromString("", "text/html");
            doc.body.appendChild(doc.createTextNode("\uD83D"));
            doc.body.appendChild(doc.createTextNode("\uDE00"));
            doc.body.appendChild(doc.createTextNode("\uD800"));
            var x=new XMLHttpRequest(), totals=[];
            x.upload.onloadstart=e=>totals.push(e.total);
            x.open("POST","/resource");
            x.send(doc);
        "#,
        )
        .unwrap();
        finish(vm);
        let requests = handle.drain_recorded_requests();
        assert_eq!(requests.len(), 1);
        let expected = "<html><head></head><body>😀�</body></html>".as_bytes();
        assert_eq!(requests[0].body.as_ref(), expected);
        assert!(eval_bool(
            vm,
            &format!("totals.length===1 && totals[0]==={}", expected.len())
        ));
    });
}
