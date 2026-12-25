//! ECMA-262 §10.4.2.4 ArraySetLength.
use super::super::value::VmErrorKind;
use super::super::{
    array_length::LengthWrite,
    value::{JsValue, ObjectKind, PropertyKey},
    Vm,
};
use super::{eval, eval_bool, eval_string};

fn expect_type_error(source: &str) {
    assert!(
        matches!(eval(source).unwrap_err().kind, VmErrorKind::TypeError),
        "{source}"
    );
}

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
    let resize =
        crate::bytecode::compiled::FunctionName::Interned(vm.inner.strings.intern("resize"));
    let f = vm
        .inner
        .compiled_functions
        .iter()
        .find(|f| f.name == resize)
        .unwrap();
    assert!(!f.ic_slots.is_empty());
    assert!(f.ic_slots.iter().all(Option::is_none));
    assert!(!vm.inner.get_object(id).storage.has(
        PropertyKey::String(vm.inner.well_known.length),
        &vm.inner.shapes
    ));
    assert!(matches!(&vm.inner.get_object(id).kind,ObjectKind::Array{store} if store.length==0));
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
        expect_type_error(&format!(
            "'use strict';var a=[1,2];Object.defineProperty(a,'length',{{writable:false}});{write}"
        ));
    }
    for desc in [
        "{configurable:true}",
        "{enumerable:true}",
        "{get:undefined}",
    ] {
        expect_type_error(&format!("Object.defineProperty([],'length',{desc})"));
    }
}

#[test]
fn conversions_reread_and_failures() {
    assert!(eval_bool("var a=[1];var n=0;a.length={valueOf:function(){n++;a.push(2);return 1;}}; n===2 && a.length===1 && !(1 in a)"));
    assert!(eval_bool("var a=[1];var n=0, caught=false;try {a.length={valueOf:function(){return ++n;}};}catch(e){caught=e instanceof RangeError} caught && n===2 && a.length===1"));
    assert!(eval_bool("var a=[1];var n=0, caught=false;try {a.length={valueOf:function(){n++;Object.freeze(a);return 2;}};}catch(e){caught=e instanceof TypeError} caught && n===2 && a.length===1"));
    for value in ["-1", "1.5", "NaN", "Infinity", "4294967296"] {
        assert!(
            matches!(
                eval(&format!("var a=[];a.length={value}"))
                    .unwrap_err()
                    .kind,
                VmErrorKind::RangeError
            ),
            "{value}"
        );
    }
}

#[test]
fn blocked_shrink_commits_prior_deletions_and_read_only() {
    assert!(eval_bool("var a=[1,2,3,4];Object.defineProperty(a,'1',{configurable:false});var failed=false;try{Object.defineProperty(a,'length',{value:0,writable:false});}catch(e){failed=e instanceof TypeError;} failed && a.length===2 && !(2 in a) && !Object.getOwnPropertyDescriptor(a,'length').writable"));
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
    assert_eq!(before, vm.inner.gc_bytes_since_last);
    for i in 0..64 {
        vm.inner
            .write_array_index(id, i, JsValue::Undefined)
            .unwrap();
    }
    let after = vm.inner.gc_bytes_since_last;
    assert!(after >= before + 64 * size_of::<JsValue>());
    vm.inner
        .array_set_length(id, LengthWrite::Resize(0))
        .unwrap();
    for i in 0..64 {
        vm.inner
            .write_array_index(id, i, JsValue::Undefined)
            .unwrap();
    }
    assert_eq!(after, vm.inner.gc_bytes_since_last);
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

#[test]
fn from_entries_rechecks_length_after_key_conversion() {
    assert!(eval_bool(
        "var a=[[{toString(){a.length=0;return 'x'}},1],['y',2]];
        var r=Object.fromEntries(a);r.x===1 && !('y' in r)"
    ));
    assert!(eval_bool(
        "var a=[[{toString(){a.push(['y',2]);return 'x'}},1]];
        var r=Object.fromEntries(a);r.x===1 && r.y===2"
    ));
}

#[test]
fn array_length_precedes_cached_prototype() {
    assert!(eval_bool(
        "function f(o){return o.length} var p={length:9},a=[1];
        Object.setPrototypeOf(a,p);f(Object.create(p))===9 && f(a)===1"
    ));
}

#[test]
fn reviver_write_back_observes_current_array() {
    for (change, expected) in [
        ("this.length=0", "[7]"),
        ("Object.freeze(this)", "[1]"),
        ("Object.seal(this)", "[1]"),
        ("Object.preventExtensions(this)", "[7]"),
        ("this.length=0; Object.preventExtensions(this)", "[]"),
        (
            "this.length=0; Object.defineProperty(this,'length',{writable:false})",
            "[]",
        ),
    ] {
        assert_eq!(eval_string(&format!("JSON.stringify(JSON.parse('[1]',function(k,v){{if(k==='0'){{{change};return 7}}return v}}))")), expected, "{change}");
    }
    assert_eq!(eval_string("JSON.stringify(JSON.parse('[1]',function(k,v){if(k==='0'){Object.freeze(this);return undefined}return v}))"),"[1]");
}

#[test]
fn assign_non_extensible_existing_index() {
    assert!(eval_bool(
        "var a=[1];Object.preventExtensions(a);Object.assign(a,{0:7});a[0]===7"
    ));
}

#[test]
fn growth_charges_capacity_without_collecting() {
    let mut vm = Vm::new();
    let id = vm.inner.create_array_object(Vec::new());
    let rhs = vm.inner.create_array_object(vec![JsValue::Number(42.0)]);
    let dead = vm.inner.create_array_object(Vec::new());
    vm.inner.gc_enabled = true;
    vm.inner.gc_threshold = 1;
    let before = vm.inner.gc_bytes_since_last;
    vm.inner
        .write_array_index(id, 1000, JsValue::Object(rhs))
        .unwrap();
    assert!(vm.inner.objects[dead.0 as usize].is_some());
    assert!(vm.inner.objects[rhs.0 as usize].is_some());
    let ObjectKind::Array { store } = &vm.inner.get_object(id).kind else {
        panic!()
    };
    assert_eq!(store.length, 1001);
    assert!(store.elements.is_empty());
    let table = store.sparse.as_ref().unwrap();
    assert!(
        matches!(store.property(1000).unwrap().slot,super::super::value::PropertyValue::Data(JsValue::Object(r)) if r==rhs)
    );
    assert_eq!(
        vm.inner.gc_bytes_since_last - before,
        table.allocation_size() + size_of_val(&**table)
    );
}

#[test]
fn index_ownership_tracks_redefinition_deletion_and_shrink() {
    let mut vm = Vm::new();
    let JsValue::Object(id) = vm
        .eval(
            "globalThis.a=[1]; a.x=9;
        Object.defineProperty(a,'2',{value:2,configurable:true});
        Object.defineProperty(a,'2',{value:3});a",
        )
        .unwrap()
    else {
        panic!()
    };
    assert!(
        matches!(&vm.inner.get_object(id).kind,ObjectKind::Array{store} if store.property(2).is_some()    )
    );
    vm.eval("delete a[2];Object.defineProperty(a,'4',{value:4,configurable:true});a.length=0;")
        .unwrap();
    assert!(
        matches!(&vm.inner.get_object(id).kind,ObjectKind::Array{store} if store.property(2).is_none() && store.property(4).is_none()    )
    );
}

#[test]
fn growth_during_coercion_keeps_popped_operands() {
    for member in [".length", "['length']"] {
        assert!(eval_bool(&format!(
            "var a=[];(a{member}={{x:7,valueOf(){{return 1048576}}}}).x===7"
        )));
    }
    for expr in ["[7][k]===7", "[7][k]++===7", "delete [7][k]", "k in [7]"] {
        assert!(
            eval_bool(&format!(
                "var a=[],k={{toString(){{a.length=1048576;return '0'}}}};{expr}"
            )),
            "{expr}"
        );
    }
    assert!(eval_bool(
        "var a=[];({valueOf(){a.length=1048576;return 2}})-({valueOf(){return 1}})===1"
    ));
}

#[test]
fn assign_reads_dense_source_even_when_it_is_the_target() {
    assert!(eval_bool(
        "var a=[7];Object.preventExtensions(a);Object.assign(a,a);a[0]===7"
    ));
}

#[test]
fn entries_get_pair_fields_before_coercion() {
    assert!(eval_bool(
        "var a=[[{toString(){a.push({0:'x',1:1});return 'x'}},1]];Object.fromEntries(a).x===1"
    ));
    assert_eq!(eval_string("var log='',a=[{}];
        Object.defineProperty(a[0],'0',{get:function(){log+='a';a.length=0;return {toString(){log+='c';return 'x'}}}});
        Object.defineProperty(a[0],'1',{get:function(){log+='b';return 7}});
        var x=Object.fromEntries(a).x; log+'-'+x"),"abc-7");
    expect_type_error("Object.fromEntries([7])");
}

#[test]
fn array_builder_charges_reserved_capacity() {
    let mut vm = Vm::new();
    vm.inner.gc_enabled = false;
    let before = vm.inner.gc_bytes_since_last;
    let slots = Vec::with_capacity(32);
    let bytes = slots.capacity() * size_of::<JsValue>();
    vm.inner.create_array_object(slots);
    assert_eq!(
        vm.inner.gc_bytes_since_last - before,
        super::super::VmInner::object_alloc_estimate() + bytes
    );

    let id = vm.inner.create_object_with_methods(&[]);
    let before = vm.inner.gc_bytes_since_last;
    let slots = vec![JsValue::Empty; 32];
    let bytes = slots.capacity() * size_of::<JsValue>();
    vm.inner.promote_to_array(id, slots).unwrap();
    assert_eq!(vm.inner.gc_bytes_since_last - before, bytes);
}

#[test]
fn array_builder_charges_bulk_copy_once() {
    let mut vm = Vm::new();
    let src = vm.inner.create_array_object(vec![JsValue::Undefined; 32]);
    let dest = vm.inner.create_array_object(Vec::new());
    let before = vm.inner.gc_bytes_since_last;
    let mut ctx = super::super::value::NativeContext::new_call(&mut vm.inner);
    super::super::array_like::copy(&mut ctx, src, 0..32, JsValue::Object(dest)).unwrap();
    let ObjectKind::Array { store } = &vm.inner.get_object(dest).kind else {
        panic!()
    };
    assert_eq!(store.length, 32);
    assert_eq!(
        vm.inner.gc_bytes_since_last - before,
        store.elements.capacity() * size_of::<JsValue>()
    );
}

#[test]
fn sparse_length_and_boundary_names() {
    assert!(eval_bool(
        r"
        var a=[];
        a.length=134217728;
        a[4294967294]=7;
        a[4294967295]=9;
        var names=Object.getOwnPropertyNames(a).join();
        var high=a.length===4294967295 && a[4294967294]===7;
        a.length=0;
        high && names==='4294967294,length,4294967295' &&
        !(4294967294 in a) && a[4294967295]===9
    "
    ));
}

#[test]
fn sparse_shrink_keeps_blocker_and_locks_length() {
    assert!(eval_bool(
        r"
        var a=[1], failed=false;
        Object.defineProperty(a, '200000000', {value:5});
        a[4294967294]=undefined;
        try {Object.defineProperty(a,'length',{value:0,writable:false});}
        catch (e) {failed=e instanceof TypeError;}
        failed && a.length===200000001 && a[0]===1 && a[200000000]===5 &&
        !(4294967294 in a) && !Object.getOwnPropertyDescriptor(a,'length').writable
    "
    ));
}

#[test]
fn sparse_length_attribute_only_preserves_elements() {
    assert!(eval_bool(
        r"
        var a=[], n=0;
        Object.defineProperty(a, '4000000000', {get(){n++;return 5;}});
        Object.defineProperty(a,'length',{writable:false});
        n===0 && a.length===4000000001 && (4000000000 in a) &&
        !Object.getOwnPropertyDescriptor(a,'length').writable
    "
    ));
}

#[test]
fn sparse_copy_and_iteration_use_live_ordered_keys() {
    assert!(eval_bool(
        r"
        var a=[undefined], keys='';
        a.foo=1; a[10]=10; a[2]=2;
        Object.defineProperty(a,'1',{get(){delete a[2];return 1;},enumerable:true});
        var names=Object.keys(a).join();
        var copy={...a};
        for (var k in a) keys+=k+',';
        names==='0,1,2,10,foo' && keys==='0,1,10,foo,' &&
        (0 in copy) && !(2 in copy) && copy[10]===10 && copy.foo===1
    "
    ));
}

#[test]
fn sparse_freeze_preserves_accessors() {
    assert!(eval_bool(
        r"
        var a=[], seen=0;
        Object.defineProperty(a,'4000000000',{set(v){seen=v;},configurable:true});
        Object.freeze(a); a[4000000000]=7;
        seen===7 && Object.isFrozen(a) && !Object.getOwnPropertyDescriptor(a,'4000000000').configurable
    "
    ));
}

#[test]
fn sparse_gc_traces_data_and_accessor_halves() {
    let mut vm = Vm::new();
    vm.eval("globalThis.a=[];a[4000000000]={n:41};Object.defineProperty(a,'2000000000',{get(){return this[4000000000].n;},set(n){this[4000000000].n=n;}});").unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.eval("a[2000000000]++;a[2000000000]").unwrap(),
        JsValue::Number(42.0)
    );
    let JsValue::Object(id) = vm.eval("a[4000000000]").unwrap() else {
        panic!()
    };
    vm.eval("delete a[4000000000];").unwrap();
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[id.0 as usize].is_none());
}

#[test]
fn sparse_set_preserves_receiver_and_attributes() {
    assert!(eval_bool(
        r"
        var p=[], a=[], reads=0;
        Object.defineProperty(p,'4000000000',{get(){reads++;return this.n;},set(v){this.n=v;}});
        Object.setPrototypeOf(a,p);
        a[4000000000]=42;
        var ok=reads===0 && (4000000000 in a) && reads===0 && a[4000000000]===42 && a.length===0;
        Object.defineProperty(a,'4000000000',{value:1,writable:true});
        a[4000000000]=7;
        var d=Object.getOwnPropertyDescriptor(a,'4000000000');
        ok && d.value===7 && !d.enumerable && !d.configurable && reads===1
    "
    ));
}

#[test]
fn sparse_json_runs_getter_before_output_limit() {
    assert!(eval_bool(
        r"
        var a=new Array(4294967295), caught=false;
        Object.defineProperty(a,'0',{get(){throw 7;}});
        try { JSON.stringify(a); } catch(e) {caught=e===7;}
        caught
    "
    ));
}

#[test]
#[should_panic(expected = "array descriptors require the fallible property entry")]
fn fixed_registration_rejects_array_indices_in_release() {
    let mut vm = Vm::new();
    let id = vm.inner.create_array_object(Vec::new());
    let key = PropertyKey::String(vm.inner.strings.intern("42"));
    vm.inner.define_shaped_property(
        id,
        key,
        super::super::value::PropertyValue::Data(JsValue::Undefined),
        super::super::shape::PropertyAttrs::DATA,
    );
}

#[test]
fn dynamic_definition_and_reconfiguration_propagate_reservation_errors() {
    use super::super::{
        array_store::fail_next_reservation, shape::PropertyAttrs, value::PropertyValue,
    };
    let mut vm = Vm::new();
    let id = vm.inner.create_array_object(Vec::new());
    let key = PropertyKey::String(vm.inner.strings.intern("0"));
    let value = PropertyValue::Data(JsValue::Null);
    fail_next_reservation();
    assert!(vm
        .inner
        .try_define_shaped_property(id, key, value, PropertyAttrs::DATA)
        .is_err());
    assert_eq!(vm.inner.get_object(id).kind.array_len(), Some(0));
    vm.inner
        .try_define_shaped_property(id, key, value, PropertyAttrs::DATA)
        .unwrap();
    fail_next_reservation();
    assert!(vm
        .inner
        .reconfigure_property(id, key, PropertyAttrs::METHOD, None)
        .is_err());
    assert_eq!(vm.inner.dense_index(id, 0), Some(JsValue::Null));
    assert!(!vm.inner.get_object(id).storage.has(key, &vm.inner.shapes));
}

#[test]
fn json_converts_member_before_charging_its_escaped_name() {
    assert_eq!(
        eval_string(r#"JSON.stringify([{["\u0000".repeat(3000000)]:undefined}])"#),
        "[{}]"
    );
    assert!(eval_bool(
        r#"var caught=false;
        try { JSON.stringify([{["\u0000".repeat(3000000)]:{toJSON(){throw 7}}}]); }
        catch(e){caught=e===7;} caught"#
    ));
    assert!(matches!(
        eval(r#"JSON.stringify([{["\u0000".repeat(3000000)]:1}])"#)
            .unwrap_err()
            .kind,
        VmErrorKind::RangeError
    ));
}
