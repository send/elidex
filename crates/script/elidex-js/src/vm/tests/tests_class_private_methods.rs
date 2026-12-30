//! Private methods and accessors in classes.
//!
//! Spec: ECMA-262 §15.7.14 ClassDefinitionEvaluation, §7.3.28
//! PrivateMethodOrAccessorAdd, §7.3.30 PrivateGet, §7.3.31 PrivateSet, §7.3.33
//! InitializeInstanceElements, §9.2.1.2 ResolvePrivateIdentifier, §13.10.1
//! (`#x in o`).

use super::super::value::{JsValue, VmError};
use super::super::Vm;
use super::tests_scope_entry::check_bodies;
use crate::bytecode::compiled::{CompiledFunction, Constant, FunctionName};
use crate::compiler::compile_script;
use crate::error::MAX_NESTING_DEPTH;
use crate::vm::CompileOptions;

/// §13.10.1 steps 8-9.
#[test]
fn method_name_in_a_plain_object() {
    check_bodies(&[(
        "class C { #m() {} has(o) { return #m in o } } const c = new C(); \
         return [c.has({}), c.has(c)].join();",
        "false,true",
    )]);
}

/// §7.3.33 steps 2 and 4: the methods are there before the first field.
#[test]
fn method_called_in_an_initializer() {
    check_bodies(&[
        (
            "class C { #m() { return 1 } #x = this.#m(); get() { return this.#x } } \
             return new C().get();",
            "1",
        ),
        (
            "class C { #m() { return 1 } x = this.#m(); } return new C().x;",
            "1",
        ),
    ]);
}

/// §7.3.28 Note and §15.7.14 step 26: one closure for all the instances of one
/// evaluation of the class.
#[test]
fn one_closure_for_all_instances() {
    check_bodies(&[(
        "const f = () => class { #m() {} static get(o) { return o.#m } }; \
         const A = f(), B = f(); const c = new A, d = new A; \
         return [A.get(c) === A.get(c), A.get(c) === A.get(d), A.get(c) === B.get(new B)].join();",
        "true,true,false",
    )]);
}

/// §13.3.6.1.
#[test]
fn call_and_receiver() {
    check_bodies(&[(
        "class C { #m(a, b) { return [this, a, b] } static t() { const o = new C; \
         const r = o.#m(1, ...[2]); const f = o.#m; \
         return [r[0] === o, r[1], r[2], String(f()[0])].join() } } return C.t();",
        "true,1,2,undefined",
    )]);
}

/// §7.3.31 step 5.d and §13.15.2 step 1.f: the setter's result is dropped.
#[test]
fn getter_setter_pair() {
    check_bodies(&[(
        "class C { v = 1; get #a() { return this.v } set #a(x) { this.v = x; return 9 } \
         t() { const r = [this.#a]; r.push(this.#a = 5); r.push(this.v, this.#a); \
         return r.join() } } return new C().t();",
        "1,5,5,5",
    )]);
}

/// §7.3.31 steps 3 and 5.b and §13.15.2 step 9: the write fails in PutValue,
/// after the right side and after the read of a compound form.
#[test]
fn write_to_a_method_or_getter() {
    check_bodies(&[(
        "const log = []; const r = () => (log.push('r'), 1); \
         class C { #m() { return 'm' } get #g() { log.push('g'); return 2 } t() { const out = []; \
         for (const f of [() => this.#m = r(), () => this.#g = r(), () => this.#m += r(), \
         () => this.#g -= r()]) { log.length = 0; try { f(); out.push('no') } \
         catch (e) { out.push(e.name + ':' + log.join('')) } } \
         out.push(this.#m(), this.#g); return out.join() } } return new C().t();",
        "TypeError:r,TypeError:r,TypeError:r,TypeError:gr,m,2",
    )]);
}

/// §7.3.30 step 5.
#[test]
fn read_of_a_setter_alone() {
    check_bodies(&[(
        "const log = []; class C { v; set #s(x) { this.v = x } t() { const out = []; \
         try { this.#s } catch (e) { out.push(e.name) } \
         try { this.#s += log.push('r') } catch (e) { out.push(e.name, log.length) } \
         this.#s = 1; out.push(this.v); return out.join() } } return new C().t();",
        "TypeError,TypeError,0,1",
    )]);
}

#[test]
fn messages() {
    let cases: Vec<_> = [
        (
            "({}).#m",
            "Cannot access private method or accessor '#m' of a value that does not have it",
        ),
        ("this.#m = 1", "Cannot write to private method '#m'"),
        ("this.#g = 1", "Private accessor '#g' has no setter"),
        ("this.#s", "Private accessor '#s' has no getter"),
        (
            "#m in 1",
            "The right side of 'in' after a private name is not an object",
        ),
    ]
    .map(|(form, message)| {
        (
            format!(
                "class C {{ #m() {{}} get #g() {{ return 1 }} set #s(v) {{}} \
                 t() {{ try {{ {form}; }} catch (e) {{ return e.message }} return 'no' }} }} \
                 return new C().t();"
            ),
            message,
        )
    })
    .into_iter()
    .collect();
    check_bodies(&cases);
}

/// §13.15.2: the receiver, the read, the right side and the write, once each.
#[test]
fn compound_order() {
    check_bodies(&[(
        "const log = []; class C { get #a() { log.push('get'); return 1 } \
         set #a(x) { log.push('set') } \
         static t() { const f = () => (log.push('f'), new C); const r = () => (log.push('r'), 1); \
         f().#a += r(); return log.join() } } return C.t();",
        "f,get,r,set",
    )]);
}

/// The reference and its brand wait on the saved stack of a suspended function.
#[test]
fn compound_order_across_a_suspension() {
    let mut vm = Vm::new();
    vm.eval(
        "class G { #v = 0; get #a() { return this.#v } set #a(x) { this.#v = x } \
         *g() { this.#a = yield; return this.#a } \
         async h(p) { this.#a = await p; globalThis.out = this.#a } } \
         globalThis.it = new G().g(); it.next(); \
         new G().h(new Promise(resolve => { globalThis.resolve = resolve }));",
    )
    .unwrap();
    vm.inner.collect_garbage();
    let number = |result: Result<JsValue, VmError>| match result {
        Ok(JsValue::Number(n)) => n,
        other => panic!("{other:?}"),
    };
    assert!((number(vm.eval("it.next(42).value;")) - 42.0).abs() < f64::EPSILON);
    vm.eval("resolve(5);").unwrap();
    assert!((number(vm.eval("out;")) - 5.0).abs() < f64::EPSILON);
}

#[test]
fn logical_forms() {
    check_bodies(&[(
        "const log = []; const r = x => (log.push('r'), x); \
         class C { v; get #a() { return this.v } set #a(x) { this.v = x } #m() {} set #s(x) {} \
         t() { const out = []; \
         out.push((this.#m ??= r(1)) === this.#m, (this.#m ||= r(1)) === this.#m, log.length); \
         try { this.#m &&= r(1) } catch (e) { out.push(e.name) } out.push(log.length); \
         this.v = null; out.push(this.#a ??= r(5), this.v); \
         out.push(this.#a ??= r(6), this.v); \
         this.v = 0; out.push(this.#a ||= r(7), this.v); \
         out.push(this.#a ||= r(8)); \
         this.v = 1; out.push(this.#a &&= r(9), this.v); \
         this.v = 0; out.push(this.#a &&= r(10), this.v); \
         out.push(log.length); log.length = 0; \
         try { this.#s ??= r(1) } catch (e) { out.push(e.name, log.length) } \
         return out.join() } } return new C().t();",
        "true,true,0,TypeError,1,5,5,5,5,7,7,7,9,9,0,0,4,TypeError,0",
    )]);
}

/// §13.4.2.1-§13.4.5.1: one get, one set and one evaluation of the receiver; a
/// postfix form answers with the converted old value.
#[test]
fn updates() {
    let mut cases = Vec::new();
    for start in ["'5'", "5n"] {
        let numeric = if start == "5n" { "bigint" } else { "number" };
        for (form, value, set) in [
            ("f().#a++", 5, 6),
            ("++f().#a", 6, 6),
            ("f().#a--", 5, 4),
            ("--f().#a", 4, 4),
            ("(f().#a)++", 5, 6),
            ("++(f().#a)", 6, 6),
        ] {
            cases.push((
                format!(
                    "class C {{ v = {start}; gets = 0; sets = []; \
                     get #a() {{ this.gets++; return this.v }} \
                     set #a(x) {{ this.sets.push(x); this.v = x }} \
                     t() {{ let n = 0; const f = () => {{ n++; return this }}; const r = {form}; \
                     return [r, typeof r, this.sets.join(), this.gets, n].join() }} }} \
                     return new C().t();"
                ),
                format!("{value},{numeric},{set},1,1"),
            ));
        }
    }
    check_bodies(&cases);
}

/// Each run of a postfix update keeps its own old value.
#[test]
fn update_in_its_own_setter() {
    check_bodies(&[(
        "class C { v = 0; depth = 0; results = []; get #a() { return this.v } \
         set #a(x) { this.v = x; if (this.depth++ < 2) this.results.push(this.#a++) } \
         t() { this.results.push(this.#a++); return [this.results.join(), this.v].join(';') } } \
         return new C().t();",
        "2,1,0;3",
    )]);
}

/// §13.4.2.1 steps 3 and 6: ToNumeric runs, then the store throws.
#[test]
fn update_of_a_method_or_getter() {
    check_bodies(&[(
        "const log = []; class C { #m() {} get #g() { log.push('g'); return 1 } t() { \
         this.#m.valueOf = () => (log.push('v'), 1); const out = []; \
         for (const f of [() => this.#m++, () => ++this.#m, () => this.#g++, () => --this.#g]) { \
         log.length = 0; try { f(); out.push('no') } \
         catch (e) { out.push(e.name + ':' + log.join('')) } } \
         return out.join() } } return new C().t();",
        "TypeError:v,TypeError:v,TypeError:g,TypeError:g",
    )]);
}

/// §13.15.5.2 and §14.7.5.7: pattern and loop head targets.
#[test]
fn targets() {
    check_bodies(&[(
        "class C { log = []; set #a(x) { this.log.push(String(x)) } #m() {} t() { \
         [this.#a] = [7]; ({a: this.#a} = {a: 8}); [...this.#a] = [1]; \
         for (this.#a of [1, 2]); for (this.#a in {k: 1}); \
         const out = [this.log.join(';')]; \
         for (const f of [() => { [this.#m] = [7] }, () => { ({a: this.#m} = {a: 8}) }, \
         () => { [...this.#m] = [1] }, () => { for (this.#m of [1]); }, \
         () => { for (this.#m in {k: 1}); }]) { \
         try { f(); out.push('no') } catch (e) { out.push(e.name) } } \
         return out.join() } } return new C().t();",
        "7;8;1;1;2;k,TypeError,TypeError,TypeError,TypeError,TypeError",
    )]);
}

/// §13.10.1.
#[test]
fn in_operator() {
    check_bodies(&[(
        "class C { #m() {} get #g() {} set #s(v) {} get #a() {} set #a(v) {} \
         static t(o) { return [#m in o, #g in o, #s in o, #a in o].join(' ') } } \
         class D extends C {} \
         const r = [C.t(new C), C.t(new D), C.t({}), C.t(Object.create(new C))]; \
         try { C.t(1) } catch (e) { r.push(e.name) } return r.join();",
        "true true true true,true true true true,false false false false,\
         false false false false,TypeError",
    )]);
}

/// §13.3.9.2.
#[test]
fn optional_chains() {
    check_bodies(&[(
        "class C { c = this; #m() { return 'm' } get #a() { return 'a' } get #g() {} \
         t(n, o) { return [String(n?.#m()), String(n?.#a), o?.#m(), o?.c.#a, o.#m?.(), \
         String(o.#g?.z)].join() } } const o = new C; return o.t(null, o);",
        "undefined,undefined,m,a,m,undefined",
    )]);
}

/// §7.3.30 step 2 and §7.3.31 step 2: without the brand every use throws, and
/// no accessor runs.
#[test]
fn missing_brand() {
    let mut cases = Vec::new();
    for base in [
        "{}",
        "null",
        "1",
        "Object.create(new C)",
        // Of another evaluation of the class.
        "new D",
    ] {
        for form in [
            "b.#m",
            "b.#m()",
            "b.#m = 1",
            "b.#m++",
            "b.#a",
            "b.#a = 1",
            "b.#a += 1",
            "b.#a++",
            "++b.#a",
            "b.#a ??= 1",
            "[b.#a] = [1]",
            "({x: b.#a} = {x: 1})",
            "[...b.#a] = [1]",
            "for (b.#a of [1]);",
            "b.#g",
            "b.#s = 1",
        ] {
            cases.push((
                format!(
                    "const log = []; const f = () => class {{ #m() {{ log.push('m') }} \
                     get #a() {{ log.push('get') }} set #a(x) {{ log.push('set') }} \
                     get #g() {{ log.push('g') }} set #s(x) {{ log.push('s') }} \
                     static t(b) {{ try {{ {form}; }} catch (e) {{ return e.name + log.join() }} \
                     return 'no' }} }}; const C = f(), D = f(); return C.t({base});"
                ),
                "TypeError",
            ));
        }
    }
    check_bodies(&cases);
}

/// §9.2.1.2: the brand and the functions come from the class that declares the
/// name, not from the nearest class with a brand.
#[test]
fn inner_class_with_its_own_brand() {
    check_bodies(&[
        (
            "class O { #m() { return 'o' } f() { return class { #n() { return 'i' } \
             g(o) { return o.#m() + this.#n() } } } } \
             const I = new O().f(); return new I().g(new O());",
            "oi",
        ),
        (
            "class O { #m() { return 'o' } f() { return class { static #n() { return 'i' } \
             static g(o) { return o.#m() + this.#n() } } } } return new O().f().g(new O());",
            "oi",
        ),
        (
            "class O { #m() { return 'o' } f() { return class { #n() { return 'i' } \
             g(o) { return (() => o.#m() + this.#n())() } } } } \
             const I = new O().f(); return new I().g(new O());",
            "oi",
        ),
        (
            "class O { v = 'o'; get #a() { return this.v } set #a(x) { this.v = x } \
             static f() { return class { get #a() { return 'i' } \
             t() { try { this.#a = 'z' } catch (e) { return e.name + this.#a } } } } \
             outer() { this.#a = 'w'; return this.#a } } \
             return [new (O.f())().t(), new O().outer()].join();",
            "TypeErrori,w",
        ),
    ]);
}

#[test]
fn class_in_a_loop() {
    check_bodies(&[(
        "const cs = []; for (let i = 0; i < 3; i++) \
         cs.push(class { get #a() { return i } set #a(v) { this.set = i } #m() { return i } \
         static read(o) { o.#a = 1; return '' + o.#m() + o.#a + o.set } }); \
         const out = []; for (const a of cs) for (const b of cs) { \
         try { out.push(a.read(new b())) } catch (e) { out.push('-') } } \
         return out.join();",
        "000,-,-,-,111,-,-,-,222",
    )]);
}

/// A computed key runs before the closure of a later element exists, and no
/// object has the brand then.
#[test]
fn computed_keys_before_the_closures() {
    check_bodies(&[(
        "let t, seen; const log = x => (seen = x, 0); \
         class C { [(t = o => o.#m(), log(#m in {}), 'k')](){} #m() { return 1 } } \
         let e; try { t({}) } catch (x) { e = x.name } return [seen, e, t(new C())].join();",
        "false,TypeError,1",
    )]);
}

/// §15.7.14 step 31 comes before step 32.
#[test]
fn static_members() {
    check_bodies(&[(
        "class C { static #m() { return 'm' } static get #g() { return 'g' } \
         static set #s(x) { C.seen = x } static get #a() { return C.v } \
         static set #a(x) { C.v = x } \
         static x = this.#m() + this.#g; \
         static { this.#s = 's'; this.#a = 'a'; C.y = this.#a } \
         static read() { return [this.x, this.seen, this.y, this.#m(), #m in C].join() } } \
         return C.read();",
        "mg,s,a,m,true",
    )]);
}

#[test]
fn static_and_instance_brands() {
    check_bodies(&[(
        "class A { #i() {} static #s() { return 's' } static read(o) { return o.#s() } \
         static callS() { return this.#s() } static hasI(o) { return #i in o } \
         static hasS(o) { return #s in o } } class B extends A {} \
         const out = []; for (const f of [() => A.read(B), () => A.read(new A()), () => A.read(A), \
         () => B.callS()]) { try { out.push(f()) } catch (e) { out.push(e.name) } } \
         out.push(A.hasI(A), A.hasS(new A()), A.hasI(new A()), A.hasS(A)); return out.join();",
        "TypeError,TypeError,s,TypeError,false,false,true,true",
    )]);
}

/// §7.3.28 step 4: the brand comes before the fields, so a second add logs
/// nothing.
#[test]
fn same_object_twice() {
    let twice = "Cannot add the private methods of a class to the same object twice";
    let with_field = "class D extends B { #m() {} x = log(); static has(o) { return #m in o } }";
    let without = "class D extends B { #m() {} static has(o) { return #m in o } }";
    let mut cases = Vec::new();
    for (class, object, logged) in [
        (with_field, "{}", 1),
        (with_field, "[]", 1),
        (with_field, "function () {}", 1),
        (without, "{}", 0),
        (without, "Object.freeze({})", 0),
    ] {
        cases.push((
            format!(
                "let n = 0; const log = () => ++n; class B {{ constructor(o) {{ return o }} }} \
                 {class} const o = {object}; new D(o); \
                 try {{ new D(o) }} catch (e) {{ return [e.name, e.message, n, D.has(o)].join() }}"
            ),
            format!("TypeError,{twice},{logged},true"),
        ));
    }
    check_bodies(&cases);
}

/// §7.3.33: the methods and the fields before the one that throws stay.
#[test]
fn initializer_throws() {
    check_bodies(&[(
        "let keep; const fail = () => { throw 1 }; \
         class C { #m() { return 1 } #x = 1; y = (keep = this, fail()); \
         static t() { try { new C } catch (e) {} return [keep.#m(), #x in keep].join() } } \
         return C.t();",
        "1,true",
    )]);
}

/// §13.3.7.1 step 12 and §10.2.2 step 12.
#[test]
fn constructors() {
    check_bodies(&[(
        "class A { #m() { return 'a' } static get(o) { return o.#m() } } \
         class A2 { constructor() { this.k = this.#m() } #m() { return 'b' } } \
         class B {} \
         class D extends B { #m() { return 'd' } static get(o) { return o.#m() } } \
         class E extends B { #m() { return 'e' } constructor() { super(); this.k = this.#m() } } \
         class F extends B { #m() { return 'f' } \
         constructor() { const s = () => super(); s(); this.k = this.#m() } } \
         class G extends B { #m() {} constructor() { this.#m(); super() } } \
         class H extends B { #m() {} constructor() { super(); H.self = this; return {} } \
         static has(o) { return #m in o } } \
         const out = [A.get(new A), new A2().k, D.get(new D), new E().k, new F().k]; \
         try { new G } catch (e) { out.push(e.name) } \
         const h = new H; out.push(H.has(H.self), H.has(h)); return out.join();",
        "a,b,d,e,f,ReferenceError,true,false",
    )]);
}

#[test]
fn function_objects() {
    check_bodies(&[(
        "class C { #m(a, b) { return 1 } *#g() { yield 2 } async #y() { return 3 } \
         t() { let e; try { new this.#m(); e = 'no' } catch (x) { e = x.name } \
         return [this.#m.name, this.#m.length, this.#m.toString(), e, this.#g().next().value, \
         this.#g.name, this.#y.name, this.#y() instanceof Promise].join('|') } } \
         return new C().t();",
        "#m|2|#m(a, b) { return 1 }|TypeError|2|#g|#y|true",
    )]);
}

/// The compiled function named `name` among `function`'s and theirs.
fn compiled<'a>(function: &'a CompiledFunction, name: &str) -> Option<&'a CompiledFunction> {
    let units: Vec<u16> = name.encode_utf16().collect();
    function.constants.iter().find_map(|constant| {
        let Constant::Function(nested) = constant else {
            return None;
        };
        if matches!(&nested.name, FunctionName::Source(found) if *found == units) {
            return Some(nested.as_ref());
        }
        compiled(nested, name)
    })
}

/// §10.2.9 steps 3 and 5. An async generator has no object yet, so it is only
/// compiled.
#[test]
fn names_of_compiled_functions() {
    let script = compile_script(
        "class C { async *#q() { this.#q } get #a() { return 1 } set #a(v) {} }",
        CompileOptions::not_installed(),
    )
    .unwrap();
    let generator = compiled(&script.top_level, "#q").expect("#q");
    assert!(generator.is_async && generator.is_generator);
    assert!(!generator.upvalues.is_empty());
    for name in ["get #a", "set #a"] {
        assert!(compiled(&script.top_level, name).is_some(), "{name}");
    }
}

#[test]
fn nothing_leaks() {
    check_bodies(&[(
        "class B {} B.prototype.x = 'bx'; \
         class C extends B { #m() { try { return super.x } catch (e) { return e.name } } \
         q() { try { return super.x } catch (e) { return e.name } } static #w() {} \
         t() { const keys = o => Object.getOwnPropertyNames(o) \
         .concat(Object.getOwnPropertySymbols(o).map(String)); \
         const all = keys(this).concat(keys(C), keys(C.prototype)); \
         return [all.filter(k => k === 'm' || k === 'w' || k.indexOf('#') >= 0 \
         || k.indexOf('brand') >= 0).length, String(this.#m()) === String(this.q())].join() } } \
         return new C().t();",
        "0,true",
    )]);
}

/// Until PR 3: `delete` of a private method is accepted, gives `true` and leaves
/// the method.
#[test]
fn delete_is_kept_for_pr_3() {
    check_bodies(&[(
        "class C { #m() { return 1 } t() { return [delete this.#m, this.#m()].join() } } \
         return new C().t();",
        "true,1",
    )]);
}

/// §15.7.1: a getter and a setter of one name are both static or both not.
#[test]
fn halves_that_differ_in_static() {
    for source in [
        "class C { get #a(){} static set #a(v){} }",
        "class C { static get #a(){} set #a(v){} }",
        "class C { set #a(v){} static get #a(){} }",
        "class C { static set #a(v){} get #a(){} }",
    ] {
        let errors = crate::parse_script(source).errors;
        let messages: Vec<_> = errors.iter().map(|error| error.message.as_str()).collect();
        assert_eq!(messages, ["Duplicate private name '#a'"], "{source}");
    }
    for source in [
        "class C { static get #a(){} static set #a(v){} }",
        "class C { set #a(v){} get #a(){} }",
    ] {
        let errors = crate::parse_script(source).errors;
        assert!(errors.is_empty(), "{source}: {errors:?}");
    }
}

/// The body of a private method has private references in the part that the
/// scope walk does not visit: the left end of a chain that is longer than the
/// nesting limit.
#[test]
fn names_below_the_scope_walk() {
    let body = || {
        let chain = ".b".repeat(MAX_NESTING_DEPTH as usize + 76);
        check_bodies(&[(
            format!(
                "class C {{ #x; #y() {{ return this }} get #g() {{ return this }} \
                 constructor() {{ this.b = this; this.#x = this }} \
                 #run() {{ return [this.#x{chain}, this.#y(){chain}, this.#g{chain}] }} \
                 static t() {{ const o = new C(); return o.#run().every(v => v === o) }} }} \
                 return C.t();"
            ),
            "true",
        )]);
    };
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(body)
        .unwrap()
        .join()
        .unwrap();
}
