//! `import.meta` (ECMA-262 §13.3.12.1).

use std::rc::Rc;

use super::super::tests::{arm_gc_at_alloc, armed_gc_fired};
use super::super::value::JsValue;
use super::super::Vm;
use super::tests_support::Graph;
use super::{
    ImportMetaProperty, ImportMetaValue, LoadAnswer, LoadState, LoadToken, ModuleLoader, Referrer,
};
use crate::bytecode::module::ModuleRequest;

fn text(key: &str, value: &str) -> ImportMetaProperty {
    ImportMetaProperty {
        key: key.to_owned(),
        value: ImportMetaValue::String(value.to_owned()),
    }
}

/// What the modules log when `root` of the linked graph is evaluated.
#[track_caller]
fn logged(graph: &mut Graph, root: &str) -> String {
    let promise = graph.evaluate(root);
    graph.assert_fulfilled(promise);
    graph.logged()
}

#[track_caller]
fn string(graph: &mut Graph, value: JsValue) -> String {
    let JsValue::String(value) = value else {
        panic!("not a string: {value:?}")
    };
    graph.vm.get_string(value)
}

/// I1.
#[test]
fn all_code_of_a_module_sees_one_object() {
    let sources = [
        (
            "a",
            "export const meta = import.meta; \
             export function f() { return import.meta } \
             export const arrow = () => import.meta; \
             function* g() { yield 1; return import.meta } \
             export function generator() { const it = g(); it.next(); return it.next().value } \
             class C { m = import.meta } \
             export function field() { return new C().m } \
             log(import.meta === import.meta)",
        ),
        (
            "b",
            "import { meta, f, arrow, generator, field } from 'a'; \
             for (const get of [f, arrow, generator, field]) log(get() === meta); \
             log(import.meta === meta)",
        ),
    ];
    let mut graph = Graph::ready(&sources, "b");
    assert_eq!(logged(&mut graph, "b"), "true,true,true,true,true,false");
}

/// I2.
#[test]
fn each_module_has_its_own_object_however_many_import_it() {
    let sources = [
        ("a", "export const meta = import.meta"),
        (
            "b",
            "import { meta } from 'a'; export const own = import.meta; export const b = meta",
        ),
        ("c", "import { meta } from 'a'; export const c = meta"),
        (
            "root",
            "import { own, b } from 'b'; import { c } from 'c'; log(own !== b); log(b === c)",
        ),
    ];
    let mut graph = Graph::ready(&sources, "root");
    assert_eq!(logged(&mut graph, "root"), "true,true");
    assert_eq!(graph.meta_calls(), [graph.id("a"), graph.id("b")]);
}

/// I3.
#[test]
fn the_object_is_ordinary_with_a_null_prototype() {
    let source = "log(Object.getPrototypeOf(import.meta)); \
                  log(Object.isExtensible(import.meta)); \
                  const d = Object.getOwnPropertyDescriptor(import.meta, 'a'); \
                  log([d.value, d.writable, d.enumerable, d.configurable].join())";
    let mut graph = Graph::ready(&[("m", source)], "m");
    graph.set_meta("m", vec![text("a", "x")]);
    assert_eq!(logged(&mut graph, "m"), "null,true,x,true,true,true");
}

/// I4.
#[test]
fn the_host_names_the_properties_once() {
    let source = "export function read() { return import.meta.b } \
                  log(Object.keys(import.meta).join('|')); log(import.meta.b); \
                  import.meta.b = 'changed'; log(import.meta.b)";
    let mut graph = Graph::ready(&[("m", source)], "m");
    graph.set_meta("m", vec![text("b", "1"), text("a", "2")]);
    assert_eq!(logged(&mut graph, "m"), "b|a,1,changed");
    let value = graph.call("m", "read", &[]);
    assert_eq!(string(&mut graph, value), "changed");
    assert_eq!(graph.meta_calls(), [graph.id("m")]);
}

/// A module whose object the loader gives a string and an object, and nothing
/// has asked for yet.  The object is a root at the returned depth of the stack.
fn with_a_value() -> (Graph, usize) {
    let source = "export function read() { \
                    return [import.meta.s, import.meta.o.v, import.meta.extra].join() } \
                  export function change() { import.meta.extra = 'kept' }";
    let mut graph = Graph::evaluated(&[("m", source)], "m");
    let value = graph.vm.eval("({ v: 7 })").unwrap();
    let depth = graph.vm.inner.stack.len();
    graph.vm.inner.stack.push(value);
    let object = ImportMetaProperty {
        key: "o".to_owned(),
        value: ImportMetaValue::Value(value),
    };
    graph.set_meta("m", vec![text("s", "text"), object]);
    (graph, depth)
}

/// I5.
#[test]
fn a_collection_while_the_object_is_made_loses_nothing() {
    let mut collections = 0;
    for k in 1.. {
        let (mut graph, _) = with_a_value();
        arm_gc_at_alloc(&mut graph.vm, k);
        let value = graph.call("m", "read", &[]);
        let fired = armed_gc_fired(&graph.vm, k);
        assert_eq!(string(&mut graph, value), "text,7,", "{k}");
        if !fired {
            break;
        }
        collections = k;
    }
    // The object of `import.meta` and the array.
    assert!(collections >= 2, "{collections}");
}

/// I5.
#[test]
fn the_record_alone_keeps_the_object_and_its_values() {
    let (mut graph, depth) = with_a_value();
    graph.call("m", "change", &[]);
    graph.vm.inner.stack.truncate(depth);
    graph.collect();
    graph.vm.eval("var others = [{}, {}, {}]").unwrap();
    let value = graph.call("m", "read", &[]);
    assert_eq!(string(&mut graph, value), "text,7,kept");
    assert_eq!(graph.meta_calls(), [graph.id("m")]);
}

/// I6.  Nothing keeps the object after its last reference either.
#[test]
fn the_object_does_not_keep_its_record() {
    let source = "globalThis.kept = import.meta; import.meta.x = 'held'";
    let mut graph = Graph::evaluated(&[("m", source)], "m");
    graph.release("m");
    graph.collect();
    assert!(!graph.is_there("m"));
    let value = graph.vm.eval("kept.x").unwrap();
    assert_eq!(string(&mut graph, value), "held");
    let JsValue::Object(object) = graph.vm.eval("kept").unwrap() else {
        panic!("not an object")
    };
    graph.vm.eval("kept = undefined; 0").unwrap();
    graph.collect();
    assert!(graph.vm.inner.objects[object.0 as usize].is_none());
}

/// I7, with no loader.
#[test]
fn without_a_loader_the_object_is_empty() {
    let mut vm = Vm::new();
    let source = "globalThis.seen = Object.keys(import.meta).length + ' ' \
                  + Object.getPrototypeOf(import.meta)";
    let module = vm.parse_module(source).unwrap();
    vm.load_requested_modules(module.id(), None);
    vm.link_module(module.id()).unwrap();
    vm.evaluate_module(module.id());
    assert_seen_empty(&mut vm);
}

#[track_caller]
fn assert_seen_empty(vm: &mut Vm) {
    let JsValue::String(seen) = vm.eval("seen").unwrap() else {
        panic!("not a string")
    };
    assert_eq!(vm.get_string(seen), "0 null");
}

struct LoadsOnly;

impl ModuleLoader for LoadsOnly {
    fn load_imported_module(
        &self,
        _: Referrer,
        _: &ModuleRequest,
        _: Option<LoadState>,
        _: LoadToken,
    ) -> LoadAnswer {
        unreachable!("the module requests nothing")
    }
}

/// I7, with a loader that does not have the method.
#[test]
fn the_default_names_no_property() {
    let source = "globalThis.seen = Object.keys(import.meta).length + ' ' \
                  + Object.getPrototypeOf(import.meta)";
    let mut graph = Graph::linked(&[("m", source)], "m");
    graph.vm.set_module_loader(Rc::new(LoadsOnly));
    let promise = graph.evaluate("m");
    graph.assert_fulfilled(promise);
    assert_seen_empty(&mut graph.vm);
}

/// I8.
#[test]
fn the_host_is_not_asked_before_the_expression_runs() {
    let source = "export function f() { return import.meta }";
    let mut graph = Graph::evaluated(&[("m", source)], "m");
    assert!(graph.meta_calls().is_empty());
    graph.call("m", "f", &[]);
    assert_eq!(graph.meta_calls(), [graph.id("m")]);
}

/// I9.
#[cfg(feature = "engine")]
#[test]
fn a_name_or_a_value_without_room_in_the_string_pool_is_a_limit() {
    for (key, value) in [("unheardOfKey", ""), ("value", "unheard of value")] {
        let source = "export function f() { return import.meta } \
                      export function seen() { \
                        const keys = Object.keys(import.meta); \
                        const d = Object.getOwnPropertyDescriptor(import.meta, keys[0]); \
                        return [...keys, d.value, d.writable, d.enumerable, d.configurable].join('|') }";
        let mut graph = Graph::evaluated(&[("m", source)], "m");
        graph.set_meta("m", vec![text(key, value)]);
        let JsValue::Object(f) = graph.read("m", "f").unwrap() else {
            panic!("not a function")
        };
        graph.vm.inner.strings.simulate_full_pool();
        for _ in 0..2 {
            let error = graph.vm.inner.call(f, JsValue::Undefined, &[]).unwrap_err();
            assert!(error.is_resource_limit(), "{error}");
            assert_eq!(graph.record("m").unwrap().import_meta, None);
        }
        graph.vm.inner.strings.end_full_pool_simulation();
        let object = graph.call("m", "f", &[]);
        let kept = graph.record("m").unwrap().import_meta;
        assert_eq!(object, JsValue::Object(kept.unwrap()));
        assert_eq!(graph.meta_calls().len(), 3);
        let seen = graph.call("m", "seen", &[]);
        assert_eq!(
            string(&mut graph, seen),
            format!("{key}|{value}|true|true|true")
        );
    }
}
