//! Own definitions on objects with virtual properties.
use super::{eval_bool, Vm};
use crate::vm::value::{JsValue, PropertyKey};

#[test]
fn string_index_only_accepts_compatible_definitions() {
    assert!(eval_bool(
        r"
        const s = new String('😀');
        Object.defineProperties(s, {0:{}, 1:{value:'\ude00', enumerable:true}});
        Object.defineProperty(s, '01', {value:9});
        Object.defineProperty(s, '-0', {value:8});
        const sym = Symbol();
        Object.defineProperty(s, sym, {value:7});
        Object.preventExtensions(s);
        Object.defineProperty(s, '0', {value:'\ud83d', writable:false, configurable:false});
        [ {value:'x'}, {value:undefined}, {get:undefined}, {set:undefined},
          {writable:true}, {configurable:true}, {enumerable:false} ].every(d => {
            try { Object.defineProperty(s,'0',d); return false } catch(e) { return e instanceof TypeError }
        }) && s[0] === '\ud83d' && s['01'] === 9 && s['-0'] === 8 && s[sym] === 7 &&
        Object.keys(s).join() === '0,1'
    "
    ));
}

#[test]
fn string_index_creation_refuses_without_shadowing() {
    let mut vm = Vm::new();
    let JsValue::Object(id) = vm.eval("globalThis.s = Object('x'); s").unwrap() else {
        panic!()
    };
    let key = PropertyKey::String(vm.inner.strings.intern("0"));
    assert!(!vm
        .inner
        .create_data_property(id, key, JsValue::Undefined)
        .unwrap());
    assert!(vm
        .inner
        .get_object(id)
        .storage
        .get(key, &vm.inner.shapes)
        .is_none());
    assert!(eval_bool(
        r"
        class Base {constructor(){return new String('abc')}}
        class Child extends Base { [0] = 7 }
        let refused = false;
        try { new Child() } catch(e) { refused = e instanceof TypeError }
        refused
    "
    ));
}

#[cfg(feature = "engine")]
#[test]
fn legacy_definitions_use_the_host_or_refuse() {
    use crate::vm::test_helpers::bind_vm;
    let mut vm = Vm::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let doc = dom.create_document_root();
    let mut session = elidex_script_session::SessionCore::new();
    // SAFETY: session and dom remain live and untouched until vm.unbind().
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let JsValue::Object(data) = vm
        .eval("globalThis.el = document.createElement('div'); el.dataset")
        .unwrap()
    else {
        panic!()
    };
    let key = PropertyKey::String(vm.inner.strings.intern("testKey"));
    assert!(vm
        .inner
        .create_data_property(data, key, JsValue::Number(12.0))
        .unwrap());
    assert_eq!(
        vm.eval("el.getAttribute('data-test-key') === '12'")
            .unwrap(),
        JsValue::Boolean(true)
    );
    let JsValue::Object(list) = vm.eval("el.childNodes").unwrap() else {
        panic!()
    };
    let zero = PropertyKey::String(vm.inner.strings.intern("0"));
    assert!(!vm
        .inner
        .create_data_property(list, zero, JsValue::Undefined)
        .unwrap());
    vm.unbind();
}
