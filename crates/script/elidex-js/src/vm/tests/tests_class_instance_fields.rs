//! Public instance fields (ECMA-262 §7.3.33 InitializeInstanceElements,
//! §7.3.32 DefineField): the key is evaluated with the class (§15.7.10
//! ClassFieldDefinitionEvaluation step 1), the fields are defined before a
//! base constructor's parameters (§10.2.2 [[Construct]] step 6.b) or right
//! after `super()` settles `this` (§13.3.7.1 SuperCall evaluation step 12).

use super::tests_scope_entry::{check_bodies, check_scripts};

/// `log(v)` records `v` in `r` and returns it; `own(o, k)` is whether `o` has
/// the own property `k`; `desc(o, k)` is its descriptor.
const HELPERS: &str = "const r = []; const log = v => (r.push(v), v); \
     const own = (o, k) => Object.prototype.hasOwnProperty.call(o, k); \
     const desc = (o, k) => JSON.stringify(Object.getOwnPropertyDescriptor(o, k)); ";

fn check_with_helpers(cases: &[(&str, &str)]) {
    let cases: Vec<_> = cases
        .iter()
        .map(|(body, value)| (format!("{HELPERS}{body}"), *value))
        .collect();
    check_bodies(&cases);
}

// ── Base classes ───────────────────────────────────────────────────────

#[test]
fn a_base_class_defines_its_fields() {
    check_with_helpers(&[
        (
            "class A { x = 1; y } const a = new A; return desc(a, 'x') + own(a, 'y') + a.y;",
            "{\"value\":1,\"writable\":true,\"enumerable\":true,\"configurable\":true}trueundefined",
        ),
        (
            "class A { y } const a = new A; const d = Object.getOwnPropertyDescriptor(a, 'y'); \
             return [own(a, 'y'), a.y, d.writable, d.enumerable, d.configurable].join();",
            "true,,true,true,true",
        ),
    ]);
    check_scripts(&[("class A { x = 1; y } new A().x;", "1")]);
}

#[test]
fn a_base_constructor_body_sees_its_fields() {
    check_with_helpers(&[(
        "class A { x = 1; constructor() { this.r = this.x; } } return new A().r;",
        "1",
    )]);
}

#[test]
fn base_fields_come_before_the_parameters() {
    check_with_helpers(&[
        (
            "class A { x = 1; constructor(a = this.x) { this.a = a; } } return new A().a;",
            "1",
        ),
        (
            "class A { x = log('x'); constructor(a = log('a')) { var v = arguments.length; log(v); } } \
             new A; return r.join();",
            "x,a,0",
        ),
    ]);
}

#[test]
fn a_returned_object_does_not_get_the_base_fields() {
    check_with_helpers(&[(
        "let seen; class A { x = (seen = this, 1); constructor() { return {}; } } \
         const o = new A; return [seen.x, seen === o, own(o, 'x')].join();",
        "1,false,false",
    )]);
}

#[test]
fn fields_are_defined_in_source_order() {
    check_with_helpers(&[(
        "class C { a = this.b; b = 1; } const c = new C; \
         return [Object.keys(c).join('-'), c.a, c.b].join();",
        "a-b,,1",
    )]);
}

#[test]
fn an_anonymous_function_in_a_field_is_named_and_bound_to_the_instance() {
    check_with_helpers(&[(
        "const sym = Symbol('desc'); \
         class C { f = () => this; g = function () {}; [sym] = () => {}; } const c = new C; \
         return [c.f() === c, c.f.name, c.g.name, c[sym].name].join();",
        "true,f,g,[desc]",
    )]);
}

#[test]
fn new_target_in_an_initializer_is_undefined() {
    check_with_helpers(&[(
        "class C { x = new.target; } const c = new C; return own(c, 'x') + ':' + c.x;",
        "true:undefined",
    )]);
    check_scripts(&[(
        "class C { x = new.target; } const c = new C; ('x' in c) + ':' + c.x;",
        "true:undefined",
    )]);
}

/// §15.7.14 ClassDefinitionEvaluation step 30 sets the fields before step 32
/// runs the static elements.
#[test]
fn a_static_element_constructs_an_instance_with_its_fields() {
    check_with_helpers(&[(
        "class N { [log('k')] = log('x'); static [log('s')] = new N; } \
         return r.join() + ':' + own(N.s, 'k');",
        "k,s,x:true",
    )]);
}

#[test]
fn an_anonymous_class_in_a_field_is_named_before_its_elements_run() {
    check_with_helpers(&[
        (
            "let seen; class C { f = class { static seen = seen = this.name; }; } new C; return seen;",
            "f",
        ),
        (
            "class C { f = class { static { delete this.name; } }; } return own(new C().f, 'name');",
            "false",
        ),
    ]);
}

// ── Keys ───────────────────────────────────────────────────────────────

#[test]
fn a_computed_key_is_evaluated_once() {
    check_with_helpers(&[
        (
            "let n = 0; class C { [++n] = 1; } const a = new C, b = new C; \
             return [n, own(a, '1'), own(b, '1'), a[1], b[1]].join();",
            "1,true,true,1,1",
        ),
        (
            "let n = 0; class C { [++n]; } const a = new C, b = new C; \
             return [n, own(a, '1'), own(b, '1')].join();",
            "1,true,true",
        ),
    ]);
}

#[test]
fn each_class_of_a_loop_keeps_its_own_key() {
    check_with_helpers(&[(
        "const cs = []; for (let i = 0; i < 3; i++) cs.push(class { ['k' + i] = i; }); \
         return cs.map(C => Object.keys(new C).join('-')).join();",
        "k0,k1,k2",
    )]);
}

/// Each iteration has its own `i` (ECMA-262 §14.7.4.4
/// CreatePerIterationEnvironment), and an initializer sees the one of its
/// class's iteration.
#[test]
fn a_loop_variable_in_an_initializer_is_per_iteration() {
    check_with_helpers(&[
        (
            "const cs = []; for (let i = 0; i < 3; i++) cs.push(class { ['k' + i] = i; }); \
             return cs.map(C => Object.values(new C).join('-')).join();",
            "0,1,2",
        ),
        (
            "let C; for (let i = 0; i < 1; i++) C = class { x = i }; return new C().x;",
            "0",
        ),
    ]);
}

#[test]
fn a_class_can_have_many_computed_keys() {
    let fields: Vec<_> = (0..300).map(|i| format!("['k' + {i}] = {i}; ")).collect();
    let fields = fields.concat();
    check_bodies(&[(
        format!(
            "class C {{ {fields} }} const c = new C; let ok = 0; \
             for (let i = 0; i < 300; i++) if (c['k' + i] === i) ok++; \
             return ok + ':' + Object.keys(c).length;"
        ),
        "300:300",
    )]);
}

// ── Derived classes ────────────────────────────────────────────────────

#[test]
fn a_default_derived_constructor_defines_the_fields() {
    check_with_helpers(&[
        (
            "class A {} class B extends A { y = 2; } return new B().y;",
            "2",
        ),
        (
            "class A { x = 1; } class B extends A { y = 2; } return Object.keys(new B).join();",
            "x,y",
        ),
    ]);
}

#[test]
fn a_derived_constructor_sees_its_fields_after_super() {
    check_with_helpers(&[(
        "class A {} class B extends A { y = 2; constructor() { super(); this.z = this.y; } } \
         const b = new B; return b.y + ':' + b.z;",
        "2:2",
    )]);
}

#[test]
fn base_and_derived_fields_run_once_each_in_order() {
    check_with_helpers(&[(
        "class A { x = log('Ax'); constructor() { log('A'); } } \
         class B extends A { y = (log('By'), this.x); constructor() { super(); log('B'); } } \
         const b = new B; return r.join() + ':' + b.y;",
        "Ax,A,By,B:Ax",
    )]);
}

#[test]
fn a_derived_constructor_without_super_defines_no_field() {
    check_with_helpers(&[(
        "class A {} class B extends A { x = log('x'); constructor() { return {}; } } \
         const o = new B; return r.length + ':' + own(o, 'x');",
        "0:false",
    )]);
}

#[test]
fn fields_are_defined_after_super_in_try_and_with_spread() {
    check_with_helpers(&[
        (
            "class A {} class B extends A { y = 2; \
               constructor() { try { super(); } finally { this.r = this.y; } } } return new B().r;",
            "2",
        ),
        (
            "class A { constructor(a, b) { this.s = a + b; } } class B extends A { y = 2; \
               constructor(...args) { super(...args); this.r = this.y; } } \
             const b = new B(3, 4); return b.r + ':' + b.s;",
            "2:7",
        ),
    ]);
}

#[test]
fn super_evaluates_to_this() {
    check_with_helpers(&[(
        "class A {} class B extends A { x = 1; \
           constructor() { const s = super(); this.same = s === this; } } return new B().same;",
        "true",
    )]);
}

/// ECMA-262 §13.3.7.1 step 12 uses the enclosing constructor even
/// when the arrow runs after the constructor frame has returned.
#[test]
fn super_in_an_arrow_initializes_the_enclosing_class_fields() {
    check_with_helpers(&[
        ("class A {} class B extends A { x = 1; constructor() { const f = () => super(); f(); } }
          return new B().x;", "1"),
        ("class A {} class B extends A { x = 1; constructor() { return () => super(); } }
          const init = new B(); return init().x;", "1"),
        ("class A { x = 2; y = this.x + 1 }
          class B extends A { z = this.y + 1; self = this; constructor() { (() => super())(); } }
          const b = new B(); return b.z + ':' + (b.self === b);", "4:true"),
        ("class A { constructor(){ return { n: 6 } } }
          class B extends A { value = this.n + 1; constructor(){ return (...args) => super(...args) } }
          const init = new B(); return init().value;", "7"),
    ]);
}

#[test]
fn the_fields_go_on_the_object_the_parent_returned() {
    check_with_helpers(&[
        (
            "const o = {}; class A { constructor() { return o; } } class B extends A { y = 2; } \
             const b = new B; return (b === o) + ':' + o.y;",
            "true:2",
        ),
        (
            "const o = {}; class A { constructor() { return o; } } \
             class B extends A { y = 2; constructor() { super(); } } \
             const b = new B; return (b === o) + ':' + o.y;",
            "true:2",
        ),
    ]);
}

/// ECMA-262 §10.2.2 [[Construct]] steps 14-17 return the middle
/// constructor's bound `this`, so both classes initialize the same object.
#[test]
fn a_three_level_chain_initializes_the_returned_object() {
    check_with_helpers(&[(
        "const o = {}; class A { constructor() { return o; } } \
         class B extends A { b = 2; } class C extends B { c = 3; } \
         const it = new C; \
         return [it === o, Object.keys(it).join('-'), Object.keys(o).join('-')].join();",
        "true,b-c,b-c",
    )]);
}

/// Defect against the specification: `new B` throws a TypeError, as the
/// parent %Function.prototype% is not a constructor (ECMA-262 §15.7.14 step
/// 14.a.4.iii).  Today the default constructor completes
/// (`docs/plans/2026-11-vm-native-construct-r-js.md`, R-JS-2, C-3); it calls
/// no `super()`, so it defines no field.
#[test]
fn a_class_extending_null_constructs_without_fields_today() {
    check_with_helpers(&[(
        "class B extends null { x = log('x'); } const b = new B; return typeof b + ':' + r.length;",
        "object:0",
    )]);
}

#[test]
fn fields_are_defined_when_super_is_returned_from_try() {
    check_with_helpers(&[(
        "class A {} class B extends A { x = 1; \
           constructor() { try { return super(); } finally { this.y = this.x; } } } return new B().y;",
        "1",
    )]);
}

#[test]
fn a_throwing_parent_constructor_leaves_the_derived_fields_undefined() {
    check_with_helpers(&[(
        "class A { constructor() { throw new RangeError; } } class B extends A { x = log('x'); } \
         let e; try { new B; } catch (x) { e = x.name; } return e + ':' + r.length;",
        "RangeError:0",
    )]);
}

// ── Definition and abrupt completion ───────────────────────────────────

#[test]
fn a_field_is_defined_not_assigned() {
    check_with_helpers(&[
        (
            "class P { set x(v) { log('set'); } } class C extends P { x = 1; } const c = new C; \
             return [r.length, own(c, 'x'), c.x].join();",
            "0,true,1",
        ),
        (
            "class P {} Object.defineProperty(P.prototype, 'x', { value: 0, writable: false }); \
             class C extends P { x = 1; } const c = new C; return [own(c, 'x'), c.x].join();",
            "true,1",
        ),
    ]);
}

#[test]
fn a_field_on_a_frozen_object_throws() {
    check_with_helpers(&[(
        "class P { constructor() { return Object.freeze({}); } } class D extends P { x = 1; } new D;",
        "TypeError",
    )]);
}

#[test]
fn a_throwing_initializer_stops_the_construction() {
    check_with_helpers(&[(
        "let fail = true; \
         class A { a = log('a'); b = (() => { if (fail) throw new RangeError; return log('b'); })(); \
           c = log('c'); constructor() { log('body'); } } \
         try { new A; } catch (e) { log(e.name); } \
         fail = false; const a = new A; return r.join() + ':' + Object.keys(a).join();",
        "a,RangeError,a,b,c,body:a,b,c",
    )]);
}

#[test]
fn a_throwing_derived_initializer_is_caught_around_super() {
    check_with_helpers(&[(
        "class A {} class B extends A { x = (() => { throw new RangeError; })(); \
           constructor() { try { super(); } catch (e) { return { caught: e.name }; } } } \
         return new B().caught;",
        "RangeError",
    )]);
}

#[test]
fn an_index_field_on_an_array_is_an_element() {
    check_with_helpers(&[(
        "class A extends Array { 0 = 'a'; } const a = new A; \
         const read = () => [a[0], a['0'], Object.getOwnPropertyDescriptor(a, '0').value].join('-'); \
         log(a.length); log(read()); log(desc(a, '0')); \
         Object.defineProperty(a, '0', { value: 'b' }); log(read()); return r.join();",
        "1,a-a-a,{\"value\":\"a\",\"writable\":true,\"enumerable\":true,\"configurable\":true},b-b-b",
    )]);
}

/// Each step of `new B` runs `super()` inside the parent's initializer, so it
/// uses Rust stack; the stack check turns the depth into a RangeError.
#[test]
fn deep_construction_through_super_is_a_range_error() {
    check_with_helpers(&[
        (
            "let n = 100000; class A { x = --n ? new B : 0; } class B extends A {} \
             let e; try { new B; } catch (x) { e = x.name; } \
             n = 1; return e + ':' + new B().x;",
            "RangeError:0",
        ),
        (
            "class A { x = new B; } class B extends A {} \
             let e; try { new B; } catch (x) { e = x.name; } \
             class C { y = 1; } return e + ':' + new C().y;",
            "RangeError:1",
        ),
    ]);
}

/// ECMA-262 §10.4.2.1 step 1: an array's `length` goes to ArraySetLength
/// (§10.4.2.4), which converts the value first and refuses the configurable
/// property a field defines.  The array keeps its length.
#[test]
fn a_length_field_on_an_array_throws() {
    check_with_helpers(&[
        ("class A extends Array { length = 1; } new A;", "TypeError"),
        // Dense constructor arguments and a distant logical end both use
        // ArraySetLength before any elements can be removed.
        (
            "class A extends Array { length = 1; } new A(2, 3);",
            "TypeError",
        ),
        (
            "class A extends Array { length = 1; } new A(4000000001);",
            "TypeError",
        ),
        (
            "let a; class A extends Array { 4000000000 = (a = this, 7); length = 1; } \
             let e; try { new A; } catch (x) { e = x.name; } \
             return e + ':' + a.length + ':' + a[4000000000];",
            "TypeError:4000000001:7",
        ),
        (
            "class A extends Array { length = -1; } new A;",
            "RangeError",
        ),
        (
            "const a = [1, 2]; class P { constructor() { return a; } } \
             class D extends P { length = 1; } \
             let e; try { new D; } catch (x) { e = x.name; } \
             return e + ':' + a.length + ':' + Object.getOwnPropertyNames(a).join();",
            "TypeError:2:0,1,length",
        ),
    ]);
}

#[test]
fn an_index_field_on_a_non_extensible_array() {
    check_with_helpers(&[
        (
            "class P { constructor() { return Object.preventExtensions([]); } } \
             class D extends P { 0 = 1; } new D;",
            "TypeError",
        ),
        (
            "class P { constructor() { return Object.preventExtensions([0]); } } \
             class D extends P { 0 = 1; } return new D()[0];",
            "1",
        ),
    ]);
}

#[test]
fn a_refused_field_on_the_global_object_is_not_visible() {
    check_scripts(&[(
        "class P { constructor() { return Object.preventExtensions(globalThis); } } \
         class D extends P { q = 7; } \
         let e; try { new D; } catch (x) { e = x.name; } e + ':' + typeof q;",
        "TypeError:undefined",
    )]);
}

/// ECMA-262 §10.4.2.1 step 2.i: an element of a frozen array is neither
/// writable nor configurable, so §10.1.6.3
/// ValidateAndApplyPropertyDescriptor refuses it.
#[test]
fn an_index_field_on_a_frozen_array_throws() {
    check_with_helpers(&[(
        "class P { constructor() { return Object.freeze([0]); } } class D extends P { 0 = 1; } new D;",
        "TypeError",
    )]);
}

/// ECMA-262 §10.4.4.6 CreateUnmappedArgumentsObject: its indexed properties
/// are ordinary, writable and configurable.
#[test]
fn an_index_field_on_an_arguments_object_replaces_the_argument() {
    check_with_helpers(&[(
        "function f(v) { return arguments; } class P { constructor() { return f(1); } } \
         class D extends P { 0 = 9; } const d = new D; return d[0] + ':' + d['0'];",
        "9:9",
    )]);
}

/// VM-defined: the initializers' function is not a generator, so a `yield`
/// directly in one throws, when the instance is made.
#[test]
fn yield_in_an_instance_initializer_throws_at_construction() {
    check_with_helpers(&[(
        "function* g() { class C { x = yield; } log('defined'); \
           try { new C; } catch (e) { log(e.name); } } \
         const step = g().next(); return r.join() + ':' + step.done;",
        "defined,TypeError:true",
    )]);
}

// ── Private fields ─────────────────────────────────────────────────────

/// Defect against the specification: the private field's initializer runs
/// and `m()` reads its value (ECMA-262 §7.3.32 DefineField step 5,
/// `#11-step9-class-extras`).  Today it is not defined; the public field is.
#[test]
fn an_instance_private_field_is_not_defined_today() {
    check_with_helpers(&[(
        "class A { #x = log('x'); y = 1; m() { return this.#x; } } const a = new A; \
         return [r.length, a.m() === undefined, a.y].join();",
        "0,true,1",
    )]);
}

#[test]
fn second_super_runs_parent_then_refuses_binding_and_skips_fields() {
    check_with_helpers(&[(
        "class A { constructor(){ log(this); } }
         class B extends A { x = log('field'); constructor() {
            super(); const first = this;
            try { super(); } catch (err) { log(err.name); }
            log(this === first);
         } }
         const result = new B();
         return [r.length,r[0]===result,r[1],r[2]!==result,Object.getPrototypeOf(r[2])===B.prototype,r[3],r[4]].join();",
        "5,true,field,true,true,ReferenceError,true",
    )]);
}

#[test]
fn second_super_after_throw_gets_fresh_receiver_and_can_bind() {
    check_with_helpers(&[(
        "class A { constructor() { log(this); if (r.length===1) throw 1; } }
         class X extends A { constructor(){try {super();} catch (_) {super();}} }
         const x = new X();
         return r.length===2 && r[0]!==x && r[1]===x && x instanceof X;",
        "true",
    )]);
}

#[test]
fn second_super_arrow_inside_parent_can_bind_before_outer_call_returns() {
    check_with_helpers(&[(
        "let again;
         class A {constructor(){log(this); if(r.length===1) again();}}
         class X extends A { constructor(){
             again=()=>super();
             try { super(); } catch(e) {log(e.name);}
         }}
         const x=new X(); return [x===r[1], x!==r[0], r[2]].join();",
        "true,true,ReferenceError",
    )]);
}

#[test]
fn second_super_type_error_does_not_reuse_first_error() {
    check_with_helpers(&[(
        "class E extends TypeError {constructor(){super('a'); try {super('b');} catch(e){log(e.name);}}}
         const first=new E(); return [r[0],first.message].join();",
        "ReferenceError,a",
    )]);
}

#[test]
fn second_super_from_escaped_arrow_uses_the_bound_record() {
    check_with_helpers(&[(
        "let again, read;
         class A { constructor(n) { log(n); log(this); } }
         class X extends A { constructor(){
             again = () => super(log('arg'));
             read = () => this;
             super('first');
         } }
         const x = new X();
         try { again(); } catch (e) { log(e.name); }
         return [r[0],r[1]===x,r[2],r[3],r[4]!==x,r[5],read()===x].join();",
        "first,true,arg,arg,true,ReferenceError,true",
    )]);
}
