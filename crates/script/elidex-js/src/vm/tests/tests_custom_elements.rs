//! D-17 `#11-custom-elements-vm` — `customElements` thin VM binding tests.
//!
//! Covers WHATWG HTML §4.13.4 (define / get / whenDefined / upgrade) +
//! §4.13.3 lifecycle callbacks (connectedCallback / disconnectedCallback /
//! attributeChangedCallback) + CSS Selectors Level 4 §6.3 (`:defined`).

#![cfg(feature = "engine")]

use elidex_custom_elements::{CEState, CustomElementState};
use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

fn build_doc(dom: &mut EcsDom) -> elidex_ecs::Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    doc
}

fn run(script: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval(script).unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

fn run_throws(script: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let err = vm.eval(script).expect_err("expected an error");
    vm.unbind();
    format!("{err:?}")
}

/// Run `setup` then read back a JS expression in a second `eval`, after the
/// microtask, task and backup-element-queue drains at the end of the first.
fn run_then_read(setup: &str, read_expr: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(setup).expect("setup failed");
    let result = vm.eval(read_expr).expect("read failed");
    let JsValue::String(sid) = result else {
        panic!("expected string from read, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

// --- Surface --------------------------------------------------------

#[test]
fn customelements_global_installed() {
    let out = run("typeof customElements === 'object' && customElements !== null ? 'yes' : 'no';");
    assert_eq!(out, "yes");
}

// Current VM limitation. HTML §4.13.4 requires a new scoped registry
// (`#11-shadow-scoped-custom-element-registry`).
#[test]
fn customelements_registry_constructor_throws() {
    let err = run_throws("new CustomElementRegistry();");
    assert!(
        err.contains("Illegal constructor"),
        "expected Illegal constructor TypeError, got: {err}"
    );
}

#[test]
fn customelements_method_brand_check_define() {
    let err = run_throws("CustomElementRegistry.prototype.define.call({}, 'my-el', function(){});");
    assert!(
        err.contains("Illegal invocation"),
        "expected brand-check TypeError, got: {err}"
    );
}

#[test]
fn customelements_method_brand_check_get() {
    let err = run_throws("CustomElementRegistry.prototype.get.call({}, 'my-el');");
    assert!(
        err.contains("Illegal invocation"),
        "expected brand-check TypeError, got: {err}"
    );
}

// --- define() ------------------------------------------------------

#[test]
fn define_accepts_valid_name() {
    let out = run("customElements.define('my-el', class extends HTMLElement {}); typeof customElements.get('my-el');");
    assert_eq!(out, "function");
}

#[test]
fn define_invalid_name_throws_syntax_error() {
    // Names without a hyphen are invalid per HTML §4.13.3 `valid custom element name`.
    let err = run_throws("customElements.define('nohyphen', class extends HTMLElement {});");
    assert!(
        err.contains("SyntaxError") || err.contains("valid custom element name"),
        "expected SyntaxError for invalid name, got: {err}"
    );
}

#[test]
fn define_invalid_name_preempts_brand_check() {
    // HTML §4.13.4 step ordering: invalid name (step 2 → SyntaxError) must
    // fire BEFORE the HTMLConstructor brand check (out-of-spec addition).
    // Otherwise `define('nohyphen', class {})` returns TypeError
    // ("must extend HTMLElement") instead of SyntaxError
    // ("not a valid custom element name"). D-17b R14 G14-1 regression.
    let err = run_throws("customElements.define('nohyphen', class {});");
    assert!(
        err.contains("SyntaxError") || err.contains("valid custom element name"),
        "invalid name must throw SyntaxError before brand check fires; got: {err}"
    );
}

#[test]
fn define_reserved_name_throws() {
    // `font-face` is reserved per §4.13.3 `valid custom element name`.
    let err = run_throws("customElements.define('font-face', class extends HTMLElement {});");
    assert!(
        err.contains("SyntaxError") || err.contains("valid custom element name"),
        "expected SyntaxError for reserved name, got: {err}"
    );
}

#[test]
fn define_duplicate_constructor_throws_not_supported_error() {
    // HTML §4.13.4 step 4: same ctor passed under two different names
    // must throw NotSupportedError on the second call. Otherwise the
    // host-side reverse map (`HostData::ce_constructor_to_id`) would
    // overwrite the FIRST definition's binding and `new.target` from
    // a `new FirstCtor()` would resolve to the SECOND definition's
    // name (D-17b R5 G5-1).
    let err = run_throws(
        "class MyEl extends HTMLElement {} \
         customElements.define('a-el', MyEl); \
         customElements.define('b-el', MyEl);",
    );
    assert!(
        err.contains("NotSupportedError")
            || err.contains("has already been used with this registry"),
        "expected NotSupportedError for duplicate constructor, got: {err}"
    );
}

#[test]
fn define_duplicate_throws_not_supported_error() {
    let err = run_throws(
        "customElements.define('my-el', class extends HTMLElement {}); \
         customElements.define('my-el', class extends HTMLElement {});",
    );
    assert!(
        err.contains("NotSupportedError") || err.contains("already been defined"),
        "expected NotSupportedError for duplicate define, got: {err}"
    );
}

#[test]
fn define_non_constructor_throws() {
    let err = run_throws("customElements.define('my-el', 42);");
    assert!(
        err.contains("not a constructor"),
        "expected non-constructor TypeError, got: {err}"
    );
}

#[test]
fn define_arrow_function_throws_not_constructor() {
    // Arrow functions are callable but NOT constructable
    // (InstantiateArrowFunctionExpression, ECMA-262 §15.3.4, never
    // applies MakeConstructor) — WebIDL CustomElementConstructor requires
    // [[Construct]], so arrow functions must be rejected here.
    // (Copilot R2 #1: prior `is_callable` accepted them.)
    let err = run_throws("customElements.define('my-el', () => {});");
    assert!(
        err.contains("not a constructor"),
        "expected arrow function to be rejected as non-constructor, got: {err}"
    );
}

#[test]
fn define_extends_rejected_as_not_supported() {
    // Customized built-in elements are defer slot `#11-customized-
    // built-in-elements` — reject with NotSupportedError per spec
    // (subset declaration in plan §1).
    let err = run_throws(
        "customElements.define('my-button', class extends HTMLElement {}, { extends: 'button' });",
    );
    assert!(
        err.contains("NotSupportedError") || err.contains("customized built-in"),
        "expected customized-built-in NotSupportedError, got: {err}"
    );
}

// --- get() ---------------------------------------------------------

#[test]
fn get_returns_undefined_for_unknown() {
    let out = run("typeof customElements.get('never-defined');");
    assert_eq!(out, "undefined");
}

#[test]
fn get_returns_constructor_after_define() {
    let out = run("class MyEl extends HTMLElement {} \
         customElements.define('my-el', MyEl); \
         (customElements.get('my-el') === MyEl) ? 'same' : 'different';");
    assert_eq!(out, "same");
}

// --- whenDefined() ------------------------------------------------

#[test]
fn whendefined_resolved_for_defined_name() {
    let out = run_then_read(
        "globalThis.MyEl = class extends HTMLElement {}; \
         customElements.define('my-el', MyEl); \
         globalThis.__result = 'pending'; \
         customElements.whenDefined('my-el').then(function(ctor){ \
             globalThis.__result = (ctor === MyEl) ? 'resolved-same' : 'resolved-different'; \
         });",
        "globalThis.__result;",
    );
    assert_eq!(out, "resolved-same");
}

#[test]
fn whendefined_invalid_name_rejects() {
    let out = run_then_read(
        "globalThis.__status = 'pending'; \
         customElements.whenDefined('nohyphen').then( \
             function(){ globalThis.__status = 'resolved'; }, \
             function(e){ globalThis.__status = 'rejected:' + e.name; } \
         );",
        "globalThis.__status;",
    );
    assert!(
        out.starts_with("rejected"),
        "expected rejected promise for invalid name, got: {out}"
    );
}

#[test]
fn whendefined_pending_resolves_on_define() {
    let out = run_then_read(
        "globalThis.MyEl = class extends HTMLElement {}; \
         globalThis.__status = 'pending'; \
         customElements.whenDefined('my-el').then(function(ctor){ \
             globalThis.__status = (ctor === MyEl) ? 'resolved-same' : 'resolved-other'; \
         }); \
         customElements.define('my-el', MyEl);",
        "globalThis.__status;",
    );
    assert_eq!(out, "resolved-same");
}

#[test]
fn whendefined_same_promise_for_repeat_calls() {
    let out = run("var p1 = customElements.whenDefined('my-el'); \
         var p2 = customElements.whenDefined('my-el'); \
         (p1 === p2) ? 'same' : 'different';");
    assert_eq!(out, "same");
}

// --- createElement integration ------------------------------------

#[test]
fn createelement_hyphenated_tag_gets_pending_state() {
    // Pre-define: element created in Undefined state, then connected to
    // the document. define() upgrades it as a shadow-including
    // document descendant (HTML §4.13.4 "upgrade particular elements
    // within a document") and it transitions to Custom. (A *detached*
    // element would instead upgrade on its later insertion, not at
    // define() time — see `re_insert_after_define_triggers_upgrade`.)
    let out = run_then_read(
        "var el = document.createElement('my-el'); \
         document.body.appendChild(el); \
         globalThis.__upgraded = 'no'; \
         class MyEl extends HTMLElement { constructor() { globalThis.__upgraded = 'yes'; } } \
         customElements.define('my-el', MyEl);",
        "globalThis.__upgraded;",
    );
    assert_eq!(out, "yes");
}

#[test]
fn createelement_after_define_upgrades_immediately() {
    let out = run_then_read(
        "globalThis.__upgraded = 'no'; \
         class MyEl extends HTMLElement { constructor() { globalThis.__upgraded = 'yes'; } } \
         customElements.define('my-el', MyEl); \
         document.createElement('my-el');",
        "globalThis.__upgraded;",
    );
    assert_eq!(out, "yes");
}

#[test]
fn createelement_non_hyphenated_not_a_custom_element() {
    // Plain `<div>` should not be classified as a custom element —
    // no state component, no upgrade reactions.
    let out = run("var defined_called = 'no'; \
         class MyEl extends HTMLElement { constructor() { defined_called = 'yes'; } } \
         customElements.define('my-el', MyEl); \
         var d = document.createElement('div'); \
         defined_called;");
    assert_eq!(out, "no");
}

// --- Lifecycle callbacks ------------------------------------------

#[test]
fn connected_callback_fires_on_append() {
    let out = run_then_read(
        "globalThis.__log = []; \
         class MyEl extends HTMLElement { connectedCallback() { globalThis.__log.push('connected'); } } \
         customElements.define('my-el', MyEl); \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el);",
        "globalThis.__log.join(',');",
    );
    assert_eq!(out, "connected");
}

#[test]
fn disconnected_callback_fires_on_remove() {
    let out = run_then_read(
        "globalThis.__log = []; \
         class MyEl extends HTMLElement { disconnectedCallback() { globalThis.__log.push('disconnected'); } } \
         customElements.define('my-el', MyEl); \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el); \
         document.body.removeChild(el);",
        "globalThis.__log.join(',');",
    );
    assert_eq!(out, "disconnected");
}

#[test]
fn attribute_changed_callback_fires_for_observed() {
    let out = run_then_read(
        "globalThis.__log = []; \
         class MyEl extends HTMLElement { \
             static get observedAttributes() { return ['x']; } \
             attributeChangedCallback(name, oldVal, newVal) { \
                 globalThis.__log.push(name + ':' + (oldVal === null ? 'null' : oldVal) + '->' + (newVal === null ? 'null' : newVal)); \
             } \
         } \
         customElements.define('my-el', MyEl); \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el); \
         el.setAttribute('x', 'hello'); \
         el.setAttribute('y', 'ignored');",
        "globalThis.__log.join(',');",
    );
    assert_eq!(out, "x:null->hello");
}

#[test]
fn attribute_changed_callback_skipped_for_unobserved() {
    let out = run_then_read(
        "globalThis.__fired = 'no'; \
         class MyEl extends HTMLElement { \
             static get observedAttributes() { return ['x']; } \
             attributeChangedCallback() { globalThis.__fired = 'yes'; } \
         } \
         customElements.define('my-el', MyEl); \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el); \
         el.setAttribute('y', 'value');",
        "globalThis.__fired;",
    );
    assert_eq!(out, "no");
}

#[test]
fn observed_attributes_that_are_no_sequence_are_rejected() {
    // Web IDL §3.2.21 step 1: only an Object converts to a sequence.
    for value in ["'abc'", "null"] {
        let err = run_throws(&format!(
            "customElements.define('my-el', class extends HTMLElement {{ \
                 static get observedAttributes() {{ return {value}; }} \
                 attributeChangedCallback() {{}} }});"
        ));
        assert!(
            err.contains("TypeError") && err.contains("observedAttributes"),
            "{value}: {err}"
        );
    }
}

/// HTML §4.13.4 `define` steps 14.1–14.5: the prototype, then each callback
/// once, then `observedAttributes` if there is an `attributeChangedCallback`.
#[test]
fn define_reads_each_callback_once_and_observed_attributes_only_for_its_callback() {
    let reads = |attribute_changed: &str| {
        run_then_read(
            &format!(
                "globalThis.reads = []; \
                 class C extends HTMLElement {{ \
                     static get observedAttributes() {{ reads.push('observed'); return ['a']; }} }} \
                 [['connectedCallback', () => {{}}], \
                         ['disconnectedCallback', undefined], ['adoptedCallback', undefined], \
                         ['attributeChangedCallback', {attribute_changed}]].forEach(([n, f]) => \
                     Object.defineProperty(C.prototype, n, \
                         {{ get() {{ reads.push(n.replace('Callback', '')); return f; }} }})); \
                 customElements.define('my-el', C); \
                 const e = document.createElement('my-el'); \
                 document.body.append(e); e.setAttribute('a', 1); e.remove();"
            ),
            "reads.join()",
        )
    };
    let callbacks = "connected,disconnected,adopted,attributeChanged";
    assert_eq!(reads("undefined"), callbacks);
    assert_eq!(reads("() => {}"), format!("{callbacks},observed"));
}

// --- upgrade() ----------------------------------------------------

#[test]
fn customelements_upgrade_walks_descendants() {
    let out = run_then_read(
        "globalThis.__log = []; \
         class MyEl extends HTMLElement { constructor() { globalThis.__log.push('upgraded'); } } \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el); \
         customElements.define('my-el', MyEl);",
        "globalThis.__log.join(',');",
    );
    assert_eq!(out, "upgraded");
}

#[test]
fn customelements_upgrade_handles_constructor_throw_as_failed() {
    // Constructor throws → state should be Failed; subsequent
    // setAttribute on observed attr should not fire callback.
    let out = run_then_read(
        "globalThis.__ctor_attempts = 0; \
         class MyEl extends HTMLElement { \
             static get observedAttributes() { return ['x']; } \
             constructor() { globalThis.__ctor_attempts++; throw new Error('boom'); } \
             attributeChangedCallback() { globalThis.__ctor_attempts = 99; } \
         } \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el); \
         try { customElements.define('my-el', MyEl); } catch (e) {} \
         el.setAttribute('x', 'after');",
        "'' + globalThis.__ctor_attempts;",
    );
    // The constructor should run once (during upgrade) then fail. The
    // setAttribute should not trigger attributeChangedCallback because
    // the element is in Failed state.
    assert_eq!(out, "1");
}

#[test]
fn customelements_upgrade_method_requires_node_arg() {
    let err = run_throws("customElements.upgrade();");
    assert!(
        err.contains("argument required") || err.contains("not of type 'Node'"),
        "expected upgrade() arg error, got: {err}"
    );
}

#[test]
fn customelements_ctor_returning_different_object_marks_failed() {
    // HTML §4.13.5 step 11.4 throws TypeError for a different object.
    // The VM sets Failed (`#11-ce-upgrade-returned-object-typeerror`). This test observes
    // the failed state via the later attribute change. DOM §4.9 "handle
    // attribute changes" step 2 requires a custom element before enqueueing
    // the callback, even for an observed name.
    let out = run_then_read(
        "globalThis.__ctor_attempts = 0; \
         globalThis.__cb_attempts = 0; \
         class MyEl extends HTMLElement { \
             static get observedAttributes() { return ['x']; } \
             constructor() { globalThis.__ctor_attempts++; return {}; } \
             attributeChangedCallback() { globalThis.__cb_attempts++; } \
         } \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el); \
         customElements.define('my-el', MyEl); \
         el.setAttribute('x', 'after');",
        "globalThis.__ctor_attempts + ':' + globalThis.__cb_attempts;",
    );
    assert_eq!(out, "1:0");
}

// --- F1: within-tree moves fire BOTH disconnected + connected -----

#[test]
fn within_tree_move_fires_both_disconnected_and_connected() {
    // F1 fix: per WHATWG DOM §4.2.3 insertion-steps, a Custom
    // element moved within the connected tree fires
    // disconnectedCallback (from the implicit detach) AND
    // connectedCallback (from the new insert): DOM remove step 12 and
    // insert each enqueue one.
    //
    // Uses 3 evals so the initial Connected fires (and drains) BEFORE
    // the log reset, isolating the move's own dispatch.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.__log = []; \
         class MyEl extends HTMLElement { \
             connectedCallback() { globalThis.__log.push('C'); } \
             disconnectedCallback() { globalThis.__log.push('D'); } \
         } \
         customElements.define('my-el', MyEl); \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el); \
         globalThis.el = el; \
         globalThis.other = document.body.appendChild(document.createElement('div'));",
    )
    .expect("setup failed");
    vm.eval("globalThis.__log = [];").expect("reset failed");
    vm.eval("globalThis.other.appendChild(globalThis.el);")
        .expect("move failed");
    let result = vm.eval("globalThis.__log.join(',');").expect("read failed");
    let JsValue::String(sid) = result else {
        panic!("expected string");
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    assert_eq!(
        out, "D,C",
        "within-tree move should fire D then C (got: {out})"
    );
}

// --- F2: Insert→try_to_upgrade for detached-pre-define elements ---

#[test]
fn re_insert_after_define_triggers_upgrade() {
    // F2 fix: an Undefined CE that was orphaned at define() time
    // (and therefore missed by the document-rooted upgrade walk —
    // now world-wide via the hecs query) must still upgrade when
    // later inserted into the document.
    let out = run_then_read(
        "globalThis.__upgraded = 'no'; \
         var el = document.createElement('my-el'); \
         document.body.removeChild(document.body.appendChild(el)); \
         class MyEl extends HTMLElement { constructor() { globalThis.__upgraded = 'yes'; } } \
         customElements.define('my-el', MyEl); \
         document.body.appendChild(el);",
        "globalThis.__upgraded;",
    );
    assert_eq!(out, "yes");
}

// --- F5: cloneNode re-attaches CustomElementState ----------------

#[test]
fn clone_node_attaches_ce_state_so_upgrade_fires() {
    // F5 fix: cloneNode on a Custom element must re-attach
    // CustomElementState::undefined so that subsequent insert + flush
    // queues the clone for upgrade. Without the fix, the clone has
    // no CE state component and the upgrade pipeline silently skips
    // it.
    let out = run_then_read(
        "globalThis.__count = 0; \
         class MyEl extends HTMLElement { constructor() { globalThis.__count++; } } \
         customElements.define('my-el', MyEl); \
         var src = document.createElement('my-el'); \
         var clone = src.cloneNode(); \
         document.body.appendChild(clone);",
        "'' + globalThis.__count;",
    );
    // src constructor (immediate sync upgrade in createElement) +
    // clone constructor (upgrade triggered by Insert) = 2.
    assert_eq!(out, "2");
}

// --- F4: createElement('MY-EL') case-folds before CE validation --

#[test]
fn createelement_mixed_case_tag_still_attaches_ce_state() {
    // F4 fix: createElement('MY-EL') case-folds tag to 'my-el' before
    // attaching CustomElementState (matching the engine-indep handler
    // which stores TagType lowercased). Without the fold, the
    // mixed-case input would silently skip CE state attachment.
    let out = run_then_read(
        "globalThis.__upgraded = 'no'; \
         class MyEl extends HTMLElement { constructor() { globalThis.__upgraded = 'yes'; } } \
         customElements.define('my-el', MyEl); \
         document.createElement('MY-EL');",
        "globalThis.__upgraded;",
    );
    assert_eq!(out, "yes");
}

// --- F14: workers do NOT expose customElements ---------------
// (no test — worker VM construction requires bind_worker setup
//  that the regular test fixture doesn't provide; gating verified by
//  inspection of register_globals.)

// --- Lifecycle callbacks

/// HTML §4.13.4 `define` step 14.4.2, Web IDL §3.2.19 step 1. The name stays
/// free.
#[test]
fn define_rejects_a_lifecycle_callback_that_is_no_function() {
    for value in ["42", "null", "{}"] {
        let out = run_then_read(
            &format!(
                "class Broken extends HTMLElement {{}} \
                 Broken.prototype.disconnectedCallback = {value}; \
                 try {{ customElements.define('my-el', Broken); }} \
                 catch (e) {{ globalThis.name1 = e.name; }} \
                 globalThis.free = customElements.get('my-el') === undefined;"
            ),
            "name1 + ' ' + free",
        );
        assert_eq!(out, "TypeError true", "{value}");
    }
}

/// HTML §4.13.4 `define` steps 2–4 and 7 come before the reads of step 14.
#[test]
fn a_refused_define_reads_nothing_from_the_constructor() {
    for (name, constructor, options, expected) in [
        ("nohyphen", "C", "{}", "SyntaxError"),
        ("us-ed", "C", "{}", "NotSupportedError"),
        ("my-el", "Used", "{}", "NotSupportedError"),
        ("my-el", "C", "{ extends: 'p' }", "NotSupportedError"),
    ] {
        let out = run_then_read(
            &format!(
                "globalThis.log = []; \
                 class Used extends HTMLElement {{}} customElements.define('us-ed', Used); \
                 const spy = (o, n) => Object.defineProperty(o, n, \
                     {{ get() {{ log.push(n); return () => {{}}; }} }}); \
                 class C extends HTMLElement {{}} \
                 [C, Used].forEach((c) => {{ spy(c, 'observedAttributes'); \
                     ['connected', 'disconnected', 'adopted', 'attributeChanged'].forEach((n) => \
                         spy(c.prototype, n + 'Callback')); }}); \
                 try {{ customElements.define('{name}', {constructor}, {options}); }} \
                 catch (e) {{ log.push(e.name); }}"
            ),
            "log.join()",
        );
        assert_eq!(out, expected, "{name} {constructor} {options}");
    }
}

/// HTML §4.13.4 `define` steps 8, 9 and 14: an exception of a getter leaves no
/// definition and clears *element definition is running*; a `define()` inside a
/// getter is refused, and the outer one goes on.
#[test]
fn a_getter_that_throws_or_defines_leaves_define_usable() {
    for (class, expected) in [
        (
            "class C extends HTMLElement { static get observedAttributes() { throw Error('g'); } \
             attributeChangedCallback() {} }",
            "Error,free,ok",
        ),
        (
            "class C extends HTMLElement {} \
             Object.defineProperty(C.prototype, 'adoptedCallback', { get() { throw Error('g'); } });",
            "Error,free,ok",
        ),
        (
            "class C extends HTMLElement {} \
             Object.defineProperty(C.prototype, 'adoptedCallback', { get() { \
                 try { customElements.define('in-ner', class extends HTMLElement {}); } \
                 catch (e) { log.push(e.name); } } });",
            "NotSupportedError,defined,ok",
        ),
    ] {
        let out = run_then_read(
            &format!(
                "globalThis.log = []; {class} \
                 try {{ customElements.define('my-el', C); }} catch (e) {{ log.push(e.name); }} \
                 log.push(customElements.get('my-el') === C ? 'defined' : 'free'); \
                 const D = class extends HTMLElement {{}}; customElements.define('in-ner', D); \
                 log.push(customElements.get('in-ner') === D ? 'ok' : 'lost');"
            ),
            "log.join()",
        );
        assert_eq!(out, expected, "{class}");
    }
}

/// The callbacks are those that `define()` read.
#[test]
fn a_change_of_the_prototype_after_define_changes_no_callback() {
    let out = run_then_read(
        "globalThis.log = []; \
         class C extends HTMLElement { connectedCallback() { log.push('in'); } } \
         customElements.define('my-el', C); \
         C.prototype.connectedCallback = () => log.push('new in'); \
         C.prototype.disconnectedCallback = () => log.push('new out'); \
         const e = document.createElement('my-el'); \
         document.body.append(e); e.remove(); \
         delete C.prototype.connectedCallback; document.body.append(e);",
        "log.join()",
    );
    assert_eq!(out, "in,in");
}

#[test]
fn absent_lifecycle_callbacks_are_silent_noop() {
    // HTML §4.13.4 `define` steps 14.3–14.4 leave an absent callback
    // null. HTML §4.13.7 “enqueue a custom element callback reaction”
    // step 4 then queues nothing.
    let out = run_then_read(
        "globalThis.__log = []; \
         class MyEl extends HTMLElement { \
             static get observedAttributes() { return ['x']; } \
             connectedCallback() { globalThis.__log.push('C'); } \
         } \
         customElements.define('my-el', MyEl); \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el); \
         document.body.removeChild(el); \
         el.setAttribute('x', 'val');",
        "globalThis.__log.join(',');",
    );
    assert_eq!(out, "C");
}

// --- /review R-LOW6: detached DocumentFragment does NOT fire Connected

#[test]
fn document_fragment_subtree_upgrade_without_connected_callback() {
    // /review R-LOW6: A custom element inside a DocumentFragment that
    // is never inserted into the document must NOT receive a
    // connectedCallback even after `customElements.define()` upgrades
    // it. attributeChangedCallback / Upgrade still fire as appropriate
    // (definition + observedAttributes match), but the document-
    // disconnected gate suppresses the Connected enqueue.
    let out = run_then_read(
        "globalThis.__log = []; \
         class MyEl extends HTMLElement { \
             constructor() { globalThis.__log.push('U'); } \
             connectedCallback() { globalThis.__log.push('C'); } \
         } \
         customElements.define('my-el', MyEl); \
         var frag = document.createDocumentFragment(); \
         var el = document.createElement('my-el'); \
         frag.appendChild(el);",
        "globalThis.__log.join(',');",
    );
    // Upgrade fires (immediate-sync at createElement post-define), but
    // the appendChild into the fragment leaves `el` disconnected — no
    // Connected enqueue.
    assert_eq!(out, "U");
}

// --- /review R-RISK1: insertBefore / replaceChild move semantics --

#[test]
fn insert_before_move_fires_both_disconnected_and_connected() {
    // /review R-RISK1: within-tree move via insertBefore (different
    // code path than append_child) — must fire D then C, same as
    // append_child move (covered by the F1 test).
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.__log = []; \
         class MyEl extends HTMLElement { \
             connectedCallback() { globalThis.__log.push('C'); } \
             disconnectedCallback() { globalThis.__log.push('D'); } \
         } \
         customElements.define('my-el', MyEl); \
         var el = document.createElement('my-el'); \
         document.body.appendChild(el); \
         var ref = document.body.appendChild(document.createElement('span')); \
         globalThis.el = el; globalThis.ref = ref;",
    )
    .expect("setup failed");
    vm.eval("globalThis.__log = [];").expect("reset failed");
    vm.eval("document.body.insertBefore(globalThis.el, globalThis.ref);")
        .expect("insertBefore failed");
    let JsValue::String(sid) = vm.eval("globalThis.__log.join(',');").expect("read failed") else {
        panic!("expected string");
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    assert_eq!(
        out, "D,C",
        "insertBefore move should fire D then C (got: {out})"
    );
}

#[test]
fn replace_child_fires_disconnected_for_replaced_element() {
    // /review R-RISK1: replaceChild replaces an old element with a new
    // one — the old (if Custom) fires disconnectedCallback, the new
    // (if Custom) fires connectedCallback.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.__log = []; \
         globalThis.__nextId = 0; \
         class MyEl extends HTMLElement { \
             constructor() { super(); globalThis.__nextId++; this._id = globalThis.__nextId; } \
             connectedCallback() { globalThis.__log.push('C' + this._id); } \
             disconnectedCallback() { globalThis.__log.push('D' + this._id); } \
         } \
         customElements.define('my-el', MyEl); \
         var oldEl = document.createElement('my-el'); \
         document.body.appendChild(oldEl); \
         globalThis.oldEl = oldEl;",
    )
    .expect("setup failed");
    vm.eval("globalThis.__log = [];").expect("reset failed");
    vm.eval(
        "var newEl = document.createElement('my-el'); \
         document.body.replaceChild(newEl, globalThis.oldEl);",
    )
    .expect("replaceChild failed");
    let JsValue::String(sid) = vm.eval("globalThis.__log.join(',');").expect("read failed") else {
        panic!("expected string");
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    // oldEl was instance 1 (sync upgrade at createElement); newEl is
    // instance 2 (sync upgrade at createElement). replaceChild fires
    // Remove(oldEl)→D1, Insert(newEl)→C2.
    assert_eq!(out, "D1,C2");
}

mod html_element;
mod mutation_delivery;
mod native_exit;
mod upgrade_construct;
mod upgrade_reactions;

#[test]
fn attribute_key_observed_names_are_exact_during_upgrade_and_mutation() {
    let out = run_then_read(
        r"
        globalThis.log = [];
        var h = 'a\uD800', r = 'a\uFFFD';
        var el = document.createElement('x-keys');
        el.setAttribute(r, 'ignore');
        el.setAttribute(h, 'before');
        el.setAttribute('b\uD800', 'case');
        document.body.appendChild(el);
        class Keys extends HTMLElement {
            static get observedAttributes() { return [h, 'B\uD800']; }
            attributeChangedCallback(n, old, value) {
                log.push((n === h) + ':' + old + ':' + value);
            }
        }
        customElements.define('x-keys', Keys);
        el.setAttribute(r, 'other');
        el.removeAttribute(h);
        el.setAttribute(h, 'after');
    ",
        "log.join(',')",
    );
    assert_eq!(out, "true:null:before,true:before:null,true:null:after");
}

#[test]
fn derived_binding_custom_element_creation_paths() {
    let mut parsed = elidex_html_parser::parse_html(
        elidex_html_parser::ParseDocumentOptions::PAGE,
        "<!doctype html><body><x-cell></x-cell></body>",
    );
    let mut session = SessionCore::new();
    let mut vm = Vm::new();
    #[allow(unsafe_code)]
    // SAFETY: both borrowed resources outlive vm and are untouched until unbind.
    unsafe {
        bind_vm(&mut vm, &mut session, &mut parsed.dom, parsed.document);
    }
    vm.eval(
        "globalThis.parsed=document.querySelector('x-cell');
        globalThis.detached=document.createElement('x-cell');
        class Cell extends HTMLElement {
            constructor(){
                const read=()=>this;
                let caught=false;
                try { read() } catch(e) { caught=e instanceof ReferenceError }
                super();
                this.ok=caught && read()===this;
            }
        }
        customElements.define('x-cell',Cell);
        globalThis.created=document.createElement('x-cell');
        customElements.upgrade(detached)",
    )
    .unwrap();
    let result = vm
        .eval("[parsed,created,detached].map(el=>String(el.ok)).join(',')")
        .unwrap();
    vm.unbind();
    let JsValue::String(id) = result else {
        panic!()
    };
    assert_eq!(vm.get_string(id), "true,true,true");
}

// --- Instance fields (ECMA-262 §13.3.7.1 SuperCall evaluation step 12) ---

#[test]
fn instance_fields_of_a_constructed_and_a_created_element() {
    let out = run("class X extends HTMLElement { n = 1 } \
         customElements.define('x-a', X); \
         var made = new X(); var created = document.createElement('x-a'); \
         [made.n, created.n, created instanceof X, Object.keys(created).join()].join(':');");
    assert_eq!(out, "1:1:true:n");
}

/// Upgrading constructs with the element's existing wrapper as the object
/// `super()` returns (HTML §3.2.3 step 16), so the fields go on it, before
/// the callback reaction queued by the upgrade runs.
#[test]
fn instance_fields_of_an_upgraded_element() {
    let out = run_then_read(
        "document.body.innerHTML = '<x-a></x-a>'; \
         globalThis.el = document.querySelector('x-a'); \
         globalThis.before = el.n; globalThis.seen = 'not connected'; \
         class X extends HTMLElement { n = 1; connectedCallback() { seen = this.n; } } \
         customElements.define('x-a', X);",
        "[before === undefined, el.n, el === document.querySelector('x-a'), el instanceof customElements.get('x-a'), seen].join(':');",
    );
    assert_eq!(out, "true:1:true:true:1");
}

/// HTML §4.13.5 step 11: an exception from constructing leaves the element
/// not customized, and the reactions of the next elements still run.
#[test]
fn a_throwing_instance_field_fails_only_its_own_upgrade() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.tries = 0; globalThis.connected = 0; \
         document.body.innerHTML = '<x-a></x-a><x-b></x-b><x-b></x-b>'; \
         customElements.define('x-a', class extends HTMLElement { \
             a = ++tries; x = (() => { throw 1 })(); \
             connectedCallback() { connected++; } }); \
         globalThis.first = true; \
         customElements.define('x-b', class extends HTMLElement { \
             x = (() => { if (first) { first = false; throw 1 } return 2 })(); });",
    )
    .unwrap();
    let out = vm
        .eval(
            "var bs = document.querySelectorAll('x-b'); \
             [tries, connected, 'x' in document.querySelector('x-a'), bs[0].x, bs[1].x].join(':');",
        )
        .unwrap();
    let JsValue::String(sid) = out else {
        panic!("expected string, got {out:?}")
    };
    assert_eq!(vm.inner.strings.get_utf8(sid), "1:0:false::2");
    vm.unbind();

    let state = |entity| {
        dom.world()
            .get::<&CustomElementState>(entity)
            .expect("a custom element state")
            .state
    };
    let [a] = dom.query_by_tag("x-a")[..] else {
        panic!("expected one x-a")
    };
    // The specification leaves "precustomized" (step 11.2); the state machine
    // records "failed".
    assert_eq!(state(a), CEState::Failed);
    let mut b: Vec<_> = dom.query_by_tag("x-b").into_iter().map(state).collect();
    b.sort_by_key(|state| *state == CEState::Custom);
    assert_eq!(b, [CEState::Failed, CEState::Custom]);
}

/// A field is defined, not assigned (ECMA-262 §7.3.32 DefineField step 6.b),
/// so one named as a reflecting attribute does not reach the setter.
#[test]
fn an_instance_field_does_not_reach_a_reflecting_setter() {
    let out = run("class X extends HTMLElement { title = 'x' } \
         customElements.define('x-a', X); var el = document.createElement('x-a'); \
         [Object.prototype.hasOwnProperty.call(el, 'title'), el.title, \
          el.getAttribute('title') === null].join(':');");
    assert_eq!(out, "true:x:true");
}
