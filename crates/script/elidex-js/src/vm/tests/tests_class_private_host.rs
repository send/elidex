//! Private fields of platform objects: custom elements (WHATWG HTML §3.2.3,
//! §4.13.5) and the objects that take no private element (§8.1.6.1
//! HostEnsureCanAddPrivateElement).

#![cfg(feature = "engine")]

use elidex_custom_elements::{CEState, CustomElementState};
use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_script_session::{NavigableId, SessionCore, WindowRoutes};

use super::super::test_helpers::bind_vm;
use super::super::value::{JsValue, ObjectId};
use super::super::Vm;
use super::tests_worker::{eval_bool_on, with_worker_vm, WORKER_URL};

/// The element that keeps its state in a private field.
const X: &str = "class X extends HTMLElement { \
    #s = 1; get() { return this.#s } set(v) { this.#s = v } } ";

/// A base constructor that returns its argument, so that `new D(o)` adds `#x`
/// to `o`.
const D: &str = "class B { constructor(o) { return o } } \
    class D extends B { #x = 1; static has(o) { return #x in o } } ";

fn build_doc(dom: &mut EcsDom) -> Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    doc
}

/// A VM bound to a document with a body.  The three values must stay where
/// they are while bound, so this is a macro.
macro_rules! bound {
    ($vm:ident, $session:ident, $dom:ident, $doc:ident) => {
        let mut $vm = Vm::new();
        let mut $session = SessionCore::new();
        let mut $dom = EcsDom::new();
        let $doc = build_doc(&mut $dom);
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut $vm, &mut $session, &mut $dom, $doc);
        }
    };
}

fn text(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source) {
        Ok(JsValue::String(id)) => vm.get_string(id),
        other => panic!("{other:?}: {source}"),
    }
}

fn object(vm: &mut Vm, source: &str) -> ObjectId {
    match vm.eval(source) {
        Ok(JsValue::Object(id)) => id,
        other => panic!("{other:?}: {source}"),
    }
}

fn run(source: &str) -> String {
    bound!(vm, session, dom, doc);
    let out = text(&mut vm, source);
    vm.unbind();
    out
}

/// §3.2.3: the element is the object `super()` returns, so the fields are on
/// it, whether the script or the document made it.
#[test]
fn created_element_has_its_private_fields() {
    let out = run(&format!(
        "{X} customElements.define('x-a', X); \
         [new X().get(), document.createElement('x-a').get()].join();"
    ));
    assert_eq!(out, "1,1");
}

/// §4.13.5 step 11.3: upgrading keeps the element's wrapper.
#[test]
fn parsed_then_upgraded_element() {
    bound!(vm, session, dom, doc);
    vm.eval(
        "document.body.innerHTML = '<x-a></x-a>'; \
         globalThis.el = document.querySelector('x-a'); \
         class X extends HTMLElement { \
             #s = 1; get() { return this.#s } connectedCallback() { globalThis.seen = this.#s } } \
         customElements.define('x-a', X);",
    )
    .unwrap();
    let out = text(
        &mut vm,
        "[el.get(), seen, el === document.querySelector('x-a')].join();",
    );
    vm.unbind();
    assert_eq!(out, "1,1,true");
}

#[test]
fn private_state_in_an_event_listener() {
    let out = run("class X extends HTMLElement { \
             #s = 1; \
             constructor() { super(); this.addEventListener('click', () => this.#s++) } \
             get() { return this.#s } } \
         customElements.define('x-a', X); \
         const el = document.createElement('x-a'); \
         el.dispatchEvent(new Event('click')); el.dispatchEvent(new Event('click')); \
         '' + el.get();");
    assert_eq!(out, "3");
}

/// The wrapper of a node, and so its private elements, live as long as the
/// entity: across `unbind` and a collection, without a reference from script.
#[test]
fn private_state_survives_turns_and_collection() {
    bound!(vm, session, dom, doc);
    let value = object(
        &mut vm,
        &format!(
            "{X} customElements.define('x-a', X); \
             document.body.appendChild(document.createElement('x-a')); \
             (function () {{ \
                 const v = {{}}; document.querySelector('x-a').set(v); return v; \
             }})();"
        ),
    );
    vm.eval("0;").unwrap();
    vm.unbind();
    vm.inner.collect_garbage();
    // The field is all that leads to the value.
    assert!(vm.inner.objects[value.0 as usize].is_some());
    // SAFETY: the bindings of the macro still live and the VM is unbound.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    assert_eq!(
        object(&mut vm, "document.querySelector('x-a').get();"),
        value
    );
    vm.unbind();
}

/// §7.3.33 step 4: the fields before the one that throws are on the element.
#[test]
fn throwing_initializer_fails_the_upgrade() {
    bound!(vm, session, dom, doc);
    vm.eval(
        "document.body.innerHTML = '<x-a></x-a>'; \
         customElements.define('x-a', class extends HTMLElement { \
             #a = 1; #b = (() => { throw 1 })(); \
             static read(o) { return [#a in o, #b in o] } });",
    )
    .unwrap();
    let out = text(
        &mut vm,
        "customElements.get('x-a').read(document.querySelector('x-a')).join();",
    );
    vm.unbind();
    assert_eq!(out, "true,false");
    let [a] = dom.query_by_tag("x-a")[..] else {
        panic!("expected one x-a")
    };
    let state = dom
        .world()
        .get::<&CustomElementState>(a)
        .expect("a custom element state")
        .state;
    assert_eq!(state, CEState::Failed);
}

/// §4.13.5 step 1: a failed element is not constructed again.
#[test]
fn failed_element_is_not_upgraded_again() {
    bound!(vm, session, dom, doc);
    vm.eval(
        "globalThis.runs = 0; \
         document.body.innerHTML = '<x-a></x-a>'; \
         customElements.define('x-a', class extends HTMLElement { \
             #a = ++globalThis.runs; #b = (() => { throw 1 })(); });",
    )
    .unwrap();
    vm.eval(
        "const el = document.querySelector('x-a'); \
         customElements.upgrade(el); \
         document.body.removeChild(el); document.body.appendChild(el);",
    )
    .unwrap();
    let out = text(&mut vm, "'' + runs;");
    vm.unbind();
    assert_eq!(out, "1");
}

/// The name of what `new D(target)` threw, and whether `target` has `#x`.
fn add_field(target: &str) -> String {
    format!(
        "{D} let name = 'none'; \
         try {{ new D({target}) }} catch (e) {{ name = e.name }} \
         [name, D.has({target})].join();"
    )
}

#[test]
fn window_and_location_refuse_a_field() {
    for target in ["window", "location"] {
        assert_eq!(run(&add_field(target)), "TypeError,false", "{target}");
    }
}

#[test]
fn remote_window_refuses_a_field() {
    bound!(vm, session, dom, doc);
    let parent = NavigableId::fresh();
    vm.host_data().unwrap().window_routes = Some(WindowRoutes {
        parent: parent.clone(),
        top: parent,
        send: std::sync::Arc::new(|_| panic!("unexpected send")),
    });
    let out = text(&mut vm, &add_field("parent"));
    vm.unbind();
    assert_eq!(out, "TypeError,false");
}

/// A worker's global object is no WindowProxy, and its `location` is no
/// Location.
#[test]
fn worker_scope_accepts_a_field() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert!(eval_bool_on(
            vm,
            &format!(
                "{D} const t = [self, self.location]; t.forEach(o => new D(o)); \
                 t.every(o => D.has(o));"
            )
        ));
    });
}

/// §4.13.5: a method of the element's class runs with the element as `this`,
/// however the element was made.
#[test]
fn custom_element_with_private_methods() {
    bound!(vm, session, dom, doc);
    vm.eval(
        "globalThis.ran = []; document.body.innerHTML = '<x-a></x-a>'; \
         class X extends HTMLElement { \
             #go() { ran.push(this.tagName) } connectedCallback() { this.#go() } } \
         customElements.define('x-a', X); \
         document.body.appendChild(document.createElement('x-a')); \
         document.body.appendChild(new X());",
    )
    .unwrap();
    let out = text(&mut vm, "ran.join();");
    vm.unbind();
    assert_eq!(out, "X-A,X-A,X-A");
}

/// A base constructor that returns its argument, and a class with a method and
/// no field: `new D(o)` adds the brand to `o`.
const BRAND: &str = "class B { constructor(o) { return o } } \
    class D extends B { #m() {} static has(o) { return #m in o } } ";

/// The message of what `new D(target)` threw, and whether `target` has `#m`.
fn add_brand(target: &str) -> String {
    format!(
        "{BRAND} let message = 'none'; \
         try {{ new D({target}) }} catch (e) {{ message = e.name + ':' + e.message }} \
         [message, D.has({target})].join('|');"
    )
}

const REFUSED: &str = "TypeError:Cannot add a private member to a Window or Location object|false";

#[test]
fn window_and_location_refuse_a_brand() {
    for target in ["window", "location"] {
        assert_eq!(run(&add_brand(target)), REFUSED, "{target}");
    }
    let plain = format!("var plain = {{}}; {}", add_brand("plain"));
    assert_eq!(run(&plain), "none|true");
}

#[test]
fn remote_window_refuses_a_brand() {
    bound!(vm, session, dom, doc);
    let parent = NavigableId::fresh();
    vm.host_data().unwrap().window_routes = Some(WindowRoutes {
        parent: parent.clone(),
        top: parent,
        send: std::sync::Arc::new(|_| panic!("unexpected send")),
    });
    let out = text(&mut vm, &add_brand("parent"));
    vm.unbind();
    assert_eq!(out, REFUSED);
}

#[test]
fn worker_scope_accepts_a_brand() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert!(eval_bool_on(
            vm,
            &format!(
                "{BRAND} const t = [self, self.location]; t.forEach(o => new D(o)); \
                 t.every(o => D.has(o));"
            )
        ));
    });
}
