//! ECMA-262 §§20.1.2.2–20.1.2.3.1.
use super::{eval_bool, Vm};
use crate::vm::value::JsValue;

#[test]
fn create_checks_prototype_and_optional_properties() {
    for expr in [
        "Object.create()",
        "Object.create(undefined)",
        "Object.create(1)",
        "Object.create(null,null)",
        "Object.create({},'x')",
    ] {
        assert!(
            eval_bool(&format!(
                "try {{ {expr}; false }} catch(e) {{ e.name==='TypeError' }}"
            )),
            "{expr}"
        );
    }
    assert!(eval_bool("Object.getPrototypeOf(Object.create(null,undefined))===null && Object.keys(Object.create(null,42)).length===0"));
}

#[test]
fn create_handles_symbols_accessors_and_descriptor_defaults() {
    assert!(eval_bool(
        "const k=Symbol(), props=Object.create({inherited:{value:1}});
         Object.defineProperty(props,'hidden',{value:{value:1}});
         props.x={value:7}; props[k]={get(){return this.x},enumerable:true};
         const o=Object.create(null,props), d=Object.getOwnPropertyDescriptor(o,'x');
         Object.getPrototypeOf(o)===null && o[k]===7 && !d.writable && !d.enumerable &&
         !d.configurable && !('hidden' in o) && !('inherited' in o)"
    ));
}

#[test]
fn method_shape_and_target_validation() {
    assert!(eval_bool(
        "const d=Object.getOwnPropertyDescriptor(Object,'defineProperties');
         let seen=false;
         try { Object.defineProperties(1,{get x(){seen=true}}); false }
         catch(e){e.name==='TypeError' && !seen && !d.enumerable && d.writable &&
                  d.configurable && d.value.length===2}"
    ));
}

#[test]
fn reads_in_key_order_and_rechecks_later_properties() {
    assert!(eval_bool(
        "const target={}, k=Symbol(); let order='';
         const props={get [k](){order+='s';return {value:3}},
            get x(){order+='x';delete this.y;return {get value(){order+='v';return 2}}},
            y:{value:0},get 1(){order+='1';return {value:1}}};
         Object.defineProperties(target,props)===target && order==='1xvs' &&
         !('y' in target) && target[1]===1 && target.x===2 && target[k]===3"
    ));
}

#[test]
fn abrupt_conversion_writes_nothing_but_failed_definition_keeps_prior_writes() {
    assert!(eval_bool(
        "const t={}, marker={}; let caught=false;
         try { Object.defineProperties(t,{a:{value:1},b:{get value(){throw marker}}}) }
         catch(e){caught=e===marker && !('a' in t)}
         Object.defineProperty(t,'b',{value:0});
         try { Object.defineProperties(t,{a:{value:1},b:{value:2},c:{value:3}}); false }
         catch(e){caught && e.name==='TypeError' && t.a===1 && t.b===0 && !('c' in t)}"
    ));
    assert!(eval_bool("const marker={}; try { Object.create(null,{get a(){throw marker}}); false } catch(e){e===marker}"));
}

#[test]
fn creation_roots_target_and_previously_converted_fields() {
    let mut vm = Vm::new();
    // Native calls suppress allocation-triggered GC. Collect synchronously
    // inside the getter and check the hook's result on the created object.
    let collect = vm.inner.create_native_function("collect", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Boolean(true))
    });
    vm.set_global("collect", JsValue::Object(collect));
    assert_eq!(
        vm.eval(
            "const o=Object.create(null,{
         get x(){return {get value(){return {n:7}}}},
         get y(){return {get get(){return function(){return this.x.n}},get set(){return function(v){this.x.n=v}}}},
         get z(){return {value:collect()}}});
         const before=o.y; o.y=8;
         Object.getPrototypeOf(o)===null && o.z && before===7 && o.y===8"
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
}

#[test]
fn array_length_and_arguments_use_exotic_definitions() {
    assert!(eval_bool(
        "const a=[1,2]; Object.defineProperties(a,{length:{value:1,writable:false}});
         function f(x){Object.defineProperties(arguments,{0:{value:9}});return arguments[0]===9}
         a.length===1 && !(1 in a) && !Object.getOwnPropertyDescriptor(a,'length').writable && f(1)"
    ));
}
