//! Constructor — URL validation + `protocols` argument.

use crate::vm::tests::{assert_eval_number, assert_eval_string};
use crate::vm::value::JsValue;

use super::with_ws_vm;

// ---------------------------------------------------------------------------
// Constructor: success path + URL validation
// ---------------------------------------------------------------------------

#[test]
fn ctor_accepts_ws_url() {
    with_ws_vm(false, |vm| {
        vm.eval("globalThis.s = new WebSocket('ws://example.com/socket');")
            .expect("ctor succeeds");
        assert_eval_number(vm, "s.readyState", 0.0);
    });
}

#[test]
fn ctor_accepts_wss_url() {
    with_ws_vm(true, |vm| {
        vm.eval("globalThis.s = new WebSocket('wss://example.com/socket');")
            .expect("wss should succeed on https page");
    });
}

#[test]
fn ctor_promotes_http_to_ws() {
    // WebSockets §3.1 constructor step 4 changes the HTTP scheme to ws.
    with_ws_vm(false, |vm| {
        vm.eval("globalThis.s = new WebSocket('http://example.com/socket');")
            .expect("http promotes to ws");
        match vm.eval("s.url").unwrap() {
            JsValue::String(id) => {
                let s = vm.get_string(id);
                assert!(s.starts_with("ws://"), "expected ws:// prefix, got: {s}");
            }
            other => panic!("url should be String, got {other:?}"),
        }
    });
}

#[test]
fn ctor_promotes_https_to_wss() {
    with_ws_vm(true, |vm| {
        vm.eval("globalThis.s = new WebSocket('https://example.com/socket');")
            .expect("https promotes to wss");
        match vm.eval("s.url").unwrap() {
            JsValue::String(id) => {
                let s = vm.get_string(id);
                assert!(s.starts_with("wss://"), "expected wss:// prefix, got: {s}");
            }
            other => panic!("url should be String, got {other:?}"),
        }
    });
}

#[test]
fn ctor_rejects_unsupported_scheme() {
    with_ws_vm(false, |vm| {
        let err = vm
            .eval("new WebSocket('ftp://example.com/socket');")
            .unwrap_err();
        let msg = format!("{err:?}");
        assert!(
            msg.contains("Syntax") && msg.contains("scheme"),
            "expected SyntaxError mentioning scheme, got: {msg}"
        );
    });
}

#[test]
fn ctor_rejects_fragment() {
    // WebSockets §3.1 constructor step 7 rejects a non-null fragment.
    // This assertion checks the diagnostic text.
    with_ws_vm(false, |vm| {
        let err = vm
            .eval("new WebSocket('ws://example.com/socket#frag');")
            .unwrap_err();
        let msg = format!("{err:?}");
        assert!(
            msg.contains("Syntax") && msg.contains("fragment"),
            "expected SyntaxError mentioning fragment, got: {msg}"
        );
    });
}

#[test]
fn ctor_resolves_window_paths_before_scheme_normalization() {
    with_ws_vm(false, |vm| {
        assert_eval_string(
            vm,
            "new WebSocket('not a url at all').url",
            "ws://example.com/not%20a%20url%20at%20all",
        );
    });
    with_ws_vm(true, |vm| {
        for (input, expected) in [
            ("", "wss://example.com/page"),
            ("?x", "wss://example.com/page?x"),
            ("//other.example/path", "wss://other.example/path"),
            (r"\uD800", "wss://example.com/%EF%BF%BD"),
            ("wss://other.example/ws", "wss://other.example/ws"),
        ] {
            assert_eval_string(vm, &format!("new WebSocket('{input}').url"), expected);
        }
    });
}

#[test]
fn ctor_rejects_invalid_host_and_relative_fragment() {
    with_ws_vm(false, |vm| {
        for input in ["http://[", "#fragment"] {
            let err = vm.eval(&format!("new WebSocket('{input}')")).unwrap_err();
            let msg = format!("{err:?}");
            assert!(msg.contains("Syntax"), "expected SyntaxError, got: {msg}");
            assert!(vm.host_data().unwrap().websocket_states.is_empty());
        }
    });
}

#[test]
fn ctor_rejects_missing_url_arg() {
    with_ws_vm(false, |vm| {
        let err = vm.eval("new WebSocket();").unwrap_err();
        let msg = format!("{err:?}");
        assert!(
            msg.contains("argument") || msg.contains("required"),
            "expected arity error, got: {msg}"
        );
    });
}

#[test]
fn ctor_rejects_mixed_content() {
    // https page + ws:// URL → SecurityError (DOMException).
    with_ws_vm(true, |vm| {
        let err = vm
            .eval("new WebSocket('ws://example.com/socket');")
            .unwrap_err();
        let msg = format!("{err:?}");
        assert!(
            msg.contains("Security") || msg.contains("insecure"),
            "expected SecurityError, got: {msg}"
        );
    });
}

#[test]
fn ctor_requires_new_operator() {
    super::super::assert_ctor_requires_new("WebSocket('ws://example.com/socket')", "WebSocket");
}

// ---------------------------------------------------------------------------
// Constructor: protocols arg
// ---------------------------------------------------------------------------

#[test]
fn ctor_accepts_single_string_protocol() {
    with_ws_vm(false, |vm| {
        vm.eval("new WebSocket('ws://example.com/socket', 'chat');")
            .expect("single string protocol ok");
    });
}

#[test]
fn ctor_accepts_array_of_protocols() {
    with_ws_vm(false, |vm| {
        vm.eval("new WebSocket('ws://example.com/socket', ['chat', 'superchat']);")
            .expect("array of distinct protocols ok");
    });
}

/// Construct a WebSocket with `protocols_js` (a JS expression) inside `try`, evaluate
/// `catch_expr` on the caught `e`, and assert it equals `expected`.
fn assert_ctor_protocols_throw(protocols_js: &str, catch_expr: &str, expected: &str) {
    with_ws_vm(false, |vm| {
        vm.eval(&format!(
            "try {{ new WebSocket('ws://example.com/socket', {protocols_js}) }} catch (e) {{ globalThis.r = {catch_expr} }}"
        ))
        .expect("eval ok");
        assert_eval_string(vm, "r", expected);
    });
}

#[test]
fn ctor_rejects_empty_protocol() {
    assert_ctor_protocols_throw(
        "''",
        "e.name + '|' + e.message",
        "SyntaxError|Failed to construct 'WebSocket': empty sub-protocol is not allowed",
    );
}

#[test]
fn ctor_rejects_protocol_with_separator() {
    // RFC 9110 §5.6.2 `token`: a comma is a delimiter, not a tchar.
    assert_ctor_protocols_throw(
        "'bad,protocol'",
        "e.name + '|' + e.message",
        "SyntaxError|Failed to construct 'WebSocket': sub-protocol 'bad,protocol' contains a character not allowed by RFC 7230 token ABNF",
    );
}

#[test]
fn ctor_rejects_protocol_with_space() {
    // RFC 9110 §5.6.2 `token`: SP is not a tchar.
    assert_ctor_protocols_throw(
        "'bad protocol'",
        "e.name + '|' + e.message",
        "SyntaxError|Failed to construct 'WebSocket': sub-protocol 'bad protocol' contains a character not allowed by RFC 7230 token ABNF",
    );
}

#[test]
fn ctor_rejects_duplicate_protocols() {
    assert_ctor_protocols_throw(
        "['chat', 'chat']",
        "e.name + '|' + e.message",
        "SyntaxError|Failed to construct 'WebSocket': duplicate sub-protocol 'chat'",
    );
}

#[test]
fn ctor_protocol_collect_precedes_validation() {
    assert_ctor_protocols_throw(
        "['', {toString() { throw new TypeError('t') }}]",
        "e.name + '|' + e.message",
        "TypeError|t",
    );
}

/// The error is an ECMAScript `SyntaxError`, not a `DOMException` (the kind
/// `#11-host-syntaxerror-domexception`'s PR must flip).
#[test]
fn ctor_protocol_error_is_ecmascript_syntaxerror() {
    assert_ctor_protocols_throw(
        "''",
        "(e instanceof DOMException) + '|' + (e instanceof SyntaxError) + '|' + e.name",
        "false|true|SyntaxError",
    );
}

#[test]
fn ctor_protocol_duplicate_comparison_is_exact() {
    with_ws_vm(false, |vm| {
        vm.eval("new WebSocket('ws://example.com/socket', ['chat', 'Chat']);")
            .expect("case-distinct protocols are not duplicates");
    });
}

#[test]
fn ctor_protocol_validation_order() {
    assert_ctor_protocols_throw(
        "['chat', '', 'chat']",
        "e.name + '|' + e.message",
        "SyntaxError|Failed to construct 'WebSocket': empty sub-protocol is not allowed",
    );
}

#[test]
fn sequence_binding_protocols_convert_before_validation() {
    // Web IDL §3.7.1 steps 1.7–9: conversion throws before the invalid
    // host could fail URL parsing (WebSockets §3.1 steps 2–3).
    with_ws_vm(false, |vm| {
        let result = vm
            .eval(
                "let reads=0, err;
             const protocols = [];
             Object.defineProperty(protocols, Symbol.iterator, {get(){
                 reads++;
                 return function(){return ['bad token',{toString(){throw 7}}].values();};
             }});
             try { new WebSocket('http://[', protocols); } catch(e) { err=e; }
             reads===1 && err===7;",
            )
            .unwrap();
        assert_eq!(result, JsValue::Boolean(true));
    });
}

#[test]
fn sequence_binding_protocols_use_single_string_fallback() {
    with_ws_vm(false, |vm| {
        let result = vm
            .eval(
                "let reads=0, conversions=0;
             const protocols = {toString(){ conversions++; return 'chat'; }};
             Object.defineProperty(protocols, Symbol.iterator, {get(){ reads++; return null; }});
             new WebSocket('ws://example.com/socket', protocols);
             reads===1 && conversions===1;",
            )
            .unwrap();
        assert_eq!(result, JsValue::Boolean(true));
    });
}
