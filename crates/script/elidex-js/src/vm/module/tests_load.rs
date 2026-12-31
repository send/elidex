//! Parsing modules and loading their graphs.

use super::super::tests::{arm_gc_at_alloc, armed_gc_fired};
use super::super::value::{JsValue, ObjectId, VmError};
use super::super::Vm;
use super::graph::ModuleStatus;
use super::tests_support::{new_error, Graph, Mode, REFUSED};
use super::{LoadState, ModuleId};

/// The `name: message` text of a thrown error object.
fn thrown_text(vm: &mut Vm, error: &VmError) -> String {
    assert!(matches!(error.thrown_value(), JsValue::Object(_)));
    let text = vm.inner.exception_text(error);
    text.strip_prefix("Uncaught ")
        .expect("a thrown value")
        .to_owned()
}

// ── Parsing ────────────────────────────────────────────────────────

/// L13. ECMA-262 §16.2.1.7.1 step 2; a limit of the VM is not such an error.
#[test]
fn a_module_that_cannot_be_parsed_has_no_record() {
    use super::super::resource_limit::{inject, InjectAt};
    use crate::compiler::CompileStep;
    let mut vm = Vm::new();
    let error = vm.parse_module("let let").unwrap_err();
    assert!(!error.is_resource_limit());
    assert!(thrown_text(&mut vm, &error).starts_with("SyntaxError: "));

    let armed = inject(InjectAt::CompileStep(CompileStep::Class, 1));
    let error = vm.parse_module("export default class {}").unwrap_err();
    assert!(armed.fired());
    assert!(error.is_resource_limit(), "{error}");
    assert!(vm.inner.modules.records.is_empty());
}

/// An id is not given again, so the names of records can run out.
#[test]
fn a_record_without_a_free_name_is_refused_at_a_limit() {
    let last = u32::MAX as usize;
    assert_eq!(ModuleId::after(last).unwrap(), ModuleId(u32::MAX));
    assert!(ModuleId::after(last + 1).unwrap_err().is_resource_limit());
}

/// G13. An error that the host keeps is not the memory of a later one.
#[test]
fn the_errors_of_two_sources_survive_a_collection() {
    let mut vm = Vm::new();
    let first = vm.parse_module("let let").unwrap_err();
    vm.inner.stack.push(first.thrown_value());
    let first_text = thrown_text(&mut vm, &first);
    arm_gc_at_alloc(&mut vm, 1);
    let second = vm.parse_module("export { missing }").unwrap_err();
    assert!(armed_gc_fired(&vm, 1));
    vm.inner.stack.push(second.thrown_value());
    let second_text = thrown_text(&mut vm, &second);
    vm.inner.collect_garbage();
    assert_ne!(first_text, second_text);
    for (error, text) in [(&first, &first_text), (&second, &second_text)] {
        assert!(text.starts_with("SyntaxError: "), "{text}");
        assert_eq!(&thrown_text(&mut vm, error), text);
    }
}

// ── Loading ────────────────────────────────────────────────────────

const THREE: &[(&str, &str)] = &[
    ("root", "import 'x'; import 'y'; import 'z'"),
    ("x", ""),
    ("y", ""),
    ("z", ""),
];

/// The text of the error that `promise` is rejected with.
#[track_caller]
fn reason_text(graph: &mut Graph, promise: ObjectId) -> String {
    let error = VmError::throw(graph.reason(promise));
    thrown_text(&mut graph.vm, &error)
}

fn refused_text() -> String {
    format!("TypeError: {REFUSED}")
}

/// L1. InnerModuleLoading step 2.d.iii.
#[test]
fn each_specifier_is_asked_for_once_in_the_order_of_the_source() {
    let source = "import {a} from 'x'; import {b} from 'y'; export {c} from 'x'";
    let mut graph = Graph::new(&[("root", source), ("x", ""), ("y", "")]);
    let promise = graph.load("root");
    graph.assert_fulfilled(promise);
    assert_eq!(graph.log(), ["root>x", "root>y"]);
    let calls = graph.calls();
    assert!(calls.iter().all(|c| c.load_state == Some(LoadState(7))));
    assert_ne!(calls[0].token, calls[1].token);
}

/// L2. InnerModuleLoading steps 5.a to 5.c.
#[test]
fn a_module_without_requests_is_loaded_at_once() {
    let mut graph = Graph::new(&[("root", "export let a = 1")]);
    assert_eq!(graph.status("root"), ModuleStatus::New);
    let promise = graph.load("root");
    graph.assert_fulfilled(promise);
    assert_eq!(graph.status("root"), ModuleStatus::Unlinked);
    assert!(graph.calls().is_empty());
}

/// L3. The order of the answers changes nothing in the records.
#[test]
fn answers_can_come_in_any_order() {
    let mut graph = Graph::new(THREE);
    graph.all_later();
    let promise = graph.load("root");
    for call in [2, 1, 0] {
        graph.assert_pending(promise);
        assert_eq!(graph.status("root"), ModuleStatus::New);
        graph.answer(call);
    }
    graph.assert_fulfilled(promise);
    let expected = ["x", "y", "z"].map(|name| Some(graph.id(name)));
    assert_eq!(graph.loaded("root"), expected);
    for (name, _) in THREE {
        assert_eq!(graph.status(name), ModuleStatus::Unlinked);
    }
}

/// L4. ECMA-262 §16.2.1.10: one FinishLoadingImportedModule for each call.
#[test]
fn the_second_answer_to_a_request_does_nothing() {
    let mut graph = Graph::new(THREE);
    graph.all_later();
    let promise = graph.load("root");
    graph.answer(0);
    graph.refuse(0, new_error());
    graph.assert_pending(promise);
    graph.answer(1);
    graph.answer(1);
    graph.assert_pending(promise);
    graph.answer(2);
    graph.assert_fulfilled(promise);
    graph.refuse(2, new_error());
    graph.assert_fulfilled(promise);
}

/// L5.
#[test]
fn an_answer_after_the_loads_are_dropped_does_nothing() {
    let mut graph = Graph::new(THREE);
    graph.all_later();
    let promise = graph.load("root");
    graph.vm.drop_pending_module_loads();
    graph.answer(0);
    graph.refuse(1, new_error());
    graph.answer(2);
    graph.assert_pending(promise);
    assert_eq!(graph.status("root"), ModuleStatus::New);
    assert_eq!(graph.loaded("root"), [None; 3]);
}

/// The end of a document drops them too.
#[cfg(feature = "engine")]
#[test]
fn the_end_of_the_document_drops_the_loads() {
    let mut graph = Graph::new(THREE);
    graph.all_later();
    graph.load("root");
    assert_eq!(graph.vm.inner.modules.requests.len(), 3);
    graph.vm.teardown_document();
    assert!(graph.vm.inner.modules.loads.is_empty());
    assert!(graph.vm.inner.modules.requests.is_empty());
}

/// L6. InnerModuleLoading step 2.d.iv, ContinueModuleLoading step 3.
#[test]
fn a_refusal_at_once_ends_the_load() {
    let mut graph = Graph::new(THREE);
    graph.set("x", Mode::Refuse);
    let promise = graph.load("root");
    assert_eq!(graph.log(), ["root>x"]);
    assert_eq!(reason_text(&mut graph, promise), refused_text());
    assert_eq!(graph.status("root"), ModuleStatus::New);

    let mut graph = Graph::new(THREE);
    let value = graph.vm.eval("globalThis.kept = {}").unwrap();
    graph.set("x", Mode::RefuseWith(value));
    let promise = graph.load("root");
    assert_eq!(graph.log(), ["root>x"]);
    assert_eq!(graph.reason(promise), value);
}

/// L7. FinishLoadingImportedModule step 1.b runs also for a load that has ended.
#[test]
fn an_answer_after_a_failed_load_is_noted() {
    let mut graph = Graph::new(THREE);
    graph.all_later();
    let promise = graph.load("root");
    graph.refuse(0, new_error());
    let reason = graph.reason(promise);
    graph.answer(1);
    assert_eq!(graph.reason(promise), reason);
    assert_eq!(graph.loaded("root"), [None, Some(graph.id("y")), None]);
    assert_eq!(graph.status("y"), ModuleStatus::New);

    graph.load("root");
    assert_eq!(graph.log()[3..], ["root>x", "root>z"]);
}

/// L8. InnerModuleLoading steps 2.d.ii and 2.d.iii.
#[test]
fn a_refused_request_is_asked_for_again_by_the_next_load() {
    let mut graph = Graph::new(THREE);
    graph.set("y", Mode::Refuse);
    let first = graph.load("root");
    graph.reason(first);
    graph.set("y", Mode::Now(graph.id("y")));
    let second = graph.load("root");
    graph.assert_fulfilled(second);
    assert_eq!(graph.log(), ["root>x", "root>y", "root>y", "root>z"]);
    graph.reason(first);
}

/// The sources of a graph, and each pair that the loader is asked for.
type Shape<'a> = (&'a [(&'a str, &'a str)], &'a [&'a str]);

/// L9. InnerModuleLoading step 2, `[[Visited]]`.
#[test]
fn a_module_that_is_reached_twice_is_walked_once() {
    let cycle = [("a", "import 'b'"), ("b", "import 'a'")];
    let itself = [("a", "import 'a'")];
    let diamond = [
        ("a", "import 'b'; import 'c'"),
        ("b", "import 'd'"),
        ("c", "import 'd'"),
        ("d", ""),
    ];
    let shapes: [Shape; 3] = [
        (&cycle, &["a>b", "b>a"]),
        (&itself, &["a>a"]),
        (&diamond, &["a>b", "a>c", "b>d", "c>d"]),
    ];
    for (sources, pairs) in shapes {
        for later in [false, true] {
            let mut graph = Graph::new(sources);
            if later {
                graph.all_later();
            }
            let promise = graph.load("a");
            if later {
                graph.assert_pending(promise);
                graph.answer_all(|_| {});
            }
            graph.assert_fulfilled(promise);
            let mut log = graph.log();
            log.sort();
            assert_eq!(log, pairs);
            for (name, _) in sources {
                assert_eq!(graph.status(name), ModuleStatus::Unlinked);
            }
        }
    }
}

/// L10. ECMA-262 §16.2.1.10, the second requirement; FinishLoadingImportedModule
/// step 1.a.
#[test]
fn two_loads_under_way_each_ask_for_what_they_share() {
    let mut graph = Graph::new(&[
        ("a", "import 's'"),
        ("b", "import 's'"),
        ("s", "import 'd'"),
        ("d", ""),
    ]);
    graph.set("d", Mode::Later);
    let (first, second) = (graph.load("a"), graph.load("b"));
    assert_eq!(graph.log(), ["a>s", "s>d", "b>s", "s>d"]);
    graph.answer(1);
    graph.assert_fulfilled(first);
    graph.assert_pending(second);
    graph.answer(3);
    graph.assert_fulfilled(second);
    assert_eq!(graph.loaded("s"), [Some(graph.id("d"))]);
}

/// L11. InnerModuleLoading step 2: the status is not new.
#[test]
fn a_loaded_graph_is_not_asked_for_again() {
    let mut graph = Graph::new(THREE);
    graph.load("root");
    let promise = graph.load("root");
    graph.assert_fulfilled(promise);
    assert_eq!(graph.calls().len(), 3);
}

/// L12. VM-defined.
#[test]
fn without_a_loader_a_request_is_refused() {
    let mut graph = Graph::new(THREE);
    graph.vm.inner.modules.loader = None;
    let promise = graph.load("root");
    let text = reason_text(&mut graph, promise);
    assert_eq!(text, "TypeError: no module loader is installed");
    let promise = graph.load("x");
    graph.assert_fulfilled(promise);
}

/// L14. The calls come in the order of the recursion of InnerModuleLoading.
#[test]
fn a_module_that_comes_at_once_is_walked_before_its_sibling() {
    let mut graph = Graph::new(&[
        ("root", "import 'x'; import 'y'"),
        ("x", "import 'c'; import 'e'"),
        ("c", "import 'f'"),
        ("e", ""),
        ("f", ""),
        ("y", ""),
    ]);
    graph.set("c", Mode::Later);
    let promise = graph.load("root");
    assert_eq!(graph.log(), ["root>x", "x>c", "x>e", "root>y"]);
    graph.assert_pending(promise);
    graph.answer(1);
    assert_eq!(graph.log()[4..], ["c>f"]);
    graph.assert_fulfilled(promise);
}

// ── What a collection keeps ────────────────────────────────────────

/// G1.
#[test]
fn a_collection_before_any_answer_loses_nothing() {
    let sources = [
        ("root", "import 'x'; import 'y'"),
        ("x", "import 'c'"),
        ("y", "import 'c'; import 'root'"),
        ("c", ""),
    ];
    let mut graph = Graph::new(&sources);
    graph.all_later();
    let promise = graph.load("root");
    graph.answer_all(|vm| vm.inner.collect_garbage());
    graph.collect();
    graph.assert_fulfilled(promise);
    for (name, _) in sources {
        assert_eq!(graph.status(name), ModuleStatus::Unlinked, "{name}");
    }
}

/// G12.
#[test]
fn the_error_of_a_refusal_survives_a_collection() {
    // The first allocation of a load is its promise, the second the error.
    let mut graph = Graph::new(THREE);
    graph.set("x", Mode::Refuse);
    arm_gc_at_alloc(&mut graph.vm, 2);
    let promise = graph.load("root");
    assert!(armed_gc_fired(&graph.vm, 2));
    graph.collect();
    assert_eq!(reason_text(&mut graph, promise), refused_text());

    let mut graph = Graph::new(THREE);
    graph.all_later();
    let id = graph.id("root");
    // Only the load keeps its promise until the answer.
    arm_gc_at_alloc(&mut graph.vm, 1);
    let promise = graph.vm.load_requested_modules(id, None);
    assert!(armed_gc_fired(&graph.vm, 1));
    graph.collect();
    graph.assert_pending(promise);
    arm_gc_at_alloc(&mut graph.vm, 1);
    graph.refuse(0, new_error());
    assert!(armed_gc_fired(&graph.vm, 1));
    graph.vm.inner.stack.push(JsValue::Object(promise));
    graph.collect();
    assert_eq!(reason_text(&mut graph, promise), refused_text());
}

/// G2.
#[test]
fn a_load_keeps_its_modules() {
    let mut graph = Graph::new(&[("root", "import 'x'"), ("x", "import 'y'"), ("y", "")]);
    graph.set("y", Mode::Later);
    let promise = graph.load("root");
    graph.release("root");
    graph.release("x");
    graph.collect();
    assert!(graph.is_there("root") && graph.is_there("x"));
    graph.answer(1);
    graph.assert_fulfilled(promise);
    assert_eq!(graph.status("root"), ModuleStatus::Unlinked);
    graph.collect();
    assert!(!graph.is_there("root") && !graph.is_there("x"));
}

/// G3.
#[test]
fn a_released_graph_is_collected_with_its_cycles() {
    let mut graph = Graph::new(&[
        ("a", "import 'b'"),
        ("b", "import 'a'; import 'c'"),
        ("c", "import 'd'"),
        ("d", "import 'd'"),
    ]);
    graph.load("a");
    for name in ["a", "b", "d"] {
        graph.release(name);
    }
    graph.collect();
    assert_eq!(
        ["a", "b", "c", "d"].map(|name| graph.is_there(name)),
        [false, false, true, true]
    );
    graph.parse("e", "");
    assert!(!graph.is_there("a"), "an id is not given again");
    graph.release("c");
    graph.collect();
    assert!(!graph.is_there("c") && !graph.is_there("d"));
}

/// G4.
#[test]
fn a_request_keeps_its_referrer() {
    let mut graph = Graph::new(&[("root", "import 'x'; import 'y'")]);
    graph.set("x", Mode::Later);
    graph.set("y", Mode::Later);
    let promise = graph.load("root");
    graph.refuse(0, new_error());
    graph.reason(promise);
    graph.release("root");
    graph.collect();
    assert!(graph.is_there("root"));
    graph.parse("y", "");
    graph.answer(1);
    assert_eq!(graph.loaded("root"), [None, Some(graph.id("y"))]);
    graph.collect();
    assert!(!graph.is_there("root"));
    assert!(graph.is_there("y"));
}

#[test]
#[should_panic(expected = "the module record has been collected")]
fn an_id_does_not_keep_its_record() {
    let mut graph = Graph::new(&[("a", "")]);
    graph.release("a");
    graph.collect();
    graph.load("a");
}

/// B1. Neither the walk nor the marker is as deep as the graph.
#[test]
fn a_chain_of_ten_thousand_modules_loads() {
    const LENGTH: usize = 10_000;
    let sources: Vec<_> = (0..LENGTH)
        .map(|i| match i + 1 {
            LENGTH => (format!("m{i}"), String::new()),
            next => (format!("m{i}"), format!("import 'm{next}'")),
        })
        .collect();
    for later in [false, true] {
        let mut graph = Graph::new(&sources);
        if later {
            graph.all_later();
        }
        let promise = graph.load("m0");
        graph.answer_all(|_| {});
        graph.assert_fulfilled(promise);
        assert_eq!(graph.calls().len(), LENGTH - 1);
        for (name, _) in &sources[1..] {
            graph.release(name);
        }
        graph.collect();
        assert!(graph.is_there(&sources[LENGTH - 1].0));
        graph.release("m0");
        graph.collect();
        assert!(sources.iter().all(|(name, _)| !graph.is_there(name)));
    }
}
