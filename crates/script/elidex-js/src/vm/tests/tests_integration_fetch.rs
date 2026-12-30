//! End-to-end integration for the M4-12 fetch/Request/Response/
//! Headers/Blob surface.  Exercises multi-object chains (fetch →
//! clone → text/json) and cross-API error contracts (`TypeError`
//! on invalid URL, `RangeError` on out-of-range status, etc.) so
//! a regression in any one component breaks a real user scenario
//! rather than only a narrow unit test.
//!
//! These tests deliberately live in their own file so the
//! per-interface test modules (`tests_fetch`, `tests_body_mixin`,
//! `tests_headers`, `tests_request_response`, `tests_blob`) stay
//! focused on their own API surface.  Running a fetch from a
//! headers test would hide a coverage gap the other way around.

#![cfg(feature = "engine")]

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;
use elidex_net::{HttpVersion, Response as NetResponse};

use super::super::value::JsValue;
use super::super::Vm;

fn mock_vm(responses: Vec<(url::Url, Result<NetResponse, String>)>) -> Vm {
    let mut vm = Vm::new();
    // Same-origin context for HTTP fetches (Copilot R3 PR #133):
    // default `about:blank` would now serialize to an opaque
    // origin and force the cors path on every fetch.
    vm.inner.navigation.current_url =
        url::Url::parse("http://example.com/page").expect("valid base URL");
    vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(responses)));
    vm
}

use super::drain_fetch_replies;

fn json_response(url: &str, body: &'static str) -> NetResponse {
    let parsed = url::Url::parse(url).expect("valid URL");
    NetResponse {
        status: 200,
        headers: vec![("content-type".to_string(), "application/json".to_string())],
        body: bytes::Bytes::from_static(body.as_bytes()),
        url: parsed.clone(),
        version: HttpVersion::H1,
        url_list: vec![parsed],
        encoded_size: None,
        status_message: std::borrow::Cow::Borrowed(&[]),
        is_redirect_tainted: false,
        checked_cors: None,
    }
}

#[test]
fn fetch_clone_lets_body_be_consumed_twice() {
    // `Response.clone()` yields a second Response that shares the
    // same body bytes but an independent `bodyUsed` latch, so a
    // single fetch can be parsed twice without an extra network
    // round-trip.  This is the idiom service worker handlers use:
    // read once for parsing, again for forwarding.
    let url = url::Url::parse("http://example.com/api").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(json_response("http://example.com/api", "{\"v\":42}")),
    )]);
    vm.eval(
        "globalThis.r_json = 0; \
         globalThis.r_text = ''; \
         fetch('http://example.com/api').then(resp => { \
             var copy = resp.clone(); \
             resp.json().then(o => { globalThis.r_json = o.v; }); \
             copy.text().then(t => { globalThis.r_text = t; }); \
         });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r_json") {
        Some(JsValue::Number(n)) => assert!((n - 42.0).abs() < f64::EPSILON),
        other => panic!("expected r_json to be 42, got {other:?}"),
    }
    match vm.get_global("r_text") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "{\"v\":42}"),
        other => panic!("expected r_text to be JSON body, got {other:?}"),
    }
}

#[test]
fn response_from_multi_part_blob_round_trips_text() {
    // Multi-part Blob concatenates its parts in order (WHATWG File
    // API §3.3 step 3).  Wrapping in a Response and reading back
    // via `.text()` must recover the same byte stream, confirming
    // the Blob → body-store → UTF-8 decode path is consistent
    // across the three crates involved (Blob storage, body mixin
    // read, StringPool intern).
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = ''; \
         new Response(new Blob(['a', 'b', 'c'])).text() \
             .then(t => { globalThis.r = t; });",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "abc"),
        other => panic!("expected r to be 'abc', got {other:?}"),
    }
}

#[test]
fn headers_iteration_sorts_lowercased_names_with_combined_values() {
    // WHATWG Fetch §5.2 "sort and combine": iteration lowercases
    // names, byte-sorts them in ascending order, and joins
    // duplicate-name values with `", "`.  Three names inserted
    // out of ASCII order must iterate out sorted, and a
    // duplicate name with two `append` calls must appear once
    // with the values combined.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = ''; \
         var h = new Headers(); \
         h.append('X-B', '1'); \
         h.append('A-Thing', '2'); \
         h.append('Z-Last', '3'); \
         h.append('A-Thing', 'extra'); \
         var collected = []; \
         h.forEach((v, k) => collected.push(k + '=' + v)); \
         globalThis.r = collected.join('|');",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(
            vm.get_string(id),
            "a-thing=2, extra|x-b=1|z-last=3",
            "expected sort-and-combine output"
        ),
        other => panic!("expected r to be sort-and-combine CSV, got {other:?}"),
    }
}

#[test]
fn response_redirect_static_sets_status_and_location() {
    // `Response.redirect(url, 302)` returns an opaque-redirect-
    // shaped Response: spec-required status in 30x, headers
    // carrying the absolute Location, body empty.  Confirms the
    // static factory routes through the same Immutable-headers
    // path as a regular Response ctor (so user code can't
    // mutate the Location header afterwards).
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r_status = 0; \
         globalThis.r_loc = ''; \
         var r = Response.redirect('http://example.com/target', 302); \
         globalThis.r_status = r.status; \
         globalThis.r_loc = r.headers.get('location');",
    )
    .unwrap();
    match vm.get_global("r_status") {
        Some(JsValue::Number(n)) => assert!((n - 302.0).abs() < f64::EPSILON),
        other => panic!("expected r_status to be 302, got {other:?}"),
    }
    match vm.get_global("r_loc") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "http://example.com/target"),
        other => panic!("expected r_loc to be absolute URL, got {other:?}"),
    }
}

#[test]
fn response_ctor_rejects_out_of_range_status_with_range_error() {
    // WHATWG §5.5 "initialize a response" step 1: `init.status`
    // must be in [200, 599]; out of range throws RangeError
    // (distinct from TypeError).  The ctor is the only place this
    // distinction is observable at the Fetch surface, so the
    // assertion also pins the `f64_to_uint16` → range check
    // ordering.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = ''; \
         try { new Response('', {status: 900}); } \
         catch (e) { globalThis.r = e instanceof RangeError ? e.name : 'not-range'; }",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "RangeError"),
        other => panic!("expected RangeError, got {other:?}"),
    }
}

#[test]
fn request_ctor_rejects_invalid_url_with_type_error() {
    // `new Request('/relative')` with the default `about:blank`
    // navigation base has no host to join against, so
    // `Url::parse` / `base.join` both fail → TypeError (not
    // RangeError / DOMException).  Mirrors the fetch-side
    // `fetch_invalid_url_rejects_type_error` but exercises the
    // synchronous ctor path rather than the Promise-reject path.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = ''; \
         try { new Request('/relative'); } \
         catch (e) { globalThis.r = e instanceof TypeError ? e.name : 'not-type'; }",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "TypeError"),
        other => panic!("expected TypeError, got {other:?}"),
    }
}

#[test]
fn response_init_unsigned_short() {
    let mut vm = Vm::new();
    vm.eval(
        r"
        globalThis.ok = true;
        for (const make of [init => new Response(null, init), init => Response.json({}, init)]) {
            for (const value of [65736, -65336, 200.9]) {
                if (make({status:value}).status !== 200) globalThis.ok = false;
            }
            for (const value of [NaN, Infinity, -Infinity, 65536, 66136]) {
                try { make({status:value}); globalThis.ok = false; }
                catch (e) { if (!(e instanceof RangeError)) globalThis.ok = false; }
            }
        }
    ",
    )
    .unwrap();
    assert_eq!(vm.get_global("ok"), Some(JsValue::Boolean(true)));
}

#[test]
fn response_init_body_bytes_after_dictionary() {
    let mut vm = Vm::new();
    vm.eval(
        r"
        const bytes = new Uint8Array([65, 66, 67]);
        const init = {
            get headers() { bytes[0] = 88; },
            get status() { bytes[1] = 89; },
            get statusText() { bytes[2] = 90; }
        };
        const response = new Response(bytes.buffer, init);
        bytes[1] = 66;
        response.text().then(text => { globalThis.full = text; });
        const view = new DataView(bytes.buffer, 1, 1);
        new Response(view, init).text().then(text => { globalThis.slice = text; });
    ",
    )
    .unwrap();
    for (key, expected) in [("full", "XYZ"), ("slice", "Y")] {
        let Some(JsValue::String(id)) = vm.get_global(key) else {
            panic!("{key}");
        };
        assert_eq!(vm.get_string(id), expected);
    }
}

#[test]
fn response_init_mutable_form_bodies() {
    let mut vm = Vm::new();
    vm.eval(
        r"
        const params = new URLSearchParams('a=1');
        const form = new FormData();
        new Response(params, {get headers(){params.set('a','2');}})
            .text().then(text => { globalThis.paramsOk = text === 'a=2'; });
        const response = new Response(form, {get status(){form.append('key','value');}});
        response.text().then(text => {
            globalThis.formOk = text.includes('value') &&
                response.headers.get('content-type').includes('boundary=');
        });
    ",
    )
    .unwrap();
    for key in ["paramsOk", "formOk"] {
        assert_eq!(vm.get_global(key), Some(JsValue::Boolean(true)), "{key}");
    }
}

#[test]
fn response_init_string_conversion_precedes_dictionary() {
    let mut vm = Vm::new();
    vm.eval(
        r"
        let order = '';
        new Response({toString(){order+='b'; return 'body';}},
            {get headers(){order+='h';}, get status(){order+='s';}, get statusText(){order+='t';}});
        globalThis.ok = order === 'bhst';
    ",
    )
    .unwrap();
    assert_eq!(vm.get_global("ok"), Some(JsValue::Boolean(true)));
}

#[test]
fn response_init_headers_before_null_body_status() {
    let mut vm = Vm::new();
    // Both failures are TypeErrors. Use the VM diagnostic to identify the step.
    vm.eval(r"
        globalThis.ok = true;
        for (const make of [init => new Response('x', init), init => Response.json({}, init)]) {
            for (const status of [204,205,304]) {
                try { make({status, headers:{'bad name':'x'}}); globalThis.ok = false; }
                catch (e) {
                    if (!(e instanceof TypeError) || !e.message.includes('Invalid header name')) globalThis.ok = false;
                }
            }
        }
    ").unwrap();
    assert_eq!(vm.get_global("ok"), Some(JsValue::Boolean(true)));
}

#[test]
fn fetch_request_input_with_init_method_override() {
    // WHATWG Fetch §5.1 step 12 + §5.3 Request ctor: when
    // `input` is a Request and `init.method` is present, the
    // init value overrides the Request's method before the
    // broker call.  Regression: pre-R4 this path ignored init
    // entirely and silently sent the Request's original method.
    let url = url::Url::parse("http://example.com/req-init-method").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(json_response("http://example.com/req-init-method", "ok")),
    )]);
    // The mock doesn't verify method — but we can observe the
    // method in the returned Response via a follow-up Request
    // constructed from the same merged semantics.  Simpler:
    // assert the fetch resolves (proves the override doesn't
    // crash), and separately verify the merge on a second
    // Request built from the same init.
    vm.eval(
        "globalThis.r = 0; \
         globalThis.m = ''; \
         var req = new Request('http://example.com/req-init-method', {method: 'GET'}); \
         fetch(req, {method: 'POST'}).then(resp => { globalThis.r = resp.status; }); \
         globalThis.m = new Request(req, {method: 'POST'}).method;",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 200.0).abs() < f64::EPSILON),
        other => panic!("expected r to be 200, got {other:?}"),
    }
    match vm.get_global("m") {
        Some(JsValue::String(id)) => assert_eq!(
            vm.get_string(id),
            "POST",
            "init.method must override Request's own method"
        ),
        other => panic!("expected m to be POST, got {other:?}"),
    }
}

#[test]
fn fetch_request_input_without_init_preserves_request_method() {
    // Regression for the same §5.1 step 12 codepath in the
    // opposite direction: when `init` is absent or has no
    // `method` key, the Request's own method passes through
    // unchanged.
    let url = url::Url::parse("http://example.com/req-preserve").expect("valid");
    let mut vm = mock_vm(vec![(
        url,
        Ok(json_response("http://example.com/req-preserve", "ok")),
    )]);
    vm.eval(
        "globalThis.r = 0; \
         var req = new Request('http://example.com/req-preserve', {method: 'DELETE'}); \
         fetch(req).then(resp => { globalThis.r = resp.status; });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    match vm.get_global("r") {
        Some(JsValue::Number(n)) => assert!((n - 200.0).abs() < f64::EPSILON),
        other => panic!("expected r to be 200, got {other:?}"),
    }
}

#[test]
fn headers_append_invalid_name_error_includes_context() {
    // WHATWG Fetch §5.2 validation errors must be attributable
    // to the surface that triggered them.  Before R4.3 the
    // message was a bare "Invalid header name: must match RFC
    // 7230 token syntax" and users couldn't tell whether the
    // fault came from `append` / `set` / ctor.  Now the error
    // starts with `"Failed to execute 'append' on 'Headers'"`
    // so the stack trace is self-explanatory.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = ''; \
         var h = new Headers(); \
         try { h.append('bad name with spaces', 'v'); } \
         catch (e) { globalThis.r = e.message; }",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::String(id)) => {
            let msg = vm.get_string(id);
            assert!(
                msg.starts_with("Failed to execute 'append' on 'Headers'"),
                "expected operation-prefixed error, got: {msg}"
            );
        }
        other => panic!("expected error message string, got {other:?}"),
    }
}

#[test]
fn fetch_response_headers_go_through_normalisation() {
    // Broker-delivered response headers must satisfy the same
    // invariants as script-constructed Headers: names are
    // lowercased, values are HTTP-whitespace-trimmed.  A broker
    // that delivers `Content-Type` with surrounding whitespace
    // and mixed-case name must appear to JS as a clean
    // `content-type` header with trimmed value — so
    // `resp.headers.get('content-type')` works regardless of
    // capitalization and without leading spaces.
    let url = url::Url::parse("http://example.com/resp-norm").expect("valid");
    let parsed = url.clone();
    let response = elidex_net::Response {
        status: 200,
        // Broker emits mixed-case name + whitespace-padded value.
        // Normalisation must fold both to script-visible form.
        headers: vec![(
            "Content-TYPE".to_string(),
            "\r\n  text/plain \t\n".to_string(),
        )],
        body: bytes::Bytes::from_static(b"hi"),
        url: parsed.clone(),
        version: HttpVersion::H1,
        url_list: vec![parsed],
        encoded_size: None,
        status_message: std::borrow::Cow::Borrowed(&[]),
        is_redirect_tainted: false,
        checked_cors: None,
    };
    let mut vm = mock_vm(vec![(url, Ok(response))]);
    vm.eval(
        "globalThis.name_get = ''; \
         globalThis.value_get = ''; \
         fetch('http://example.com/resp-norm').then(resp => { \
             globalThis.name_get = resp.headers.get('content-type'); \
             globalThis.value_get = resp.headers.get('CONTENT-TYPE'); \
         });",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    // Header name lookup is case-insensitive on our side (`.get`
    // calls `validate_and_normalise_name` which lowercases), so
    // both accesses resolve to the same entry.
    match vm.get_global("name_get") {
        Some(JsValue::String(id)) => assert_eq!(
            vm.get_string(id),
            "text/plain",
            "broker value must be HTTP-whitespace-trimmed"
        ),
        other => panic!("expected trimmed value, got {other:?}"),
    }
    match vm.get_global("value_get") {
        Some(JsValue::String(id)) => assert_eq!(
            vm.get_string(id),
            "text/plain",
            "case-insensitive lookup must match the normalised entry"
        ),
        other => panic!("expected trimmed value via case-variant lookup, got {other:?}"),
    }
}

#[test]
fn body_mixin_unhandled_rejection_drained_by_vm() {
    // R15.1: the Body mixin's `reject_promise_sync` /
    // `resolve_promise_sync` helpers formerly bypassed
    // `pending_rejections` entirely — so a user who called
    // `resp.json()` twice (double-read → TypeError) without a
    // `.catch` would silently lose the rejection.  Now both
    // helpers delegate to `natives_promise::settle_promise`,
    // so the queue + end-of-eval drain catches them exactly
    // like `fetch()` does after R14.
    use super::super::value::{ObjectKind, PromiseStatus};
    let mut vm = Vm::new();
    vm.eval(
        "var r = new Response('x'); \
         r.text(); \
         globalThis.p2 = r.text();",
    )
    .unwrap();
    let JsValue::Object(id) = vm.get_global("p2").expect("p2 must be defined") else {
        panic!("p2 must be a Promise Object");
    };
    let kind = &vm
        .inner
        .objects
        .get(id.0 as usize)
        .and_then(|o| o.as_ref())
        .expect("p2's slot must be live")
        .kind;
    let ObjectKind::Promise(state) = kind else {
        panic!("p2 must be a Promise");
    };
    assert!(
        matches!(state.status, PromiseStatus::Rejected),
        "double-read r.text() must reject"
    );
    assert!(
        !state.handled && vm.inner.outstanding_rejections.contains(&id),
        "unhandled double-read rejection must be drained — pre-R15 this stayed false because reject_promise_sync bypassed the queue"
    );
}

#[test]
fn handover_null_init_inherits_request_body() {
    // Fetch #dom-request steps 38–41. Only a non-null body overrides input.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.text_len = -1; \
         var seed = new Request('http://example.com/x', {method: 'POST', body: 'payload'}); \
         var merged = new Request(seed, {body: null}); \
         merged.text().then(t => { globalThis.text_len = t.length; });",
    )
    .unwrap();
    match vm.get_global("text_len") {
        Some(JsValue::Number(n)) => assert_eq!(n, 7.0, "expected the inherited payload"),
        other => panic!("expected text_len to be a Number, got {other:?}"),
    }
}

#[test]
fn fetch_unhandled_rejection_drained_by_vm() {
    // WHATWG HTML §8.1.4.7: a rejected Promise that settles with
    // no reaction attached must surface on the VM's unhandled-
    // rejection queue so the end-of-drain scan can process it
    // (either firing an `unhandledrejection` event or logging to
    // stderr).
    //
    // Pre-R14, `fetch()` settled via `reject_promise_sync` which
    // bypassed that queue entirely — so `fetch(url)` without a
    // trailing `.catch()` silently lost its error.  After R14
    // `fetch()` goes through `settle_promise` which enqueues on
    // `pending_rejections`, then the outstanding weak set.
    use super::super::value::{ObjectKind, PromiseStatus};
    let mut vm = Vm::new();
    vm.eval("globalThis.p = fetch('http://example.com/no-handle');")
        .unwrap();
    assert!(vm.has_deliveries());
    vm.tick_network();
    // HTML §8.1.4.7 queues the notification task at the network
    // checkpoint. Reporting runs when the host drains that task.
    vm.inner.settle_tasks_and_reactions();
    let JsValue::Object(id) = vm.get_global("p").expect("p must be defined") else {
        panic!("p must be a Promise Object");
    };
    let kind = &vm
        .inner
        .objects
        .get(id.0 as usize)
        .and_then(|o| o.as_ref())
        .expect("p's slot must be live")
        .kind;
    let ObjectKind::Promise(state) = kind else {
        panic!("p must be a Promise");
    };
    assert!(
        matches!(state.status, PromiseStatus::Rejected),
        "fetch() with no handle must reject"
    );
    assert!(
        !state.handled && vm.inner.outstanding_rejections.contains(&id),
        "unhandled fetch rejection must be drained — pre-R14 this stayed false because `reject_promise_sync` bypassed the queue"
    );
}

#[test]
fn mime_record_blob_and_combined_header() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.combined_get = ''; \
         globalThis.blob_type = ''; \
         var resp = new Response('x', {headers: [\
             ['content-type', 'text/plain'], \
             ['content-type', 'charset=utf-8'] \
         ]}); \
         globalThis.combined_get = resp.headers.get('content-type'); \
         resp.blob().then(b => { globalThis.blob_type = b.type; });",
    )
    .unwrap();
    match vm.get_global("combined_get") {
        Some(JsValue::String(id)) => assert_eq!(
            vm.get_string(id),
            "text/plain, charset=utf-8",
            "Headers.get must combine with ', '"
        ),
        other => panic!("expected combined Content-Type, got {other:?}"),
    }
    match vm.get_global("blob_type") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "text/plain"),
        other => panic!("expected Blob.type, got {other:?}"),
    }
}

#[test]
fn request_ctor_rejects_null_headers_and_inherits_when_undefined() {
    let mut vm = Vm::new();
    let value = vm
        .eval(
            "var seed = new Request('http://example.com/x', {headers: {x:'1'}}); \
         var threw = false; try { new Request(seed, {headers:null}); } \
         catch(e) { threw = e instanceof TypeError; } \
         threw && new Request(seed).headers.get('x') === '1' && \
         new Request(seed, {headers:undefined}).headers.get('x') === '1';",
        )
        .unwrap();
    assert!(matches!(value, JsValue::Boolean(true)));
}

#[test]
fn fetch_rejects_null_headers() {
    let mut vm = mock_vm(vec![]);
    vm.eval(
        "var req = new Request('http://example.com/null-headers', {headers:{x:'1'}}); \
         fetch(req, {headers:null}).catch(e => {globalThis.rejected = e instanceof TypeError;});",
    )
    .unwrap();
    drain_fetch_replies(&mut vm);
    assert!(matches!(
        vm.get_global("rejected"),
        Some(JsValue::Boolean(true))
    ));
}

#[test]
fn fetch_method_selection_for_request_mode() {
    let mut vm = mock_vm(vec![]);
    vm.eval(r"
        const url = 'http://example.com/';
        const init = {mode:'no-cors'};
        const base = new Request(url,{method:'PUT'});
        const methods = ['get','head','post'].map(method=>new Request(url,{mode:'no-cors',method}).method);
        globalThis.valid = methods.join(',') === 'GET,HEAD,POST';
        try { new Request(base,init); } catch (e) { globalThis.inherited = e instanceof TypeError; }
        fetch(url,{mode:'no-cors',method:'patch'}).catch(e=>{globalThis.rejected=e instanceof TypeError;});
    ").unwrap();
    drain_fetch_replies(&mut vm);
    assert!(vm
        .inner
        .network_handle
        .as_ref()
        .unwrap()
        .drain_recorded_requests()
        .is_empty());
    for key in ["valid", "inherited", "rejected"] {
        assert_eq!(vm.get_global(key), Some(JsValue::Boolean(true)), "{key}");
    }
}

#[test]
fn request_method_canonical_uppercase_is_normalised() {
    // Fetch §2.2.1 normalizes six methods, including POST.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.m = ''; \
         var req = new Request('http://example.com/x', {method: 'post'}); \
         globalThis.m = req.method;",
    )
    .unwrap();
    match vm.get_global("m") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "POST"),
        other => panic!("expected canonical POST, got {other:?}"),
    }
}

#[test]
fn normalize_method_preserves_patch_in_request_and_outbound_fetch() {
    let mut vm = Vm::new();
    let url = url::Url::parse("http://example.com/").unwrap();
    vm.inner.navigation.current_url = url.clone();
    let handle = Rc::new(NetworkHandle::mock_with_responses(vec![(
        url,
        Ok(json_response("http://example.com/", "ok")),
    )]));
    vm.install_network_handle(Rc::clone(&handle));
    vm.eval(
        r#"
        globalThis.m = new Request("http://example.com/", {method: "PaTcH"}).method;
        fetch("http://example.com/", {method: "patch"});
    "#,
    )
    .unwrap();
    let Some(JsValue::String(id)) = vm.get_global("m") else {
        panic!("expected method")
    };
    assert_eq!(vm.get_string(id), "PaTcH");
    let sent = handle.drain_recorded_requests();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].method, "patch");
}

#[test]
fn request_method_unknown_extension_preserves_case() {
    // Fetch §2.2.1 preserves extension method spelling.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.m1 = ''; \
         globalThis.m2 = ''; \
         var req1 = new Request('http://example.com/x', {method: 'CustomOperation'}); \
         var req2 = new Request('http://example.com/x', {method: 'MkCol'}); \
         globalThis.m1 = req1.method; \
         globalThis.m2 = req2.method;",
    )
    .unwrap();
    match vm.get_global("m1") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "CustomOperation"),
        other => panic!("expected verbatim CustomOperation, got {other:?}"),
    }
    match vm.get_global("m2") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "MkCol"),
        other => panic!("expected verbatim MkCol, got {other:?}"),
    }
}

#[test]
fn request_forbidden_method_rejects_case_insensitively() {
    // The §2.2.1 forbidden-method filter must run on the
    // uppercased token so `connect` / `Trace` / `track` all
    // reject regardless of input casing — even though unknown
    // tokens preserve their case on success.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r1 = ''; \
         globalThis.r2 = ''; \
         try { new Request('http://example.com/x', {method: 'connect'}); } \
         catch (e) { globalThis.r1 = e instanceof TypeError ? e.name : 'not-type'; } \
         try { new Request('http://example.com/x', {method: 'Trace'}); } \
         catch (e) { globalThis.r2 = e instanceof TypeError ? e.name : 'not-type'; }",
    )
    .unwrap();
    match vm.get_global("r1") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "TypeError"),
        other => panic!("expected TypeError for connect, got {other:?}"),
    }
    match vm.get_global("r2") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "TypeError"),
        other => panic!("expected TypeError for Trace, got {other:?}"),
    }
}

#[test]
fn response_redirect_type_is_opaque_redirect() {
    // WHATWG Fetch §5.5 step 7: `Response.redirect(url, status)`
    // produces an opaque-redirect response whose `type` is
    // `"opaqueredirect"`.  Without this, consumer code that
    // branches on `resp.type === 'opaqueredirect'` to detect
    // redirect responses would silently miss them.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = ''; \
         var r = Response.redirect('http://example.com/target', 302); \
         globalThis.r = r.type;",
    )
    .unwrap();
    match vm.get_global("r") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "opaqueredirect"),
        other => panic!("expected 'opaqueredirect', got {other:?}"),
    }
}

#[test]
fn body_init_type_converted_strings() {
    let mut vm = Vm::new();
    vm.eval(r"
        const url = 'https://example.com/';
        const type = 'text/plain;charset=UTF-8';
        globalThis.number = new Response(42).headers.get('content-type') === type;
        globalThis.object = new Response({toString(){return 'x'}}).headers.get('content-type') === type;
        globalThis.request = new Request(url, {method:'POST', body:42}).headers.get('content-type') === type;
    ").unwrap();
    let actual = ["number", "object", "request"].map(|key| vm.get_global(key));
    assert_eq!(actual, [Some(JsValue::Boolean(true)); 3]);
}

#[test]
fn body_init_type_binary_inputs() {
    let mut vm = Vm::new();
    vm.eval(
        r"
        globalThis.ok = true;
        for (const body of [new ArrayBuffer(3), new Uint8Array(1), new Blob(['x'])]) {
            if (new Response(body).headers.has('content-type')) globalThis.ok = false;
        }
    ",
    )
    .unwrap();
    assert_eq!(vm.get_global("ok"), Some(JsValue::Boolean(true)));
}

#[test]
fn body_init_type_fetch_post() {
    let mut vm = Vm::new();
    vm.inner.navigation.current_url = url::Url::parse("http://example.com/page").unwrap();
    let handle = Rc::new(NetworkHandle::mock_with_responses(vec![]));
    vm.install_network_handle(handle.clone());
    vm.eval("fetch('http://example.com/', {method:'POST', body:42}).catch(()=>{});")
        .unwrap();
    let requests = handle.drain_recorded_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].body.as_ref(), b"42");
    assert!(requests[0]
        .headers
        .iter()
        .any(|(name, value)| name.eq_ignore_ascii_case("content-type")
            && value == "text/plain;charset=UTF-8"));
}

#[test]
fn request_init_member_order() {
    let mut vm = mock_vm(vec![]);
    vm.eval(
        r"
        let log = '';
        const input = {toString(){log += 'I'; return 'http://example.com/';}};
        const init = {
            get body(){log += 'b'; return {toString(){log += 'B'; return 'x';}};},
            get cache(){log += 'c';},
            get credentials(){log += 'C';},
            get headers(){log += 'h'; return {get x(){log += 'H'; return 'v';}};},
            get method(){log += 'm'; return {toString(){log += 'M'; return 'POST';}};},
            get mode(){log += 'o';},
            get redirect(){log += 'r';},
            get signal(){log += 's';}
        };
        new Request(input, init);
        globalThis.ctor = log;
        log = '';
        fetch(input, init).catch(()=>{});
        globalThis.call = log;
    ",
    )
    .unwrap();
    for (key, expected) in [("ctor", "IbBcChHmMor"), ("call", "IbBcChHmMors")] {
        let Some(JsValue::String(id)) = vm.get_global(key) else {
            panic!("{key}")
        };
        assert_eq!(vm.get_string(id), expected);
    }
}

#[test]
fn request_init_input_exception_skips_dictionary() {
    let mut vm = mock_vm(vec![]);
    vm.eval(
        r"
        globalThis.reads = 0;
        const input = {toString(){throw new TypeError('input');}};
        const init = {get body(){reads++;}, get signal(){reads++;}};
        fetch(input, init).catch(e=>{globalThis.failed = e instanceof TypeError && reads === 0;});
    ",
    )
    .unwrap();
    assert!(matches!(
        vm.get_global("failed"),
        Some(JsValue::Boolean(true))
    ));
}

#[test]
fn request_init_snapshot_after_headers() {
    let mut vm = mock_vm(vec![]);
    let handle = Rc::new(NetworkHandle::mock_with_responses(vec![]));
    vm.install_network_handle(handle.clone());
    vm.eval(
        r"
        const bytes = new Uint8Array([65,66,67]);
        const init = {method:'POST', body:new DataView(bytes.buffer,1,1),
            headers:{get x(){bytes[1]++; return 'v';}}};
        const url = 'http://example.com/';
        new Request(url, init).text().then(s=>{globalThis.snapshot = s;});
        fetch(url, init).catch(()=>{});
    ",
    )
    .unwrap();
    let Some(JsValue::String(id)) = vm.get_global("snapshot") else {
        panic!()
    };
    assert_eq!(vm.get_string(id), "C");
    let requests = handle.drain_recorded_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].body.as_ref(), b"D");
}

#[test]
fn request_init_source_after_getters() {
    let mut vm = mock_vm(vec![]);
    let handle = Rc::new(NetworkHandle::mock_with_responses(vec![]));
    vm.install_network_handle(handle.clone());
    vm.eval(
        r"
        const url = 'http://example.com/';
        const source = new Request(url, {method:'POST', body:'x'});
        const init = {get body(){source.headers.set('x','after');}};
        const copy = new Request(source, init);
        globalThis.changed = copy.headers.get('x') === 'after';
        const original = new Request(url, {method:'POST', body:'x'});
        const consume = {get body(){original.text();}};
        fetch(original, consume).catch(e=>{globalThis.used = e instanceof TypeError;});
    ",
    )
    .unwrap();
    assert!(handle.drain_recorded_requests().is_empty());
    for key in ["changed", "used"] {
        assert!(
            matches!(vm.get_global(key), Some(JsValue::Boolean(true))),
            "{key}"
        );
    }
}

#[test]
fn request_init_validation_order() {
    let mut vm = mock_vm(vec![]);
    vm.eval(
        r"
        const url = 'http://example.com/';
        function check(init, expected) {
            try { new Request(url, init); } catch(e) {
                return e instanceof TypeError && e.message.includes(expected);
            }
            return false;
        }
        globalThis.modeFirst = check({mode:'navigate',method:'TRACE'}, 'navigate');
        globalThis.methodFirst = check({method:'TRACE',headers:{'bad name':'x'}}, 'TRACE');
        globalThis.later = false;
        fetch(url,{get body(){throw new TypeError('body');},get cache(){later=true;}})
            .catch(e=>{globalThis.early = e instanceof TypeError && !later;});
    ",
    )
    .unwrap();
    for key in ["modeFirst", "methodFirst", "early"] {
        assert!(
            matches!(vm.get_global(key), Some(JsValue::Boolean(true))),
            "{key}"
        );
    }
}

#[test]
fn request_init_detach_during_conversion() {
    let mut vm = mock_vm(vec![]);
    let detach = vm.inner.create_native_function("detach", |ctx, _, args| {
        let JsValue::Object(id) = args[0] else {
            unreachable!()
        };
        super::super::host::array_buffer::array_buffer_detach(ctx.vm, id);
        Ok(JsValue::Undefined)
    });
    vm.set_global("detach", JsValue::Object(detach));
    vm.eval(
        r"
        const data = new Uint8Array([65]);
        const init = {body:data, get method(){detach(data.buffer); return 'POST';}};
        const req = new Request('http://example.com/', init);
        req.text().then(s=>{globalThis.empty = s === '';});
    ",
    )
    .unwrap();
    assert!(matches!(
        vm.get_global("empty"),
        Some(JsValue::Boolean(true))
    ));
}

#[test]
fn body_init_fetch_stream_rejection_precedes_string_and_dictionary_getters() {
    let mut vm = mock_vm(vec![]);
    vm.eval(
        r"
        const url = 'http://example.com/';
        const stream = new ReadableStream();
        globalThis.reads = 0;
        stream.toString = () => { reads++; return 'unexpected'; };
        const init = {body: stream, get cache(){ reads++; }, method: 'POST'};
        try { new Request(url, init); } catch(e) { globalThis.req = e instanceof TypeError; }
        try { new Response(stream, {get status(){ reads++; return 200; }}); }
        catch(e) { globalThis.res = e instanceof TypeError; }
        fetch(url, init).catch(e => { globalThis.call = e instanceof TypeError; });
    ",
    )
    .unwrap();
    for key in ["req", "res", "call"] {
        assert_eq!(vm.get_global(key), Some(JsValue::Boolean(true)), "{key}");
    }
    assert_eq!(vm.get_global("reads"), Some(JsValue::Number(0.0)));
}
