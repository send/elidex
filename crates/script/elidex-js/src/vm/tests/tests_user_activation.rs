//! What a page observes of the user activation of its Window (HTML §6.4): the history
//! handling of `location` (§7.2.4) and `window.open` (§7.2.2.1).

#![cfg(feature = "engine")]

use std::time::Instant;

use elidex_ecs::{EcsDom, TRANSIENT_ACTIVATION_DURATION};
use elidex_plugin::parse_sandboxing_directive;
use elidex_script_session::{
    NavigationRequest, NavigationType, OpenTabRequest, SessionCore, WindowOpenIntent,
};

use super::super::test_helpers::{bind_vm, with_bound_vm};
use super::super::value::JsValue;
use super::super::Vm;

/// The user activation of the Window when the script runs.
#[derive(Clone, Copy, Debug)]
enum Activation {
    Never,
    Now,
    /// As long ago as transient activation lasts.
    Ended,
}

fn activate(vm: &mut Vm, activation: Activation) {
    let now = Instant::now();
    let last = match activation {
        Activation::Never => return,
        Activation::Now => now,
        Activation::Ended => now.checked_sub(TRANSIENT_ACTIVATION_DURATION).unwrap(),
    };
    let host = vm.host_data().unwrap();
    let window = host.window_entity().unwrap();
    host.dom().notify_user_activation(window, last);
}

fn is_active(vm: &mut Vm) -> bool {
    let host = vm.host_data().unwrap();
    let window = host.window_entity().unwrap();
    host.dom().has_transient_activation(window, Instant::now())
}

/// Run `f` in a VM bound to a document that is still loading.
#[allow(unsafe_code)]
fn with_loading_document(f: impl FnOnce(&mut Vm)) {
    with_bound_vm(
        |vm, session, dom, doc| {
            // SAFETY: `with_bound_vm` keeps `session` / `dom` live until its guard
            // unbinds, and nothing touches them through a Rust reference meanwhile.
            unsafe { bind_vm(vm, session, dom, doc) };
        },
        |vm| {
            vm.inner
                .navigation
                .set_current_url(Some(url::Url::parse("https://example.com/").unwrap()));
            f(vm);
        },
    );
}

fn take_nav(vm: &mut Vm) -> Option<NavigationRequest> {
    vm.inner.navigation.pending_navigation.take()
}

/// The history handling that `script` requests.
fn nav_type(script: &str, activation: Activation) -> NavigationType {
    let mut requested = None;
    with_loading_document(|vm| {
        activate(vm, activation);
        vm.eval(script).unwrap();
        requested = take_nav(vm).map(|nav| nav.nav_type);
    });
    requested.unwrap()
}

/// W17 a.
#[test]
fn location_pushes_while_loading_with_activation() {
    use NavigationType::{Push, Replace};
    for (script, expected) in [
        ("location.href = '/a'", Push),
        ("location.assign('/a')", Push),
        ("location.replace('/a')", Replace),
    ] {
        assert_eq!(nav_type(script, Activation::Now), expected, "{script}");
    }
}

/// W17 b.
#[test]
fn location_replaces_while_loading_without_activation() {
    for activation in [Activation::Never, Activation::Ended] {
        for script in [
            "location.href = '/a'",
            "location.assign('/a')",
            "location.replace('/a')",
        ] {
            assert_eq!(
                nav_type(script, activation),
                NavigationType::Replace,
                "{script}, {activation:?}"
            );
        }
    }
}

/// W18a.
#[test]
fn open_top_by_user_activation_needs_the_activation() {
    for (activation, expected) in [
        (Activation::Now, Some("https://example.com/x")),
        (Activation::Never, None),
        (Activation::Ended, None),
    ] {
        with_loading_document(|vm| {
            let host = vm.host_data().unwrap();
            host.set_iframe_depth(1);
            host.set_sandbox_flags(parse_sandboxing_directive(
                "allow-scripts allow-top-navigation-by-user-activation",
            ));
            activate(vm, activation);
            let result = vm.eval("window.open('/x', '_top')").unwrap();
            assert!(matches!(result, JsValue::Null), "{activation:?}");
            let nav = take_nav(vm);
            assert_eq!(
                nav.as_ref().map(|nav| nav.url.as_str()),
                expected,
                "{activation:?}"
            );
            if let Some(nav) = nav {
                assert_eq!(nav.nav_type, NavigationType::Push);
            }
            assert!(vm.inner.navigation.pending_window_open.is_empty());
        });
    }
}

/// W20 a.
#[test]
fn an_open_consumes_the_activation_before_it_returns() {
    with_loading_document(|vm| {
        activate(vm, Activation::Now);
        vm.eval("window.open('/x'); location.href = '/y'").unwrap();
        assert!(!is_active(vm));
        let opens: Vec<_> = vm.inner.navigation.pending_window_open.drain(..).collect();
        assert_eq!(
            opens,
            [WindowOpenIntent::Popup(OpenTabRequest {
                url: "https://example.com/x".to_string()
            })]
        );
        let nav = take_nav(vm).unwrap();
        assert_eq!(nav.url, "https://example.com/y");
        assert_eq!(nav.nav_type, NavigationType::Replace);
    });
}

#[test]
#[allow(unsafe_code)]
fn the_activation_outlives_an_unbind() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    // SAFETY: `session` and `dom` outlive the bracket, and only the VM uses them in it.
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, doc) };
    activate(&mut vm, Activation::Now);
    vm.unbind();
    // SAFETY: as above.
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, doc) };
    let active = is_active(&mut vm);
    vm.unbind();
    assert!(active);
}
