use super::{build_doc, run, run_then_read, run_throws};
use crate::vm::test_helpers::bind_vm;
use crate::vm::value::JsValue;
use crate::vm::Vm;
use elidex_custom_elements::{CEState, CustomElementState};
use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

// ---------------------------------------------------------------------------
// D-17b CE / HTMLElement integration tests (slot
// `#11-html-element-constructor-base-vm`). Covers wrapper-prototype
// splice ([C1] §3.2.3 step 14), HTMLElement-on-globalThis ([C1] step
// 1 illegal-ctor + WebIDL §3.7.1 Interface object), the HTMLConstructor
// chain check at define time ([C3] §4.13.4), and `this.method()`
// reachability inside lifecycle callbacks after upgrade.
// ---------------------------------------------------------------------------

#[test]
fn html_element_installed_as_global_constructor() {
    let out = run("typeof HTMLElement === 'function' ? 'yes' : 'no';");
    assert_eq!(out, "yes");
}

#[test]
fn new_html_element_direct_throws() {
    // [C1] §3.2.3 step 1 — `new HTMLElement()` with `NewTarget`
    // pointing at the HTMLElement constructor itself throws TypeError.
    let err = run_throws("new HTMLElement();");
    assert!(
        err.contains("Illegal constructor"),
        "expected Illegal constructor TypeError, got: {err}"
    );
}

#[test]
fn define_accepts_html_element_ctor() {
    // Positive base case — sibling of `define_rejects_non_html_element_ctor`.
    let out = run(
        "customElements.define('my-el', class extends HTMLElement {}); \
         typeof customElements.get('my-el');",
    );
    assert_eq!(out, "function");
}

#[test]
fn define_rejects_non_html_element_ctor() {
    // VM-defined restriction beyond HTML §4.13.4 `define`: the constructor's
    // `[[Prototype]]` chain must reach the cached `HTMLElement` constructor
    // (`#11-ce-define-no-htmlelement-chain-check`).
    let err = run_throws("customElements.define('my-el', class {});");
    assert!(
        err.contains("must extend HTMLElement") || err.contains("HTMLElement"),
        "expected HTMLElement chain-check TypeError, got: {err}"
    );
}

#[test]
fn define_rejects_html_element_itself() {
    // Rejecting `HTMLElement` itself at registration is VM-defined
    // (`#11-ce-define-no-htmlelement-chain-check`). The chain walk starts
    // at the supplied constructor, so it would accept an immediate match.
    // HTML §3.2.3 step 1 rejects direct construction at construction time.
    let err = run_throws("customElements.define('x-a', HTMLElement);");
    assert!(
        err.contains("must extend HTMLElement, not be HTMLElement itself")
            || err.contains("HTMLElement itself"),
        "expected reject-HTMLElement-itself TypeError, got: {err}"
    );
}

#[test]
fn registered_ctor_exposes_no_brand_symbol_to_js() {
    // [C1] §3.2.3 step 5 reverse-map (new.target → constructor_id)
    // lives on `HostData::ce_constructor_to_id` (host-side Rust
    // state). Asserts that NO Symbol-keyed brand leaks onto the
    // ctor JS object — replaces the earlier symbol-brand which
    // `Object.getOwnPropertySymbols` could discover + copy to
    // another ctor for spoofing (D-17b R2 G1).
    let out = run("class MyEl extends HTMLElement {} \
         customElements.define('my-el', MyEl); \
         String(Object.getOwnPropertySymbols(MyEl).length);");
    assert_eq!(
        out, "0",
        "registered CE ctor should expose no brand symbols; got Object.getOwnPropertySymbols length = {out}"
    );
}

#[test]
fn unregistered_ctor_cannot_spoof_registered_definition() {
    // [C1] §3.2.3 step 5 reverse-map is keyed by host-side ObjectId
    // with no JS-visible counterpart, so a user cannot copy/synthesize
    // a brand onto an unregistered ctor to impersonate a registered
    // one. `new Fake()` where Fake extends HTMLElement but was never
    // `define`d must TypeError on the brand check (D-17b R2 G1 + G4
    // joint regression).
    let err = run_throws(
        "class MyEl extends HTMLElement {} \
         customElements.define('my-el', MyEl); \
         class Fake extends HTMLElement {} \
         const sym = Symbol('attacker-brand'); \
         Object.defineProperty(Fake, sym, { value: 0, writable: false, configurable: false }); \
         new Fake();",
    );
    assert!(
        err.contains("not a registered custom element"),
        "expected 'not a registered custom element' rejection; got: {err}"
    );
}

#[test]
fn define_accepts_deep_class_extends_chain() {
    // The VM-defined inheritance check in `define` is bounded by the
    // VM-wide `coerce::PROTO_CHAIN_LIMIT` (10_000), not a smaller
    // bespoke cap. A valid `class extends` chain reaching
    // `HTMLElement` only after many hops must still be accepted at
    // `customElements.define` time. Mirrors `tests_canvas.rs::
    // put_image_data_accepts_deep_prototype_chain` for the sibling
    // brand-check (ImageData).
    let out = run("var Base = HTMLElement; \
         for (var i = 0; i < 100; i++) { Base = class extends Base { }; } \
         customElements.define('deep-el', Base); \
         typeof customElements.get('deep-el');");
    assert_eq!(out, "function");
}

#[test]
fn instanceof_post_upgrade_via_parser_baked() {
    // [C1] §3.2.3 step 14 + D-17b §6 pre-publication invariant —
    // after upgrade the wrapper's prototype chain reaches
    // `MyEl.prototype`, so `instanceof MyEl` returns true.
    let out = run_then_read(
        "globalThis.MyEl = class extends HTMLElement {}; \
         customElements.define('my-el', globalThis.MyEl); \
         var el = document.createElement('my-el'); \
         globalThis.__r = (el instanceof globalThis.MyEl) ? 'yes' : 'no';",
        "globalThis.__r;",
    );
    assert_eq!(out, "yes");
}

#[test]
fn callback_this_dot_helper_method_resolves() {
    // [C1] §3.2.3 step 14 + D-17b §6 pre-publication — the wrapper
    // has `MyEl.prototype` in its chain after upgrade, so
    // `this.helper()` inside a lifecycle callback reaches the
    // class-declared method (Copilot D-17 R6 #1 / R12 #1 closure).
    let out = run_then_read(
        "globalThis.__log = []; \
         class MyEl extends HTMLElement { \
             connectedCallback() { this.helper(); } \
             helper() { globalThis.__log.push('helper-called'); } \
         } \
         customElements.define('my-el', MyEl); \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el);",
        "globalThis.__log.join(',');",
    );
    assert_eq!(out, "helper-called");
}

#[test]
fn user_ctor_super_call_works() {
    // `class extends HTMLElement { constructor() { super(); ... } }`
    // — user-written derived ctor calling super() reaches the
    // HTMLElement constructor's upgrade branch ([C1] step 12+) and
    // produces a fully-upgraded wrapper.
    let out = run_then_read(
        "globalThis.__log = []; \
         class MyEl extends HTMLElement { \
             constructor() { super(); globalThis.__log.push('ctor-ran'); } \
         } \
         customElements.define('my-el', MyEl); \
         document.createElement('my-el');",
        "globalThis.__log.join(',');",
    );
    assert_eq!(out, "ctor-ran");
}

#[test]
fn error_dot_call_does_not_pollute_construct_mode() {
    // Copilot D-17 R6 #1 / R12 #1 closure — `Error.call(this)`
    // inside a class ctor body that was invoked via `new MyEl()`
    // must NOT enter Error's construct branch (no `is_construct()
    // === true` leak from an outer construct frame's
    // `native_construct_stack` entry). Verifies that `Vm::call`'s
    // call-mode entry boundary correctly pushes `None` onto the
    // stack so Error's native ctor sees call mode — without this
    // push, the outer CE-upgrade's `Some(MyEl)` push would still
    // be the stack top when ensure_instance_or_alloc reads it,
    // causing Error to reuse the wrapper as the Error instance
    // and write `name='Error'` / `message='...'` onto the CE
    // wrapper.
    //
    // Probes BOTH the side-effect (constructor ran to completion)
    // AND the wrapper itself (no Error-shaped contamination on
    // the CE entity / wrapper). Earlier draft only checked
    // `__upgraded === 'yes'`, which would silently pass even if
    // the wrapper got polluted — that assertion was orthogonal to
    // the test's docstring claim.
    let out = run_then_read(
        "globalThis.__upgraded = 'no'; \
         globalThis.__poll = 'unset'; \
         class MyEl extends HTMLElement { \
             constructor() { \
                 super(); \
                 try { Error.call(this, 'should not pollute'); } catch (e) {} \
                 globalThis.__upgraded = 'yes'; \
             } \
         } \
         customElements.define('my-el', MyEl); \
         var el = document.createElement('my-el'); \
         globalThis.__poll = (el.message === undefined && el.name === undefined) \
             ? 'clean' : 'polluted:' + el.message + '/' + el.name;",
        "globalThis.__upgraded + '|' + globalThis.__poll;",
    );
    assert_eq!(out, "yes|clean");
}

#[test]
fn new_target_inside_ce_ctor_is_constructor() {
    // [C11] [[Construct]] step 4 — inside a CE class ctor body
    // (post-`super()`), `new.target` is the MyEl constructor
    // (the originally-invoked class).
    let out = run_then_read(
        "globalThis.MyEl = class extends HTMLElement { \
             constructor() { super(); globalThis.__nt = new.target; } \
         }; \
         customElements.define('my-el', globalThis.MyEl); \
         document.createElement('my-el');",
        "(globalThis.__nt === globalThis.MyEl) ? 'same' : 'different';",
    );
    assert_eq!(out, "same");
}

#[test]
fn html_element_call_mode_throws() {
    // `HTMLElement()` invoked as a call (no `new`) — WebIDL
    // constructable-only function requires `new`; rejects with
    // TypeError per D-17b §4.2 step 0.
    let err = run_throws("HTMLElement();");
    assert!(
        err.contains("'new' operator")
            || err.contains("'new' is required")
            || err.contains("Illegal constructor"),
        "expected call-without-new TypeError, got: {err}"
    );
}

// ---------------------------------------------------------------------------
// Upgrading a definition whose constructor is a bound function: `[[Construct]]`
// of the bound function (ECMA-262 §10.4.1.2 step 5) gives the target itself as
// NewTarget, and the target has no definition.
// ---------------------------------------------------------------------------

/// Upgrade one `<x-a>` through `define`, with `X` as the class to define from.
/// Returns what `X`'s constructor saw, the element as script sees it, and its
/// custom element state.
fn upgrade_x_a(define: &str) -> (String, CEState) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(&format!(
        "globalThis.seen = 'not run'; globalThis.thrown = 'nothing'; \
         class X extends HTMLElement {{ \
             constructor() {{ \
                 globalThis.seen = new.target === X; \
                 try {{ super(); }} \
                 catch (e) {{ globalThis.thrown = e.constructor.name; throw e; }} \
             }} \
         }} \
         document.body.innerHTML = '<x-a></x-a>'; \
         {define}"
    ))
    .unwrap();
    let out = vm
        .eval(
            "var el = document.querySelector('x-a'); \
             [seen, thrown, el.matches(':defined'), el instanceof X].join(':')",
        )
        .unwrap();
    let JsValue::String(sid) = out else {
        panic!("expected string, got {out:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    let [element] = dom.query_by_tag("x-a")[..] else {
        panic!("expected one x-a")
    };
    let state = dom
        .world()
        .get::<&CustomElementState>(element)
        .expect("a custom element state")
        .state;
    (out, state)
}

#[test]
fn a_bound_constructor_definition_fails_to_upgrade() {
    let (out, state) = upgrade_x_a("customElements.define('x-a', X.bind(null));");
    assert_eq!(out, "true:TypeError:false:false");
    assert_eq!(state, CEState::Failed);
}

#[test]
fn a_twice_bound_constructor_definition_fails_to_upgrade() {
    let (out, state) = upgrade_x_a("customElements.define('x-a', X.bind(null).bind(null));");
    assert_eq!(out, "true:TypeError:false:false");
    assert_eq!(state, CEState::Failed);
}

#[test]
fn super_through_an_intermediate_class_upgrades() {
    // `new.target` in `X` is `Y`, the class that is defined.
    let (out, state) = upgrade_x_a(
        "class Y extends X { constructor() { super(); } } \
         customElements.define('x-a', Y);",
    );
    assert_eq!(out, "false:nothing:true:true");
    assert_eq!(state, CEState::Custom);
}
