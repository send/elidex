//! Collections while a class with instance fields is alive, constructing or
//! dropped: what the constructor's instance-elements record keeps, and what
//! the initializers' frame keeps.

use super::super::value::JsValue;
use super::super::Vm;
use super::helpers::{arm_gc_at_alloc, armed_gc_fired};
use super::tests_eval_result_root_gc::install_arm_gc;

fn text(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source) {
        Ok(JsValue::String(id)) => vm.get_string(id),
        other => panic!("{other:?}: {source}"),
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
