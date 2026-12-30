//! Private names and private fields in classes.
//!
//! Spec: ECMA-262 §12.7 (PrivateIdentifier), §15.7.7
//! AllPrivateIdentifiersValid, §15.7.8 PrivateBoundIdentifiers, §16.1.1 and
//! §16.2.1.1 (the early error of a script and of a module); §15.7.14
//! ClassDefinitionEvaluation, §7.3.26-§7.3.33 (private elements), §13.10.1
//! (`#x in o`).

use super::tests_member_reference::assert_balanced_in;
use super::tests_scope_entry::check_bodies;
use crate::ast::{ClassMember, ProgramKind, StmtKind};
use crate::bytecode::disasm::disassemble_script;
use crate::compiler::compile_script;
use crate::error::{ParseOutput, MAX_NESTING_DEPTH};
use crate::vm::value::{JsValue, ObjectId, ObjectKind, VmErrorKind};
use crate::vm::{CompileOptions, Vm};
use crate::{analyze_scopes, parse_module, parse_script, BindingKind, ScopeKind};

/// Sources that refer to the private name `#x` where no enclosing class body
/// declares it. Each is in code that never runs.
fn undeclared() -> Vec<(ProgramKind, String)> {
    let chain = ".b".repeat(MAX_NESTING_DEPTH as usize + 8);
    let mut sources: Vec<String> = [
        // The productions of §15.7.7.
        "function f(a) { a.#x }",
        "function f(a) { a().#x }",
        "function f(a) { a?.#x }",
        "function f(a) { a?.b.#x }",
        "function f(a) { return #x in a }",
        "class C { m(a) { a.#x } }",
        // Where another class declares the name, or none around the use does.
        "class C { #x } class D { m(a) { a.#x } }",
        "class C { #x } function f(a) { a.#x }",
        "class C { m(a) { class D { #x } a.#x } }",
        "class C extends f(o => o.#x) { #x }",
        "class C { [a.#x](){} }",
    ]
    .map(String::from)
    .to_vec();
    // The left end of a chain that is longer than the nesting limit.
    sources.extend([
        format!("class C {{ m(a) {{ a.#x{chain} }} }}"),
        format!("class C {{ #m(a) {{ a.#x{chain} }} }}"),
        format!("class C {{ m(a) {{ a.#x{chain}`t` }} }}"),
    ]);
    let module = "export default function f(a) { a.#x }".to_string();
    sources
        .into_iter()
        .map(|source| (ProgramKind::Script, source))
        .chain([(ProgramKind::Module, module)])
        .collect()
}

/// The forms of [`undeclared`] with a declaration in an enclosing class.
fn declared() -> Vec<(ProgramKind, String)> {
    let chain = ".b".repeat(8);
    let mut sources: Vec<String> = [
        "class C { #x; m(a) { a.#x } }",
        "class C { #x; m(a) { a().#x } }",
        "class C { #x; m(a) { a?.#x } }",
        "class C { #x; m(a) { a?.b.#x } }",
        "class C { #x; m(a) { return #x in a } }",
        // Declared after the use.
        "class C { m(a) { a.#x } #x }",
        // Declared by an outer class.
        "class C { #x; m() { class D { n(a) { a.#x } } } }",
        "class C { m() { class D { n(a) { a.#x } } } #x }",
        "class C { #x; m() { class D extends f(o => o.#x) {} } }",
        "class C { [(o => o.#x, 'k')](){} #x }",
        // Each kind of member declares a name.
        "class C { static #x; m(a) { a.#x } }",
        "class C { #x() {} m(a) { a.#x() } }",
        "class C { get #x() { return 1 } m(a) { a.#x } }",
        "class C { set #x(v) {} m(a) { a.#x = 1 } }",
        "class C { get #x() { return 1 } set #x(v) {} m(a) { a.#x++ } }",
    ]
    .map(String::from)
    .to_vec();
    sources.push(format!("class C {{ #x; m(a) {{ a.#x{chain} }} }}"));
    let module = "export default class { #x; m(a) { a.#x } }".to_string();
    sources
        .into_iter()
        .map(|source| (ProgramKind::Script, source))
        .chain([(ProgramKind::Module, module)])
        .collect()
}

fn parse(kind: ProgramKind, source: &str) -> ParseOutput {
    match kind {
        ProgramKind::Script => parse_script(source),
        ProgramKind::Module => parse_module(source),
    }
}

#[test]
fn undeclared_names() {
    for (kind, source) in undeclared() {
        let errors = parse(kind, &source).errors;
        let messages: Vec<_> = errors.iter().map(|error| error.message.as_str()).collect();
        assert_eq!(
            messages,
            ["Private name '#x' is not declared in an enclosing class"],
            "{kind:?} {source:.80}"
        );
        if kind == ProgramKind::Script {
            assert!(
                compile_script(&source, CompileOptions::not_installed()).is_err(),
                "{source:.80}"
            );
        }
    }
}

#[test]
fn declared_names_are_accepted() {
    for (kind, source) in declared() {
        let errors = parse(kind, &source).errors;
        assert!(errors.is_empty(), "{kind:?} {source:.80}: {errors:?}");
        if kind == ProgramKind::Script {
            compile_script(&source, CompileOptions::not_installed())
                .unwrap_or_else(|e| panic!("{source:.80}: {e:?}"));
        }
    }
}

#[test]
fn lexer() {
    for name in ["#1", "#", "# x", "#\\u0031"] {
        let source = format!("class C {{ {name} }}");
        assert!(!parse_script(&source).errors.is_empty(), "{source}");
    }
    // An escape gives the same name.
    for source in [
        "class C { #a; m() { this.#\\u{61} } }",
        "class C { #\\u{61}; m() { this.#a } }",
    ] {
        let errors = parse_script(source).errors;
        assert!(errors.is_empty(), "{source}: {errors:?}");
    }

    let output = parse_script("class C { #ab }");
    assert!(output.errors.is_empty(), "{:?}", output.errors);
    let statement = output.program.body.iter().next().expect("the class");
    let StmtKind::ClassDeclaration(class) = &output.program.stmts.get(*statement).kind else {
        panic!("expected a class");
    };
    let (name, _) = class
        .body
        .iter()
        .find_map(ClassMember::private_name)
        .expect("a private name");
    assert_eq!(output.program.interner.get_utf8(name), "#ab");
}

/// The names that the parser accepts in a class body are the bindings of the
/// body's scope.
#[test]
fn the_parser_and_the_scopes_agree() {
    for (kind, source) in declared() {
        let output = parse(kind, &source);
        let analysis = analyze_scopes(&output.program);
        assert!(
            analysis.errors.is_empty(),
            "{source:.80}: {:?}",
            analysis.errors
        );
        let name = output.program.interner.lookup("#x");
        let bound: Vec<_> = analysis
            .scopes
            .iter()
            .filter(|scope| scope.kind == ScopeKind::ClassBody)
            .flat_map(|scope| &scope.bindings)
            .filter(|binding| matches!(binding.kind, BindingKind::PrivateName { .. }))
            .collect();
        assert_eq!(bound.len(), 1, "{source:.80}");
        assert_eq!(bound[0].name, name, "{source:.80}");
        // The compiler finds every name that the parser accepted.
        if kind == ProgramKind::Script {
            compile_script(&source, CompileOptions::not_installed())
                .unwrap_or_else(|e| panic!("{source:.80}: {e:?}"));
        }
    }
}

// ── Fields ─────────────────────────────────────────────────────────────

fn read_miss() -> String {
    "TypeError:Cannot read private field '#x' of a value that does not have it".to_string()
}

fn write_miss() -> String {
    "TypeError:Cannot write private field '#x' of a value that does not have it".to_string()
}

#[test]
fn read_write_basic() {
    check_bodies(&[(
        "class A { #x = 1; m() { this.#x = 2; return this.#x } } return new A().m();",
        "2",
    )]);
}

#[test]
fn parameter_with_the_same_letters() {
    check_bodies(&[(
        "class A { #x = 1; m(x) { return [x, this.#x].join() } } return new A().m(5);",
        "5,1",
    )]);
}

#[test]
fn field_without_initializer() {
    check_bodies(&[
        (
            "class A { #x; m() { return this.#x } has() { return #x in this } } const a = new A; \
             return [a.m() === undefined, a.has()].join();",
            "true,true",
        ),
        // No code of the class refers to the name.
        ("class A { #x; y = 1 } return new A().y;", "1"),
    ]);
}

#[test]
fn every_write_form() {
    let cases: Vec<_> = [
        ("=", "1", "5", "5,5,1"),
        ("+=", "6", "2", "8,8,1"),
        ("-=", "6", "2", "4,4,1"),
        ("*=", "6", "2", "12,12,1"),
        ("/=", "6", "2", "3,3,1"),
        ("%=", "7", "4", "3,3,1"),
        ("**=", "2", "3", "8,8,1"),
        ("&=", "6", "3", "2,2,1"),
        ("|=", "6", "3", "7,7,1"),
        ("^=", "6", "3", "5,5,1"),
        ("<<=", "6", "1", "12,12,1"),
        (">>=", "-8", "1", "-4,-4,1"),
        (">>>=", "8", "1", "4,4,1"),
        ("&&=", "1", "5", "5,5,1"),
        ("&&=", "0", "5", "0,0,1"),
        ("||=", "0", "5", "5,5,1"),
        ("||=", "1", "5", "1,1,1"),
        ("??=", "null", "5", "5,5,1"),
        ("??=", "1", "5", "1,1,1"),
    ]
    .iter()
    .map(|(op, start, right, expected)| {
        (
            format!(
                "class A {{ #x = {start}; m() {{ let n = 0; const f = () => {{ n++; return this; }}; \
                 const v = (f().#x {op} {right}); return [v, this.#x, n].join() }} }} \
                 return new A().m();"
            ),
            *expected,
        )
    })
    .collect();
    check_bodies(&cases);
}

#[test]
fn updates() {
    let mut cases = Vec::new();
    for start in ["5", "5n", "{ valueOf() { return 5 } }", "'5'"] {
        for (form, expected) in [
            ("f().#x++", "5,6,1"),
            ("++f().#x", "6,6,1"),
            ("f().#x--", "5,4,1"),
            ("--f().#x", "4,4,1"),
            ("(f().#x)++", "5,6,1"),
            ("++(f().#x)", "6,6,1"),
        ] {
            // A postfix form answers with the converted old value.
            cases.push((
                format!(
                    "class A {{ #x = {start}; m() {{ let n = 0; \
                     const f = () => {{ n++; return this; }}; const v = {form}; \
                     return [v, this.#x, n].join() }} }} return new A().m();"
                ),
                expected,
            ));
        }
    }
    check_bodies(&cases);
}

#[test]
fn parenthesized_public_updates() {
    check_bodies(&[
        ("var x = 1; (x)++; return x;", "2"),
        ("var a = [1]; (a[0])++; return a[0];", "2"),
    ]);
}

#[test]
fn destructuring_and_loop_heads() {
    check_bodies(&[(
        "class A { #x; m() { const out = []; [this.#x] = [7]; out.push(this.#x); \
         ({a: this.#x} = {a: 8}); out.push(this.#x); \
         ({...this.#x} = {p: 1}); out.push(JSON.stringify(this.#x)); \
         for (this.#x of [1, 2]); out.push(this.#x); \
         for (this.#x in {k: 1}); out.push(this.#x); return out.join() } } \
         return new A().m();",
        "7,8,{\"p\":1},2,k",
    )]);
}

#[test]
fn calls() {
    check_bodies(&[(
        "class A { #f = function () { return this }; #C = class { constructor() { this.k = 1 } }; \
         m(o) { return [o.#f() === o, o?.#f() === o, new o.#C().k].join() } } \
         const a = new A; return a.m(a);",
        "true,true,1",
    )]);
}

#[test]
fn optional_chains() {
    check_bodies(&[(
        "class A { #x = 1; #f; a = null; m(n, o) { \
         return [String(n?.#x), o?.#x, o?.a.#x, String(o.#f?.()), String(n?.#f().z)].join() } } \
         const o = new A; o.a = new A; return o.m(null, o);",
        "undefined,1,1,undefined,undefined",
    )]);
}

#[test]
fn missing_element_throws() {
    let mut cases = Vec::new();
    for base in ["{}", "null", "undefined", "1", "''", "Object.create(new A)"] {
        for (form, expected) in [
            ("b.#x", read_miss()),
            ("b.#x = 2", write_miss()),
            ("b.#x += 1", read_miss()),
            ("b.#x++", read_miss()),
            ("b.#x()", read_miss()),
        ] {
            cases.push((
                format!(
                    "class A {{ #x = 1; static t(b) {{ try {{ {form}; }} \
                     catch (e) {{ return e.name + ':' + e.message }} return 'no' }} }} \
                     return A.t({base});"
                ),
                expected,
            ));
        }
    }
    check_bodies(&cases);
}

#[test]
fn write_evaluates_the_right_side_first() {
    check_bodies(&[(
        "var log = []; class C { #x; static t() { \
         try { ({}).#x = (log.push('r'), 1) } catch (e) { return log.join() + ':' + e.name } } } \
         return C.t();",
        "r:TypeError",
    )]);
}

#[test]
fn in_operator() {
    let refused = "TypeErrorThe right side of 'in' after a private name is not an object";
    check_bodies(&[(
        "class A { #x; static has(o) { return #x in o } static t() { const a = new A; \
         const r = [A.has(a), A.has({}), A.has(Object.create(a))]; \
         for (const v of [1, null]) { try { A.has(v) } catch (e) { r.push(e.name + e.message) } } \
         return r.join() } } return A.t();",
        format!("true,false,false,{refused},{refused}").as_str(),
    )]);
}

#[test]
fn in_operator_precedence() {
    check_bodies(&[(
        "class A { #x; m() { return [#x in this < 2, false == #x in {}, \
         #x in this in {true: 1}].join() } } return new A().m();",
        "true,true,true",
    )]);
}

#[test]
fn two_evaluations_two_names() {
    check_bodies(&[(
        "const f = () => class { #x = 1; static read(o) { return o.#x } }; \
         const A = f(), B = f(); \
         try { A.read(new B()) } catch (e) { return e.name + ':' + A.read(new A()) }",
        "TypeError:1",
    )]);
}

#[test]
fn class_in_a_loop() {
    check_bodies(&[(
        "const cs = []; for (let i = 0; i < 3; i++) \
         cs.push(class { #x = i; static read(o) { return o.#x } }); \
         const out = []; for (const a of cs) for (const b of cs) { \
         try { out.push(a.read(new b())) } catch (e) { out.push('-') } } \
         return out.join();",
        "0,-,-,-,1,-,-,-,2",
    )]);
}

#[test]
fn inner_class_hides() {
    check_bodies(&[(
        "class O { #x = 'o'; static get(o) { return o.#x } static make() { \
         return class I { #x = 'i'; static t(o, p) { return o.#x + O.get(p) } } } } \
         const I = O.make(); return I.t(new I(), new O());",
        "io",
    )]);
}

#[test]
fn inner_functions() {
    check_bodies(&[(
        "class C { #x = 1; m() { const self = this; const a = () => this.#x; \
         function n() { return self.#x } function* g() { yield self.#x } \
         let v; (async () => { v = self.#x })(); \
         return [a(), n(), g().next().value, v].join() } \
         static s; static { C.s = new C().#x } } \
         return new C().m() + C.s;",
        "1,1,1,11",
    )]);
}

#[test]
fn computed_key_captures() {
    check_bodies(&[(
        "let read; class C { [(read = o => o.#x, 'k')](){} #x = 4 } return read(new C());",
        "4",
    )]);
}

#[test]
fn computed_key_uses_the_name_at_once() {
    check_bodies(&[(
        "let seen; class C { [(seen = #x in {}, 'k')](){} #x = 4 } return seen;",
        "false",
    )]);
    let code = disassemble_script(
        &compile_script("class C { #x; #y }", CompileOptions::not_installed()).unwrap(),
    );
    let last_name = code.rfind("NewPrivateName").expect("the names");
    let closure = code.find("Closure").expect("the constructor");
    assert!(last_name < closure, "{code}");
}

#[test]
fn heritage_and_constructor() {
    check_bodies(&[(
        "class B {} class O { #x = 'outer'; static make() { let r; \
         class I extends (r = o => o.#x, B) { #x = 2; \
         constructor() { super(); this.v = this.#x } } return [I, r] } \
         static t() { const [I, r] = O.make(); const i = new I(); let e; \
         try { r(i) } catch (err) { e = err.name } return [i.v, r(new O()), e].join() } } \
         return O.t();",
        "2,outer,TypeError",
    )]);
}

/// What shows the properties of an object does not show its private fields.
#[test]
fn invisible() {
    check_bodies(&[(
        "class A { #x = 1; static t(o) { let n = 0; for (const k in o) n++; \
         return [Object.keys(o).length, Object.getOwnPropertyNames(o).length, \
         Object.getOwnPropertySymbols(o).length, JSON.stringify(o), Object.keys({...o}).length, \
         Object.keys(Object.assign({}, o)).length, n, '#x' in o, 'x' in o, o.#x].join() } } \
         return A.t(new A());",
        "0,0,0,{},0,0,0,false,false,1",
    )]);
}

#[cfg(feature = "engine")]
#[test]
fn a_structured_clone_has_no_private_field() {
    check_bodies(&[(
        "class A { #x = 1; static t(o) { const c = structuredClone(o); \
         return [Object.keys(c).length, #x in c, o.#x].join() } } return A.t(new A());",
        "0,false,1",
    )]);
}

#[test]
fn frozen_and_other_objects() {
    check_bodies(&[(
        "class A { #x = 1; m() { Object.freeze(this); this.#x = 2; return this.#x } } \
         class B { constructor(o) { return o } } \
         class D extends B { #y = 3; static get(o) { return o.#y } } \
         const r = [new A().m()]; \
         for (const o of [[], function () {}, Object.freeze({})]) r.push(D.get(new D(o))); \
         return r.join();",
        "2,3,3,3",
    )]);
}

#[test]
fn order_with_public_fields() {
    check_bodies(&[(
        "const r = []; const log = v => (r.push(v), v); \
         class C { a = log(1); #b = log(2); [log('k')] = log(3); #c = log(4) } new C; \
         return r.join();",
        "k,1,2,3,4",
    )]);
}

#[test]
fn throw_in_the_middle() {
    check_bodies(&[(
        "let o; class B { constructor() { o = this } } \
         class C extends B { #a = 1; #b = 2; #c = (() => { throw 1 })(); #d = 4; #e = 5; \
         static has(o) { return [#a in o, #b in o, #c in o, #d in o, #e in o].join() } } \
         try { new C } catch (e) {} return C.has(o);",
        "true,true,false,false,false",
    )]);
}

#[test]
fn same_object_twice() {
    check_bodies(&[(
        "class B { constructor(o) { return o } } let n = 0; \
         class D extends B { #x = ++n; static get(o) { return o.#x } } \
         const o = {}; new D(o); \
         try { new D(o) } catch (e) { return [e.name, e.message, D.get(o)].join() }",
        "TypeError,Cannot add private field '#x' to the same object twice,1",
    )]);
}

#[test]
fn derived_classes() {
    check_bodies(&[(
        "class B {} \
         class E extends B { #x = 1; constructor() { super(); } get() { return this.#x } } \
         class F extends B { #x = 1; get() { return this.#x } } \
         class G extends B { #x = 1; constructor() { const s = () => super(); s(); } \
         get() { return this.#x } } \
         class H extends B { #x = 1; constructor() { this.#x; super(); } } \
         let e; try { new H } catch (x) { e = x.name } \
         return [new E().get(), new F().get(), new G().get(), e].join();",
        "1,1,1,ReferenceError",
    )]);
}

#[test]
fn initializer_reads_an_earlier_field() {
    check_bodies(&[
        (
            "class A { #a = 1; #b = this.#a + 1; get() { return this.#b } } return new A().get();",
            "2",
        ),
        ("class R { #b = this.#a + 1; #a = 1 } new R;", "TypeError"),
    ]);
}

#[test]
fn static_fields() {
    check_bodies(&[(
        "let v; class C { static #x = 1; static #y; static { v = C.#x } \
         static x() { return this.#x } static y() { return this.#y } } \
         class D extends C {} let e; try { D.x() } catch (err) { e = err.name } \
         return [v, String(C.y()), e].join();",
        "1,undefined,TypeError",
    )]);
}

#[test]
fn names_of_functions() {
    check_bodies(&[(
        "class A { #f = () => {}; static #g = function () {}; #h = class {}; \
         static #i = class {}; \
         names() { return [this.#f.name, A.#g.name, this.#h.name, A.#i.name].join() } } \
         return new A().names();",
        "#f,#g,#h,#i",
    )]);
}

#[test]
fn no_public_property() {
    check_bodies(&[(
        "class C { #m() {} get #a() { return 1 } static #s = 1 } \
         return ['m', 'a', 's', '#m', '#a', '#s'] \
         .filter(k => k in C || k in C.prototype).length;",
        "0",
    )]);
}

/// Until PR 3: `delete` of a private member is accepted and gives `true`, and
/// `#a` is a property key.
#[test]
fn kept_for_pr_3() {
    check_bodies(&[
        (
            "class C { #x = 1; m() { return [delete this.#x, this.#x].join() } } \
             return new C().m();",
            "true,1",
        ),
        ("return Object.keys({#a: 1}).join();", "#a"),
    ]);
}

#[test]
fn name_never_leaves() {
    let code = disassemble_script(
        &compile_script(
            "class C { #secret = 1; m() { return this.#secret } }",
            CompileOptions::not_installed(),
        )
        .unwrap(),
    );
    let name = code
        .lines()
        .find(|line| line.contains("NewPrivateName"))
        .expect("the name");
    assert!(name.ends_with("; \"#secret\""), "{name}");

    let code = disassemble_script(
        &compile_script(
            "class C { #m() {} static #t() {} set #s(v) {} \
             f() { this.#m(); this.#m ??= 1; this.#s = 1 } }",
            CompileOptions::not_installed(),
        )
        .unwrap(),
    );
    for (op, operand) in [
        ("NewPrivateName", "; \"instance brand\""),
        ("NewPrivateName", "; \"static brand\""),
        ("SetInstanceBrand", ""),
        ("AddPrivateBrand", ""),
        ("CheckPrivateBrand ", "; \"#m\""),
        ("CheckPrivateBrandRef", "; \"#m\""),
        ("SetPrivateAccessor", "; \"#s\""),
    ] {
        assert!(
            code.lines()
                .any(|line| line.contains(op) && line.ends_with(operand)),
            "{op} {operand}: {code}"
        );
    }

    let mut vm = Vm::new();
    vm.eval("var keep = class { #secret = 1 };").unwrap();
    let cell = vm
        .inner
        .objects
        .iter()
        .position(|slot| {
            slot.as_ref()
                .is_some_and(|o| matches!(o.kind, ObjectKind::PrivateName { .. }))
        })
        .expect("a name cell");
    let cell = JsValue::Object(ObjectId(u32::try_from(cell).unwrap()));
    let debug = format!("{cell:?}");
    assert!(!debug.contains("secret"), "{debug}");

    // A name operand that is no name cell is an internal error.
    vm.inner.stack.push(JsValue::Number(1.0));
    vm.inner.stack.push(JsValue::Number(2.0));
    let error = vm.inner.op_private_get().unwrap_err();
    assert!(
        matches!(error.kind, VmErrorKind::InternalError),
        "{error:?}"
    );
}

/// The class of [`stack_balance`], whose instance has the fields, a method
/// `#m`, a pair `#a` over `v`, a getter `#g` and a setter `#s`.
fn with_fields(code: &str) -> String {
    format!(
        "(class {{ #x = 1; #f = function () {{ return 'c'; }}; v = 1; \
         #m() {{ return 'm'; }} get #a() {{ return this.v; }} set #a(x) {{ this.v = x; }} \
         get #g() {{ return 2; }} set #s(x) {{}} \
         static t() {{ var o = new this(); return {code}; }} }}).t()"
    )
}

#[test]
fn stack_balance() {
    let mut wrong = Vec::new();
    for (expr, value) in [
        ("o.#x", "1"),
        ("o.#x = 5", "5"),
        ("o.#x += 2", "3"),
        ("o.#x -= 2", "-1"),
        ("o.#x *= 3", "3"),
        ("o.#x &&= 4", "4"),
        ("o.#x ||= 4", "1"),
        ("o.#x ??= 4", "1"),
        ("(o.#x = 0, o.#x &&= 4)", "0"),
        ("(o.#x = 0, o.#x ||= 4)", "4"),
        ("(o.#x = null, o.#x ??= 4)", "4"),
        ("o.#x++", "1"),
        ("++o.#x", "2"),
        ("o.#x--", "1"),
        ("--o.#x", "0"),
        ("(o.#x)++", "1"),
        ("[o.#x] = [7]", "7"),
        ("({a: o.#x} = {a: 8})", "[object Object]"),
        ("({...o.#x} = {})", "[object Object]"),
        ("(() => { for (o.#x of [1, 2]) {} return o.#x; })()", "2"),
        ("#x in o", "true"),
        ("#x in {}", "false"),
        ("o?.#x", "1"),
        ("null?.#x", "undefined"),
        ("o.#f()", "c"),
        ("o?.#f()", "c"),
        ("o.#f?.()", "c"),
        ("null?.#f().z", "undefined"),
        ("delete o.#x", "true"),
        ("delete o?.#x", "true"),
        ("delete null?.#x", "true"),
        // Methods and accessors: the forms that do not throw, taken and short.
        ("o.#m()", "m"),
        ("o?.#m()", "m"),
        ("o.#m?.()", "m"),
        ("null?.#m()", "undefined"),
        ("typeof o.#m", "function"),
        ("(o.#m ||= 4) === o.#m", "true"),
        ("(o.#m ??= 4) === o.#m", "true"),
        ("delete o.#m", "true"),
        ("#m in o", "true"),
        ("o.#a", "1"),
        ("o.#g", "2"),
        ("o.#a = 5", "5"),
        ("o.#s = 7", "7"),
        ("o.#a += 2", "3"),
        ("o.#a &&= 4", "4"),
        ("o.#a ||= 4", "1"),
        ("o.#a ??= 4", "1"),
        ("(o.#a = 0, o.#a &&= 4)", "0"),
        ("(o.#a = 0, o.#a ||= 4)", "4"),
        ("(o.#a = null, o.#a ??= 4)", "4"),
        ("o.#g ||= 4", "2"),
        ("o.#g ??= 4", "2"),
        ("o.#a++", "1"),
        ("++o.#a", "2"),
        ("o.#a--", "1"),
        ("--o.#a", "0"),
        ("[o.#a] = [7]", "7"),
        ("({a: o.#a} = {a: 8})", "[object Object]"),
        ("({...o.#a} = {})", "[object Object]"),
        ("(() => { for (o.#a of [1, 2]) {} return o.#a; })()", "2"),
    ] {
        assert_balanced_in(&mut wrong, "", expr, value, with_fields);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn deep_nesting() {
    let open = "[".repeat(32);
    let close = "]".repeat(32);
    check_bodies(&[(
        format!("class C {{ #x = 1; m() {{ return {open}this.#x{close} }} }} return new C().m();"),
        "1",
    )]);
}

/// The failure is injected into each check of the compiler's recursion that a
/// chain on a private reference makes, one check after the other.
#[test]
fn a_chain_on_a_private_reference_asks_for_stack() {
    use crate::compiler::CompileStep;
    use crate::vm::resource_limit::{count, inject, CheckKind, InjectAt};
    let source = "class C { #x = { a: { a: 1 } }; m() { return this.#x.a.a; } \
         w() { this.#x.a.a = 2; } c(o) { return o?.#x.a.a; } } \
         globalThis.ran = true;";
    for step in [
        CompileStep::Expr,
        CompileStep::Stmt,
        CompileStep::Class,
        CompileStep::Function,
    ] {
        let mut vm = Vm::new();
        let (result, checks) = count(CheckKind::CompileStep(step), || vm.eval(source));
        result.unwrap();
        assert!(checks > 0, "{step:?}");
        for n in 1..=checks {
            let mut vm = Vm::new();
            let armed = inject(InjectAt::CompileStep(step, n));
            let error = vm.eval(source).unwrap_err();
            assert!(armed.fired(), "{step:?} {n}");
            drop(armed);
            assert!(error.is_resource_limit(), "{step:?} {n}: {error:?}");
            assert!(matches!(
                vm.eval("globalThis.ran === undefined && new (class { #x = 1; m() { return this.#x; } })().m() === 1;")
                    .unwrap(),
                JsValue::Boolean(true)
            ));
        }
    }
}
