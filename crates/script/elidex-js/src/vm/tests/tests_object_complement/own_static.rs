//! ECMA-262 §§20.1.2.9 and 20.1.2.14.
use super::eval_bool;

#[test]
fn own_static_conversion_order_and_symbols() {
    assert!(eval_bool(
        "var n=0, s=Symbol('x'), key={[Symbol.toPrimitive](hint){
            if(hint!=='string')throw 1; ++n; return s;
         }};
         var caught=false;
         try { Object.hasOwn(null,key) } catch(e) { caught=e.name==='TypeError' }
         var o=Object.create(null); o[s]=undefined; o.hasOwnProperty=0;
         caught && n===0 && Object.hasOwn(o,key) && n===1 &&
         !Object.hasOwn(Object.create(o),s) && Object.hasOwn('ab',1) &&
         Object.hasOwn('','length') && Object.hasOwn({undefined:0})"
    ));
}

#[test]
fn own_static_descriptors_preserve_keys_and_accessors() {
    assert!(eval_bool(
        "var s=Symbol(), o=Object.create({inherited:1});
         function read(){throw 1} function write(v){throw 2}
         Object.defineProperty(o,'hidden',{get:read,set:write});
         Object.defineProperty(o,'__proto__',{value:3});
         o[s]=4; o[2]=5;
         var d=Object.getOwnPropertyDescriptors(o);
         Object.getPrototypeOf(d)===Object.prototype &&
         Object.keys(d).join(',')==='2,hidden,__proto__' &&
         d.hidden.get===read && d.hidden.set===write && !d.hidden.enumerable &&
         !('value' in d.hidden) && d.__proto__.value===3 &&
         d[s].value===4 && d[s].writable && d[2].value===5 && !('inherited' in d)"
    ));
}

#[test]
fn own_static_arrays_and_strings() {
    assert!(eval_bool(
        "var a=[1,,3], d=Object.getOwnPropertyDescriptors(a);
         var t=Object.getOwnPropertyDescriptors('ab');
         !Object.hasOwn(a,1) && Object.hasOwn(a,'length') &&
         !('1' in d) && d[2].value===3 && d.length.value===3 &&
         !d.length.enumerable && !d.length.configurable && d.length.writable &&
         t.length.value===2 && t[1].value==='b' && !t[1].writable"
    ));
}

#[test]
fn own_static_method_attributes_and_errors() {
    assert!(eval_bool(
        "var h=Object.getOwnPropertyDescriptor(Object,'hasOwn');
         var d=Object.getOwnPropertyDescriptor(Object,'getOwnPropertyDescriptors');
         var n=0;
         try{Object.getOwnPropertyDescriptors()}catch(e){if(e.name==='TypeError')++n}
         try{Object.hasOwn('a',{toString(){throw 42}})}catch(e){if(e===42)++n}
         n===2 && h.value.length===2 && d.value.length===1 &&
         h.writable && h.configurable && !h.enumerable &&
         d.writable && d.configurable && !d.enumerable"
    ));
}

#[cfg(feature = "engine")]
#[test]
fn own_static_legacy_names_and_indices() {
    use crate::vm::{test_helpers::with_page, value::JsValue};
    with_page(|vm| {
        assert_eq!(
            vm.eval(
                "var el=document.createElement('div'), data=el.dataset;
                 data.someKey='v'; var list=el.attributes;
                 var d=Object.getOwnPropertyDescriptors(data);
                 var a=Object.getOwnPropertyDescriptors(list);
                 Object.hasOwn(data,'someKey') && !Object.hasOwn(data,'other') &&
                 d.someKey.value==='v' && Object.hasOwn(list,0) &&
                 Object.hasOwn(list,'data-some-key') && a[0].value===list[0] &&
                 a['data-some-key'].value===list[0] && !a[0].writable"
            )
            .unwrap(),
            JsValue::Boolean(true)
        );
    });
}
