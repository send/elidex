//! Linking: which binding an import names, and what a graph that does not link
//! is left as.  No body runs here, so the tests read function declarations and
//! `var`s, which have their values from Link on.

use super::super::value::{JsValue, VmError};
use super::graph::ModuleStatus::{Linked, Unlinked};
use super::tests_support::Graph;

fn number(value: u32) -> JsValue {
    JsValue::Number(f64::from(value))
}

/// The text of the error that the Link of `root` ends with.
#[track_caller]
fn link_error(sources: &[(&str, &str)], root: &str) -> String {
    let mut graph = Graph::new(sources);
    graph.load(root);
    let error = graph.link(root).unwrap_err();
    assert_eq!(graph.status(root), Unlinked);
    text(&mut graph, &error)
}

fn text(graph: &mut Graph, error: &VmError) -> String {
    graph.vm.inner.exception_text(error)
}

/// `x` is one function in `one` and another in `two`.
const ONE: (&str, &str) = ("one", "export function x() { return 1 }");
const TWO: (&str, &str) = ("two", "export function x() { return 2 }");

// ── A graph that links ─────────────────────────────────────────────

#[test]
fn a_cycle_is_linked_once() {
    let sources = [
        (
            "a",
            "import { g } from 'b'; export function f() { return 1 } \
             export function callG() { return g() }",
        ),
        (
            "b",
            "import { f } from 'a'; import 'c'; export function g() { return f() + 1 }",
        ),
        ("c", "import 'a'; import 'c'"),
    ];
    let mut graph = Graph::linked(&sources, "a");
    for (name, _) in sources {
        assert_eq!(graph.status(name), Linked, "{name}");
    }
    assert_eq!(graph.call("a", "callG", &[]), number(2));
    let function = graph.read("a", "f").unwrap();
    graph.link("a").unwrap();
    graph.link("b").unwrap();
    assert_eq!(graph.read("a", "f").unwrap(), function);
}

/// Refusals reach the `try` of the module.  A write to an import does not look at
/// the target, which has no value here.
#[test]
fn a_slot_refuses_what_its_binding_does_not_allow() {
    let mut graph = Graph::linked(
        &[
            (
                "a",
                "import { v } from 'b'; var free; let own; const fixed = 1; \
                 function name(run) { try { return run() } catch (e) { return e.name } } \
                 export function results() { return [ \
                     name(() => v), name(() => { v = 1 }), \
                     name(() => own), name(() => { own = 1 }), name(() => { fixed = 2 }), \
                     name(() => free = 3), free ].join() }",
            ),
            ("b", "export let v = 1"),
        ],
        "a",
    );
    let JsValue::String(results) = graph.call("a", "results", &[]) else {
        panic!("not a string")
    };
    assert_eq!(
        graph.vm.inner.strings.get_utf8(results),
        "ReferenceError,TypeError,ReferenceError,ReferenceError,ReferenceError,3,3"
    );
    let error = graph.read("a", "v").unwrap_err();
    assert!(text(&mut graph, &error).contains("'v'"));
}

/// K8. ECMA-262 §16.2.1.7.1 step 10.a.ii.3.
#[test]
fn an_import_that_is_exported_again_is_the_binding_itself() {
    let mut graph = Graph::linked(
        &[
            (
                "root",
                "import { m, n } from 'middle'; export function sum() { return m + n }",
            ),
            (
                "middle",
                "import { i as l } from 'x'; export { l as m, l as n }",
            ),
            ("x", "export var i; export function set(v) { i = v }"),
        ],
        "root",
    );
    for value in [2, 5] {
        graph.call("x", "set", &[number(value)]);
        assert_eq!(graph.call("root", "sum", &[]), number(2 * value));
        assert_eq!(graph.read("middle", "l").unwrap(), number(value));
    }
}

// ── A graph that does not link ─────────────────────────────────────

/// K1, K2, K3.
#[test]
fn a_failed_link_leaves_its_component_unlinked() {
    for (request, expected) in [
        ("import { q } from 'c'", "module 'c' has no export 'q'"),
        ("export { q } from 'c'", "module 'c' has no export 'q'"),
        ("export { q as p } from 'c'", "module 'c' has no export 'q'"),
    ] {
        let a = format!("import 'b'; {request}; globalThis.ran = true");
        let mut graph = Graph::new(&[
            ("a", a.as_str()),
            ("b", "import 'a'; import 'd'; globalThis.ran = true"),
            ("c", "globalThis.ran = true"),
            ("d", "globalThis.ran = true"),
        ]);
        graph.load("a");
        let first = graph.link("a").unwrap_err();
        let second = graph.link("a").unwrap_err();
        for error in [&first, &second] {
            assert_eq!(
                text(&mut graph, error),
                format!("SyntaxError: {expected}"),
                "{request}"
            );
            // The script of the error is the module that asked.
            assert_eq!(error.script.get(), Some(graph.record("a").unwrap().script));
        }
        let inner = &mut graph.vm.inner;
        let objects = [&first, &second].map(|error| inner.vm_error_to_thrown(error));
        assert_ne!(objects[0], objects[1]);
        assert_eq!(
            ["a", "b", "c", "d"].map(|name| graph.status(name)),
            [Unlinked, Unlinked, Linked, Linked],
            "{request}"
        );
        let ran = graph.vm.eval("'ran' in globalThis").unwrap();
        assert_eq!(ran, JsValue::Boolean(false));
        assert!(graph.vm.inner.modules.walk.is_none());
    }
}

/// K9. The last two ask while the module of the namespace is itself being linked.
#[test]
fn a_namespace_is_refused() {
    for (sources, root) in [
        (
            [("a", ""), ("root", "import * as n from 'a'"), ("ns", "")],
            "root",
        ),
        (
            [("a", ""), ("root", "export * as n from 'a'"), ("ns", "")],
            "root",
        ),
        (
            [
                ("a", ""),
                ("root", "import { n } from 'ns'"),
                ("ns", "import 'root'; export * as n from 'a'"),
            ],
            "ns",
        ),
        (
            [
                ("a", ""),
                ("root", "export { n } from 'ns'"),
                ("ns", "import 'root'; export * as n from 'a'"),
            ],
            "ns",
        ),
    ] {
        assert_eq!(
            link_error(&sources, root),
            "TypeError: module namespace objects are not supported",
            "{sources:?}"
        );
    }
}

// ── ResolveExport ──────────────────────────────────────────────────

/// K4.
#[test]
fn a_name_of_two_stars_is_ambiguous_if_the_bindings_differ() {
    const STARS: (&str, &str) = ("stars", "export * from 'l'; export * from 'r'");
    const ROOT: (&str, &str) = (
        "root",
        "import { x } from 'stars'; export function get() { return x() }",
    );
    let ambiguous = "SyntaxError: module 'stars' has more than one export 'x'";
    let modules = [
        ("l", "export * from 'one'"),
        ("r", "export * from 'two'"),
        ONE,
        TWO,
        STARS,
        ROOT,
        ("unused", "import 'stars'"),
    ];
    assert_eq!(link_error(&modules, "root"), ambiguous);
    Graph::linked(&modules, "unused");

    let one_binding = [
        ("l", "export * from 'one'"),
        ("r", "export { x } from 'one'"),
        ONE,
        STARS,
        ROOT,
    ];
    let mut graph = Graph::linked(&one_binding, "root");
    assert_eq!(graph.call("root", "get", &[]), number(1));

    let two_of_one_module = [
        ("l", "export { f as x } from 'm'"),
        ("r", "export { g as x } from 'm'"),
        ("m", "export function f() {} export function g() {}"),
        STARS,
        ROOT,
    ];
    assert_eq!(link_error(&two_of_one_module, "root"), ambiguous);
}

/// K5.
#[test]
fn a_circle_of_indirect_exports_has_no_binding() {
    let sources = [
        ("first", "export { a as b } from 'm'"),
        ("m", "export { b as a } from 'first'"),
    ];
    assert_eq!(
        link_error(&sources, "first"),
        "SyntaxError: module 'first' has no export 'b'"
    );
}

/// K6.
#[test]
fn a_star_does_not_give_a_default_export() {
    let sources = [
        ("root", "import d from 's'"),
        ("s", "export * from 't'"),
        ("t", "export default function () {}"),
    ];
    assert_eq!(
        link_error(&sources, "root"),
        "SyntaxError: module 's' has no export 'default'"
    );
}

/// K7. In the first order, the search from `a` has no binding for `b`, as it cuts
/// the circle there.
#[test]
fn an_answer_that_was_made_on_the_way_is_not_kept() {
    let sources = [
        ("a", "export * from 'b'; export * from 'one'"),
        ("b", "export * from 'a'"),
        ONE,
        (
            "from a",
            "import { x } from 'a'; export function get() { return x() }",
        ),
        (
            "from b",
            "import { x } from 'b'; export function get() { return x() }",
        ),
    ];
    for order in [["from a", "from b"], ["from b", "from a"]] {
        let mut graph = Graph::new(&sources);
        for root in order {
            graph.load(root);
            graph.link(root).unwrap();
            assert_eq!(graph.call(root, "get", &[]), number(1), "{order:?}");
        }
    }
}

/// B3.
#[test]
fn a_name_is_looked_up_once_in_each_module() {
    const COUNT: usize = 100;
    let names: Vec<_> = (0..COUNT).map(|i| format!("n{i}")).collect();
    let mut sources: Vec<_> = (1..COUNT)
        .map(|i| (format!("s{}", i - 1), format!("export * from 's{i}'")))
        .collect();
    let functions = names.iter().enumerate();
    let functions = functions.map(|(i, name)| format!("export function {name}() {{ return {i} }}"));
    sources.push((
        format!("s{}", COUNT - 1),
        functions.collect::<Vec<_>>().join(";"),
    ));
    let root = format!(
        "import {{ {} }} from 's0'; export function sum() {{ return {}() }}",
        names.join(", "),
        names.join("() + "),
    );
    sources.push(("root".to_owned(), root));
    let mut graph = Graph::linked(&sources, "root");
    assert_eq!(graph.call("root", "sum", &[]), number(4950));
    let visits = graph.vm.inner.modules.export_visits;
    assert!((COUNT..=COUNT * COUNT).contains(&visits), "{visits}");
}

/// B2, as far as Link.  Neither a walk nor the marker is as deep as the graph.
#[test]
fn a_chain_of_ten_thousand_modules_links() {
    const LENGTH: usize = 10_000;
    for (link, first) in [
        ("import", LENGTH - 1),
        ("export * from", 0),
        ("export { end } from", 0),
    ] {
        let mut sources: Vec<_> = (1..LENGTH)
            .map(|i| (format!("m{}", i - 1), format!("{link} 'm{i}'")))
            .collect();
        sources.push((
            format!("m{}", LENGTH - 1),
            "export function end() { return 42 }".to_owned(),
        ));
        let root = format!(
            "import 'm0'; import {{ end }} from 'm{first}'; \
             export function get() {{ return end() }}"
        );
        sources.push(("root".to_owned(), root));
        let mut graph = Graph::linked(&sources, "root");
        assert_eq!(graph.call("root", "get", &[]), number(42), "{link}");
        assert_eq!(graph.vm.eval("1 + 1").unwrap(), number(2));
        for (name, _) in &sources[..LENGTH] {
            graph.release(name);
        }
        graph.collect();
        assert_eq!(graph.call("root", "get", &[]), number(42), "{link}");
        graph.release("root");
        graph.collect();
        assert!(sources.iter().all(|(name, _)| !graph.is_there(name)));
    }
}

// ── Names ──────────────────────────────────────────────────────────

/// N1.
#[cfg(feature = "engine")]
#[test]
fn a_name_without_room_in_the_string_pool_is_a_limit() {
    let mut vm = super::super::Vm::new();
    vm.inner.strings.simulate_full_pool();
    for source in [
        "import { unheardOf } from 'x'",
        "export { name as unheardOf } from 'x'",
        "function name() {} export { name as unheardOf }",
    ] {
        let error = vm.parse_module(source).unwrap_err();
        assert!(error.is_resource_limit(), "{source}: {error}");
    }
    assert!(vm.inner.modules.records.is_empty());
    let module = vm.parse_module("function name() {} export { name as '' }");
    let id = module.unwrap().id();
    let empty = vm.inner.well_known.empty;
    let record = vm.inner.modules.record(id);
    assert_eq!(record.exports.len(), 1);
    assert!(record.exports.contains_key(&empty));
}
