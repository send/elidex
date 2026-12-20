use super::eval_bool;

#[test]
fn splice_deletes_absent_sources_after_coercion() {
    assert!(eval_bool(
        "var a=[1,2,3,4];a.splice({valueOf(){a.length=2;return 0}},1);!(1 in a)"
    ));
}

#[test]
fn splice_failed_final_set_keeps_added_tail() {
    assert!(eval_bool("var a=[1,2];try{a.splice({valueOf(){a.push(3);Object.defineProperty(a,'length',{writable:false});return 0}},0)}catch(e){} a[2]===3"));
}

#[test]
fn fill_writes_prefix_before_length_rejection() {
    assert!(eval_bool("var a=[1,2];try{a.fill(9,{valueOf(){a.length=1;Object.defineProperty(a,'length',{writable:false});return 0}})}catch(e){} a[0]===9"));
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
