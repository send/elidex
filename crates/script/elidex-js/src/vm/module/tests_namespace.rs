//! Module namespace exotic objects (ECMA-262 §10.4.6): the internal methods
//! through every path, the names, Link and the roots.

use std::fmt::Write as _;

use super::super::array_index::OwnKey;
use super::super::exotic_define::Descriptor;
use super::super::tests::{arm_gc_at_alloc, armed_gc_fired};
use super::super::value::{JsValue, ObjectId, PropertyKey};
use super::super::virtual_own::{self, SetOutcome};
use super::graph::ModuleStatus::Unlinked;
use super::tests_support::Graph;

/// What the module under test logs for an expression: the value as a string, or
/// the name of the error.
const PRELUDE: &str = "function t(f) { try { log(f()) } catch (e) { log(e.name) } }";

/// Evaluate `main` with a call of each expression between `head` and `tail`, in
/// a graph with `deps`, and compare what each one gives.  An export of `main`
/// that `tail` declares with `let` has no value in the expressions.
#[track_caller]
pub(super) fn check(head: &str, tail: &str, deps: &[(&str, &str)], cases: &[(&str, &str)]) {
    let mut body = format!("{head}\n{PRELUDE}\n");
    for (expression, _) in cases {
        writeln!(body, "t(() => {expression});").unwrap();
    }
    body.push_str(tail);
    let mut sources = deps.to_vec();
    sources.push(("main", &body));
    let mut graph = Graph::evaluated(&sources, "main");
    let JsValue::String(out) = graph.vm.eval("out.join('\\n')").unwrap() else {
        panic!("not a string")
    };
    let out = graph.vm.get_string(out);
    let got: Vec<_> = out.split('\n').collect();
    assert_eq!(got.len(), cases.len(), "{out}");
    for (got, (expression, expected)) in got.iter().zip(cases) {
        assert_eq!(got, expected, "{expression}");
    }
}

/// [`check`] of expressions on `ns`, the namespace of `d`.
#[track_caller]
fn check_of(d: &str, cases: &[(&str, &str)]) {
    check("import * as ns from 'd';", "", &[("d", d)], cases);
}

/// [`check`] of expressions on `ns`, the namespace of `main` itself, in which
/// the `let`s of `tail` have no value.
#[track_caller]
fn check_self(tail: &str, cases: &[(&str, &str)]) {
    check("import * as ns from 'main';", tail, &[], cases);
}

fn id_of(value: JsValue) -> ObjectId {
    let JsValue::Object(id) = value else {
        panic!("not an object")
    };
    id
}

/// The namespace that the record of `name` has.
fn namespace(graph: &Graph, name: &str) -> ObjectId {
    graph.record(name).unwrap().namespace.expect("made")
}

fn eval_text(graph: &mut Graph, source: &str) -> String {
    let JsValue::String(text) = graph.vm.eval(source).unwrap() else {
        panic!("not a string: {source}")
    };
    graph.vm.get_string(text)
}

fn keys_of(graph: &mut Graph, id: ObjectId) -> String {
    graph.vm.set_global("keys_of", JsValue::Object(id));
    eval_text(graph, "Object.getOwnPropertyNames(keys_of).join()")
}

// ── Names ──────────────────────────────────────────────────────────

/// N1.
#[test]
fn the_names_are_in_code_unit_order() {
    check_of(
        "export let b = 1, a = 2, $ = 3; const x = 0; \
         export { x as '10', x as '2', x as 'é', x as '\u{1f600}', x as '\u{ffff}' }",
        &[(
            "Object.getOwnPropertyNames(ns).join(' ')",
            "$ 10 2 a b é \u{1f600} \u{ffff}",
        )],
    );
}

/// N2, N4, N5, N49. The keys of `ns`, the namespace of `d`, or of `ns.n`.
#[test]
fn a_star_gives_each_name_once_and_no_default() {
    for (deps, cases) in [
        (
            &[
                (
                    "d",
                    "export let own = 1; export { r } from 'e'; export * from 'f'; \
                     export * from 'd'",
                ),
                ("e", "export let r = 1"),
                ("f", "export let f = 2; export * from 'g'"),
                (
                    "g",
                    "export let g = 3; export * from 'd'; export * from 'g'",
                ),
            ][..],
            &[("Object.keys(ns).join()", "f,g,own,r")][..],
        ),
        (
            &[
                (
                    "d",
                    "export * from 'e'; export * from 'f'; export * from 'g'; \
                     export * from 'h'; export * from 'o'; export var own = 'own'",
                ),
                ("e", "export var x = 1"),
                ("f", "export var x = 2"),
                ("g", "export { z } from 'i'"),
                ("h", "export { z } from 'i'"),
                ("i", "export var z = 'z'"),
                ("o", "export var own = 'star'"),
            ],
            &[
                ("Object.keys(ns).join()", "own,z"),
                ("ns.own", "own"),
                ("'x' in ns", "false"),
            ],
        ),
        (
            &[
                ("d", "export * from 'e'"),
                ("e", "export default 1; export var a = 1"),
            ],
            &[("Object.keys(ns).join()", "a")],
        ),
        (
            &[("d", "export default 2")],
            &[("Object.keys(ns).join()", "default")],
        ),
        (
            &[
                ("d", "export { default } from 'e'"),
                ("e", "export default 3"),
            ],
            &[("Object.keys(ns).join()", "default"), ("ns.default", "3")],
        ),
        (
            &[
                ("d", "export * as n from 'b'"),
                ("b", "export * from 'c'; export * from 'd2'"),
                ("c", "export { x } from 'e'"),
                ("d2", "export { x } from 'e'"),
                ("e", "export let x = 'x'"),
            ],
            &[("Object.keys(ns.n).join()", "x"), ("ns.n.x", "x")],
        ),
    ] {
        check("import * as ns from 'd';", "", deps, cases);
    }
}

/// N3. One visit of ResolveExport for each name, from the module that says it.
#[test]
fn a_name_of_a_long_chain_of_stars_is_resolved_where_it_is_said() {
    const COUNT: usize = 10_000;
    let mut sources: Vec<_> = (0..COUNT)
        .map(|i| {
            let star = if i + 1 < COUNT {
                format!("export * from 's{}';", i + 1)
            } else {
                String::new()
            };
            (format!("s{i}"), format!("{star} export let n{i} = 1"))
        })
        .collect();
    let main = "import * as ns from 's0'; \
                export function count() { return Object.getOwnPropertyNames(ns).length }";
    sources.push(("main".to_owned(), main.to_owned()));
    let mut graph = Graph::linked(&sources, "main");
    let count = graph.call("main", "count", &[]);
    let expected = f64::from(u32::try_from(COUNT).unwrap());
    assert_eq!(count, JsValue::Number(expected));
    let visits = graph.vm.inner.modules.export_visits;
    assert!((COUNT..=2 * COUNT).contains(&visits), "{visits}");
}

/// N6. `x` is null for the namespace: its only way leads back.
#[test]
fn a_name_that_resolves_to_nothing_is_left_out() {
    let sources = [
        ("a", "import 'b'; export * from 'm'; export let y = 1"),
        ("b", "import * as n from 'a'"),
        ("m", "export { x } from 'm2'"),
        ("m2", "export * from 'a'"),
    ];
    let mut graph = Graph::new(&sources);
    graph.load("a");
    let error = graph.link("a").unwrap_err();
    let error = graph.vm.inner.exception_text(&error);
    assert_eq!(error, "SyntaxError: module 'm2' has no export 'x'");
    let id = namespace(&graph, "a");
    assert_eq!(keys_of(&mut graph, id), "y");
}

// ── Link ───────────────────────────────────────────────────────────

/// N7. The last two ask while the module of the namespace is itself being
/// linked.
#[test]
fn a_namespace_links() {
    for (sources, root, holder) in [
        (
            [("a", ""), ("root", "import * as n from 'a'"), ("ns", "")],
            "root",
            "root",
        ),
        (
            [("a", ""), ("root", "export * as n from 'a'"), ("ns", "")],
            "root",
            "",
        ),
        (
            [
                ("a", ""),
                ("root", "import { n } from 'ns'"),
                ("ns", "import 'root'; export * as n from 'a'"),
            ],
            "ns",
            "root",
        ),
        (
            [
                ("a", ""),
                ("root", "export { n } from 'ns'"),
                ("ns", "import 'root'; export * as n from 'a'"),
            ],
            "ns",
            "",
        ),
    ] {
        let graph = Graph::linked(&sources, root);
        if !holder.is_empty() {
            let bound = graph.read(holder, "n").unwrap();
            assert_eq!(
                bound,
                JsValue::Object(namespace(&graph, "a")),
                "{sources:?}"
            );
        }
    }
}

/// N8, N9. A module has one namespace.
#[test]
fn a_module_has_one_namespace() {
    check(
        "import { n } from 'b'; import * as ns2 from 'b'; import { get } from 'c';",
        "",
        &[
            ("a", "export let v = 1"),
            ("b", "import * as n from 'a'; export { n }"),
            (
                "c",
                "import * as n from 'a'; export function get() { return n }",
            ),
        ],
        &[
            ("n === get()", "true"),
            ("ns2.n === n", "true"),
            ("ns2.n.v", "1"),
        ],
    );
    check(
        "import * as a from 'a'; import * as me from 'main';",
        "export let own = 1",
        &[
            (
                "a",
                "import * as b from 'b'; export * as self from 'a'; export { b }",
            ),
            ("b", "import * as a from 'a'; export { a }"),
        ],
        &[
            ("a.self === a", "true"),
            ("a.b.a === a", "true"),
            ("me === me", "true"),
            ("'own' in me", "true"),
        ],
    );
}

/// N48. No recursion, and each inner namespace is the one of its record.
#[test]
fn a_long_chain_of_namespaces_is_made_at_link() {
    const COUNT: usize = 10_000;
    let mut sources: Vec<_> = (0..COUNT)
        .map(|i| {
            let source = if i + 1 < COUNT {
                format!("export * as n from 'm{}'", i + 1)
            } else {
                String::new()
            };
            (format!("m{i}"), source)
        })
        .collect();
    sources.push(("main".to_owned(), "import * as ns from 'm0'".to_owned()));
    let graph = Graph::linked(&sources, "main");
    let n = graph.vm.inner.strings.lookup("n").unwrap();
    let mut at = namespace(&graph, "m0");
    for i in 1..COUNT {
        let inner = graph.vm.inner.namespace_get(at, n).unwrap().unwrap();
        at = id_of(inner);
        assert_eq!(at, namespace(&graph, &format!("m{i}")), "{i}");
    }
}

// ── The internal methods ───────────────────────────────────────────

/// N10, N12, N25.
#[test]
fn a_read_gives_the_value_of_the_binding() {
    check_of(
        "export var x = 'v'; export var n = {}; export var count = 1; \
         export function f() { return this } export function bump() { count++ }",
        &[
            ("ns.x", "v"),
            ("ns.f() === ns", "true"),
            ("ns.nope", "undefined"),
            ("ns[Symbol.toStringTag]", "Module"),
            ("Object.prototype.toString.call(ns)", "[object Module]"),
            ("typeof ns", "object"),
            ("ns.count", "1"),
            ("(ns.bump(), ns.count)", "2"),
            ("({ ...ns }).n === ns.n", "true"),
            ("Object.assign({}, ns).n === ns.n", "true"),
        ],
    );
}

/// N11. Every form of a key that names an export finds it, and a Number that
/// names none makes no string.
#[test]
fn a_key_of_any_type_finds_its_export() {
    let d = "var a = '0', b = '1.5', c = 'NaN', d = '-1', e = 'true', f = 'a b', g = 'p'; \
             export { a as '0', b as '1.5', c as 'NaN', d as '-1', e as 'true', \
             f as 'a b', g as '__proto__' }";
    check_of(
        d,
        &[
            ("ns[0]", "0"),
            ("ns['0']", "0"),
            ("ns[0n]", "0"),
            ("ns[-0]", "0"),
            ("ns[1.5]", "1.5"),
            ("ns[NaN]", "NaN"),
            ("ns[-1]", "-1"),
            ("ns[true]", "true"),
            ("ns['a b']", "a b"),
            ("ns['__proto__']", "p"),
            (
                "(() => { let runs = 0; \
                 const v = ns[{ toString() { runs++; return '0' } }]; return [v, runs] })()",
                "0,1",
            ),
            ("(() => { const { '0': y } = ns; return y })()", "0"),
            ("ns[7123]", "undefined"),
        ],
    );
    let main = "import * as ns from 'd'; export function get() { return ns[7123] }";
    let mut graph = Graph::evaluated(&[("d", d), ("main", main)], "main");
    assert_eq!(graph.call("main", "get", &[]), JsValue::Undefined);
    assert!(graph.vm.inner.strings.lookup("7123").is_none());
}

/// N13, N14, N15.
#[test]
fn a_namespace_as_a_prototype_is_read_and_has_its_names() {
    check_of(
        "export var x = 'x'; const z = 'zero'; export { z as '0' }",
        &[
            ("Object.create(ns).x", "x"),
            ("Object.create(ns)[0]", "zero"),
            (
                "(() => { const a = []; a.length = 1; Object.setPrototypeOf(a, ns); \
                 return a[0] })()",
                "zero",
            ),
            ("'x' in ns", "true"),
            ("'nope' in ns", "false"),
            ("Symbol.toStringTag in ns", "true"),
            ("Symbol.iterator in ns", "false"),
            ("0 in ns", "true"),
            ("'x' in Object.create(ns)", "true"),
            ("'nope' in Object.create(ns)", "false"),
            ("Symbol.toStringTag in Object.create(ns)", "true"),
            ("Symbol.iterator in Object.create(ns)", "false"),
            ("0 in Object.create(ns)", "true"),
        ],
    );
    check_self(
        "export let a = 1",
        &[("'a' in ns", "true"), ("'a' in Object.create(ns)", "true")],
    );
}

/// N16, N18.
#[test]
fn an_enumeration_has_the_order_of_the_names() {
    check_of(
        "export var a = 'A', b = 'B'; const p = 'P', q = 'Q'; export { p as '10', q as '2' }",
        &[
            ("Object.keys(ns)", "10,2,a,b"),
            ("Object.entries(ns)", "10,P,2,Q,a,A,b,B"),
            (
                "(() => { const k = []; for (const key in ns) k.push(key); return k })()",
                "10,2,a,b",
            ),
            (
                "(() => { const k = []; for (const key in Object.create(ns)) k.push(key); \
                 return k })()",
                "10,2,a,b",
            ),
            ("Object.keys({ ...ns })", "2,10,a,b"),
            ("Object.keys(Object.assign({}, ns))", "2,10,a,b"),
            (
                "JSON.stringify(ns)",
                r#"{"10":"P","2":"Q","a":"A","b":"B"}"#,
            ),
        ],
    );
}

/// N17, N18, N19, N24, N26.  `b` has no value.
#[test]
fn a_name_without_a_value_throws_where_the_value_is_read() {
    let seen = |object: &str| {
        format!(
            "(() => {{ const seen = []; try {{ for (const k in {object}) seen.push(k) }} \
             catch (e) {{ return seen + ';' + e.name }} }})()"
        )
    };
    let (own, inherited) = (seen("ns"), seen("Object.create(ns)"));
    check_self(
        "export var a = 1; export let b = 2; export var c = 3",
        &[
            ("Object.keys(ns)", "ReferenceError"),
            ("Object.entries(ns)", "ReferenceError"),
            (&own, "a;ReferenceError"),
            (&inherited, "a;ReferenceError"),
            ("({ ...ns })", "ReferenceError"),
            ("Object.assign({}, ns)", "ReferenceError"),
            ("JSON.stringify(ns)", "ReferenceError"),
            ("Object.getOwnPropertyNames(ns)", "a,b,c"),
            (
                "Object.getOwnPropertySymbols(ns).map(String)",
                "Symbol(Symbol.toStringTag)",
            ),
            (
                "Object.prototype.hasOwnProperty.call(ns, 'b')",
                "ReferenceError",
            ),
            (
                "Object.prototype.propertyIsEnumerable.call(ns, 'b')",
                "ReferenceError",
            ),
            ("Object.prototype.hasOwnProperty.call(ns, 'a')", "true"),
            (
                "Object.prototype.propertyIsEnumerable.call(ns, 'a')",
                "true",
            ),
            ("(() => { const { b, ...rest } = ns })()", "ReferenceError"),
            ("(() => { const { a, ...rest } = ns })()", "ReferenceError"),
        ],
    );
}

/// N20, N28.
#[test]
fn a_write_and_a_delete_of_an_export_are_refused() {
    check(
        "import * as ns from 'd'; \
         Object.defineProperty(Object.prototype, 'nope2', \
           { set() { log('setter') }, configurable: true });",
        "export let u = 1",
        &[("d", "export var x = 1")],
        &[
            ("ns.x = 2", "TypeError"),
            ("ns.x = ns.x", "TypeError"),
            ("ns.nope = 1", "TypeError"),
            ("ns.nope2 = 1", "TypeError"),
            ("ns[0] = 1", "TypeError"),
            ("ns[Symbol()] = 1", "TypeError"),
            ("ns.x++", "TypeError"),
            ("([ns.x] = [1])", "TypeError"),
            ("delete ns.x", "TypeError"),
            ("delete ns.nope", "true"),
            ("delete ns[0]", "true"),
            ("delete ns[Symbol.toStringTag]", "TypeError"),
            ("delete ns[Symbol()]", "true"),
        ],
    );
    check_self(
        "export let a = 1",
        &[("ns.a = 1", "TypeError"), ("delete ns.a", "TypeError")],
    );
    check_of(
        "var v = 1; export { v as '0' }",
        &[
            ("delete ns[0]", "TypeError"),
            ("delete ns['0']", "TypeError"),
            ("ns[0]", "1"),
        ],
    );
}

/// N21, N22. A namespace below an object refuses its writes, not its defines.
#[test]
fn a_write_below_a_namespace_is_refused() {
    check(
        "import * as ns from 'd'; const o = Object.create(ns); \
         const a = [0]; Object.setPrototypeOf(a, ns);",
        "",
        &[("d", "export var x = 1")],
        &[
            ("o.x = 1", "TypeError"),
            ("o.nope = 1", "TypeError"),
            ("o[Symbol()] = 1", "TypeError"),
            ("o[5] = 1", "TypeError"),
            ("a[5] = 1", "TypeError"),
            ("a['5'] = 1", "TypeError"),
            ("a.length", "1"),
            ("Object.defineProperty(o, 'x', { value: 7 }).x", "7"),
        ],
    );
}

/// N23.
#[test]
fn a_descriptor_of_an_export_is_writable_and_not_configurable() {
    check_of(
        "export var x = 'v'",
        &[
            (
                "JSON.stringify(Object.getOwnPropertyDescriptor(ns, 'x'))",
                r#"{"value":"v","writable":true,"enumerable":true,"configurable":false}"#,
            ),
            (
                "JSON.stringify(Object.getOwnPropertyDescriptor(ns, Symbol.toStringTag))",
                r#"{"value":"Module","writable":false,"enumerable":false,"configurable":false}"#,
            ),
            ("Object.getOwnPropertyDescriptor(ns, 'nope')", "undefined"),
            (
                "Object.getOwnPropertyNames(Object.getOwnPropertyDescriptors(ns))",
                "x",
            ),
        ],
    );
}

/// N29, N30.
#[test]
fn a_define_accepts_what_changes_nothing() {
    let define =
        |key: &str, desc: &str| format!("(Object.defineProperty(ns, {key}, {desc}), 'ok')");
    let cases = [
        ("'x'", "{}", "ok"),
        ("'x'", "{ value: 5 }", "ok"),
        ("'x'", "{ value: 6 }", "TypeError"),
        ("'n'", "{ value: NaN }", "ok"),
        ("'z'", "{ value: 0 }", "TypeError"),
        ("'x'", "{ writable: false }", "TypeError"),
        ("'x'", "{ enumerable: false }", "TypeError"),
        ("'x'", "{ configurable: true }", "TypeError"),
        ("'x'", "{ configurable: false }", "ok"),
        ("'x'", "{ get() {} }", "TypeError"),
        ("'x'", "{ get: undefined }", "TypeError"),
        ("'x'", "{ set: undefined }", "TypeError"),
        (
            "'x'",
            "{ value: 5, writable: true, enumerable: true, configurable: false }",
            "ok",
        ),
        ("'nope'", "{}", "TypeError"),
        ("Symbol.toStringTag", "{ value: 'Module' }", "ok"),
        ("Symbol.toStringTag", "{ value: 'x' }", "TypeError"),
        ("Symbol()", "{}", "TypeError"),
    ];
    let cases: Vec<_> = cases
        .iter()
        .map(|&(key, desc, expected)| (define(key, desc), expected))
        .collect();
    let cases: Vec<_> = cases.iter().map(|(e, x)| (e.as_str(), *x)).collect();
    check_of("export var x = 5, n = NaN, z = -0", &cases);
    let (empty, configurable, missing) = (
        define("'a'", "{}"),
        define("'a'", "{ configurable: true }"),
        define("'nope'", "{}"),
    );
    check_self(
        "export let a = 1",
        &[
            (&empty, "ReferenceError"),
            (&configurable, "ReferenceError"),
            (&missing, "TypeError"),
        ],
    );
}

/// N31, N39.
#[test]
fn the_prototype_and_the_extensibility_do_not_change() {
    check(
        "import * as ns from 'd'; \
         class Base { constructor() { return ns } } \
         class Public extends Base { f = 1 } \
         class Private extends Base { #p = 1; static has(o) { return #p in o } }",
        "",
        &[("d", "export var x = 1")],
        &[
            ("Object.getPrototypeOf(ns)", "null"),
            ("Object.setPrototypeOf(ns, null) === ns", "true"),
            ("(Object.setPrototypeOf(ns, {}), 1)", "TypeError"),
            ("Object.isExtensible(ns)", "false"),
            ("Object.preventExtensions(ns) === ns", "true"),
            ("(new Public(), 1)", "TypeError"),
            ("(new Private(), Private.has(ns))", "true"),
        ],
    );
}

/// N32 to N35.
#[test]
fn integrity_is_tested_and_set_by_the_internal_methods() {
    const SEAL: &str = "Object.seal(ns) === ns";
    const FREEZE: &str = "Object.freeze(ns) === ns";
    const IS_SEALED: &str = "Object.isSealed(ns)";
    const IS_FROZEN: &str = "Object.isFrozen(ns)";
    let filled = [
        (SEAL, "true"),
        (FREEZE, "TypeError"),
        (IS_SEALED, "true"),
        (IS_FROZEN, "false"),
    ];
    check_of("export var a = 1, b = 2", &filled);
    check_self(
        "export var a = 1; export let b = 2",
        &[
            (SEAL, "ReferenceError"),
            (FREEZE, "TypeError"),
            (IS_SEALED, "ReferenceError"),
            (IS_FROZEN, "false"),
        ],
    );
    check_self(
        "export let a = 1; export var b = 2",
        &[
            (SEAL, "ReferenceError"),
            (FREEZE, "ReferenceError"),
            (IS_SEALED, "ReferenceError"),
            (IS_FROZEN, "ReferenceError"),
        ],
    );
    check_of(
        "",
        &[
            (SEAL, "true"),
            (FREEZE, "true"),
            (IS_SEALED, "true"),
            (IS_FROZEN, "true"),
        ],
    );
}

/// N27. `import()` has no loader yet, so what its options give shows in the
/// reason of the promise.
#[test]
fn import_options_are_read_from_a_namespace() {
    const NOT_A_STRING: &str = "TypeError:An import attribute must have a string value";
    let main = "import * as typed from 'typed'; import * as texts from 'texts'; \
                import * as numbers from 'numbers'; import * as main from 'main'; \
                const reason = p => p.catch(e => log(e.name + ':' + e.message)); \
                reason(import('x', typed)); reason(import('x', { with: texts })); \
                reason(import('x', { with: main })); \
                reason(import('x', { with: numbers })); \
                export let later = 'v'";
    let mut graph = Graph::evaluated(
        &[
            ("typed", "const w = { type: 1 }; export { w as with }"),
            ("texts", "export var type = 'json'"),
            ("numbers", "export var type = 1"),
            ("main", main),
        ],
        "main",
    );
    graph.logged();
    let out = graph.logged();
    let got: Vec<_> = out.split(',').collect();
    assert_eq!(got.len(), 4, "{out}");
    assert_eq!(got[0], NOT_A_STRING);
    assert_eq!(got[3], NOT_A_STRING);
    assert_eq!(got[1], "TypeError:dynamic import is not supported");
    assert!(got[2].starts_with("ReferenceError:"), "{out}");
}

/// N36. The global object has the names of a namespace that is its prototype.
#[test]
fn the_global_object_inherits_the_names_of_a_namespace() {
    let inherit = "Object.setPrototypeOf(globalThis, ns);";
    check(
        &format!(
            "import * as ns from 'd'; import {{ bump }} from 'd'; {inherit} \
             function read() {{ return x }}"
        ),
        "",
        &[("d", "export let x = 1; export function bump() { x = 2 }")],
        &[
            ("x", "1"),
            ("typeof x", "number"),
            ("x = 1", "TypeError"),
            ("[read(), bump(), read()].join()", "1,,2"),
        ],
    );
    check(
        &format!("import * as ns from 'main'; {inherit}"),
        "let y = 1; export { y as x };",
        &[],
        &[
            ("x", "ReferenceError"),
            ("typeof x", "ReferenceError"),
            ("x = 1", "TypeError"),
        ],
    );
}

/// N38. No inline cache answers for a namespace.
#[test]
fn a_namespace_is_read_and_written_without_a_cache() {
    let d = "export var x = 'first'; export function bump() { x = 'second' }";
    let main = "import * as ns from 'd'; import { bump } from 'd'; \
                const read = o => o.x; const write = o => { o.x = 'w' }; \
                const below = Object.create(ns); \
                export function plain() { \
                  let v; for (let i = 0; i < 100; i++) { const o = { x: 'p' }; write(o); v = read(o) } \
                  return v } \
                export function ofNs() { return read(ns) } \
                export function ofBelow() { return read(below) } \
                export function writes() { return [ns, below].map(o => { \
                  try { write(o) } catch (e) { return e.name } }).join() } \
                export { bump }";
    let mut graph = Graph::evaluated(&[("d", d), ("main", main)], "main");
    let text = |graph: &mut Graph, function: &str| {
        let JsValue::String(value) = graph.call("main", function, &[]) else {
            panic!("not a string")
        };
        graph.vm.get_string(value)
    };
    for value in ["first", "second"] {
        assert_eq!(text(&mut graph, "plain"), "w");
        let before = graph.vm.inner.ic_get_prop_cache_paths;
        assert_eq!(text(&mut graph, "ofNs"), value);
        assert_eq!(graph.vm.inner.ic_get_prop_cache_paths, before);
        assert_eq!(text(&mut graph, "ofBelow"), value);
        assert!(graph.vm.inner.ic_get_prop_cache_paths > before);
        assert_eq!(text(&mut graph, "writes"), "TypeError,TypeError");
        graph.call("main", "bump", &[]);
    }
}

/// N41. Resolving a promise with a namespace reads its `then`.
#[test]
fn a_resolved_namespace_is_a_thenable() {
    for (source, tail, expected) in [
        ("d", "", "called"),
        ("main", "export let then = 1", "ReferenceError"),
    ] {
        let main = format!(
            "import * as ns from '{source}'; \
             Promise.resolve(ns).then(log, e => log(e.name)); {tail}"
        );
        let d = "export function then(resolve) { resolve('called') }";
        let mut graph = Graph::evaluated(&[("d", d), ("main", &main)], "main");
        graph.logged();
        assert_eq!(graph.logged(), expected);
    }
}

/// N42. A failed Link leaves a namespace of a module without an environment.
#[test]
fn a_module_without_an_environment_is_a_reference_error() {
    let sources = [
        ("a", "import 'b'; export let y = 1; export { q } from 'c'"),
        ("b", "import * as n from 'a'"),
        ("c", ""),
    ];
    let mut graph = Graph::new(&sources);
    graph.load("a");
    graph.link("a").unwrap_err();
    assert_eq!(graph.status("a"), Unlinked);
    assert!(graph.record("a").unwrap().environment.is_none());
    let ns = graph.read("b", "n").unwrap();
    graph.vm.set_global("ns", ns);
    let name = eval_text(&mut graph, "try { ns.y } catch (e) { e.name }");
    assert_eq!(name, "ReferenceError");
}

// ── Roots ──────────────────────────────────────────────────────────

/// N43. A collection at each allocation of Link.
#[test]
fn a_collection_while_link_makes_namespaces_loses_none() {
    let sources = [
        (
            "root",
            "import { n } from 'b'; import * as ns2 from 'b'; import * as a from 'a'; \
             export function check() { \
               return [n === ns2.n, a === n, a.self === a, a.b.a === a, a.v].join() }",
        ),
        (
            "a",
            "import * as b from 'b'; export * as self from 'a'; export { b }; \
             export var v = 'v'",
        ),
        (
            "b",
            "import * as n from 'a'; import * as a from 'a'; export { n, a }",
        ),
    ];
    for k in 1.. {
        let mut graph = Graph::new(&sources);
        graph.load("root");
        arm_gc_at_alloc(&mut graph.vm, k);
        graph.link("root").unwrap();
        let fired = armed_gc_fired(&graph.vm, k);
        graph.evaluate("root");
        let JsValue::String(text) = graph.call("root", "check", &[]) else {
            panic!("not a string")
        };
        assert_eq!(graph.vm.get_string(text), "true,true,true,true,v", "{k}");
        for name in ["a", "b"] {
            namespace(&graph, name);
        }
        if !fired {
            assert!(k > 2, "{k}");
            break;
        }
    }

    let sources = [
        (
            "main",
            "import * as o from 'a'; export function get() { return o.n.v }",
        ),
        ("a", "export * as n from 'b'"),
        ("b", "export var v = 'v'"),
    ];
    let mut graph = Graph::new(&sources);
    graph.load("main");
    arm_gc_at_alloc(&mut graph.vm, 2);
    graph.link("main").unwrap();
    assert!(armed_gc_fired(&graph.vm, 2));
    // Only the record of `b` leads to its namespace: no slot has it.
    graph.collect();
    let outer = graph.read("main", "o").unwrap();
    assert_eq!(outer, JsValue::Object(namespace(&graph, "a")));
    let n = graph.vm.inner.strings.lookup("n").unwrap();
    let inner = graph.vm.inner.namespace_get(id_of(outer), n).unwrap();
    assert_eq!(inner, Some(JsValue::Object(namespace(&graph, "b"))));
    graph.evaluate("main");
    let JsValue::String(v) = graph.call("main", "get", &[]) else {
        panic!("not a string")
    };
    assert_eq!(graph.vm.get_string(v), "v");
}

/// N44. No question to a namespace makes an object.
#[test]
fn a_question_to_a_namespace_allocates_nothing() {
    let sources = [
        (
            "a",
            "export * as inner from 'b'; var v = 1; export { v, v as '0' }; export let w = 1",
        ),
        ("b", "export var x = 1"),
        ("main", "import * as ns from 'a'"),
    ];
    let mut graph = Graph::linked(&sources, "main");
    let ns = namespace(&graph, "a");
    let vm = &mut graph.vm.inner;
    let live = |vm: &super::super::VmInner| vm.objects.iter().filter(|o| o.is_some()).count();
    let before = live(vm);
    let names = ["inner", "v", "0", "w", "nope"].map(|name| vm.strings.intern(name));
    let mut keys: Vec<_> = names.into_iter().map(PropertyKey::String).collect();
    keys.push(PropertyKey::Symbol(vm.well_known_symbols.to_string_tag));
    let define = Descriptor {
        enumerable: None,
        configurable: None,
        value: None,
        writable: None,
        get: None,
        set: None,
    };
    for key in keys {
        let _ = virtual_own::get(vm, ns, key);
        let _ = virtual_own::has(vm, ns, key);
        let _ = virtual_own::own_property(vm, ns, OwnKey::Named(key));
        let _ = virtual_own::delete(vm, ns, key);
        let _ = virtual_own::define(vm, ns, key, &define);
        // N20. An ordinary answer would refuse the write too, as `ns` is not
        // extensible, so the answer itself is looked at.
        let set = virtual_own::set(vm, ns, key, JsValue::Null, true);
        assert!(matches!(set, Ok(SetOutcome::Refused)));
        if let PropertyKey::String(name) = key {
            let _ = virtual_own::owns_name(vm, ns, name);
        }
        let _ = virtual_own::get_element(vm, ns, key.into());
    }
    for key in [0.0, 1.5, f64::NAN] {
        let _ = virtual_own::get_element(vm, ns, JsValue::Number(key));
    }
    let _ = virtual_own::keys(vm, ns);
    let _ = virtual_own::refuses_inherited_set(vm, ns);
    let _ = virtual_own::index_for_set(vm, ns, 0);
    assert_eq!(live(vm), before);
}

/// N45.
#[test]
fn a_namespace_keeps_its_module() {
    for keep in [false, true] {
        let sources = [
            ("m", "export var x = 1"),
            ("main", "import * as ns from 'm'"),
        ];
        let mut graph = Graph::evaluated(&sources, "main");
        if keep {
            let ns = graph.read("main", "ns").unwrap();
            graph.vm.set_global("ns", ns);
        }
        for (name, _) in sources {
            graph.release(name);
        }
        graph.collect();
        assert_eq!(graph.is_there("m"), keep);
        assert!(!graph.is_there("main"));
        if keep {
            assert_eq!(graph.vm.eval("ns.x").unwrap(), JsValue::Number(1.0));
        }
    }
}

/// N47. A collection at each allocation, with a namespace that only the
/// expression holds and errors of a binding without a value.
#[test]
fn a_collection_while_a_namespace_is_asked_loses_nothing() {
    let sources = [
        ("b", ""),
        ("a", "export * as prototype from 'b'"),
        (
            "c",
            "export function toString() { log('toString'); return '1' }",
        ),
        ("d", "export * as n from 'c'"),
        (
            "main",
            "import * as a from 'a'; import * as d from 'd'; import * as ns from 'main'; \
             const f = () => 0; Object.setPrototypeOf(f, a); \
             const run = f => { try { log(f()) } catch (e) { log(e.name) } }; \
             run(() => ({}) instanceof f); \
             run(() => Object.create(d).n++); \
             run(() => ({}) instanceof Object.setPrototypeOf(() => 0, ns)); \
             run(() => Object.create(ns).later++); \
             export let prototype = 1; export let later = 1",
        ),
    ];
    for k in 1.. {
        let mut graph = Graph::ready(&sources, "main");
        arm_gc_at_alloc(&mut graph.vm, k);
        let promise = graph.evaluate("main");
        let fired = armed_gc_fired(&graph.vm, k);
        graph.assert_fulfilled(promise);
        assert_eq!(
            graph.logged(),
            "false,toString,TypeError,ReferenceError,ReferenceError",
            "{k}"
        );
        if !fired {
            break;
        }
    }
}
