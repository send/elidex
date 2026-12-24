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

#[cfg(feature = "engine")]
#[test]
fn typed_index_preserves_omissions_and_uses_view_offset() {
    assert!(eval_bool(
        r"
        const bytes = new Uint8Array(3), a = new Uint8Array(bytes.buffer,1,1);
        Object.defineProperties(a, {'01':{value:3},0:{value:257}});
        Object.preventExtensions(a);
        Object.defineProperty(a, 0, {});
        Object.defineProperty(a, 0, {enumerable:true, configurable:true, writable:true});
        const before = bytes[1];
        Object.defineProperty(a, 0, {value:undefined});
        before === 1 && bytes[0] === 0 && bytes[1] === 0 && a['01'] === 3 &&
        Object.keys(a).join() === '0'
    "
    ));
}

#[cfg(feature = "engine")]
#[test]
fn typed_index_rejects_before_conversion() {
    assert!(eval_bool(
        r"
        const a = new Uint8Array([9]);
        let calls = 0;
        const value = {valueOf(){calls++; return 1}};
        function refuses(key,d) {
            try { Object.defineProperty(a,key,d); return false } catch(e) { return e instanceof TypeError }
        }
        ['1','-0','-1','1.5','NaN','Infinity','4294967296'].every(k => refuses(k,{value})) &&
        [{value,writable:false},{value,configurable:false},{value,enumerable:false},
         {get:undefined},{set:undefined}].every(d => refuses('0',d)) &&
        calls === 0 && a[0] === 9 && Object.getOwnPropertyNames(a).join() === '0'
    "
    ));
}

#[cfg(feature = "engine")]
#[test]
fn typed_index_handles_create_field_and_abrupt_conversion() {
    let mut vm = Vm::new();
    let JsValue::Object(id) = vm.eval("globalThis.a = new Uint8Array(1); a").unwrap() else {
        panic!()
    };
    for (name, accepted) in [("0", true), ("1", false)] {
        let key = PropertyKey::String(vm.inner.strings.intern(name));
        assert_eq!(
            vm.inner
                .create_data_property(id, key, JsValue::Number(19.0))
                .unwrap(),
            accepted
        );
        assert!(vm
            .inner
            .get_object(id)
            .storage
            .get(key, &vm.inner.shapes)
            .is_none());
    }
    assert_eq!(
        vm.eval(
            r"
        const unchanged = a[0] === 19;
        class Base {constructor(){return a}}
        class Child extends Base { [0] = 7 }
        new Child();
        const b = new BigInt64Array(1);
        Object.defineProperty(b,'0',{value:9n});
        let caught = false;
        try { Object.defineProperty(b,'0',{value:3}) } catch(e) { caught = e instanceof TypeError }
        unchanged && a[0] === 7 && caught && b[0] === 9n
    "
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
}

#[cfg(feature = "engine")]
#[test]
fn typed_index_detach_during_conversion_succeeds_once() {
    let mut vm = Vm::new();
    let detach = vm.inner.create_native_function("detach", |ctx, _, args| {
        let JsValue::Object(buffer) = args[0] else {
            unreachable!()
        };
        crate::vm::host::array_buffer::array_buffer_detach(ctx.vm, buffer);
        Ok(JsValue::Undefined)
    });
    vm.set_global("detach", JsValue::Object(detach));
    assert_eq!(
        vm.eval(
            r"
        const a = new Uint8Array(1);
        let calls = 0, refused = false;
        const value = {valueOf(){calls++; detach(a.buffer); return 9}};
        const first = Object.defineProperty(a,0,{value});
        try { Object.defineProperty(a,0,{value}) } catch(e) { refused = e instanceof TypeError }
        first === a && refused && calls === 1 && a.buffer.detached
    "
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
}
