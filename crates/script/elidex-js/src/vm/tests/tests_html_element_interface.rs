//! The interface of an element in the HTML namespace, from its local name
//! (HTML §3.2.2 "Elements in the DOM"), seen through the prototype of the
//! wrapper.  Each case is made both by `createElement` and by the parser.
//!
//! The interface objects are not asserted here, so an unknown element is told
//! by the direct prototype: one object that is not `HTMLElement.prototype` and
//! whose parent is `HTMLElement.prototype`.

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom};
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

/// The elements that the parsed page has, in the order of the markup.
const MARKUP: &str = "<!doctype html><body>\
    <foo></foo><blink></blink>\
    <listing></listing><xmp></xmp><pre></pre>\
    <section></section><video></video><div></div><my-element></my-element>\
    <xml-a></xml-a>\
    <span><foo is=\"x-a\"></foo></span><button is=\"x-a\"></button>\
    </body>";

/// `el(name)` and `isFoo()` for elements made by `createElement`.
const CREATED: &str = "var el = (name) => document.createElement(name); \
    var isFoo = () => document.createElement('foo', { is: 'x-a' }); \
    var isButton = () => document.createElement('button', { is: 'x-a' });";

/// The same functions for the elements of [`MARKUP`].
const PARSED: &str = "var el = (name) => document.querySelector(name); \
    var isFoo = () => document.querySelector('span > foo'); \
    var isButton = () => document.querySelector('button');";

/// Helpers over `el`.
const PRELUDE: &str = "var proto = (name) => Object.getPrototypeOf(el(name)); \
    var base = HTMLElement.prototype; \
    var isDirectSubclass = (p) => p !== base && Object.getPrototypeOf(p) === base;";

fn eval_string(vm: &mut Vm, script: &str) -> String {
    let result = vm.eval(script).unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    vm.inner.strings.get_utf8(sid)
}

/// The value of `script` on an empty page, with elements from `createElement`.
fn run_created(script: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    #[allow(unsafe_code)]
    // SAFETY: both borrowed resources outlive vm and are untouched until unbind.
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(CREATED).unwrap();
    vm.eval(PRELUDE).unwrap();
    let out = eval_string(&mut vm, script);
    vm.unbind();
    out
}

/// The value of `script` on the parsed [`MARKUP`], with its elements.
fn run_parsed(script: &str) -> String {
    let mut parsed =
        elidex_html_parser::parse_html(elidex_html_parser::ParseDocumentOptions::PAGE, MARKUP);
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    #[allow(unsafe_code)]
    // SAFETY: both borrowed resources outlive vm and are untouched until unbind.
    unsafe {
        bind_vm(&mut vm, &mut session, &mut parsed.dom, parsed.document);
    }
    vm.eval(PARSED).unwrap();
    vm.eval(PRELUDE).unwrap();
    let out = eval_string(&mut vm, script);
    vm.unbind();
    out
}

fn assert_both(script: &str, expected: &str) {
    assert_eq!(run_created(script), expected, "createElement");
    assert_eq!(run_parsed(script), expected, "parser");
}

#[test]
fn unknown_names_share_a_direct_subclass_of_html_element() {
    assert_both(
        "[proto('foo') === proto('blink'), isDirectSubclass(proto('foo'))].join()",
        "true,true",
    );
}

/// HTML §3.2.2 element interface step 3.
#[test]
fn listing_and_xmp_have_the_prototype_of_pre() {
    assert_both(
        "[proto('listing') === proto('pre'), proto('xmp') === proto('pre'), \
          isDirectSubclass(proto('pre'))].join()",
        "true,true,true",
    );
}

#[test]
fn an_is_value_does_not_make_an_unknown_name_known() {
    assert_both(
        "String(Object.getPrototypeOf(isFoo()) === proto('foo') \
          && isDirectSubclass(Object.getPrototypeOf(isFoo())))",
        "true",
    );
}

#[test]
fn an_is_value_leaves_a_button_a_button() {
    assert_both(
        "[Object.getPrototypeOf(isButton()) === proto('button'), \
          isDirectSubclass(proto('button')), proto('button') !== proto('foo')].join()",
        "true,true,true",
    );
}

/// `video` has no prototype of its own in this VM, and an element with a valid
/// custom element name that is not defined is an `HTMLElement`.
#[test]
fn known_names_without_a_subclass_prototype_have_html_element_prototype() {
    assert_both(
        "[proto('section') === base, proto('video') === base, \
          proto('my-element') === base].join()",
        "true,true,true",
    );
}

#[test]
fn a_name_with_a_prototype_is_not_unknown() {
    assert_both(
        "[isDirectSubclass(proto('div')), proto('div') !== proto('foo')].join()",
        "true,true",
    );
}

#[test]
fn an_unknown_element_is_an_html_element_with_its_members() {
    assert_both(
        "var foo = el('foo'); foo.tabIndex = 3; foo.hidden = true; \
         [foo instanceof HTMLElement, typeof foo.focus, foo.focus === base.focus, \
          foo.getAttribute('tabindex'), foo.hasAttribute('hidden')].join()",
        "true,function,true,3,true",
    );
}

/// A name that HTML §4.13.3 allows and `define` does not accept today.
#[test]
fn a_name_that_define_refuses_has_html_element_prototype() {
    assert_both(
        "var before = proto('xml-a') === base; var refused = ''; \
         try { customElements.define('xml-a', class extends HTMLElement {}) } \
         catch (e) { refused = e.name } \
         [before, refused].join()",
        "true,SyntaxError",
    );
}

/// HTML §3.2.2: an element that can still be upgraded is an `HTMLElement`
/// until its upgrade gives it the prototype of the class.
#[test]
fn a_connected_element_takes_the_class_prototype_at_define() {
    let out = run_created(
        "var kept = document.createElement('my-element'); \
         document.body.appendChild(kept); \
         var before = Object.getPrototypeOf(kept) === base; \
         class X extends HTMLElement {} customElements.define('my-element', X); \
         var found = document.querySelector('my-element'); \
         [before, found === kept, Object.getPrototypeOf(kept) === X.prototype].join()",
    );
    assert_eq!(out, "true,true,true", "createElement");
    let out = run_parsed(
        "var kept = el('my-element'); \
         var before = Object.getPrototypeOf(kept) === base; \
         class X extends HTMLElement {} customElements.define('my-element', X); \
         [before, el('my-element') === kept, Object.getPrototypeOf(kept) === X.prototype].join()",
    );
    assert_eq!(out, "true,true,true", "parser");
}

#[test]
fn a_disconnected_element_takes_the_class_prototype_at_upgrade() {
    let out = run_created(
        "var kept = document.createElement('my-element'); \
         class X extends HTMLElement {} customElements.define('my-element', X); \
         var before = Object.getPrototypeOf(kept) === base; \
         customElements.upgrade(kept); \
         [before, Object.getPrototypeOf(kept) === X.prototype].join()",
    );
    assert_eq!(out, "true,true");
}
