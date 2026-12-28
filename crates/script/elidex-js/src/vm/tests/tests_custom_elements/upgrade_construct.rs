//! The construction in *upgrade an element* (HTML §4.13.5 steps 11.3 and 11.4).

use super::super::super::host::custom_elements::upgrade::invoke_upgrade;
use super::super::super::test_helpers::with_page;
use super::super::super::value::{JsValue, NativeContext, ObjectKind};
use elidex_ecs::Entity;

/// Run `setup`, which defines `x-e`, then upgrade `el`, an `x-e` that is in no
/// document. Gives the error's name (or `ok`) and the string value of `read`.
fn upgrade(setup: &str, read: &str) -> String {
    let mut out = String::new();
    with_page(|vm| {
        let el = vm
            .eval(&format!(
                "var el = document.createElement('x-e'); el.id = 'i'; \
                 var before = Object.getPrototypeOf(el); var log = []; \
                 {setup}; el"
            ))
            .expect("setup");
        let JsValue::Object(id) = el else {
            panic!("expected an element")
        };
        let ObjectKind::HostObject { entity_bits } = vm.inner.get_object(id).kind else {
            panic!("expected an element")
        };
        let entity = Entity::from_bits(entity_bits).expect("an entity");
        let result = invoke_upgrade(&mut NativeContext::new_call(&mut vm.inner), entity);
        let error = result.map_or_else(
            |error| vm.inner.vm_error_to_thrown(&error),
            |()| JsValue::Undefined,
        );
        vm.set_global("error", error);
        let text = vm
            .eval(&format!(
                "(error === undefined ? 'ok' : error.name) + ' ' + ({read})"
            ))
            .expect("read");
        let JsValue::String(text) = text else {
            panic!("expected a string")
        };
        out = vm.inner.strings.get_utf8(text);
    });
    out
}

/// The parent of the class is replaced after `define`: its constructor makes an
/// object of its own, so step 11.4 throws, and the element is as it was.
#[test]
fn a_constructor_that_does_not_reach_html_element_fails_the_upgrade() {
    for parent in [
        "AbortController",
        "Array",
        "FileReader",
        "Map",
        "TypeError",
        "URLSearchParams",
        "class { constructor() { log.push(this === el); } }",
    ] {
        let out = upgrade(
            &format!(
                "class X extends HTMLElement {{ \
                     constructor() {{ super(); log.push(this === el); }} }} \
                 customElements.define('x-e', X); \
                 Object.setPrototypeOf(X, {parent})"
            ),
            "[log.includes(true), log.length > 0, el.tagName, el.getAttribute('id'), \
              Object.getPrototypeOf(el) === before, \
              document.body.appendChild(el) === document.getElementById('i')].join()",
        );
        assert_eq!(out, "TypeError false,true,X-E,i,true,true", "{parent}");
    }
}

#[test]
fn a_constructor_that_returns_another_object_fails_the_upgrade() {
    let out = upgrade(
        "customElements.define('x-e', class extends HTMLElement { \
             constructor() { super(); return {}; } })",
        "el.tagName",
    );
    assert_eq!(out, "TypeError X-E");
}

/// The algorithm itself does not look at `prototype`: the constructor runs.
#[test]
fn a_constructor_whose_prototype_is_not_an_object_runs() {
    let out = upgrade(
        "function F() { log.push(this === el); } \
         Object.setPrototypeOf(F, HTMLElement); \
         customElements.define('x-e', F); F.prototype = 1",
        "log.join()",
    );
    assert_eq!(out, "TypeError false");
}

/// `define` reads the property of a bound constructor. The upgrade does not, and
/// the HTML element constructor has the bound function's target as NewTarget.
#[test]
fn the_upgrade_does_not_read_the_prototype_of_the_constructor() {
    let out = upgrade(
        "class X extends HTMLElement {} \
         const B = X.bind(null); Object.setPrototypeOf(B, HTMLElement); \
         Object.defineProperty(B, 'prototype', { get() { log.push('get'); return X.prototype; } }); \
         customElements.define('x-e', B)",
        "log.join()",
    );
    assert_eq!(out, "TypeError get");
}

/// HTML §3.2.3 step 14 is where the prototype changes, and nothing changes it
/// back when the constructor throws later.
#[test]
fn the_prototype_changes_in_super() {
    for (constructor, expected) in [
        ("seen(); super(); seen();", "ok before,X"),
        (
            "seen(); throw new RangeError();",
            "RangeError before,before",
        ),
        ("super(); throw new RangeError();", "RangeError X"),
    ] {
        let out = upgrade(
            &format!(
                "var which = () => {{ \
                     const p = Object.getPrototypeOf(el); \
                     return p === before ? 'before' : p === X.prototype ? 'X' : 'other'; }}; \
                 var seen = () => log.push(which()); \
                 class X extends HTMLElement {{ constructor() {{ {constructor} }} }} \
                 customElements.define('x-e', X)"
            ),
            "(error === undefined || log.push(which()), log.join())",
        );
        assert_eq!(out, expected, "{constructor}");
    }
}

/// HTML §3.2.3 steps 12, 13 and 15: until the upgrade ends, the construction
/// stack has the marker, so no second element of the class can be made.
#[test]
fn another_element_of_the_class_cannot_be_constructed_during_the_upgrade() {
    for (constructor, expected) in [
        (
            "super(); if (first) { first = false; new X(); }",
            "TypeError 1",
        ),
        (
            "if (first) { first = false; new X(); } super();",
            "TypeError 1",
        ),
        ("super(); document.createElement('p');", "ok 1"),
    ] {
        let out = upgrade(
            &format!(
                "var first = true; \
                 class X extends HTMLElement {{ constructor() {{ {constructor} }} }} \
                 customElements.define('x-e', X)"
            ),
            "Object.getPrototypeOf(el) === X.prototype ? '1' : '0'",
        );
        assert_eq!(out, expected, "{constructor}");
    }
}
