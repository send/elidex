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

const NUMERIC_KEYS: [(&str, &str); 6] = [
    ("1", "1"),
    ("1n", "1"),
    ("0x10", "16"),
    ("1.5", "1.5"),
    ("0x10n", "16"),
    ("1e21", "1e+21"),
];

#[test]
fn numeric_object_accessor_keys() {
    for (key, name) in NUMERIC_KEYS {
        assert!(
            eval_bool(&format!(
                r"
            var o={{get {key}(){{return 5}},set {key}(v){{this.n=v}}}};
            o['{name}']=6;
            o['{name}']===5 && o.n===6 && Object.getOwnPropertyDescriptor(o,'{name}').get.name==='get {name}';
        "
            )),
            "{key}"
        );
    }
}

#[test]
fn numeric_class_accessor_keys() {
    for (key, name) in NUMERIC_KEYS {
        assert!(
            eval_bool(&format!(
                r"
            class C {{get {key}(){{return 6}} set {key}(v){{this.n=v}}}}
            var o=new C(); o['{name}']=5;
            o['{name}']===6 && o.n===5 && !Object.getOwnPropertyDescriptor(C.prototype,'{name}').enumerable;
        "
            )),
            "{key}"
        );
    }
}

#[test]
fn numeric_data_and_method_keys_use_the_same_names() {
    for (key, name) in NUMERIC_KEYS {
        assert!(
            eval_bool(&format!(
                r"
            var o={{{key}:7}};
            class C {{static {key}=8; {key}(){{return 9}}}}
            o['{name}']===7 && C['{name}']===8 && new C()['{name}']()===9;
        "
            )),
            "{key}"
        );
    }
}

#[test]
fn numeric_keys_in_binding_and_parameter_rest() {
    for (key, name) in NUMERIC_KEYS {
        assert!(
            eval_bool(&format!(
                r"
            var source={{'{name}':'x',z:'y'}};
            const {{{key}:a,...r}}=source;
            function f({{{key}:b,...t}}){{return b==='x' && !('{name}' in t) && t.z==='y'}}
            a==='x' && !('{name}' in r) && r.z==='y' && f(source);
        "
            )),
            "{key}"
        );
    }
}

#[test]
fn rest_excludes_before_get_and_converts_a_key_once() {
    assert!(eval_bool(
        r"
        var log=[], key={toString(){log.push('key');return 'x'}};
        var source={get x(){log.push('x');return 1},get y(){log.push('y');return 2},
                    get z(){log.push('z');return 3}};
        const {[key]:a,y,...r}=source;
        log.join()==='key,x,y,z' && a===1 && y===2 && r.z===3 && !('x' in r) && !('y' in r);
    "
    ));
}

#[test]
fn rest_preserves_symbol_identity_and_excludes_dense_keys() {
    assert!(eval_bool(
        r"
        var s=Symbol('s'),t=Symbol('s'),n=0;
        var k={[Symbol.toPrimitive](hint){n++;return s}};
        var source={[s]:1,[t]:2};
        const {[k]:v,...r}=source;
        const {0n:a,...b}=[4,5];
        v===1 && n===1 && !(s in r) && r[t]===2 && a===4 && !(0 in b) && b[1]===5;
    "
    ));
}
