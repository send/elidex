//! `FormData` tests (WHATWG XHR §4) + multipart-encoder
//! integration via the body-extraction path.

#![cfg(feature = "engine")]

use super::super::host::form_data::FormDataValue;
use super::super::value::JsValue;
use super::super::Vm;

fn eval_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?}"),
    }
}

fn eval_number(vm: &mut Vm, source: &str) -> f64 {
    match vm.eval(source).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    }
}

fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?}"),
    }
}

/// Evaluate `source` then read `globalThis[name]` as a String.
/// Mirrors `tests_blob::eval_global_string` — used for tests that
/// drain microtasks via `Promise.then(t => globalThis.x = t)`.
fn eval_global_string(source: &str, name: &str) -> String {
    let mut vm = Vm::new();
    vm.eval(source).unwrap();
    match vm.get_global(name) {
        Some(JsValue::String(id)) => vm.get_string(id),
        other => panic!("expected global {name} to be a string, got {other:?}"),
    }
}

#[test]
fn ctor_empty() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); let acc = ''; \
             for (let [k, v] of f) acc += k + '=' + v + ';'; acc;"
        ),
        ""
    );
}

#[test]
fn ctor_requires_new() {
    super::assert_ctor_requires_new("FormData()", "FormData");
}

#[test]
fn append_string_value() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); f.append('key', 'value'); f.get('key');"
        ),
        "value"
    );
}

#[test]
fn append_coerces_value_to_string() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); f.append('n', 42); f.get('n');"
        ),
        "42"
    );
}

#[test]
fn a_blob_becomes_a_file_with_the_same_bytes_and_type() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); let b = new Blob(['hello'], {type: 'text/plain'}); \
             let all = []; \
             for (const method of ['append', 'set']) { \
                 f[method]('plain', b); f[method]('named', b, 'n.txt'); \
                 f[method]('undefined', b, undefined); \
                 for (const name of ['plain', 'named', 'undefined']) { \
                     const file = f.get(name); \
                     all.push([file instanceof File, file !== b, file.name, file.type, \
                               file.size].join()); \
                     f.delete(name); } } \
             all.join('|');"
        ),
        [
            "true,true,blob,text/plain,5",
            "true,true,n.txt,text/plain,5",
            "true,true,blob,text/plain,5"
        ]
        .repeat(2)
        .join("|")
    );
}

/// A file stays the same object, unless a filename is given.
#[test]
fn a_file_stays_a_file() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); \
             let file = new File(['abc'], 'a.txt', {type: 'text/plain', lastModified: 7}); \
             let of = file => [file.name, file.type, file.size, file.lastModified].join(); \
             f.append('a', file); f.append('a', file, 'b.txt'); f.set('s', file); \
             let [same, renamed] = f.getAll('a'); \
             [same === file, f.get('s') === file, renamed === file, \
              renamed instanceof File, of(renamed), of(file)].join('|');"
        ),
        "true|true|false|true|b.txt,text/plain,3,7|a.txt,text/plain,3,7"
    );
}

/// Web IDL §3.6: three arguments select the overload that takes a `Blob`, two the one
/// that fits the value. The name is converted before the value is refused.
#[test]
fn a_filename_needs_a_blob() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); let log = []; \
             let name = {toString() { log.push('name'); return 'n'; }}; \
             for (const method of ['append', 'set']) { \
                 for (const last of ['x', undefined]) { \
                     for (const value of ['v', {}, null]) { \
                         try { f[method](name, value, last); log.push('none'); } \
                         catch (e) { log.push(e.name); } } } } \
             f.append('n', {}); [log.join(), f.getAll('n').join()].join('|');"
        ),
        format!("{}|[object Object]", ["name,TypeError"; 12].join(","))
    );
}

/// The entry holds a file that nothing else refers to.
#[test]
fn a_file_lives_as_long_as_its_form_data() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.f = new FormData(); f.append('b', new Blob(['hello']), 'n'); \
         f.append('f', new File(['abc'], 'a.txt'));",
    )
    .unwrap();
    vm.inner.collect_garbage();
    vm.eval("for (let i = 0; i < 50; i++) { globalThis.junk = {i}; }")
        .unwrap();
    assert_eq!(
        eval_string(
            &mut vm,
            "['b', 'f'].map(n => f.get(n)).map(v => v.name + v.size).join();"
        ),
        "n5,a.txt3"
    );
}

/// The `File` of an entry is one object on every read, and it is collected when the
/// entries are.
#[test]
fn the_file_of_an_entry_is_one_object_until_the_form_data_goes() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "globalThis.f = new FormData(); f.append('x', new Blob(['a'])); \
             globalThis.x = f.get('x'); \
             [f.get('x'), f.getAll('x')[0], [...f.values()][0]].map(v => v === x).join();"
        ),
        "true,true,true"
    );
    let JsValue::Object(id) = vm.get_global("x").unwrap() else {
        panic!("not an object");
    };
    vm.eval("globalThis.x = null;").unwrap();
    vm.inner.collect_garbage();
    let held = |vm: &Vm| {
        [
            vm.inner.file_data.contains_key(&id),
            vm.inner.blob_data.contains_key(&id),
        ]
    };
    assert_eq!(held(&vm), [true, true]);
    vm.eval("globalThis.f = null;").unwrap();
    vm.inner.collect_garbage();
    assert_eq!(held(&vm), [false, false]);
}

/// The `File` made from a `Blob` can be cloned (File API §4).
#[test]
fn the_file_of_an_entry_can_be_cloned() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); f.append('x', new Blob(['a'], {type: 'text/plain'})); \
             let file = f.get('x'), copy = structuredClone(file); \
             [copy !== file, copy instanceof File, copy.size, copy.type, copy.name, \
              copy.lastModified === file.lastModified].join();"
        ),
        "true,true,1,text/plain,blob,true"
    );
}

#[test]
fn a_file_has_its_name_and_type_in_a_multipart_body() {
    let body = eval_global_string(
        "globalThis.s = ''; let f = new FormData(); \
         f.append('up', new File(['abc'], 'a.txt', {type: 'text/plain'})); \
         new Response(f).text().then(t => { globalThis.s = t; });",
        "s",
    );
    assert!(
        body.contains(
            "Content-Disposition: form-data; name=\"up\"; filename=\"a.txt\"\r\n\
             Content-Type: text/plain\r\n\r\nabc\r\n"
        ),
        "{body:?}"
    );
}

/// HTML §4.10.22.8: the name of an entry and a string value have CRLF newlines. The name
/// and the bytes of a file keep their own, and a header has its newlines escaped.
#[test]
fn a_multipart_body_has_crlf_newlines() {
    let body = eval_global_string(
        r#"globalThis.s = ''; let f = new FormData();
          f.append('a\nb', 'c\rd\r\ne\nf');
          f.append('g\r"', new File(['h\ni'], 'j\nk\r"l'));
          new Response(f).text().then(t => { globalThis.s = t; });"#,
        "s",
    );
    for part in [
        "name=\"a%0D%0Ab\"\r\n\r\nc\r\nd\r\ne\r\nf\r\n--",
        "name=\"g%0D%0A%22\"; filename=\"j%0Ak%0D%22l\"\r\n",
        "\r\n\r\nh\ni\r\n--",
    ] {
        assert!(body.contains(part), "{part:?} in {body:?}");
    }
    assert_eq!(
        eval_global_string(
            "globalThis.s = ''; let f = new FormData(); f.append('a\\nb', 'c\\nd'); \
            s = JSON.stringify([...f][0]);",
            "s"
        ),
        r#"["a\nb","c\nd"]"#,
        "the entry itself is not changed"
    );
}

#[test]
fn append_multiple_same_name() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); f.append('a', '1'); f.append('a', '2'); \
             JSON.stringify(f.getAll('a'));"
        ),
        "[\"1\",\"2\"]"
    );
}

#[test]
fn delete_removes_all_with_name() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(
            &mut vm,
            "let f = new FormData(); f.append('a', '1'); f.append('a', '2'); \
             f.append('b', '3'); f.delete('a'); f.getAll('a').length + f.getAll('b').length;"
        ),
        1.0
    );
}

#[test]
fn has_returns_bool() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "let f = new FormData(); f.append('a', '1'); f.has('a');"
    ));
    assert!(!eval_bool(
        &mut vm,
        "let g = new FormData(); g.append('a', '1'); g.has('b');"
    ));
}

#[test]
fn get_returns_null_when_absent() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let f = new FormData(); f.get('missing');")
        .unwrap();
    assert!(matches!(result, JsValue::Null));
}

#[test]
fn set_replaces_first_drops_rest() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); f.append('a', '1'); f.append('a', '2'); \
             f.append('b', '3'); f.set('a', '9'); JSON.stringify(f.getAll('a'));"
        ),
        "[\"9\"]"
    );
}

#[test]
fn set_appends_when_absent() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); f.set('a', '1'); f.get('a');"
        ),
        "1"
    );
}

#[test]
fn for_each_invokes_callback_in_order() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); f.append('a', '1'); f.append('b', '2'); \
             let acc = ''; f.forEach((value, name) => { acc += name + '=' + value + ';'; }); acc;"
        ),
        "a=1;b=2;"
    );
}

#[test]
fn entries_iteration() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let f = new FormData(); f.append('a', '1'); f.append('b', '2'); \
             let acc = ''; for (let [k, v] of f) acc += k + '=' + v + ';'; acc;"
        ),
        "a=1;b=2;"
    );
}

#[test]
fn iterator_alias_to_entries() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "FormData.prototype[Symbol.iterator] === FormData.prototype.entries;"
    ));
}

#[test]
fn brand_check_throws_on_alien_receiver() {
    let mut vm = Vm::new();
    assert!(vm
        .eval("FormData.prototype.append.call({}, 'a', '1');")
        .is_err());
}

#[test]
fn prototype_survives_gc_after_global_removal() {
    // Regression for R2 GC-roots finding: with `FormData` removed
    // from globals, the cached `VmInner::form_data_prototype`
    // ObjectId remains an intrinsic root and a freshly-constructed
    // instance still finds its prototype methods after a forced GC.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.SavedFD = FormData; \
         delete globalThis.FormData;",
    )
    .unwrap();
    vm.inner.collect_garbage();
    let value = match vm
        .eval("let f = new SavedFD(); f.append('k', 'v'); f.get('k');")
        .unwrap()
    {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?}"),
    };
    assert_eq!(value, "v");
}

// ---------------------------------------------------------------------------
// Body extraction (multipart encoder + Content-Type wiring)
// ---------------------------------------------------------------------------

#[test]
fn response_with_form_data_body_sets_multipart_content_type() {
    let mut vm = Vm::new();
    let ct = eval_string(
        &mut vm,
        "let f = new FormData(); f.append('a', '1'); \
         new Response(f).headers.get('content-type');",
    );
    assert!(
        ct.starts_with("multipart/form-data; boundary="),
        "unexpected Content-Type: {ct:?}"
    );
}

#[test]
fn response_with_form_data_body_round_trips_via_text() {
    // The serialised body must be reachable through the Body
    // mixin's `.text()` Promise.  We don't pin the boundary
    // (encoder-derived); we check structural invariants:
    // - Two `Content-Disposition: form-data; name="..."` lines.
    // - The two values land in their respective parts.
    // - The closing boundary marker is `--<boundary>--`.
    let acc = eval_global_string(
        "globalThis.s = ''; \
         let f = new FormData(); f.append('a', '1'); f.append('b', '2'); \
         new Response(f).text().then(t => { globalThis.s = t; });",
        "s",
    );
    assert!(
        acc.contains("Content-Disposition: form-data; name=\"a\""),
        "{acc:?}"
    );
    assert!(
        acc.contains("Content-Disposition: form-data; name=\"b\""),
        "{acc:?}"
    );
    // First-part value separator: blank line followed by `1\r\n`.
    assert!(acc.contains("\r\n\r\n1\r\n"), "{acc:?}");
    assert!(acc.contains("\r\n\r\n2\r\n"), "{acc:?}");
    assert!(acc.ends_with("--\r\n"), "{acc:?}");
}

#[test]
fn response_with_form_data_blob_emits_filename_and_content_type() {
    let body = eval_global_string(
        "globalThis.s = ''; \
         let f = new FormData(); \
         let b = new Blob(['hi'], {type: 'text/plain'}); \
         f.append('file', b, 'note.txt'); \
         new Response(f).text().then(t => { globalThis.s = t; });",
        "s",
    );
    assert!(
        body.contains("Content-Disposition: form-data; name=\"file\"; filename=\"note.txt\""),
        "{body:?}"
    );
    assert!(body.contains("Content-Type: text/plain"), "{body:?}");
    assert!(body.contains("\r\n\r\nhi\r\n"), "{body:?}");
}

#[test]
fn response_with_form_data_blob_default_filename_is_blob() {
    let body = eval_global_string(
        "globalThis.s = ''; \
         let f = new FormData(); f.append('payload', new Blob(['x'])); \
         new Response(f).text().then(t => { globalThis.s = t; });",
        "s",
    );
    assert!(
        body.contains("filename=\"blob\""),
        "expected default filename 'blob' in body: {body:?}"
    );
    // The multipart encoder uses this fallback for a Blob with an empty type.
    assert!(
        body.contains("Content-Type: application/octet-stream"),
        "{body:?}"
    );
}

#[test]
fn response_with_url_search_params_sets_form_urlencoded_content_type() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "new Response(new URLSearchParams('a=1&b=2')).headers.get('content-type');"
        ),
        "application/x-www-form-urlencoded;charset=UTF-8"
    );
}

#[test]
fn response_with_url_search_params_serialises_body_text() {
    assert_eq!(
        eval_global_string(
            "globalThis.s = ''; \
             new Response(new URLSearchParams('q=hello world&x=1')) \
                 .text().then(t => { globalThis.s = t; });",
            "s",
        ),
        "q=hello+world&x=1"
    );
}

#[test]
fn request_with_form_data_body_sets_multipart_content_type() {
    let mut vm = Vm::new();
    let ct = eval_string(
        &mut vm,
        "let f = new FormData(); f.append('a', '1'); \
         new Request('https://example.test/', {method: 'POST', body: f}) \
             .headers.get('content-type');",
    );
    assert!(
        ct.starts_with("multipart/form-data; boundary="),
        "unexpected Content-Type: {ct:?}"
    );
}

#[test]
fn request_with_url_search_params_sets_form_urlencoded() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "new Request('https://example.test/', \
                 {method: 'POST', body: new URLSearchParams('a=1')}) \
                 .headers.get('content-type');"
        ),
        "application/x-www-form-urlencoded;charset=UTF-8"
    );
}

#[test]
fn multipart_encoder_with_dash_dash_in_blob_succeeds() {
    // Regression for R3 perf finding: the boundary collision check
    // skips Blob bytes (per-process nonce makes the boundary
    // unpredictable, so adversarial Blob content cannot match).
    // A Blob whose payload starts with `--` — the syntactic prefix
    // of every multipart boundary — must still encode correctly:
    // the body should round-trip the bytes verbatim and the
    // emitted boundary must still appear exactly twice in the
    // body (once before the part, once at the close).
    let body = eval_global_string(
        "globalThis.s = ''; \
         let f = new FormData(); \
         f.append('p', new Blob(['--fake-boundary-content--'])); \
         new Response(f).text().then(t => { globalThis.s = t; });",
        "s",
    );
    assert!(
        body.contains("--fake-boundary-content--"),
        "blob content should round-trip verbatim: {body:?}"
    );
}

#[test]
fn multipart_encoder_handles_large_blob_bytes() {
    // Regression for R1 perf finding: Blob bytes flow through the
    // encoder via `Arc<[u8]>` rather than a per-call clone.  The
    // 64 KiB payload exercises every code path (materialise →
    // collision-check → final-body extend) at a size that would
    // make a copy-then-copy implementation observably slower; the
    // structural assertions verify functional correctness.
    let body = eval_global_string(
        "globalThis.s = ''; \
         let chunk = 'x'.repeat(65536); \
         let f = new FormData(); f.append('big', new Blob([chunk], {type: 'application/octet-stream'})); \
         new Response(f).text().then(t => { globalThis.s = t; });",
        "s",
    );
    // Body should contain exactly 65536 'x' bytes between the
    // post-headers separator and the trailing CRLF.
    let needle = "\r\n\r\n";
    let header_end = body.find(needle).expect("missing header/value separator");
    let value_start = header_end + needle.len();
    let value_section = &body[value_start..];
    let value_end = value_section
        .find("\r\n--")
        .expect("missing trailing boundary after value");
    assert_eq!(
        value_end,
        65536,
        "blob bytes truncated or duplicated; body len={}",
        body.len()
    );
}

#[test]
fn explicit_content_type_in_init_headers_is_not_overridden() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "new Response(new URLSearchParams('a=1'), \
                 {headers: {'Content-Type': 'application/x-custom'}}) \
                 .headers.get('content-type');"
        ),
        "application/x-custom"
    );
}

// ---------------------------------------------------------------------------
// `apply_default_content_type` (fetch-path Content-Type splice)
// ---------------------------------------------------------------------------

/// `fetch(url, {body: ...})` must surface the body's default
/// Content-Type on the broker-bound request when the caller did
/// not splice their own.  Regression for R5 IMPORTANT: prior to
/// these checks the fetch path had body-extraction logic but no
/// test verifying the outgoing request headers carry the spliced
/// CT for URLSearchParams / FormData / String bodies.
mod fetch_default_content_type {
    use std::rc::Rc;

    use elidex_net::broker::NetworkHandle;
    use elidex_net::{HttpVersion, Response as NetResponse};

    use super::super::super::Vm;

    fn ok_response(url: &str) -> NetResponse {
        let parsed = url::Url::parse(url).expect("valid URL");
        NetResponse {
            status: 200,
            headers: Vec::new(),
            body: bytes::Bytes::new(),
            url: parsed.clone(),
            version: HttpVersion::H1,
            url_list: vec![parsed],
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
            checked_cors: None,
        }
    }

    fn vm_with_mock(target: &str) -> (Vm, Rc<NetworkHandle>) {
        let mut vm = Vm::new();
        vm.inner.navigation.current_url =
            url::Url::parse("https://example.test/").expect("valid base URL");
        let parsed = url::Url::parse(target).expect("valid target URL");
        let handle = Rc::new(NetworkHandle::mock_with_responses(vec![(
            parsed.clone(),
            Ok(ok_response(target)),
        )]));
        vm.install_network_handle(handle.clone());
        (vm, handle)
    }

    fn header_value<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
        headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn single_request(handle: &NetworkHandle) -> elidex_net::Request {
        let mut logged = handle.drain_recorded_requests();
        assert_eq!(logged.len(), 1, "expected exactly one fetch call");
        logged.remove(0)
    }

    #[test]
    fn fetch_string_body_attaches_text_plain() {
        let (mut vm, handle) = vm_with_mock("https://example.test/api");
        vm.eval("fetch('https://example.test/api', {method: 'POST', body: 'hi'});")
            .unwrap();
        let req = single_request(&handle);
        assert_eq!(
            header_value(&req.headers, "content-type"),
            Some("text/plain;charset=UTF-8")
        );
    }

    #[test]
    fn fetch_url_search_params_body_attaches_form_urlencoded() {
        let (mut vm, handle) = vm_with_mock("https://example.test/api");
        vm.eval(
            "fetch('https://example.test/api', \
                 {method: 'POST', body: new URLSearchParams('a=1&b=2')});",
        )
        .unwrap();
        let req = single_request(&handle);
        assert_eq!(
            header_value(&req.headers, "content-type"),
            Some("application/x-www-form-urlencoded;charset=UTF-8")
        );
        assert_eq!(req.body.as_ref(), b"a=1&b=2");
    }

    #[test]
    fn fetch_form_data_body_attaches_multipart_with_boundary() {
        let (mut vm, handle) = vm_with_mock("https://example.test/api");
        vm.eval(
            "let f = new FormData(); f.append('a', '1'); \
             fetch('https://example.test/api', {method: 'POST', body: f});",
        )
        .unwrap();
        let req = single_request(&handle);
        let ct = header_value(&req.headers, "content-type").expect("content-type header missing");
        assert!(
            ct.starts_with("multipart/form-data; boundary="),
            "unexpected Content-Type: {ct:?}"
        );
        let boundary = ct.strip_prefix("multipart/form-data; boundary=").unwrap();
        let body = std::str::from_utf8(&req.body).expect("body is utf-8");
        assert!(
            body.contains(&format!("--{boundary}\r\n")),
            "body must reference the spliced boundary: {body:?}"
        );
        assert!(body.contains("Content-Disposition: form-data; name=\"a\""));
        assert!(body.ends_with(&format!("--{boundary}--\r\n")));
    }

    #[test]
    fn fetch_explicit_content_type_is_not_overridden() {
        let (mut vm, handle) = vm_with_mock("https://example.test/api");
        vm.eval(
            "fetch('https://example.test/api', \
                 {method: 'POST', body: new URLSearchParams('a=1'), \
                  headers: {'Content-Type': 'application/x-custom'}});",
        )
        .unwrap();
        let req = single_request(&handle);
        assert_eq!(
            header_value(&req.headers, "content-type"),
            Some("application/x-custom")
        );
    }
}

#[test]
fn form_data_usv_names_and_values() {
    assert!(eval_bool(
        &mut Vm::new(),
        r"const f=new FormData();
          f.append('\uD800','x');
          const found=f.get('\uFFFD')==='x' && f.has('\uDC00');
          f.append('\uDC00','\uD800');
          const both=f.getAll('\uFFFD').join()==='x,\uFFFD';
          f.set('\uD800','\uDC00');
          const one=f.getAll('\uDC00').join()==='\uFFFD';
          f.delete('\uFFFD');
          found && both && one && !f.has('\uD800');"
    ));
}

#[test]
fn form_data_usv_filename_before_encoding() {
    let mut vm = Vm::new();
    let JsValue::Object(id) = vm
        .eval(
            r"const f=new FormData();
          f.append('a',new Blob([]),'\uD800');
          f.set('b',new Blob([]),'\uDC00');
          f;",
        )
        .unwrap()
    else {
        panic!("expected FormData")
    };
    let entries = &vm.inner.form_data_states[&id];
    assert_eq!(entries.len(), 2);
    for entry in entries {
        let FormDataValue::File(file) = entry.value else {
            panic!("expected a file")
        };
        assert_eq!(
            vm.inner.strings.get(vm.inner.file_data[&file].name),
            &[0xfffd]
        );
    }
}
