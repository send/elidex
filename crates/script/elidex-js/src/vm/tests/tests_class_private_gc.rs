//! Collections and the private elements of objects (ECMA-262 §6.2.10
//! PrivateElement, §6.2.12 Private Names): an element keeps its name and value
//! alive as long as its object is, and no longer.

use super::super::private_elements::{PrivateElement, PrivateElements};
use super::super::value::{FuncId, JsValue, Object, ObjectId, ObjectKind, PropertyStorage};
use super::super::{shape, Vm};
use super::helpers::{arm_gc_at_alloc, armed_gc_fired};
use crate::bytecode::opcode::Op;

fn object(vm: &mut Vm, source: &str) -> ObjectId {
    match vm.eval(source) {
        Ok(JsValue::Object(id)) => id,
        other => panic!("{other:?}: {source}"),
    }
}

fn text(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source) {
        Ok(JsValue::String(id)) => vm.get_string(id),
        other => panic!("{other:?}: {source}"),
    }
}

fn number(vm: &mut Vm, source: &str) -> f64 {
    match vm.eval(source) {
        Ok(JsValue::Number(n)) => n,
        other => panic!("{other:?}: {source}"),
    }
}

/// The keys and values of the elements of `obj`.
fn elements(vm: &Vm, obj: ObjectId) -> Vec<(ObjectId, JsValue)> {
    vm.inner
        .private_elements
        .get(obj.0 as usize)
        .and_then(Option::as_deref)
        .map_or_else(Vec::new, PrivateElements::entries)
}

fn alive(vm: &Vm, id: ObjectId) -> bool {
    vm.inner.objects[id.0 as usize].is_some()
}

fn value_object(value: JsValue) -> ObjectId {
    match value {
        JsValue::Object(id) => id,
        other => panic!("not an object: {other:?}"),
    }
}

/// Drop the value of the last script, then collect.
fn collect(vm: &mut Vm) {
    vm.eval("0;").unwrap();
    vm.inner.collect_garbage();
}

/// Add `#x` to a plain `o` and keep nothing but `o`: no class and no function
/// that names `#x`.
const ELEMENT_ON_PLAIN_OBJECT: &str = "globalThis.o = {}; \
    (function () { \
        class B { constructor(o) { return o } } \
        class D extends B { #x = { tag: 'v' }; } \
        new D(o); \
    })(); \
    o;";

#[test]
fn name_kept_by_an_element() {
    let mut vm = Vm::new();
    let o = object(&mut vm, ELEMENT_ON_PLAIN_OBJECT);
    let before = elements(&vm, o);
    let [(name, _)] = before[..] else {
        panic!("one element: {before:?}");
    };
    collect(&mut vm);
    assert!(alive(&vm, name));
    assert!(matches!(
        vm.inner.get_object(name).kind,
        ObjectKind::PrivateName { .. }
    ));
    assert_eq!(elements(&vm, o), before);
}

/// A freed object's slot is empty when its id is used again.
#[test]
fn reused_id_is_clean() {
    let mut vm = Vm::new();
    vm.eval("globalThis.C = class { #x = 1; static has(o) { return #x in o } };")
        .unwrap();
    let instance = object(&mut vm, "new C;");
    assert_eq!(elements(&vm, instance).len(), 1);
    collect(&mut vm);
    assert!(!alive(&vm, instance));

    // Allocate until the id comes back, each object rooted on the stack.
    let base = vm.inner.stack.len();
    let reused = (0..100_000).any(|_| {
        let id = vm.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: None,
            extensible: true,
        });
        vm.inner.stack.push(JsValue::Object(id));
        id == instance
    });
    assert!(reused, "the id was not used again");
    vm.set_global("reused", JsValue::Object(instance));
    vm.inner.stack.truncate(base);
    assert_eq!(elements(&vm, instance), []);
    assert_eq!(text(&mut vm, "'' + C.has(reused);"), "false");
}

#[test]
fn value_only_reachable_through_a_field() {
    let mut vm = Vm::new();
    let o = object(
        &mut vm,
        "globalThis.o = new (class { #x; constructor() { this.#x = {} } }); o;",
    );
    let [(_, value)] = elements(&vm, o)[..] else {
        panic!("one element");
    };
    collect(&mut vm);
    assert!(alive(&vm, value_object(value)));
}

/// a -> `#n` -> b -> `#n` -> c: the values of a value are marked too.
#[test]
fn chain_of_private_values() {
    let mut vm = Vm::new();
    let a = object(
        &mut vm,
        "globalThis.a = (function () { \
             class N { #n; set(v) { this.#n = v } } \
             const a = new N, b = new N, c = new N; \
             a.set(b); b.set(c); c.set({}); \
             return a; \
         })();",
    );
    let mut chain = vec![a];
    for _ in 0..3 {
        let [(_, value)] = elements(&vm, *chain.last().unwrap())[..] else {
            panic!("one element");
        };
        chain.push(value_object(value));
    }
    collect(&mut vm);
    for id in chain {
        assert!(alive(&vm, id), "{id:?} was freed");
    }
}

/// A cycle of class, closure, name and a static element that holds the class.
#[test]
fn dropped_class_is_freed() {
    let mut vm = Vm::new();
    let class = object(
        &mut vm,
        "(function () { \
             class C { static #self = C; static read() { return C.#self } } \
             return C; \
         })();",
    );
    let [(name, value)] = elements(&vm, class)[..] else {
        panic!("one element");
    };
    assert_eq!(value, JsValue::Object(class));
    collect(&mut vm);
    assert!(!alive(&vm, class));
    assert!(!alive(&vm, name));
    assert_eq!(elements(&vm, class), []);
}

/// The receiver and the name of a write that is suspended at its value are
/// part of the saved stack.
#[test]
fn generator_suspended_on_a_write() {
    let mut vm = Vm::new();
    vm.eval(
        "class G { #x = 0; *g() { this.#x = yield; return this.#x } } \
         globalThis.it = new G().g(); it.next();",
    )
    .unwrap();
    collect(&mut vm);
    assert_eq!(number(&mut vm, "it.next(42).value;"), 42.0);
}

/// The same with a receiver that only the saved stack holds: no `this` and no
/// variable of the suspended frame leads to it.
#[test]
fn receiver_only_on_the_saved_stack() {
    let mut vm = Vm::new();
    vm.eval(
        "class G { #x = 0; static *g() { new G().#x = yield } } \
         globalThis.it = G.g(); it.next();",
    )
    .unwrap();
    let holders: Vec<_> = (0..vm.inner.objects.len())
        .map(|index| ObjectId(u32::try_from(index).unwrap()))
        .filter(|&id| !elements(&vm, id).is_empty())
        .collect();
    let [receiver] = holders[..] else {
        panic!("one object with an element: {holders:?}");
    };
    collect(&mut vm);
    assert!(alive(&vm, receiver));
    vm.eval("it.next(42);").unwrap();
    let [(_, value)] = elements(&vm, receiver)[..] else {
        panic!("one element");
    };
    assert_eq!(value, JsValue::Number(42.0));
}

#[test]
fn async_method_suspended_on_a_write() {
    let mut vm = Vm::new();
    vm.eval(
        "class A { #x = 0; async f(p) { this.#x = await p; globalThis.out = this.#x } } \
         new A().f(new Promise(resolve => { globalThis.resolve = resolve }));",
    )
    .unwrap();
    collect(&mut vm);
    vm.eval("resolve(5);").unwrap();
    assert_eq!(number(&mut vm, "out;"), 5.0);
}

/// Place one collection at each allocation of evaluating a class and
/// constructing it in turn.
#[test]
fn collect_while_constructing() {
    for k in 1..=12 {
        let mut vm = Vm::new();
        arm_gc_at_alloc(&mut vm, k);
        vm.eval(
            "globalThis.C = class { \
                 #a = { v: 1 }; #b = 2; static read(o) { return [o.#a.v, o.#b].join() } \
             }; \
             globalThis.o = new C;",
        )
        .unwrap();
        if k <= 4 {
            assert!(armed_gc_fired(&vm, k), "no collection at {k}");
        }
        assert_eq!(text(&mut vm, "C.read(o);"), "1,2", "collection at {k}");
    }
}

#[test]
fn elements_are_charged() {
    let mut vm = Vm::new();
    let donor = object(&mut vm, ELEMENT_ON_PLAIN_OBJECT);
    let [(name, _)] = elements(&vm, donor)[..] else {
        panic!("one element");
    };
    let target = object(&mut vm, "({});");
    // The op alone: it allocates no object.
    let base = vm.inner.stack.len();
    for operand in [
        JsValue::Object(target),
        JsValue::Object(name),
        JsValue::Number(1.0),
    ] {
        vm.inner.stack.push(operand);
    }
    let before = vm.inner.gc_bytes_since_last;
    vm.inner
        .op_private(Op::DefinePrivateField, FuncId(0))
        .unwrap();
    assert_eq!(
        vm.inner.gc_bytes_since_last - before,
        std::mem::size_of::<PrivateElement>()
    );
    vm.inner.stack.truncate(base);
}
