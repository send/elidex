//! What keeps a linked module, and what a module keeps.

use super::super::tests::{arm_gc_at_alloc, armed_gc_fired};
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
