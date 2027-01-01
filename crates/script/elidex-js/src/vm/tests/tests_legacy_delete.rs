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

fn check_indexed_list(setup: &str) {
    with_page(|vm| {
        vm.eval(setup).unwrap();
        for expr in [
            "(function(){try{list[0]=1}catch(e){return e.name==='TypeError' && list[0]===item}})()",
            "(function(){try{list[5]=1}catch(e){return e.name==='TypeError' && !(5 in list)}})()",
            "list[Symbol.iterator] === Array.prototype.values",
            "[...list][0] === item",
            "list[0] === item && list['0'] === item && list[1] === undefined",
            "Object.keys(list).join(',') === '0' && Object.getOwnPropertyNames(list)[0] === '0'",
            "list.extra=1; list.extra===1",
            "0 in list && !('01' in list) && Object.getOwnPropertyDescriptor(list, '0').value === item",
            "(function(){try{delete list[0]}catch(e){return e.name==='TypeError'}})() && delete list[1]",
            "(function(){try{Object.preventExtensions(list)}catch(e){return e.name==='TypeError'}})() && Object.isExtensible(list)",
        ] {
            assert_eq!(vm.eval(expr).unwrap(), JsValue::Boolean(true), "{expr}");
        }
    });
}

#[test]
fn indexed_list_files() {
    check_indexed_list(
        "var dt=new DataTransfer(), item=new File(['x'],'a.txt');
                        dt.items.add(item);var list=dt.files",
    );
}

#[test]
fn indexed_list_touches() {
    check_indexed_list(
        "var item=new Touch({identifier:1,target:document.body});
                        var list=new TouchEvent('t',{touches:[item]}).touches",
    );
}

#[test]
fn indexed_list_transfer_items() {
    check_indexed_list("var list=new DataTransfer().items, item=list.add('x','text/plain')");
}

#[test]
fn indexed_list_strings() {
    check_indexed_list(
        "var item='a', list, open=indexedDB.open('list');
                        open.onupgradeneeded=()=>{open.result.createObjectStore(item);list=open.result.objectStoreNames}",
    );
}

#[test]
fn indexed_list_empty_refuses_prevent_extensions() {
    with_page(|vm| {
        for expr in [
            "new DataTransfer().files",
            "new DataTransfer().items",
            "new TouchEvent('t').touches",
        ] {
            let empty = format!("(function(list){{return list[Symbol.iterator]===Array.prototype.values && [...list].length===0}})({expr})");
            assert_eq!(vm.eval(&empty).unwrap(), JsValue::Boolean(true), "{expr}");
            let script = format!("(function(list){{try{{Object.preventExtensions(list)}}catch(e){{return e.name==='TypeError' && Object.isExtensible(list)}}}})({expr})");
            assert_eq!(vm.eval(&script).unwrap(), JsValue::Boolean(true), "{expr}");
        }
    });
}

// Web IDL §3.9.2 and ECMA-262 §10.1.9.2. A supported index stops the
// search even when an ancestor further up the chain has a setter.
#[test]
fn inherited_list_indices_respect_writability_without_reading_values() {
    with_page(|vm| {
        vm.eval(SETUP).unwrap();
        vm.eval(
            "
            var calls=0, list=root.childNodes;
            Object.defineProperty(list,'length',{get(){throw Error('length')}});
            for (let i of [0,2]) Object.defineProperty(Object.getPrototypeOf(list),i,
                {set(){calls++},get(){throw Error('getter')}});
            var select=document.createElement('select'), option=document.createElement('option');
            select.appendChild(option);
            Object.setPrototypeOf(select.options,list);",
        )
        .unwrap();
        for receiver in ["{}", "[]"] {
            let source = format!(
                "(function() {{
                'use strict';
                var d=Object.setPrototypeOf({receiver},list), before=calls;
                try {{d[0]=1;return false}}catch(e){{if(e.name!=='TypeError')return false}}
                if(calls!==before || Object.hasOwn(d,0))return false;
                d[1]=3; d[2]=4;
                if(d[1]!==3 || calls!==before+1 || Object.hasOwn(d,2))return false;
                var other=Object.setPrototypeOf({receiver},select.options);
                other[0]=5;
                return other[0]===5 && select.options[0]===option;
            }})()"
            );
            assert_eq!(
                vm.eval(&source).unwrap(),
                JsValue::Boolean(true),
                "{receiver}"
            );
        }
    });
}

#[test]
fn inherited_first_child_index_does_not_materialize_the_collection() {
    with_page(|vm| {
        vm.eval(SETUP).unwrap();
        let JsValue::Object(id) = vm.eval("items").unwrap() else {
            panic!()
        };
        let before = vm.inner.live_collection_states[&id].snapshot_bytes();
        assert_eq!(before, 0);
        assert_eq!(vm.eval("(function(){'use strict';try{Object.create(items)[0]=1}catch(e){return e.name==='TypeError'}})()").unwrap(), JsValue::Boolean(true));
        assert_eq!(
            vm.inner.live_collection_states[&id].snapshot_bytes(),
            before
        );
    });
}
