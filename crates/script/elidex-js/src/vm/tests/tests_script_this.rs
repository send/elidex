//! `this` at the top level of a classic script is the global object's this
//! value (ECMA-262 §16.1.6 ScriptEvaluation runs the body in the global
//! environment; §9.1.1.4.9 GetThisBinding returns `[[GlobalThisValue]]`,
//! whatever the strictness).
//!
//! Every script here throws a distinct string on the first failed assertion.

use super::super::Vm;

/// Evaluate `source` as a classic script; a thrown value fails the test.
fn run(vm: &mut Vm, source: &str) {
    if let Err(error) = vm.eval(source) {
        let text = vm.inner.exception_text(&error);
        panic!("{text}\n  script: {source}");
    }
}

fn run_fresh(source: &str) {
    run(&mut Vm::new(), source);
}

#[test]
fn top_level_this_is_the_global_object() {
    run_fresh("if (this !== globalThis) throw 'T1';");
}

#[test]
fn top_level_this_reaches_arrows_and_nested_statements() {
    run_fresh("const f = () => this; if (f() !== globalThis) throw 'A1';");
    run_fresh("const f = () => () => () => this; if (f()()() !== globalThis) throw 'A2';");
    run_fresh("{ { if (this !== globalThis) throw 'B1'; } }");
    run_fresh("try { if (this !== globalThis) throw 'C1'; } finally {}");
    run_fresh("try { throw 0 } catch (e) { if (this !== globalThis) throw 'C2'; }");
    run_fresh("if (`${this === globalThis}` !== 'true') throw 'L1';");
}

#[test]
fn class_parts_that_take_the_outer_this_see_the_global_object() {
    run_fresh(
        "class C { [(() => this === globalThis ? 'k' : 'bad')()] = 1 } \
         if (new C().k !== 1) throw 'K1';",
    );
    run_fresh(
        "class C { [(() => this === globalThis ? 'm' : 'bad')()]() { return 2 } } \
         if (new C().m() !== 2) throw 'K2';",
    );
    run_fresh(
        "let seen; class B {} class C extends (seen = this, B) {} \
         if (seen !== globalThis) throw 'K3';",
    );
}

#[test]
fn function_method_and_class_this_are_unchanged() {
    run_fresh("function f() { return this } if (f() !== undefined) throw 'U1';");
    run_fresh("const o = { m() { return this } }; if (o.m() !== o) throw 'U2';");
    run_fresh("class C { static { if (this !== C) throw 'U3'; } }");
    run_fresh("class C { static x = this; } if (C.x !== C) throw 'U4';");
    run_fresh(
        "class C { x = this; f = () => this; } const c = new C(); \
         if (c.x !== c) throw 'U5'; if (c.f() !== c) throw 'U6';",
    );
}

#[test]
fn writes_through_top_level_this_create_globals() {
    run_fresh("this.x = 1; if (globalThis.x !== 1) throw 'W1'; if (x !== 1) throw 'W2';");
    run_fresh(
        "(function (root) { root.y = 2; })(this); \
         if (globalThis.y !== 2) throw 'W3';",
    );
}

const LIBRARY_WRAPPERS: &str = "\
(function (root, factory) { root.LibA = factory(); })(this, function () { return 1; });
(function (root, factory) { root.LibB = factory(); })(
    typeof self !== 'undefined' ? self : this, function () { return 2; });
(function (root, factory) { root.LibC = factory(); })(globalThis, function () { return 3; });
if (LibA !== 1) throw 'M1';
if (LibB !== 2) throw 'M2';
if (LibC !== 3) throw 'M3';
";

#[test]
fn library_wrapper_forms_define_globals() {
    run_fresh(LIBRARY_WRAPPERS);
}

#[cfg(feature = "engine")]
mod scopes {
    #![allow(unsafe_code)]

    use std::rc::Rc;

    use elidex_ecs::EcsDom;
    use elidex_net::broker::NetworkHandle;
    use elidex_net::CredentialsMode;
    use elidex_script_session::SessionCore;
    use url::Url;

    use super::super::super::test_helpers::with_page;
    use super::super::super::Vm;
    use super::super::tests_worker::{bind_worker_vm, js_response, with_worker_vm, WORKER_URL};
    use super::{run, LIBRARY_WRAPPERS};

    #[test]
    fn window_top_level_this_is_window() {
        with_page(|vm| {
            run(vm, "if (this !== globalThis) throw 'N1';");
            run(vm, "if (this !== window) throw 'N2';");
            run(
                vm,
                "this.viaThis = 4; if (window.viaThis !== 4) throw 'N3';",
            );
            run(vm, LIBRARY_WRAPPERS);
        });
    }

    #[test]
    fn event_handler_attribute_this_is_the_element() {
        with_page(|vm| {
            run(
                vm,
                "el.setAttribute('onclick', 'globalThis.seen = this'); \
                 el.dispatchEvent(new Event('click')); \
                 if (seen !== el) throw 'H1';",
            );
        });
    }

    #[test]
    fn dedicated_worker_top_level_this_is_self() {
        with_worker_vm("", WORKER_URL, true, |vm| {
            run(vm, "if (this !== self) throw 'D1';");
            run(vm, "if (this !== globalThis) throw 'D2';");
            run(vm, LIBRARY_WRAPPERS);
        });
    }

    #[test]
    fn service_worker_top_level_this_is_self() {
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut vm = Vm::new_service_worker(
            Url::parse("https://example.com/").unwrap(),
            Url::parse("https://example.com/sw.js").unwrap(),
            true,
            CredentialsMode::SameOrigin,
            elidex_plugin::EngineMode::BrowserCompat,
        );
        unsafe { bind_worker_vm(&mut vm, &mut session, &mut dom, doc) };
        run(&mut vm, "if (this !== self) throw 'S1';");
        run(&mut vm, "if (this !== globalThis) throw 'S2';");
        run(&mut vm, LIBRARY_WRAPPERS);
        drop(vm);
        drop(session);
        drop(dom);
    }

    #[test]
    fn imported_script_top_level_this_is_self() {
        let helper = "https://example.com/app/helper.js";
        let response = js_response(
            helper,
            "application/javascript",
            b"if (this !== self) throw 'I1'; this.imported = 5;",
        );
        with_worker_vm("", WORKER_URL, true, |vm| {
            let handle = Rc::new(NetworkHandle::mock_with_responses(vec![(
                Url::parse(helper).unwrap(),
                Ok(response),
            )]));
            vm.install_network_handle(handle);
            run(
                vm,
                "importScripts('helper.js'); if (self.imported !== 5) throw 'I2';",
            );
        });
    }
}
