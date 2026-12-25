//! Web IDL §3.9.4 and ECMA-262 §13.5.1.2.
#![cfg(feature = "engine")]

use crate::vm::{
    test_helpers::with_page,
    value::{JsValue, PropertyKey},
};

const SETUP: &str = "
    var root=document.createElement('div'), child=document.createElement('span');
    child.id='first'; child.setAttribute('title','test');
    root.appendChild(child);
    var items=root.children, attrs=child.attributes;
";

#[test]
fn legacy_delete_internal_result() {
    with_page(|vm| {
        vm.eval(SETUP).unwrap();
        for (object, key, expected) in [
            ("items", "9", true),
            ("items", "0", false),
            ("items", "first", false),
            ("attrs", "title", false),
            ("attrs", "0", false),
            ("root.childNodes", "0", false),
        ] {
            let JsValue::Object(id) = vm.eval(object).unwrap() else {
                panic!("{object}")
            };
            let pk = PropertyKey::String(vm.inner.strings.intern(key));
            assert_eq!(
                vm.inner.try_delete_property(id, pk).unwrap(),
                expected,
                "{object}[{key}]"
            );
        }
    });
}

#[test]
fn legacy_delete_operator_throws_on_refusal() {
    with_page(|vm| {
        vm.eval(SETUP).unwrap();
        for expr in [
            "items.first",
            "attrs.title",
            "items[0]",
            "attrs[0]",
            "root.childNodes[0]",
        ] {
            for directive in ["", "'use strict';"] {
                let src = format!("(function(){{{directive}try{{delete {expr};return false}}catch(e){{return e.name==='TypeError'}}}})()");
                assert_eq!(vm.eval(&src).unwrap(), JsValue::Boolean(true), "{expr}");
            }
        }
    });
}

#[test]
fn legacy_delete_fallthrough_and_deleter() {
    with_page(|vm| {
        vm.eval(SETUP).unwrap();
        assert_eq!(
            vm.eval(
                "child.id='item'; items.extra=1; child.dataset.x='a';
             delete items.item && delete items[99] && delete items.extra &&
             !('extra' in items) && delete child.dataset.x && !('x' in child.dataset)"
            )
            .unwrap(),
            JsValue::Boolean(true)
        );
    });
}
