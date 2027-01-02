//! S5-4c VM sandbox method gates — simple dialogs (WHATWG HTML §8.9.1) +
//! `window.open` (§7.2.2.1 window open steps).
//!
//! The modal oracle is the chokepoint's **return shape** (alert → undefined /
//! confirm → false / prompt → null on BOTH gate branches — the permanent
//! §8.9.1 step-4 opt-in makes the gate behaviorally invisible, memo E12) plus
//! WebIDL argument-conversion observability.  The `window.open` oracle is the
//! **requests of the document**: whether a call asks for a navigation (own
//! context) or an open (a `Popup` or a `NamedFrame`), or is blocked (a blocked
//! call requests nothing), per target × sandbox-flag row — and the call ORDER
//! preserved across popup / named opens.

#![cfg(feature = "engine")]

use elidex_plugin::{parse_sandboxing_directive, SandboxingFlagSet};
use elidex_script_session::{
    NamedFrameNavigation, NavigationType, OpenTabRequest, SessionCore, WindowOpenIntent,
};

use super::super::host_data::HostData;
use super::super::test_helpers::{bind_vm, take_requests, with_loaded_document_at, TakenRequests};
use super::super::value::JsValue;
use super::super::Vm;

/// A VM with `HostData` installed (so sandbox flags can be configured — the
/// natives read them via `host_opt`, no DOM bind required) and a committed
/// tuple base URL so relative `window.open` inputs resolve like
/// `location.assign` inputs.
fn vm_with_flags(flags: SandboxingFlagSet) -> Vm {
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    vm.host_data()
        .expect("HostData was just installed")
        .set_sandbox_flags(flags);
    vm.inner
        .navigation
        .set_current_url(Some(url::Url::parse("https://example.com/").unwrap()));
    vm
}

fn eval_bool(vm: &mut Vm, src: &str) -> bool {
    match vm.eval(src).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected boolean, got {other:?} (src: {src})"),
    }
}

fn eval_string(vm: &mut Vm, src: &str) -> String {
    match vm.eval(src).unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?} (src: {src})"),
    }
}

/// Run `f` in a VM whose bound document is completely loaded and has `flags`.
fn with_flags<R>(flags: SandboxingFlagSet, f: impl FnOnce(&mut Vm) -> R) -> R {
    with_loaded_document_at("https://example.com/", |vm| {
        vm.host_data().unwrap().set_sandbox_flags(flags);
        f(vm)
    })
}

/// What `call`, a `window.open` that returns null, requests of a document with `flags`.
fn requested(flags: SandboxingFlagSet, call: &str) -> TakenRequests {
    with_flags(flags, |vm| {
        assert!(eval_bool(vm, &format!("{call} === null;")), "{call}");
        take_requests(vm)
    })
}

/// The one navigation that `call` requests, which opens nothing.
fn requested_navigation(flags: SandboxingFlagSet, call: &str) -> (String, NavigationType) {
    let requests = requested(flags, call);
    assert!(requests.opens.is_empty(), "{call}: {:?}", requests.opens);
    let navigation = requests.navigation.expect("a navigation was requested");
    (navigation.url, navigation.nav_type)
}

/// The one open that `call` requests, which navigates nothing.
fn requested_open(flags: SandboxingFlagSet, call: &str) -> WindowOpenIntent {
    let mut requests = requested(flags, call);
    assert!(requests.navigation.is_none(), "{call}");
    let open = requests.opens.pop().expect("an open was requested");
    assert!(requests.opens.is_empty(), "{call}: {:?}", requests.opens);
    open
}

fn popup(url: &str) -> WindowOpenIntent {
    WindowOpenIntent::Popup(OpenTabRequest {
        url: url.to_string(),
    })
}

fn named(name: &str, url: Option<&str>, aux_nav_allowed: bool) -> WindowOpenIntent {
    WindowOpenIntent::NamedFrame(NamedFrameNavigation {
        name: name.to_string(),
        url: url.map(str::to_string),
        aux_nav_allowed,
    })
}

const UNSANDBOXED: SandboxingFlagSet = SandboxingFlagSet::unsandboxed();

// ---------------------------------------------------------------------------
// Simple dialogs — the §8.9.1 return-shape triple on both gate branches
// ---------------------------------------------------------------------------

/// The spec's step-1 return triple: alert → undefined / confirm → false /
/// prompt → null (§8.9.1 method steps).  Asserted as one combined check so
/// every flag row pins all three shapes.
fn assert_modal_return_triple(vm: &mut Vm) {
    assert!(eval_bool(
        vm,
        "window.alert('m') === undefined \
         && window.confirm('m') === false \
         && window.prompt('m', 'd') === null;",
    ));
}

#[test]
fn modals_return_triple_unsandboxed() {
    let mut vm = vm_with_flags(SandboxingFlagSet::unsandboxed());
    assert_modal_return_triple(&mut vm);
    // Also reachable as bare globals (Window methods on the prototype).
    assert!(eval_bool(
        &mut vm,
        "alert() === undefined && confirm() === false && prompt() === null;",
    ));
}

#[test]
fn modals_return_triple_sandboxed_no_allow_modals() {
    // `all_represented()` = maximum restriction → the sandboxed modals flag is set
    // (§8.9.1 cannot-show step 1 fires).  The observable shape is IDENTICAL
    // to the unsandboxed row — no throw, same returns (E12: the oracle is
    // the return shape, not a UI diff).
    let mut vm = vm_with_flags(SandboxingFlagSet::all_represented());
    assert_modal_return_triple(&mut vm);
}

#[test]
fn modals_return_triple_with_allow_modals() {
    // `allow-modals` clears step 1; the permanent step-4 opt-in still keeps
    // the triple identical (presentation never happens).
    let mut vm = vm_with_flags(parse_sandboxing_directive("allow-modals"));
    assert_modal_return_triple(&mut vm);
}

#[test]
fn modal_arg_coercion_runs_even_when_sandboxed() {
    // WebIDL argument conversion precedes the method steps, so a passed
    // object's `toString` MUST run even when the modals gate would return
    // at step 1 — and `prompt` converts BOTH of its arguments.
    let mut vm = vm_with_flags(SandboxingFlagSet::all_represented());
    vm.eval(
        "globalThis.calls = ''; \
         function probe(tag) { \
             return { toString: function () { globalThis.calls += tag; return tag; } }; \
         } \
         window.alert(probe('a')); \
         window.confirm(probe('c')); \
         window.prompt(probe('p'), probe('q'));",
    )
    .unwrap();
    assert_eq!(eval_string(&mut vm, "globalThis.calls;"), "acpq");
}

// ---------------------------------------------------------------------------
// window.open — target × flag dispatch onto the requests of the document
// ---------------------------------------------------------------------------

/// Without a bound document there is no owner of a request: the calls return as they do
/// with one, and a document that is bound later has none of them.
#[test]
#[allow(unsafe_code)]
fn calls_without_a_bound_document_request_nothing() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let document = dom.create_document_root();
    let base = url::Url::parse("https://example.com/").unwrap();
    vm.inner.navigation.set_current_url(Some(base));
    let calls = "window.open('/x', '_blank') === null \
                 && window.open('/x', 'frameA') === null \
                 && window.open('/x', '_self') === null \
                 && location.assign('/x') === undefined \
                 && location.reload() === undefined;";
    // Neither without `HostData` nor with one that is not bound.
    assert!(vm.host_data().is_none());
    assert!(eval_bool(&mut vm, calls));
    vm.install_host_data(HostData::new());
    assert!(eval_bool(&mut vm, calls));

    // SAFETY: `session` and `dom` outlive the bracket, and nothing else touches them in it.
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, document) };
    assert!(take_requests(&mut vm).is_empty());
    // The same calls with the document bound.
    assert!(eval_bool(&mut vm, calls));
    let requests = take_requests(&mut vm);
    assert!(requests.navigation.is_some());
    assert_eq!(requests.opens.len(), 2);
    vm.unbind();
}

#[test]
fn open_blank_unsandboxed_requests_a_tab_and_returns_null() {
    // Returns null on the gate-passed path too (WindowProxy = S5-8).
    assert_eq!(
        requested_open(
            UNSANDBOXED,
            "window.open('https://other.example/p', '_blank')"
        ),
        popup("https://other.example/p")
    );
}

#[test]
fn open_blank_is_popup_gated() {
    // §7.3.1.7 step 8 sandboxed-auxiliary-navigation case: a blocked popup is a silent
    // null, and no request is written. An empty target is `_blank` (§7.2.2.1 step 5).
    for target in ["_blank", ""] {
        let call = format!("window.open('https://other.example/', '{target}')");
        assert!(requested(SandboxingFlagSet::all_represented(), &call).is_empty());
        assert_eq!(
            requested_open(parse_sandboxing_directive("allow-popups"), &call),
            popup("https://other.example/"),
            "{target:?}"
        );
    }
}

#[test]
fn open_top_is_gated_by_top_navigation() {
    // Gate passed → a navigation of the own context (single-navigable model routing),
    // with the RESOLVED absolute URL — the same shape `location.assign` requests.
    let call = "window.open('/x', '_top')";
    assert!(requested(SandboxingFlagSet::all_represented(), call).is_empty());
    assert_eq!(
        requested_navigation(parse_sandboxing_directive("allow-top-navigation"), call),
        ("https://example.com/x".to_string(), NavigationType::Push)
    );
}

#[test]
fn open_self_is_never_popup_gated() {
    // §7.3.1.7 resolves `_self` to the current navigable before any flag
    // check — maximum restriction still navigates the own context.
    assert_eq!(
        requested_navigation(
            SandboxingFlagSet::all_represented(),
            "window.open('/y', '_self')"
        ),
        ("https://example.com/y".to_string(), NavigationType::Push)
    );
}

#[test]
fn open_named_snapshots_the_aux_verdict() {
    // A named target is never blocked at the call — the §7.3.1.7 step-3
    // flag-set snapshot rides the payload for the shell's MISS branch.
    for (flags, aux_nav_allowed) in [
        (SandboxingFlagSet::all_represented(), false),
        (parse_sandboxing_directive("allow-popups"), true),
    ] {
        assert_eq!(
            requested_open(flags, "window.open('/f', 'frameA')"),
            named("frameA", Some("https://example.com/f"), aux_nav_allowed)
        );
    }
}

#[test]
fn open_keyword_detection_is_ascii_case_insensitive() {
    // "_BLANK" is the `_blank` keyword (§7.3.1.7), not a frame name.
    assert_eq!(
        requested_open(
            UNSANDBOXED,
            "window.open('https://other.example/', '_BLANK')"
        ),
        popup("https://other.example/")
    );
}

#[test]
fn open_invalid_url_throws_syntax_error_dom_exception() {
    // §7.2.2.1 step 4.2: "If urlRecord is failure, then throw a
    // \"SyntaxError\" DOMException" — thrown at the boundary, BEFORE any
    // dispatch (no request is written).
    with_flags(UNSANDBOXED, |vm| {
        assert!(eval_bool(
            vm,
            "var thrown = null;\
             try { window.open('http://[invalid', '_blank'); } \
             catch (e) { thrown = e; }\
             thrown && thrown.name === 'SyntaxError' \
             && thrown instanceof DOMException;",
        ));
        assert!(take_requests(vm).is_empty());
        vm.eval("window.open('http://valid.example/', '_blank');")
            .unwrap();
        assert_eq!(take_requests(vm).opens, [popup("http://valid.example/")]);
    });
}

#[test]
fn open_no_args_opens_about_blank_tab() {
    // WebIDL defaults: url = "" (→ about:blank, §7.2.2.1 step 15.3),
    // target = "_blank".
    assert_eq!(
        requested_open(UNSANDBOXED, "window.open()"),
        popup("about:blank")
    );
}

#[test]
fn open_empty_url_to_existing_navigable_is_a_noop() {
    // §7.2.2.1 window open steps: an empty url leaves urlRecord NULL (step
    // 3-4), and step 16.1 navigates an EXISTING navigable only for a
    // non-null urlRecord — so `window.open("", "_self")` (and `_top` /
    // `_parent`, all the own-context targets in the single-navigable model)
    // is a NO-OP that preserves the current document, NOT a navigation to
    // about:blank.
    for target in ["_self", "_top", "_parent"] {
        for empty in ["''", "undefined"] {
            let call = format!("window.open({empty}, '{target}')");
            assert!(requested(UNSANDBOXED, &call).is_empty(), "{call}");
        }
        // The same call with a URL.
        let call = format!("window.open('/x', '{target}')");
        assert_eq!(
            requested_navigation(UNSANDBOXED, &call).0,
            "https://example.com/x"
        );
    }
}

#[test]
fn open_empty_url_named_target_carries_none_urlrecord() {
    // §7.2.2.1: an empty-url named open snapshots a NULL urlRecord into the
    // request (`url: None`), leaving the existing-vs-new navigable choice —
    // step 16.1 no-op on HIT vs step 15.3 about:blank on MISS — to the
    // shell's frame-tree lookup at drain time.
    assert_eq!(
        requested_open(
            parse_sandboxing_directive("allow-popups"),
            "window.open('', 'frameA')"
        ),
        named("frameA", None, true)
    );
}

#[test]
fn open_whitespace_only_url_is_not_the_empty_string() {
    // §7.2.2.1 step 4 keys on the *JS* empty string, so a whitespace-only
    // url is NOT empty and IS encoding-parsed: the WHATWG URL parser strips
    // the leading/trailing spaces and resolves the empty relative reference
    // to the document URL → a NON-null urlRecord → step 16.1 navigates the
    // existing navigable to the current URL. A trim-based empty check would
    // make this a no-op and fail here.
    assert_eq!(
        requested_navigation(UNSANDBOXED, "window.open('   ', '_self')").0,
        "https://example.com/"
    );
}

#[test]
fn opens_of_both_kinds_keep_the_call_order() {
    // Popups and named targets both become user-visible browser actions, so they are
    // requested in the order of the calls, also around a navigation between them.
    with_flags(UNSANDBOXED, |vm| {
        vm.eval(
            "window.open('/first', 'missing'); \
             window.open('/second', '_blank'); \
             location.assign('/own'); \
             window.open('/third', 'other'); \
             window.open('/fourth', '_blank');",
        )
        .unwrap();
        let requests = take_requests(vm);
        assert_eq!(
            requests.opens,
            [
                named("missing", Some("https://example.com/first"), true),
                popup("https://example.com/second"),
                named("other", Some("https://example.com/third"), true),
                popup("https://example.com/fourth"),
            ]
        );
        assert_eq!(requests.navigation.unwrap().url, "https://example.com/own");
    });
}

#[test]
fn opens_over_the_bound_are_dropped() {
    // A runaway `while (true) window.open(...)` loop stops adding work instead of rotating
    // which opens survive (contrast `pending_history`, which evicts the oldest), so the
    // EARLIEST calls are left, in call order.
    with_flags(UNSANDBOXED, |vm| {
        vm.eval("for (let i = 0; i < 1100; i++) { window.open('/p' + i, '_blank'); }")
            .unwrap();
        let opens = take_requests(vm).opens;
        assert_eq!(opens.len(), 1024);
        assert_eq!(opens[0], popup("https://example.com/p0"));
        assert_eq!(opens[1023], popup("https://example.com/p1023"));
    });
}

#[test]
fn open_features_string_is_converted_then_ignored() {
    // `features` is WebIDL-converted (side effects observable) then ignored
    // (tokenization = S5-8); junk and `null` (`[LegacyNullToEmptyString]`)
    // both leave the call functional.
    with_flags(UNSANDBOXED, |vm| {
        vm.eval(
            "globalThis.fRan = false; \
             window.open('https://a.example/', '_blank', \
                         { toString: function () { globalThis.fRan = true; return 'x=1,junk'; } }); \
             window.open('https://b.example/', '_blank', null);",
        )
        .unwrap();
        assert!(eval_bool(vm, "globalThis.fRan;"));
        assert_eq!(
            take_requests(vm).opens,
            [popup("https://a.example/"), popup("https://b.example/")]
        );
    });
}
