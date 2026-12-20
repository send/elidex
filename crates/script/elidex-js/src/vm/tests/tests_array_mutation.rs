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
    vm.eval("var a=[];for(var i=0;i<500;i++)a.push(i);function take(){a.pop();a.shift()}")
        .unwrap();
    vm.eval("take()").unwrap();
    let n = vm.inner.strings.len();
    for _ in 0..100 {
        vm.eval("take()").unwrap();
    }
    assert_eq!(vm.inner.strings.len(), n);
}
