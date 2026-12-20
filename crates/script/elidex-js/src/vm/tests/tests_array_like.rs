//! Borrowed Array prototype methods (ECMA-262 §23.1.3).
use super::{eval_bool, eval_string};

#[test]
fn borrowed_array_arguments_and_strings() {
    assert!(eval_bool(
        r"
    function f(a,b){
       var log = '';
       [].forEach.call(arguments,function(v,i,o){log+=i+v+o.length;});
       return log==='0a21b2' && [].slice.call(arguments).join(':')==='a:b'
         && [].join.call(arguments,',')==='a,b';
    }
    f('a','b') && [].slice.call(7).length===0 && [].slice.call('ab').join('')==='ab'
      && [].at.call('ab',-1)==='b' && [2,3].at(-2)===2;
 "
    ));
}

#[test]
fn borrowed_array_callback_walks_are_live() {
    assert!(eval_bool(
        r"
   var proto={2:7}, x=Object.create(proto);
   x.length=3; x[0]=1; x[1]=2;
   var y=[].map.call(x,function(v,i,o){if(!i){delete o[1];o.length=1;}return v*2;});
   y.length===3 && y[0]===2 && !(1 in y) && y[2]===14;
 "
    ));
    assert!(eval_bool(
        r"
   var x={0:1,2:3,length:3};
   [].filter.call(x,v=>v>1).join()==='3' && [].some.call(x,v=>v===3)
    && [].every.call(x,v=>v>0) && [].reduce.call(x,(a,b)=>a+b)===4
    && [].reduceRight.call(x,(a,b)=>a-b)===2
    && [].find.call(x,v=>v>2)===3 && [].findIndex.call(x,v=>v===undefined)===1
    && [].includes.call(x,undefined) && [].indexOf.call(x,undefined)===-1
    && [].lastIndexOf.call(x,1,-4)===-1 && [].includes.call({0:NaN,length:1},NaN);
 "
    ));
}

#[test]
fn borrowed_array_order_and_sparse_results() {
    assert!(eval_bool(
        r"
    var log='', x={get length(){log+='L';throw 19;}};
    try{[].forEach.call(x,{});}catch(e){log+=e;}
    try{[].map.call({length:0},{});}catch(e){log+=e.name;}
    try{[].slice.call(null,{valueOf(){log+='S';}});}catch(e){log+=e.name;}
    log==='L19TypeErrorTypeError' && [].toString.call({join(){return 'ok';}})==='ok'
       && [].toString.call({})==='[object Object]';
 "
    ));
    assert!(eval_bool(
        r"
   var x={length:2,1:undefined,get constructor(){throw 7;}};
   var a=[].slice.call(x);
   var own=[].concat.call(x);
   x[Symbol.isConcatSpreadable]=true;
   var b=[].concat.call(x,3);
   !(0 in a) && 1 in a && own[0]===x && !(0 in b) && 1 in b && b[2]===3;
 "
    ));
}

#[test]
fn borrowed_array_flat_and_strings() {
    assert!(eval_bool(
        r"
    var x={0:[1,,[2]],2:3,length:3};
    [].flat.call(x,2).join()==='1,2,3' &&
      [].flatMap.call({0:1,2:3,length:3},v=>[v,v]).join()==='1,1,3,3' &&
      [].toLocaleString.call({length:2,0:{toLocaleString(){return 'a';}}})==='a,';
 "
    ));
}

#[test]
fn borrowed_array_safe_integer_tail() {
    assert!(eval_bool(
        r"
   var x={length:9007199254740991};
   x['9007199254740990']='end';
   [].at.call(x,-1)==='end' && [].slice.call(x,-1).join()==='end'
    && [].lastIndexOf.call(x,'end')===9007199254740990;
 "
    ));
}

#[test]
fn borrowed_array_iterator_advances_before_get() {
    assert_eq!(
        eval_string(
            r"
    var x={length:2,1:'b'}, i=[].values.call(x), log='';
    Object.defineProperty(x,'0',{get:function(){throw 9;}});
    try{i.next();}catch(e){log+=e;}
    log+=i.next().value;
    log+=i.next().done;
    x.length=4;
    log+i.next().done;
 "
        ),
        "9btruetrue"
    );
    assert!(eval_bool(
        r"
    var x={length:2,1:'b'}, it=[].values.call(x);
    Object.defineProperty(x,'0',{get:function(){return it.next().value;}});
    it.next().value==='b' && it.next().done && [].keys.call(x).next().value===0
       && [].entries.call({0:'x',length:1}).next().value.join()==='0,x';
 "
    ));
}

#[test]
fn borrowed_array_direct_gc_runs_during_result_allocation() {
    use super::super::{
        array_like::{dispatch, Method},
        value::{JsValue, NativeContext},
        Vm,
    };
    let mut vm = Vm::new();
    let source = vm.eval("({0:{n:42},length:1})").unwrap();
    let before = vm.inner.stack.len();
    vm.inner.gc_enabled = true;
    vm.inner.force_gc_before_next_alloc = true;
    let value = dispatch(
        &mut NativeContext::new_call(&mut vm.inner),
        source,
        &[],
        Method::Slice,
    )
    .unwrap();
    assert!(!vm.inner.force_gc_before_next_alloc);
    assert_eq!(before, vm.inner.stack.len());
    vm.set_global("result", value);
    assert_eq!(vm.eval("result[0].n").unwrap(), JsValue::Number(42.0));
}

#[test]
fn borrowed_array_iterator_length_throw_preserves_index() {
    assert!(eval_bool(
        r"
    var n=0, obj={0:'first', get length(){if(!n++) throw 7; return 1;}};
    var i=[].values.call(obj), err=0;
    try {i.next();} catch(e) {err=e;}
    err===7 && i.next().value==='first' && i.next().done;
 "
    ));
}

#[test]
fn borrowed_array_callback_throw_restores_roots() {
    let mut vm = super::super::Vm::new();
    let before = vm.inner.stack.len();
    assert_eq!(
        vm.eval("var calls=0, thrown; try { [].reduce.call({0:{},1:1,length:2},function(){calls++;throw 9;}); } catch(e){thrown=e;} calls===1 && thrown===9;").unwrap(),
        super::super::value::JsValue::Boolean(true)
    );
    assert_eq!(vm.inner.stack.len(), before);
    assert_eq!(
        vm.eval("[].at.call({0:1,length:1},0)").unwrap(),
        super::super::value::JsValue::Number(1.0)
    );
}

#[test]
fn borrowed_array_flat_uses_an_explicit_stack() {
    assert!(eval_bool(
        r"
        var v=7; for(var i=0;i<101;i++)v=[v];
        var cycle=[]; cycle[0]=cycle;
        var error='';
        try{[].flat.call({0:cycle,length:1},Infinity);}catch(e){error=e.name;}
        var a=[1], both=[].flat.call({0:a,1:a,length:2},Infinity);
        error==='RangeError' && [].flat.call({0:v,length:1},101)[0]===7 &&
        [].flat.call({0:cycle,length:1},1)[0]===cycle && both.join()==='1,1';
    "
    ));
}

#[test]
fn borrowed_array_checks_logical_length_before_reading() {
    assert_eq!(
        eval_string(
            r"
        var x={length:134217728}, log='';
        Object.defineProperty(x,'0',{get:function(){throw 17;}});
        function check(){
            try{[].map.call(x,v=>v);}catch(e){log+=e.name||e;}
            try{[].slice.call(x);}catch(e){log+=e.name||e;}
        }
        check(); x.length=4294967296; check(); log;
    "
        ),
        "1717RangeErrorRangeError"
    );
}

#[test]
fn borrowed_array_missing_indices_do_not_fill_the_pool() {
    let mut vm = super::super::Vm::new();
    assert!(vm.inner.strings.lookup("12345").is_none());
    let result = vm.eval("[].indexOf.call({length:13000,'':42},42)").unwrap();
    assert_eq!(result, super::super::value::JsValue::Number(-1.0));
    assert!(vm.inner.strings.lookup("12345").is_none());
}

#[test]
fn borrowed_array_join_checks_each_append_in_order() {
    assert_eq!(
        eval_string(
            r"
        var x={length:18}, sep='x'.repeat(1048576), log='';
        Object.defineProperty(x,'17',{get:function(){throw 3;}});
        try{[].join.call(x,sep);}catch(e){log+=e.name;}
        Object.defineProperty(x,'0',{get:function(){throw 7;}});
        try{[].join.call(x,sep);}catch(e){log+=e;}
        log;
    "
        ),
        "RangeError7"
    );
}

#[test]
fn borrowed_array_iterator_keeps_receiver_through_reentrant_length() {
    use super::super::{
        natives_symbol::native_array_iterator_next,
        value::{JsValue, NativeContext},
        Vm,
    };
    let mut vm = Vm::new();
    let iterator = vm
        .eval(
            r"
        var n=0, it=[].values.call({0:7, get length(){
            if(n++)return 0;
            it.next();
            var t={};
            return 1;
        }});
        it;
    ",
        )
        .unwrap();
    let before = vm.inner.stack.len();
    vm.inner.gc_enabled = true;
    vm.inner.force_gc_before_next_alloc = true;
    let result =
        native_array_iterator_next(&mut NativeContext::new_call(&mut vm.inner), iterator, &[])
            .unwrap();
    assert!(!vm.inner.force_gc_before_next_alloc);
    assert_eq!(before, vm.inner.stack.len());
    vm.set_global("result", result);
    vm.set_global("it", iterator);
    assert_eq!(vm.eval("result.value").unwrap(), JsValue::Number(7.0));
    assert_eq!(vm.eval("it.next().done").unwrap(), JsValue::Boolean(true));
}

#[test]
fn live_array_map_observes_updates_deletion_and_initial_length() {
    assert!(eval_bool(
        r"
        var a = [1,2,3];
        var result = a.map(function(v, i, source) {
            if (i === 0) { source[1] = 7; delete source[2]; source.push(4); }
            return v;
        });
        result.length === 3 && result[1] === 7 && !(2 in result);
        "
    ));
}

#[test]
fn live_array_flat_can_reenter_the_same_source_through_a_getter() {
    assert!(eval_bool(
        r"
        var a = Array(1), n = 0;
        Object.defineProperty(a, '0', { get: function() { return n++ === 0 ? a : 7; } });
        var result = [].flat.call({0: a, length: 1}, Infinity);
        n === 2 && result.length === 1 && result[0] === 7;
        "
    ));
}

#[test]
fn array_runs_resume_after_inherited_getter_in_both_directions() {
    assert!(eval_bool(
        r"
        var a = [1,2,,4,5], hits = 0;
        var proto = Object.create(Array.prototype);
        Object.defineProperty(proto, '2', { get: function() {
            hits++;
            this[1] = 9;
            this[3] = 8;
            return 7;
        }});
        Object.setPrototypeOf(a, proto);
        var early = a.indexOf(2) === 1 && a.lastIndexOf(4) === 3 && hits === 0;
        var forward = a.indexOf(8) === 3 && hits === 1;
        a[1] = 2;
        var backward = a.lastIndexOf(9) === 1 && hits === 2;
        a[3] = 4;
        var copy = a.slice(1, 4);
        a[3] = 4;
        var joined = [0].concat(a);
        early && forward && backward && hits === 4 &&
            copy.join() === '9,7,8' && joined.join() === '0,1,9,7,8,5';
        "
    ));
}

#[test]
fn array_runs_use_current_storage_with_the_original_range() {
    assert!(eval_bool(
        r"
        var a = [1,2,3], b = [1,2,3], c = [1,2,3];
        var forward = a.indexOf(3, {valueOf(){ a.pop(); a.pop(); return 0; }});
        var back = b.lastIndexOf(1, {valueOf(){ b.pop(); b.pop(); return 2; }});
        var copy = c.slice({valueOf(){ c.pop(); c.pop(); return 0; }});
        var sparse = [1,2,,NaN,5];
        forward === -1 && back === 0 && copy.length === 3 &&
            copy[0] === 1 && !(1 in copy) && !(2 in copy) &&
            sparse.includes(NaN) && sparse.indexOf(NaN) === -1 &&
            sparse.includes(undefined) && sparse.lastIndexOf(undefined) === -1 &&
            !(2 in sparse.slice()) && !(2 in sparse.concat());
        "
    ));
}
