//! ECMA-262 §10.4.2.4 ArraySetLength.
use super::super::{
    array_length::LengthWrite,
    value::{JsValue, ObjectKind, PropertyKey},
    Vm,
};
use super::{eval_bool, eval_string, eval_throws};

#[test]
fn truncate_and_refill() {
    assert!(eval_bool(
        "var a=[1,2,3]; a.length=0; a.push(9); a.length===1 && a[0]===9 && !(2 in a)"
    ));
    assert_eq!(eval_string("var a=[1,2,3]; a.length=0; var s=''; for(var x of a)s+=x; a.forEach(function(x){s+=x;}); s+JSON.stringify(a)+a.join(',')"),"[]");
    assert!(eval_bool("var a=[1,2,3]; a.length=5; a.length===5 && !(3 in a) && !(4 in a) && a.push(9)===6 && a[5]===9"));
}

#[test]
fn all_writers_share_length() {
    for write in [
        "a['length']=1",
        "Object.defineProperty(a,'length',{value:1})",
        "Object.assign(a,{length:1})",
        "a.length-=2",
        "a.length--; --a.length",
    ] {
        assert!(
            eval_bool(&format!(
                "var a=[1,2,3]; {write}; a.length===1 && a[0]===1 && !(2 in a) && a[2]===undefined"
            )),
            "{write}"
        );
    }
}

#[test]
fn length_is_not_a_named_slot_or_write_cache() {
    let mut vm = Vm::new();
    let JsValue::Object(id)=vm.eval("function resize(a,n){a.length=n;} var a=[1,2,3]; resize(a,2);resize(a,1);resize(a,0);a").unwrap() else {panic!()};
    let f = vm
        .inner
        .compiled_functions
        .iter()
        .find(|f| f.name.as_deref() == Some("resize"))
        .unwrap();
    assert!(!f.ic_slots.is_empty());
    assert!(f.ic_slots.iter().all(Option::is_none));
    assert!(!vm.inner.get_object(id).storage.has(
        PropertyKey::String(vm.inner.well_known.length),
        &vm.inner.shapes
    ));
    assert!(
        matches!(&vm.inner.get_object(id).kind,ObjectKind::Array{elements,..} if elements.is_empty())
    );
}

#[test]
fn descriptor_and_freeze() {
    assert!(eval_bool("var a=[]; var d=Object.getOwnPropertyDescriptor(a,'length'); a.hasOwnProperty('length') && d.value===0 && d.writable && !d.enumerable && !d.configurable"));
    assert!(eval_bool(
        "var a=[1]; Object.freeze(a); !Object.getOwnPropertyDescriptor(a,'length').writable"
    ));
    for write in [
        "a.length=1",
        "a[3]=4",
        "a.push(4)",
        "a.pop()",
        "a.shift()",
        "a.unshift(4)",
        "a.splice(0,1)",
        "Object.assign(a,{length:1})",
        "Object.defineProperty(a,'length',{writable:true})",
    ] {
        eval_throws(&format!(
            "'use strict';var a=[1,2];Object.defineProperty(a,'length',{{writable:false}});{write}"
        ));
    }
    for desc in [
        "{configurable:true}",
        "{enumerable:true}",
        "{get:undefined}",
    ] {
        eval_throws(&format!("Object.defineProperty([],'length',{desc})"));
    }
}

#[test]
fn conversions_reread_and_failures() {
    assert!(eval_bool("var a=[1];var n=0;a.length={valueOf:function(){n++;a.push(2);return 1;}}; n===2 && a.length===1 && !(1 in a)"));
    assert!(eval_bool("var a=[1];var n=0;try {a.length={valueOf:function(){return ++n;}};}catch(e){} n===2 && a.length===1"));
    assert!(eval_bool("var a=[1];var n=0;try {a.length={valueOf:function(){n++;Object.freeze(a);return 2;}};}catch(e){} n===2 && a.length===1"));
    for value in ["-1", "1.5", "NaN", "Infinity", "4294967296", "134217728"] {
        eval_throws(&format!("var a=[];a.length={value}"));
    }
}

#[test]
fn blocked_shrink_commits_prior_deletions_and_read_only() {
    assert!(eval_bool("var a=[1,2,3,4];Object.defineProperty(a,'1',{configurable:false});var failed=false;try{Object.defineProperty(a,'length',{value:0,writable:false});}catch(e){failed=true;} failed && a.length===2 && !(2 in a) && !Object.getOwnPropertyDescriptor(a,'length').writable"));
    assert!(eval_bool(
        "var a=[1,2,,]; Object.seal(a); try{a.length=0;}catch(e){} a.length===2"
    ));
}

#[test]
fn gc_charges_capacity_only_once_across_refill() {
    let mut vm = Vm::new();
    let id = vm.inner.create_array_object(Vec::new());
    let before = vm.inner.gc_bytes_since_last;
    vm.inner
        .array_set_length(id, LengthWrite::Resize(64))
        .unwrap();
    let after = vm.inner.gc_bytes_since_last;
    assert!(after >= before + 64 * size_of::<JsValue>());
    for n in [0, 64] {
        vm.inner
            .array_set_length(id, LengthWrite::Resize(n))
            .unwrap();
        assert_eq!(after, vm.inner.gc_bytes_since_last);
    }
}

#[test]
fn read_only_set_skips_coercion_and_deletion_precedes_pop_length_write() {
    assert!(eval_bool(
        "var a=[1,2], n=0; Object.defineProperty(a,'length',{writable:false});
        try { a.length={valueOf:function(){n++;return 1;}}; } catch(e){}
        try {a.pop();} catch(e){} n===0 && a.length===2 && !(1 in a)"
    ));
    assert!(eval_bool(
        "var a=[1,2]; Object.freeze(a); try{a.shift();}catch(e){}
        a[0]===1 && a[1]===2 && a.length===2"
    ));
}

#[test]
fn mutation_during_argument_conversion() {
    assert!(eval_bool(
        "var a=[1,2,3]; a.fill(9,{valueOf:function(){a.length=0;return 1;}});
        a.length===3 && !(0 in a) && a[1]===9 && a[2]===9"
    ));
    assert!(eval_bool(
        "var a=[1,2,3]; a.splice({valueOf:function(){a.length=0;return 1;}},1,8);
        a.length===3 && a[1]===8 && !(2 in a)"
    ));
    assert!(eval_bool(
        "var a=[2,1]; a.sort(function(x,y){a.length=4; a[3]=9; return x-y;});
        a.length===4 && a[0]===1 && a[1]===2 && a[3]===9"
    ));
}

#[test]
fn truncation_removes_configurable_descriptors_above_blocker() {
    assert!(eval_bool(
        "var a=[];Object.defineProperty(a,'2',{value:7});
        Object.defineProperty(a,'4',{value:9,configurable:true});
        var old=a.length; try {a.length=0;} catch(e){}
        old===5 && a.length===3 && a[2]===7 && !(4 in a)"
    ));
}
