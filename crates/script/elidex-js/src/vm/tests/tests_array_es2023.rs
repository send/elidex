//! ECMA-262 §23.1.3.11–12, 33–35, 39 and 41.
use super::eval_bool;

#[test]
fn array_method_descriptors_and_unscopables() {
    assert!(eval_bool(
        r"
        var p=Array.prototype, u=Object.getOwnPropertyDescriptor(p, Symbol.unscopables);
        var names=['findLast','findLastIndex','toReversed','toSorted','toSpliced','with'];
        names.every((name,i)=>{
            var d=Object.getOwnPropertyDescriptor(p,name), f=d.value;
            return d.writable && !d.enumerable && d.configurable
                && f.name===name && f.length===[1,1,0,1,2,2][i]
                && u.value[name]===(name==='with'?undefined:true);
        }) && !u.writable && !u.enumerable && u.configurable
        && Object.getPrototypeOf(u.value)===null && u.value.values===true;
    "
    ));
}

#[test]
fn descending_find_reads_holes_and_live_values_at_the_captured_length() {
    assert!(eval_bool(
        r"
        var a=[1,,3], log='', ctx={};
        var r=a.findLast(function(v,i,o){
            if(this!==ctx || o!==a) throw 9;
            log+=i+':'+v+';';
            if(i===2){a.push(4);a[0]=8}
            return i===0;
        },ctx);
        r===8 && log==='2:3;1:undefined;0:8;' && a.findLastIndex(x=>x===undefined)===1
          && [].findLastIndex.call('aba',v=>v==='a')===2
          && [].findLast(()=>true)===undefined && [1].findLastIndex(()=>false)===-1;
    "
    ));
}

#[test]
fn descending_find_stops_and_checks_callability_after_length() {
    assert!(eval_bool(
        r"
        var reads=0, o={get length(){reads++;return 2},get 0(){throw 8},1:7};
        var a=[].findLast.call(o,()=>true), b=[].findLastIndex.call(o,()=>true);
        try{[].findLast.call(o,null)}catch(e){e instanceof TypeError && reads===3 && a===7 && b===1}
    "
    ));
}

#[test]
fn copying_methods_materialize_holes_and_ignore_species() {
    assert!(eval_bool(
        r"
        var a=[,1,,], p=Array.prototype;
        Object.defineProperty(a,'constructor',{get(){throw 9}});
        var results=[a.toReversed(),a.toSorted(),a.toSpliced(),a.with(1,2)];
        results.every(r=>Array.isArray(r) && r!==a && r.length===3
          && r.hasOwnProperty(0) && r.hasOwnProperty(1) && r.hasOwnProperty(2))
          && !(0 in a) && !(2 in a) && a[1]===1
          && p.toReversed.call('abc').join('')==='cba';
    "
    ));
}

#[test]
fn copied_indices_get_in_order_and_skip_replaced_properties() {
    assert!(eval_bool(
        r"
        var log='', o={length:3,get 0(){log+='a';return 0},get 1(){log+='b';return 1},
            get 2(){log+='c';return 2}};
        var r=[].toReversed.call(o), w=[].with.call(o,-2,8), s=[].toSpliced.call(o,1,1,6,7);
        log==='cbaacac' && r.join()==='2,1,0' && w.join()==='0,8,2' && s.join()==='0,6,7,2';
    "
    ));
}

#[test]
fn copied_indices_include_inherited_values_and_bypass_setters() {
    assert!(eval_bool(
        r"
        var o=Object.create({1:7}); o.length=2;
        Object.defineProperty(Array.prototype,'0',{set(v){throw 9}, configurable:true});
        var r=[].toReversed.call(o);
        r[0]===7 && r.hasOwnProperty(1) && r[1]===undefined;
    "
    ));
}

#[test]
fn copying_sort_is_stable_skips_undefined_comparisons_and_preserves_source() {
    assert!(eval_bool(
        r"
        var log='', o={length:5, get 0(){log+='a';return 'b1'}, get 2(){log+='b';return 'a1'},
            3:undefined,4:'b2'};
        var r=[].toSorted.call(o,(a,b)=>{
            if(log!=='ab'||a===undefined||b===undefined)throw 1;
            return a[0]===b[0]?0:a[0]<b[0]?-1:1;
        });
        r.join()==='a1,b1,b2,,' && r.hasOwnProperty(4) && !(1 in o)
         && [10,2,1].toSorted().join()==='1,10,2';
    "
    ));
}

#[test]
fn copying_sort_validates_first_and_propagates_abrupt_completion() {
    assert!(eval_bool(
        r"
        var count=0, o={get length(){count++;return 1}};
        try{[].toSorted.call(o,0)}catch(e){if(e instanceof TypeError)count+=10}
        try{[1,2].toSorted(()=>{throw 9})}catch(e){count===10 && e===9}
    "
    ));
}

#[test]
fn copying_splice_distinguishes_missing_and_explicit_undefined() {
    assert!(eval_bool(
        r"
        var a=[1,2,3];
        a.toSpliced().join()==='1,2,3' && a.toSpliced(-1).join()==='1,2'
          && a.toSpliced(1,undefined,4).join()==='1,4,2,3'
          && a.toSpliced(-Infinity,Infinity,5).join()==='5' && a.join()==='1,2,3';
    "
    ));
}

#[test]
fn copying_methods_reject_invalid_indices_and_lengths_before_reads() {
    assert!(eval_bool(
        r"
        var o={length:4294967296,get 0(){throw 9}}, count=0;
        for(var k of ['toReversed','toSorted','toSpliced','with']){
            try{Array.prototype[k].call(o)}catch(e){if(e instanceof RangeError)count++}
        }
        try{[].toSpliced.call({length:9007199254740991},0,0,1)}catch(e){if(e instanceof TypeError)count++}
        try{[1].with(-2,0)}catch(e){if(e instanceof RangeError)count++}
        try{[1].with(Infinity,0)}catch(e){if(e instanceof RangeError)count++}
        count===7 && [1].with(NaN,2)[0]===2 && [].toSpliced.call(o,0).length===0;
    "
    ));
}

#[test]
fn copying_splice_converts_indices_before_get_and_observes_mutation() {
    assert!(eval_bool(
        r"
        var log='', obj={get length(){log+='l';return 3},get 0(){log+='a';return 1},2:3};
        var start={valueOf(){log+='s';return 1.5}}, skip={valueOf(){log+='n';obj[2]=4;return 1}};
        var r=[].toSpliced.call(obj,start,skip,2);
        log==='lsna' && r.join()==='1,2,4';
    "
    ));
}

#[test]
fn copying_with_roots_source_and_replacement_across_allocation() {
    use super::super::{
        array_like::{dispatch, Method},
        value::{JsValue, NativeContext},
        Vm,
    };
    let mut vm = Vm::new();
    let source = vm.eval("({0:{n:42},length:2})").unwrap();
    let replacement = vm.eval("({n:7})").unwrap();
    let before = vm.inner.stack.len();
    vm.inner.gc_enabled = true;
    vm.inner.force_gc_before_next_alloc = true;
    let value = dispatch(
        &mut NativeContext::new_call(&mut vm.inner),
        source,
        &[JsValue::Number(1.0), replacement],
        Method::With,
    )
    .unwrap();
    assert!(!vm.inner.force_gc_before_next_alloc);
    assert_eq!(before, vm.inner.stack.len());
    vm.set_global("result", value);
    assert_eq!(
        vm.eval("result[0].n+result[1].n").unwrap(),
        JsValue::Number(49.0)
    );
}
