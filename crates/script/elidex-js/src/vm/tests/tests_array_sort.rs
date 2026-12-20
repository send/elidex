//! ECMA-262 §23.1.3.30 SortIndexedProperties and CompareArrayElements.
use super::eval_bool;

#[test]
fn sort_validates_before_getting_length() {
    assert!(eval_bool("var touched=false;try{[].sort.call({get length(){touched=true}}, {})}catch(e){!touched && e instanceof TypeError}"));
}

#[test]
fn sort_collects_before_comparing_and_writes_in_index_order() {
    assert!(eval_bool(
        r"
        var log='', obj={length:4, 2:undefined, 3:1};
        Object.defineProperty(obj,'0',{get(){log+='g';return 4},set(x){log+='s'+x}});
        var same=[].sort.call(obj,(a,b)=>{log+='c';obj[1]=9;obj[4]=8;return a-b});
        same===obj && log==='gcs1' && obj[1]===4 && obj[2]===undefined
          && (2 in obj) && !(3 in obj) && obj[4]===8;
    "
    ));
}

#[test]
fn sort_abrupt_comparison_skips_write_back_but_keeps_callback_writes() {
    assert!(eval_bool(
        r"
       var a=[3,1,2], caught=false;
       try{a.sort(()=>{a[0]=7;return {valueOf(){throw 8}}})}catch(e){caught=e===8}
       caught && a.join()==='7,1,2';
    "
    ));
}

#[test]
fn sort_is_stable_for_equal_keys_and_nan_and_terminates_for_inconsistent_order() {
    assert!(eval_bool(
        r"
        var a=[21,11,22,12,13], calls=0;
        a.sort((x,y)=>Math.floor(x/10)-Math.floor(y/10)).sort(()=>NaN);
        var sorted=a.join()==='11,12,13,21,22';
        a.sort(()=>{calls++;return 1});
        sorted && calls>0 && calls<=15;
    "
    ));
}

#[test]
fn sorting_rechecks_deletions_and_writes_after_callback() {
    assert!(eval_bool(
        r"
        var a=[3,,1], caught=false;
        try { a.sort((x,y)=>{Object.seal(a);return x-y}) }catch(e){caught=e instanceof TypeError}
        caught && a[0]===1 && !(1 in a) && a[2]===1;
    "
    ));
    assert!(eval_bool(
        r"
        var a=[2,1,,], caught=false;
        try{a.sort((x,y)=>{Object.defineProperty(a,'2',{value:9,configurable:false});return x-y})}
        catch(e){caught=e instanceof TypeError}
        caught && a[0]===1 && a[1]===2 && a[2]===9;
    "
    ));
}

#[test]
fn reverse_input_has_logarithmic_comparisons_per_item() {
    assert!(eval_bool(
        r"
        var a=[], n=0;
        for(var i=1024;i>0;i--)a.push(i);
        a.sort((x,y)=>{n++;return x-y});
        a[0]===1 && a[1023]===1024 && n<=10240;
    "
    ));
}

#[test]
fn default_sort_preserves_observable_conversions() {
    assert!(eval_bool(
        r"
        var s=Symbol('s'), caught=false, n=0;
        var obj={toString(){n++;return 'x'}};
        var a=[obj,obj,obj,obj].sort();
        try{[s,1].sort()}catch(e){caught=e instanceof TypeError}
        caught && [s].sort()[0]===s && [s,undefined].sort()[0]===s && n>4
          && [2,10,1n,null,true,'aa'].sort().join()==='1,10,2,aa,,true';
    "
    ));
}
