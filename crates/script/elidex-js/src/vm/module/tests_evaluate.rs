//! Evaluation: the bodies run once and in order, what their names mean, and what
//! is left of one that throws.

use super::super::value::{JsValue, ObjectId, VmError};
use super::graph::{Evaluated, ModuleStatus};
use super::tests_support::Graph;

/// What the modules log when `root` is evaluated, with the jobs that they queue.
#[track_caller]
fn run(sources: &[(&str, &str)], root: &str) -> String {
    let mut graph = Graph::evaluated(sources, root);
    graph.vm.eval("0").unwrap();
    graph.logged()
}

#[track_caller]
fn assert_done(graph: &Graph, name: &str, cycle_root: &str) {
    let cycle_root = graph.id(cycle_root);
    let done = ModuleStatus::Evaluated(Evaluated::Done { cycle_root });
    assert_eq!(graph.status(name), done, "{name}");
}

/// The object that `promise` is rejected with.
#[track_caller]
fn thrown_object(graph: &Graph, promise: ObjectId) -> ObjectId {
    let JsValue::Object(reason) = graph.reason(promise) else {
        panic!("not an object")
    };
    reason
}

// ── Bindings ───────────────────────────────────────────────────────

/// E1.
#[test]
fn an_import_follows_the_binding() {
    let sources = [
        ("a", "export let n = 1; export function inc() { n++ }"),
        ("b", "import { inc, n } from 'a'; log(n); inc(); log(n)"),
    ];
    assert_eq!(run(&sources, "b"), "1,2");
}

/// E2. The value is evaluated before the write is refused.
#[test]
fn an_import_cannot_be_written() {
    let sources = [
        ("a", "export let n = 1"),
        (
            "b",
            "import { n } from 'a'; \
             try { n = (log('r'), 2) } catch (e) { log(e.name) } log(n)",
        ),
    ];
    assert_eq!(run(&sources, "b"), "r,TypeError,1");
}

/// E3. A plain write is refused at the import; the others read the target first,
/// which has no value yet.
#[test]
fn a_write_to_an_import_without_a_value_reads_only_if_the_operator_does() {
    let writes = [
        "v = (log('r'), 1)",
        "[v] = [1]",
        "v += (log('no'), 1)",
        "v++",
        "++v",
        "v &&= 1",
    ];
    let tries = writes.map(|write| format!("try {{ {write} }} catch (e) {{ log(e.name) }}"));
    let a = format!("import {{ v }} from 'b'; {}", tries.join(" "));
    let sources = [("a", a.as_str()), ("b", "import 'a'; export let v = 1")];
    assert_eq!(
        run(&sources, "b"),
        "r,TypeError,TypeError,ReferenceError,ReferenceError,ReferenceError,ReferenceError"
    );
}

/// E10.  ToNumeric (ECMA-262 §13.4.2.1 step 3) is between the read and the write.
#[test]
fn an_update_writes_the_step_from_the_value_that_it_read() {
    for (source, logged) in [
        (
            "var i = 1; log(i++); log(i); log(++i); log(i--); log(--i)",
            "1,2,3,3,1",
        ),
        (
            "let n = 1n; log(typeof n++); log(n === 2n); log(--n === 1n)",
            "bigint,true,true",
        ),
        (
            "let x = { valueOf() { x = 10; return 1 } }; log(x++); log(x)",
            "1,2",
        ),
        (
            "const c = { valueOf() { log('v'); return 1 } }; \
             try { c++ } catch (e) { log(e.name) } log(typeof c)",
            "v,TypeError,object",
        ),
        (
            "const c = 1; try { c++ } catch (e) { log(e.name) } log(c)",
            "TypeError,1",
        ),
        (
            "const e = {}; const x = { valueOf() { throw e } }; \
             try { x-- } catch (thrown) { log(thrown === e) }",
            "true",
        ),
        (
            "try { t++ } catch (e) { log(e.name) } let t = 1; log(++t)",
            "ReferenceError,2",
        ),
    ] {
        assert_eq!(run(&[("m", source)], "m"), logged, "{source}");
    }
    let sources = [
        ("a", "export let v = { valueOf() { log('v'); return 1 } }"),
        (
            "b",
            "import { v } from 'a'; try { ++v } catch (e) { log(e.name) } log(typeof v)",
        ),
    ];
    assert_eq!(run(&sources, "b"), "v,TypeError,object");
    let sources = [
        ("a", "export let v = 1"),
        (
            "b",
            "import { v } from 'a'; try { v-- } catch (e) { log(e.name) } log(v)",
        ),
    ];
    assert_eq!(run(&sources, "b"), "TypeError,1");
}

/// E4.
#[test]
fn in_a_cycle_only_functions_and_vars_have_a_value_early() {
    let sources = [
        (
            "a",
            "import { g } from 'b'; export function f() { return 'f' } \
             export var w = 1; export let l = 1; export class C {} log(g())",
        ),
        (
            "b",
            "import { f, w, l, C } from 'a'; export function g() { return typeof C + w + l } \
             log(f()); log(w); \
             try { l } catch (e) { log(e.name) } try { C } catch (e) { log(e.name) }",
        ),
    ];
    assert_eq!(
        run(&sources, "a"),
        "f,undefined,ReferenceError,ReferenceError,function11"
    );
}

/// E5.
#[test]
fn a_write_before_the_declaration_is_refused_after_its_value() {
    let write = "try { x = (log('r'), 1) } catch (e) { log(e.name) }";
    let early = "r,ReferenceError";
    for (declaration, late) in [("let x", "r"), ("const x = 0", "r,TypeError")] {
        let source = format!("{write} {declaration}; {write}");
        assert_eq!(
            run(&[("m", source.as_str())], "m"),
            format!("{early},{late}")
        );
    }
}

/// E6.
#[test]
fn a_function_sees_whether_the_declaration_has_run() {
    let source = "function get() { return x } \
                  try { get() } catch (e) { log(e.name) } let x = 5; log(get())";
    assert_eq!(run(&[("m", source)], "m"), "ReferenceError,5");
}

/// E7.
#[test]
fn this_is_undefined_at_the_top() {
    let sources = [
        (
            "a",
            "log(this); (() => log(this))(); export const later = () => log(this)",
        ),
        ("b", "import { later } from 'a'; later()"),
    ];
    assert_eq!(run(&sources, "b"), "undefined,undefined,undefined");
}

/// E8. The two names have the same position, and a coroutine is resumed from the
/// other module and from a job.
#[test]
fn a_function_uses_the_slots_of_its_own_module() {
    let sources = [
        (
            "a",
            "let x = 'a'; export function read() { return x } \
             export function* each() { yield x; x += '!'; yield x } \
             export async function later() { log(x); await 0; log(x) }",
        ),
        (
            "b",
            "let x = 'b'; import { read, each, later } from 'a'; \
             log([0].map(read)); log(read()); \
             const values = each(); log(values.next().value); log(x); \
             log(values.next().value); later(); log(x)",
        ),
    ];
    let mut graph = Graph::ready(&sources, "b");
    for name in ["a", "b"] {
        let record = graph.record(name).unwrap();
        let first = record.names[record.slots[0].name as usize];
        assert_eq!(graph.vm.inner.strings.get_utf8(first), "x");
    }
    let promise = graph.evaluate("b");
    graph.assert_fulfilled(promise);
    // Evaluate runs no job.
    assert_eq!(graph.logged(), "a,a,a,b,a!,a!,b");
    assert_eq!(graph.logged(), "a,a,a,b,a!,a!,b,a!");
}

/// E9, the source text.
#[test]
fn a_function_of_a_module_has_its_source_text() {
    let source = "/* é */ export function f(a) { return a } class C { m() {} } \
                  log(f.toString()); log(C.toString())";
    assert_eq!(
        run(&[("m", source)], "m"),
        "function f(a) { return a },class C { m() {} }"
    );
}

/// E9, the script. It is that of the code that threw, in every record that failed.
#[test]
fn an_error_of_a_module_has_the_script_of_the_module_that_threw() {
    for (root, thrower) in [
        ("import { boom } from 'a'; boom()", "a"),
        ("import 'a'; throw 1", "root"),
        ("import 'a'; null.x", "root"),
        ("import 'a'; await 1", "root"),
        ("import 'throws'", "throws"),
    ] {
        let sources = [
            ("root", root),
            ("a", "export function boom() { throw 1 }"),
            ("throws", "throw 1"),
        ];
        let mut graph = Graph::ready(&sources, "root");
        graph.evaluate("root");
        let script = Some(graph.record(thrower).unwrap().script);
        assert_eq!(graph.kept_error("root").script.get(), script, "{root}");
    }
    let mut graph = Graph::evaluated(&[("a", "export function boom() { throw 1 }")], "a");
    let JsValue::Object(boom) = graph.read("a", "boom").unwrap() else {
        panic!("not a function")
    };
    let error = graph.vm.inner.call(boom, JsValue::Undefined, &[]);
    let script = Some(graph.record("a").unwrap().script);
    assert_eq!(error.unwrap_err().script.get(), script);
}

// ── The order, and what is kept ────────────────────────────────────

/// V1.
#[test]
fn a_body_that_throws_runs_once_and_its_error_is_kept() {
    let sources = [
        ("bad", "log('bad'); throw {}"),
        ("one", "import 'bad'; log('one')"),
        ("two", "import 'bad'; log('two')"),
        ("both", "import 'one'; import 'two'"),
    ];
    let mut graph = Graph::ready(&sources, "both");
    let promises = ["one", "two", "bad"].map(|name| graph.evaluate(name));
    let reason = thrown_object(&graph, promises[0]);
    for (name, promise) in ["one", "two", "bad"].into_iter().zip(promises) {
        assert_eq!(thrown_object(&graph, promise), reason, "{name}");
        assert_eq!(graph.evaluate(name), promise, "{name}");
    }
    assert_eq!(graph.logged(), "bad");
}

/// V2.
#[test]
fn a_cycle_fails_as_a_whole() {
    let sources = [
        ("a", "import 'b'; log('a'); throw {}"),
        ("b", "import 'a'; log('b')"),
        ("c", "import 'b'; log('c')"),
    ];
    let mut graph = Graph::ready(&sources, "c");
    let first = graph.evaluate("a");
    let reason = thrown_object(&graph, first);
    for name in ["b", "c", "a"] {
        let promise = graph.evaluate(name);
        assert_eq!(thrown_object(&graph, promise), reason, "{name}");
    }
    assert_eq!(graph.logged(), "b,a");
}

/// V3. In the second graph the cycle has been evaluated by way of another module,
/// so its root has no promise at first.
#[test]
fn a_cycle_has_one_promise() {
    let cycle = [
        ("a", "import 'b'; log('a')"),
        ("b", "import 'a'; log('b')"),
        ("outside", "import 'b'; log('outside')"),
    ];
    let mut graph = Graph::evaluated(&cycle, "a");
    let promise = graph.evaluate("a");
    assert_eq!(graph.evaluate("b"), promise);
    for name in ["a", "b"] {
        assert_done(&graph, name, "a");
    }

    let mut graph = Graph::evaluated(&cycle, "outside");
    let promise = graph.evaluate("a");
    graph.assert_fulfilled(promise);
    assert_eq!(graph.evaluate("b"), promise);
    assert_ne!(graph.evaluate("outside"), promise);
    for name in ["a", "b"] {
        assert_done(&graph, name, "b");
    }
    assert_done(&graph, "outside", "outside");
    assert_eq!(graph.logged(), "a,b,outside");
}

/// V4.
#[test]
fn the_dependencies_run_first_and_once() {
    let sources = [
        ("first", "import 'x'; import 'y'; log('first')"),
        (
            "second",
            "import 'w'; import 'y'; import 'x'; log('second')",
        ),
        ("x", "import 'z'; log('x')"),
        ("y", "import 'z'; log('y')"),
        ("z", "log('z')"),
        ("w", "log('w')"),
    ];
    let mut graph = Graph::evaluated(&sources, "first");
    // Linking a graph again leaves what is evaluated as it is.
    graph.load("second");
    graph.link("second").unwrap();
    assert_done(&graph, "z", "z");
    let promise = graph.evaluate("second");
    graph.assert_fulfilled(promise);
    assert_eq!(graph.logged(), "z,x,y,first,w,second");
}

/// V5.
#[test]
fn a_module_with_a_top_level_await_does_not_run() {
    for statement in ["await 1", "for await (const x of []) {}"] {
        let module = format!("import 'dependency'; log('module'); {statement}");
        let sources = [
            ("dependency", "log('dependency')"),
            ("module", module.as_str()),
            ("importer", "import 'module'; log('importer')"),
        ];
        let mut graph = Graph::ready(&sources, "importer");
        let importer = graph.evaluate("importer");
        let module = graph.evaluate("module");
        let reason = graph.reason(importer);
        assert_eq!(graph.reason(module), reason, "{statement}");
        assert_eq!(
            graph.vm.inner.exception_text(&VmError::throw(reason)),
            "Uncaught TypeError: top-level await is not supported",
            "{statement}"
        );
        assert_done(&graph, "dependency", "dependency");
        assert_eq!(graph.logged(), "dependency", "{statement}");
    }
}

/// V6.
#[test]
fn a_dependency_of_a_failed_module_stays_evaluated() {
    let sources = [
        ("dependency", "log('dependency')"),
        ("bad", "import 'dependency'; throw 1"),
        ("other", "import 'dependency'; log('other')"),
    ];
    let mut graph = Graph::ready(&sources, "bad");
    let bad = graph.evaluate("bad");
    assert_eq!(graph.reason(bad), JsValue::Number(1.0));
    assert_done(&graph, "dependency", "dependency");
    graph.load("other");
    graph.link("other").unwrap();
    let other = graph.evaluate("other");
    graph.assert_fulfilled(other);
    assert_eq!(graph.logged(), "dependency,other");
}

/// V7.
#[test]
fn a_body_has_no_completion_value() {
    let mut graph = Graph::ready(&[("m", "1; 2")], "m");
    graph.vm.inner.completion_value = JsValue::Number(7.0);
    let promise = graph.evaluate("m");
    graph.assert_fulfilled(promise);
    assert_eq!(graph.vm.inner.completion_value, JsValue::Number(7.0));
}

// ── Depth ──────────────────────────────────────────────────────────

/// B2.  Neither a walk nor the marker is as deep as the graph.
#[test]
fn a_chain_of_ten_thousand_modules_runs() {
    const LENGTH: usize = 10_000;
    for (link, first) in [
        ("import", LENGTH - 1),
        ("export * from", 0),
        ("export { end } from", 0),
    ] {
        let mut sources: Vec<_> = (1..LENGTH)
            .map(|i| (format!("m{}", i - 1), format!("{link} 'm{i}'; count++")))
            .collect();
        sources.push((
            format!("m{}", LENGTH - 1),
            "count++; export let end = 42".to_owned(),
        ));
        let root = format!(
            "import 'm0'; import {{ end }} from 'm{first}'; log(count); log(end); \
             export function get() {{ return end }}"
        );
        sources.push(("root".to_owned(), root));
        let mut graph = Graph::ready(&sources, "root");
        graph.vm.eval("var count = 0").unwrap();
        let promise = graph.evaluate("root");
        graph.assert_fulfilled(promise);
        assert_eq!(graph.logged(), "10000,42", "{link}");
        for (name, _) in &sources[..LENGTH] {
            graph.release(name);
        }
        graph.collect();
        let end = graph.call("root", "get", &[]);
        assert_eq!(end, JsValue::Number(42.0), "{link}");
        graph.release("root");
        graph.collect();
        assert!(sources.iter().all(|(name, _)| !graph.is_there(name)));
    }
}
