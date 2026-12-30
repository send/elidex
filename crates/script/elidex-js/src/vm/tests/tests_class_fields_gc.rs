//! Collections while a class with instance fields is alive, constructing or
//! dropped: what the constructor's instance-elements record keeps, and what
//! the initializers' frame keeps.

use super::super::instance_elements::InstanceElements;
use super::super::value::{JsValue, ObjectId, ObjectKind, PropertyKey};
use super::super::Vm;
use super::helpers::{arm_gc_at_alloc, armed_gc_fired};
use super::tests_eval_result_root_gc::install_arm_gc;

fn text(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source) {
        Ok(JsValue::String(id)) => vm.get_string(id),
        other => panic!("{other:?}: {source}"),
    }
}

fn constructor(vm: &mut Vm, source: &str) -> ObjectId {
    match vm.eval(source) {
        Ok(JsValue::Object(id)) => id,
        other => panic!("{other:?}: {source}"),
    }
}

fn record(vm: &Vm, ctor: ObjectId) -> &InstanceElements {
    let ObjectKind::Function(function) = &vm.inner.get_object(ctor).kind else {
        panic!("not a function");
    };
    function.instance_elements.as_ref().expect("a record")
}

/// The computed keys the record of `ctor` holds, as strings.
fn recorded_keys(vm: &Vm, ctor: ObjectId) -> Vec<String> {
    let key = |key: &PropertyKey| match key {
        PropertyKey::String(id) => vm.get_string(*id),
        PropertyKey::Symbol(_) => "symbol".to_string(),
    };
    record(vm, ctor).computed_keys.iter().map(key).collect()
}

/// The constructor alone keeps its record: the key, and an initializer that
/// can be called.
#[test]
fn the_record_survives_a_collection() {
    let mut vm = Vm::new();
    let ctor = constructor(
        &mut vm,
        "globalThis.C = (function () { let n = 0; class C { [++n] = 7; } return C; })();",
    );
    vm.inner.collect_garbage();
    assert_eq!(recorded_keys(&vm, ctor), ["1"]);
    let initializer = record(&vm, ctor).initializer.expect("an initializer");
    let receiver = constructor(&mut vm, "globalThis.o = {}; o;");
    let key = JsValue::String(vm.inner.strings.intern("1"));
    vm.inner
        .call(initializer, JsValue::Object(receiver), &[key])
        .unwrap();
    assert_eq!(text(&mut vm, "JSON.stringify(o);"), "{\"1\":7}");
}

/// The key is evaluated with the class (ECMA-262 §15.7.10 step 1), before any
/// instance is made.
#[test]
fn the_record_holds_the_key_before_the_first_construction() {
    for class in ["class C { [++n] = 1; }", "class C { [++n]; }"] {
        let mut vm = Vm::new();
        let ctor = constructor(&mut vm, &format!("globalThis.n = 0; {class} C;"));
        assert_eq!(text(&mut vm, "'' + n;"), "1");
        assert_eq!(recorded_keys(&vm, ctor), ["1"]);
    }
}

/// The constructor, its record and the initializer's captured class name form
/// a cycle, which a collection frees.
#[test]
fn a_dropped_class_is_collected_with_its_initializer() {
    let mut vm = Vm::new();
    let ctor = constructor(
        &mut vm,
        "(function () { class D { ['k' + 1] = D; } return D; })();",
    );
    let initializer = record(&vm, ctor).initializer.expect("an initializer");
    // The value of the script that made the class no longer holds it.
    vm.eval("0;").unwrap();
    vm.inner.collect_garbage();
    for id in [ctor, initializer] {
        assert!(vm.inner.objects[id.0 as usize].is_none(), "{id:?} is kept");
    }
}

/// The receiver and the fields already defined are reachable only through the
/// construction in progress.
#[test]
fn the_instance_survives_a_collection_in_an_initializer() {
    let mut vm = Vm::new();
    install_arm_gc(&mut vm);
    let out = text(
        &mut vm,
        "const junk = () => { __armGc(); const a = []; \
           for (let i = 0; i < 64; i++) a.push({ v: 'junk' }); return a.length; }; \
         class C { a = { v: 1 }; b = junk(); ['c' + 1] = { v: junk() }; d = { v: 4 }; } \
         const c = new C; \
         [c instanceof C, c.a.v, c.b, c.c1.v, c.d.v, Object.keys(c).join('-')].join();",
    );
    assert_eq!(out, "true,1,64,64,4,a-b-c1-d");
}

/// Place one collection at each allocation of `new B` in turn: the instance,
/// the rest array of the constructor, the parent's frame.
#[test]
fn a_derived_instance_survives_a_collection_at_each_allocation() {
    for class in [
        "globalThis.B = class extends A { x = 1; };",
        "globalThis.B = class extends A { x = 1; constructor(...rest) { super(...rest); } };",
    ] {
        for k in 1..=4 {
            let mut vm = Vm::new();
            vm.eval(&format!("globalThis.A = class {{}}; {class}"))
                .unwrap();
            arm_gc_at_alloc(&mut vm, k);
            vm.eval("globalThis.b = new B;").unwrap();
            if k <= 2 {
                assert!(armed_gc_fired(&vm, k), "no collection at {k}: {class}");
            }
            let out = text(
                &mut vm,
                "[b instanceof B, b instanceof A, Array.isArray(b), b.x].join();",
            );
            assert_eq!(out, "true,true,false,1", "collection at {k}: {class}");
        }
    }
}

/// A class kept only by its constructor.
#[test]
fn a_class_constructs_with_its_fields_after_a_collection() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.C = (function () { let n = 0, v = { m: 'kept' }; \
           class C { [++n] = v; } return C; })();",
    )
    .unwrap();
    vm.inner.collect_garbage();
    let out = text(
        &mut vm,
        "for (let i = 0; i < 64; i++) ({ i }); const c = new C; Object.keys(c).join() + ':' + c[1].m;",
    );
    assert_eq!(out, "1:kept");
}
