//! ECMA-262 §§13.2.5.5, 15.4.5 and 10.2.9.
use super::eval_bool;

#[test]
fn computed_accessor_order_pair_and_name() {
    assert!(eval_bool(
        r"
        var log=[], seen=0;
        function key(n){log.push(n);return 'x'}
        var o={a:log.push(1),get [key(2)](){return this.a+seen},
               b:log.push(3),set [key(4)](v){seen=v},c:log.push(5)};
        var d=Object.getOwnPropertyDescriptor(o,'x');
        o.x=7;
        log.join()==='1,2,3,4,5' && o.x===8 && d.enumerable && d.configurable
          && d.get.name==='get x' && d.set.name==='set x';
    "
    ));
}

#[test]
fn computed_accessor_symbol_names() {
    assert!(eval_bool(
        r"
        var s=Symbol('desc'), blank=Symbol();
        var o={get [Symbol.iterator](){return 42},get [s](){return 1},
               set [s](v){this.n=v},get [blank](){return 2}};
        var d=Object.getOwnPropertyDescriptor(o,s);
        o[s]=9;
        o[Symbol.iterator]===42 && o.n===9 && d.get.name==='get [desc]'
          && d.set.name==='set [desc]' && Object.getOwnPropertyDescriptor(o,blank).get.name==='get ';
    "
    ));
}

#[test]
fn computed_accessor_coercion_and_abrupt_completion() {
    assert!(eval_bool(
        r"
        var log=[], s=Symbol('k'), caught=false;
        var k={[Symbol.toPrimitive](hint){log.push(hint);return s}};
        var o={get [k](){return 3}};
        try { ({set [{toString(){throw 7}}](v){},next:log.push('late')}) }
        catch(e){caught=e===7}
        caught && log.join()==='string' && o[s]===3;
    "
    ));
}

#[test]
fn computed_accessor_descriptor_and_class_flags() {
    assert!(eval_bool(
        r"
        var s=Symbol(''), o={set [s](v){},get ['\uD800'](){return 2}};
        var d=Object.getOwnPropertyDescriptor(o,s);
        var n=Object.getOwnPropertyDescriptor(d.set,'name');
        class C { get ['x'](){return 1} set ['x'](v){} }
        var c=Object.getOwnPropertyDescriptor(C.prototype,'x');
        n.value==='set []' && n.configurable && !n.enumerable && !n.writable
          && Object.getOwnPropertyDescriptor(o,'\uD800').get.name==='get \uD800'
          && !c.enumerable && c.configurable && c.get.name==='get x' && c.set.name==='set x';
    "
    ));
}
