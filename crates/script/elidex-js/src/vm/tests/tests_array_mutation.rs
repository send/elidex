use super::super::value::JsValue;
use super::eval_bool;

#[test]
fn splice_deletes_absent_sources_after_coercion() {
    assert!(eval_bool(
        "var a=[1,2,3,4];a.splice({valueOf(){a.length=2;return 0}},1);!(1 in a)"
    ));
}

#[test]
fn splice_failed_final_set_keeps_added_tail() {
    assert!(eval_bool("var a=[1,2],caught=false;try{a.splice({valueOf(){a.push(3);Object.defineProperty(a,'length',{writable:false});return 0}},0)}catch(e){caught=e instanceof TypeError} caught && a[2]===3"));
}

#[test]
fn fill_writes_prefix_before_length_rejection() {
    assert!(eval_bool("var a=[1,2],caught=false;try{a.fill(9,{valueOf(){a.length=1;Object.defineProperty(a,'length',{writable:false});return 0}})}catch(e){caught=e instanceof TypeError} caught && a[0]===9"));
}

#[test]
fn copy_within_absent_source_does_not_grow() {
    assert!(eval_bool(
        "var a=[,1];a.copyWithin({valueOf(){a.length=1;return 1}},0,1);a.length===1"
    ));
}

#[test]
fn fill_cannot_create_in_sealed_hole() {
    assert!(eval_bool("var a=[1];Object.seal(a);a.length=2;var caught=false;try{a.fill(7)}catch(e){caught=e instanceof TypeError} caught && a[0]===7 && !(1 in a)"));
}

#[test]
fn generic_moves_use_live_properties_and_safe_integer_keys() {
    assert!(eval_bool(
        r"
      var o={length:4294967296,4294967295:7};
      var ok=[].pop.call(o)===7 && o.length===4294967295 && !(4294967295 in o);
      var x={length:3,0:1,2:3};
      var a=[].splice.call(x,1,1,4,5);
      ok && a.length===1 && !(0 in a) && [].join.call(x)==='1,4,5,3'
        && [].shift.call(x)===1 && [].unshift.call(x,8)===4 && [].join.call(x)==='8,4,5,3';
    "
    ));
}

#[test]
fn inherited_setter_runs_before_own_creation_and_final_length_set() {
    assert!(eval_bool(
        r"
       var a=[], seen=0;
       var p=Object.create(Array.prototype);
       Object.defineProperty(p,'0',{set(v){if(this===a)seen=v}});
       Object.setPrototypeOf(a,p);
       Object.preventExtensions(a);
       a.push(7)===1 && seen===7 && !Object.prototype.hasOwnProperty.call(a,'0');
    "
    ));
}

#[test]
fn reverse_rechecks_after_get_and_observes_named_slots() {
    assert!(eval_bool(
        r"
        var a=[1,2], seen=0;
        Object.defineProperty(a,'0',{get(){a[1]=7;return 3},set(v){seen=v}});
        a.reverse()===a && seen===7 && a[1]===3;
    "
    ));
}

#[test]
fn scalar_and_dense_agree_for_overlapping_moves_and_locked_length() {
    for setup in ["", "Object.preventExtensions(a);"] {
        assert!(eval_bool(&format!(
            r"
          var a=[1,2,3,4]; {setup}
          Object.defineProperty(a,'length',{{writable:false}});
          a.copyWithin(1,0,3).fill(8,2,3).reverse();
          var caught=false;
          try{{a.shift()}}catch(e){{caught=e instanceof TypeError}}
          caught && a.length===4 && a.join()==='8,1,1,' && !(3 in a);
        "
        )));
    }
}

#[test]
fn string_indices_are_not_mutable() {
    assert!(eval_bool("var n=0;try{[].fill.call('ab',1)}catch(e){if(e instanceof TypeError)n++}try{[].pop.call('a')}catch(e){if(e instanceof TypeError)n++}n===2"));
}

#[test]
fn dense_pop_and_shift_do_not_intern_indices() {
    let mut vm = crate::vm::Vm::new();
    let JsValue::Object(take) = vm
        .eval("var a=[];for(var i=0;i<500;i++)a.push(i);function take(){a.pop();a.shift()}take;")
        .unwrap()
    else {
        panic!()
    };
    vm.inner.stack.push(JsValue::Object(take));
    let n = vm.inner.strings.len();
    for _ in 0..100 {
        vm.call(take, JsValue::Undefined, &[]).unwrap();
    }
    assert_eq!(vm.inner.strings.len(), n);
}

#[test]
fn inherited_dense_properties_keep_receiver_and_attributes() {
    assert!(eval_bool(
        "var a=Array(1);Object.setPrototypeOf(a,[42]); a[0]===42 && a.pop()===42 && a.length===0"
    ));
    assert!(eval_bool(
        "var p=[42],a=Array(1);Object.setPrototypeOf(a,p);a[0]=5;a[0]===5 && p[0]===42"
    ));
    assert!(eval_bool(
        "var a=Array(1);Object.setPrototypeOf(a,[42]);a.fill(9);a[0]===9"
    ));
    for (proto, expected) in [("Object.freeze([42])", "42"), ("Object('x')", "'x'")] {
        assert!(eval_bool(&format!(
            r"
          var a=Array(1),n=0;
          Object.setPrototypeOf(a,{proto});
          try{{a[0]=1}}catch(e){{if(e instanceof TypeError)n++}}
          try{{[].fill.call(a,9)}}catch(e){{if(e instanceof TypeError)n++}}
          n===2 && a[0]==={expected} && !Object.prototype.hasOwnProperty.call(a,'0') && [].pop.call(a)==={expected};
        "
        )));
    }
}

#[test]
fn uninterned_index_reaches_a_dense_prototype() {
    assert!(eval_bool("var p=Array(4322); p[4321]=17;var a=Array(4322);Object.setPrototypeOf(a,Object.freeze(p));var caught=false;try{a[4321]=0}catch(e){caught=e instanceof TypeError}caught&&a[4321]===17 && a.pop()===17"));
}

#[cfg(feature = "engine")]
#[test]
fn typed_array_delete_checks_integer_index_validity() {
    assert!(eval_bool(
        r"
      var a=new Uint8Array(1),caught=false;
      Object.defineProperty(a,'length',{value:1,writable:true});
      try{[].pop.call(a)}catch(e){caught=e instanceof TypeError}
      var refused=false;try{delete a[0]}catch(e){refused=e instanceof TypeError}
      caught && a.length===1 && refused && delete a[-1] && delete a[1] && delete a['-0'];
    "
    ));
    assert!(eval_bool("var a=Array(1);Object.setPrototypeOf(a,new Uint8Array([42])); a[0]===42 && [].pop.call(a)===42"));
}

#[test]
fn inherited_arguments_and_registered_indices() {
    assert!(eval_bool(
        r"
        function f(x){var a=Array(1);Object.setPrototypeOf(a,arguments);return [].pop.call(a)}
        var a=Array(1);Object.setPrototypeOf(a,Object.freeze([8]));
        var caught=false;try{a['0']=9}catch(e){caught=e instanceof TypeError}
        f(15)===15 && caught && a['0']===8 && !Object.prototype.hasOwnProperty.call(a,'0');
    "
    ));
}

#[cfg(feature = "engine")]
#[test]
fn invalid_inherited_typed_indices_succeed_without_defining_properties() {
    assert!(eval_bool(
        "var a=[];Object.setPrototypeOf(a,new Uint8Array(0));a[0]=1;a.length===0"
    ));
    assert!(eval_bool(
        r"
        var a=[],p=new Uint8Array(1);Object.setPrototypeOf(a,p);
        a[4321]=1; a['9876']=2; a[-1]=3;
        var empty=a.length===0 && !Object.prototype.hasOwnProperty.call(a,'-1');
        a[0]=9;
        empty && a[0]===9 && a.length===1 && p[0]===0;
    "
    ));
}

#[test]
fn deleting_arguments_removes_the_original_slot_after_a_successful_delete() {
    assert!(eval_bool(
        r"
      function check(x,y,z) {
        var a=arguments;
        Object.defineProperty(a,'1',{value:11,configurable:true});
        Object.defineProperty(a,'2',{value:12,configurable:false});
        delete a[0];delete a[1];
        var refused=false;try{delete a[2]}catch(e){refused=e instanceof TypeError}
        return a[0]===undefined && a[1]===undefined && !Object.prototype.hasOwnProperty.call(a,'1') && refused && a[2]===12;
      }
      check(1,2,3);
    "
    ));
}

#[test]
fn borrowed_removals_delete_trailing_arguments() {
    for op in [
        "[].pop.call(arguments)",
        "[].shift.call(arguments)",
        "[].splice.call(arguments,0,1)",
    ] {
        assert!(eval_bool(&format!(
            r"
          function f(x) {{
              {op};
              var a=arguments;
              return a.length===0 && a[0]===undefined && !Object.prototype.hasOwnProperty.call(a,'0');
          }}
          f(7);
        "
        )));
    }
}

#[test]
fn deleted_argument_can_be_recreated_and_redefined() {
    assert!(eval_bool(
        r"
        function f(x){
            var a=arguments;
            delete a[0];
            if (a[0]!==undefined || Object.prototype.hasOwnProperty.call(a,'0'))return false;
            a[0]=8;
            if(a[0]!==8 || !Object.prototype.hasOwnProperty.call(a,'0'))return false;
            Object.defineProperty(a,'0',{get(){return 9},enumerable:false,configurable:true});
            if(a[0]!==9 || Object.prototype.propertyIsEnumerable.call(a,'0'))return false;
            delete a[0];
            return a[0]===undefined;
        }
        f(7);
    "
    ));
}

#[test]
fn argument_delete_result_tracks_configurability() {
    let mut vm = crate::vm::Vm::new();
    let JsValue::Object(id)=vm.eval("function f(){Object.defineProperty(arguments,'1',{value:9,configurable:false});return arguments}f(7,8)").unwrap() else{panic!()};
    let first = vm.inner.make_property_key(JsValue::Number(0.0)).unwrap();
    let second = vm.inner.make_property_key(JsValue::Number(1.0)).unwrap();
    assert!(vm.inner.try_delete_property(id, first).unwrap());
    assert!(!vm.inner.try_delete_property(id, second).unwrap());
}

#[test]
fn sort_collects_and_writes_through_named_indices() {
    assert!(eval_bool("var a=[2,1];Object.defineProperty(a,'0',{value:2,writable:true,configurable:true});a.sort();a[0]===1 && a[1]===2"));
    assert!(eval_bool(
        r"
        var a=[0,3,1],log='';
        Object.defineProperty(a,'0',{get(){log+='g';return 2},set(v){log+='s'+v}});
        a.sort((x,y)=>{log+='c';return x-y});
        log[0]==='g' && log[1]==='c' && log.slice(-2)==='s1' && a[1]===2 && a[2]===3;
    "
    ));
}

#[test]
fn argument_descriptor_promotion_preserves_fields_and_routes_sets() {
    assert!(eval_bool(
        r"
        function f(x,y,z,w){
            var a=arguments, seen=0, caught=false;
            Object.defineProperty(a,'0',{value:1,writable:true,configurable:true});
            a[0]=5;
            Object.defineProperty(a,'1',{get(){return seen},set(v){seen=v}});
            a[1]=6;
            Object.defineProperty(a,'2',{writable:false});
            try{a[2]=0}catch(e){caught=e instanceof TypeError}
            Object.defineProperty(a,'3',{enumerable:false});
            return a[0]===5 && a[1]===6 && caught && a[2]===3 && a[3]===4
                && !Object.prototype.propertyIsEnumerable.call(a,'3');
        }
        f(1,2,3,4);
    "
    ));
    assert!(eval_bool(
        r"
        function f(x){
            var a=arguments;
            a['0']=7;
            if(a[0]!==7)return false;
            Object.preventExtensions(a);
            Object.defineProperty(a,'0',{enumerable:false});
            a['0']=8;
            return a[0]===8 && a['0']===8;
        }
        f(1);
    "
    ));
}

#[test]
fn live_descriptor_partial_definitions_keep_dense_values() {
    assert!(eval_bool(
        r"
        var a=[7,8,9];
        Object.defineProperty(a,'0',{});
        Object.defineProperty(a,'1',{writable:false});
        Object.defineProperty(a,'2',{enumerable:false});
        var d=Object.getOwnPropertyDescriptor(a,'1');
        a[2]=10;
        a[0]===7 && a[1]===8 && a[2]===10 && !d.writable && d.enumerable && d.configurable
            && !Object.prototype.propertyIsEnumerable.call(a,'2');
    "
    ));
}

#[test]
fn live_descriptor_respects_dense_integrity() {
    assert!(eval_bool(
        r"
        var a=[7],b=[8],c=[9], failures=0;
        Object.preventExtensions(a);
        Object.defineProperty(a,'0',{enumerable:false});
        Object.seal(b);
        Object.defineProperty(b,'0',{value:10});
        Object.freeze(c);
        Object.defineProperty(c,'0',{});
        try{Object.defineProperty(b,'0',{configurable:true})}catch(e){if(e instanceof TypeError)failures++}
        try{Object.defineProperty(c,'0',{value:11})}catch(e){if(e instanceof TypeError)failures++}
        failures===2 && a[0]===7 && b[0]===10 && c[0]===9;
    "
    ));
}

#[test]
fn live_descriptor_from_entries_reads_the_current_pair() {
    assert!(eval_bool(
        r"
        var a=[['x',1]], threw=false;
        Object.defineProperty(a,'0',{value:a[0],writable:true,configurable:true});
        a[0]=2;
        try{Object.fromEntries(a)}catch(e){threw=e instanceof TypeError}
        a[0]=['x',2];
        threw && Object.fromEntries(a).x===2;
    "
    ));
}
