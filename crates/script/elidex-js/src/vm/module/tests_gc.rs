//! What keeps a linked module, and what a module keeps.

use super::super::tests::{arm_gc_at_alloc, armed_gc_fired, forged_frame};
use super::super::value::JsValue;
use super::tests_support::Graph;

/// G5. Each of the three declarations allocates a prototype object and a function.
#[test]
fn a_collection_while_link_makes_functions_loses_none() {
    const ALLOCATIONS: usize = 6;
    for k in 1..=ALLOCATIONS + 1 {
        let mut graph = Graph::new(&[(
            "m",
            "export function f() { return 1 } export function g() { return 2 } \
             export function h() { return 3 }",
        )]);
        graph.load("m");
        graph.release("m");
        arm_gc_at_alloc(&mut graph.vm, k);
        graph.link("m").unwrap();
        assert_eq!(armed_gc_fired(&graph.vm, k), k <= ALLOCATIONS, "{k}");
        for (function, value) in [("f", 1.0), ("g", 2.0), ("h", 3.0)] {
            let result = graph.call("m", function, &[]);
            assert_eq!(result, JsValue::Number(value), "{k}: {function}");
        }
    }
}

/// G6, G11.  The first allocation is the promise of Evaluate, where no frame runs
/// yet; the others are in a body and in a function that the body calls.
#[test]
fn a_collection_while_evaluate_runs_loses_nothing() {
    let sources = [
        (
            "a",
            "export let list = [1]; export function add(o) { list = [...list, { o }]; return list }",
        ),
        (
            "b",
            "import { add, list } from 'a'; const own = { v: 3 }; add([2]); \
             export const read = () => [list[0], list[1].o[0], own.v, list.length].join()",
        ),
    ];
    let mut collections = 0;
    for k in 1.. {
        let mut graph = Graph::linked(&sources, "b");
        for name in ["a", "b"] {
            graph.release(name);
        }
        arm_gc_at_alloc(&mut graph.vm, k);
        let promise = graph.evaluate("b");
        let fired = armed_gc_fired(&graph.vm, k);
        graph.assert_fulfilled(promise);
        let JsValue::String(text) = graph.call("b", "read", &[]) else {
            panic!("not a string")
        };
        assert_eq!(graph.vm.get_string(text), "1,2,3,2", "{k}");
        if !fired {
            break;
        }
        collections = k;
    }
    // The promise, the list, `own`, the arrow, and what `add` makes.
    assert!(collections >= 6, "{collections}");
}

/// G9.  A collection at the promise of Evaluate or at the error object, and one when
/// only the status of `bad` leads to the error.
#[test]
fn a_failed_module_keeps_its_error() {
    for k in 1..=2 {
        let sources = [("bad", "null.x"), ("importer", "import 'bad'")];
        let mut graph = Graph::linked(&sources, "importer");
        arm_gc_at_alloc(&mut graph.vm, k);
        let promise = graph.evaluate("importer");
        assert!(armed_gc_fired(&graph.vm, k), "{k}");
        let reason = graph.reason(promise);
        graph.release("importer");
        // The list of unhandled rejections would keep the promise.
        graph.vm.inner.pending_rejections.clear();
        graph.collect();
        assert!(!graph.is_there("importer") && graph.is_there("bad"));
        graph.vm.eval("var others = [{}, {}, {}]").unwrap();
        let promise = graph.evaluate("bad");
        assert_eq!(graph.reason(promise), reason, "{k}");
        graph.vm.set_global("reason", reason);
        let is_error = graph.vm.eval("reason instanceof TypeError").unwrap();
        assert_eq!(is_error, JsValue::Boolean(true), "{k}");
    }
}

#[test]
fn a_record_keeps_the_promise_of_its_evaluation() {
    let mut graph = Graph::evaluated(&[("m", "")], "m");
    let promise = graph.evaluate("m");
    graph.collect();
    graph.vm.eval("var others = [{}, {}, {}]").unwrap();
    assert_eq!(graph.evaluate("m"), promise);
    graph.assert_fulfilled(promise);
}

/// `count` of `m` uses a `let` of its own and a function of `other`.
const COUNTER: [(&str, &str); 3] = [
    (
        "m",
        "import { one } from 'other'; let n = 0; \
         export function count() { n += one(); return n } \
         export function* each() { while (true) yield count() }",
    ),
    (
        "other",
        "const step = { by: 1 }; export function one() { return step.by }",
    ),
    ("unrelated", "let n = {}; export function f() { return n }"),
];

/// [`COUNTER`], evaluated, with every module released after `keep` has run with the
/// global `m`, an object with the two functions of `m`.
fn released_counter(keep: &str) -> Graph {
    let mut graph = Graph::evaluated(&COUNTER, "m");
    graph.load("unrelated");
    graph.link("unrelated").unwrap();
    graph.evaluate("unrelated");
    for name in ["count", "each"] {
        let function = graph.read("m", name).unwrap();
        graph.vm.set_global(name, function);
    }
    graph.vm.eval(keep).unwrap();
    graph.vm.eval("count = each = undefined").unwrap();
    for (name, _) in COUNTER {
        graph.release(name);
    }
    graph
}

#[track_caller]
fn assert_keeps_counter(graph: &mut Graph) {
    graph.collect();
    assert!(graph.is_there("m") && graph.is_there("other"));
    assert!(!graph.is_there("unrelated"));
}

#[track_caller]
fn assert_keeps_nothing(graph: &mut Graph) {
    graph.collect();
    assert!(COUNTER.iter().all(|(name, _)| !graph.is_there(name)));
}

/// G7, and G8 without the `WeakMap`.  The generator of the third case is one of the
/// module, so its frame leads there and no function does.
#[test]
fn what_can_still_run_a_function_keeps_its_module() {
    for (keep, next, drop) in [
        ("var kept = count", "kept()", "kept = undefined"),
        (
            "var held = (function* (f) { yield; while (true) yield f() })(count); held.next()",
            "held.next().value",
            "held = undefined",
        ),
        (
            "var own = each(); own.next()",
            "own.next().value - 1",
            "own = undefined",
        ),
    ] {
        let mut graph = released_counter(keep);
        for expected in [1.0, 2.0] {
            assert_keeps_counter(&mut graph);
            let value = graph.vm.eval(next).unwrap();
            assert_eq!(value, JsValue::Number(expected), "{keep}");
        }
        graph.vm.eval(drop).unwrap();
        assert_keeps_nothing(&mut graph);
    }
}

/// The last case of G8.  Evaluate leaves the jobs of a body in the queue.
#[test]
fn a_queued_job_keeps_the_module_of_its_function() {
    let sources = [
        (
            "m",
            "let n = { v: 5 }; Promise.resolve().then(() => log(n.v))",
        ),
        ("unrelated", ""),
    ];
    let mut graph = Graph::evaluated(&sources, "m");
    for name in ["m", "unrelated"] {
        graph.release(name);
    }
    graph.collect();
    assert!(graph.is_there("m") && !graph.is_there("unrelated"));
    assert_eq!(graph.logged(), "");
    assert_eq!(graph.logged(), "5");
    graph.collect();
    assert!(!graph.is_there("m"));
}

/// G10.
#[test]
fn a_frame_keeps_its_module() {
    let mut graph = released_counter("");
    let mut frame = forged_frame(graph.vm.inner.stack.len(), Vec::new());
    frame.module = Some(graph.id("m"));
    graph.vm.inner.frames.push(frame);
    assert_keeps_counter(&mut graph);
    assert_eq!(graph.read("m", "n").unwrap(), JsValue::Number(0.0));
    graph.vm.inner.frames.pop();
    assert_keeps_nothing(&mut graph);
}

/// The first case of G8. The function is found late, and leads through its module
/// to another one with a function of its own.
#[test]
fn a_function_that_a_weak_map_holds_keeps_its_module() {
    let mut graph = Graph::linked(
        &[
            (
                "m",
                "import { one } from 'other'; var n; \
                 export function count() { n = (n || 0) + one(); return n }",
            ),
            ("other", "export function one() { return 1 }"),
        ],
        "m",
    );
    graph.parse("unrelated", "export function f() {}");
    graph.load("unrelated");
    graph.link("unrelated").unwrap();
    let count = graph.read("m", "count").unwrap();
    graph.vm.set_global("count", count);
    let setup = "var key = {}; var map = new WeakMap([[key, count]]); count = undefined";
    graph.vm.eval(setup).unwrap();
    for name in ["m", "other", "unrelated"] {
        graph.release(name);
    }
    for expected in [1.0, 2.0] {
        graph.collect();
        assert!(graph.is_there("m") && graph.is_there("other"));
        assert!(!graph.is_there("unrelated"));
        let value = graph.vm.eval("map.get(key)()").unwrap();
        assert_eq!(value, JsValue::Number(expected));
    }
    graph.vm.eval("key = undefined").unwrap();
    graph.collect();
    assert!(!graph.is_there("m") && !graph.is_there("other"));
}
