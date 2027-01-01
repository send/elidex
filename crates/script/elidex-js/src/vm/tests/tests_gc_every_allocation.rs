//! The test mode that runs the collector before every allocation and never
//! uses an object id again: what it does, and that it is off by default.
//!
//! The controls here set the mode on one VM themselves, so they do not depend
//! on `ELIDEX_GC_EVERY_ALLOCATION`.

use std::ffi::OsStr;
use std::panic::{catch_unwind, AssertUnwindSafe};

use super::super::ic::{ICHolder, LayoutId, PropertyIC};
use super::super::inner::{gc_every_allocation_from, GC_EVERY_ALLOCATION_VAR};
use super::super::ops_property::{walk_property, HolderAnswer};
use super::super::shape::ROOT_SHAPE;
use super::super::value::{
    FuncId, JsValue, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, VmError,
};
use super::super::Vm;
use super::collect_before_every_allocation;

fn ordinary(prototype: Option<ObjectId>) -> Object {
    Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(ROOT_SHAPE),
        prototype,
        extensible: true,
    }
}

fn alloc(vm: &mut Vm) -> ObjectId {
    vm.inner.alloc_object(ordinary(None))
}

/// An id whose place in the object table is empty. Call with the mode off.
fn freed(vm: &mut Vm) -> ObjectId {
    let id = alloc(vm);
    vm.inner.objects[id.0 as usize] = None;
    id
}

#[test]
#[should_panic(expected = "empty place")]
fn reading_an_unrooted_object_after_an_allocation_panics() {
    let mut vm = Vm::new();
    collect_before_every_allocation(&mut vm);
    let id = alloc(&mut vm);
    alloc(&mut vm);
    let _ = vm.inner.live_object(id);
}

#[test]
fn a_rooted_object_stays_through_an_allocation() {
    let mut vm = Vm::new();
    collect_before_every_allocation(&mut vm);
    let id = alloc(&mut vm);
    let mut scope = vm.inner.push_stack_scope();
    scope.stack.push(JsValue::Object(id));
    scope.alloc_object(ordinary(None));
    assert!(scope.is_live(id));
    let object = scope.live_object(id).expect("rooted");
    assert!(matches!(object.kind, ObjectKind::Ordinary));
}

#[test]
#[should_panic(expected = "a marked id has no object")]
fn collecting_with_a_freed_id_on_the_stack_panics() {
    let mut vm = Vm::new();
    collect_before_every_allocation(&mut vm);
    let id = alloc(&mut vm);
    alloc(&mut vm);
    let mut scope = vm.inner.push_stack_scope();
    scope.stack.push(JsValue::Object(id));
    scope.alloc_object(ordinary(None));
}

#[test]
fn the_mode_does_not_use_an_id_again() {
    let mut vm = Vm::new();
    vm.inner.gc_every_allocation = false;
    vm.inner.collect_garbage();
    vm.inner.free_objects.clear();
    let first = alloc(&mut vm);
    vm.inner.collect_garbage();
    assert_eq!(alloc(&mut vm), first, "without the mode the id comes back");

    collect_before_every_allocation(&mut vm);
    let first = alloc(&mut vm);
    let second = alloc(&mut vm);
    assert!(!vm.inner.is_live(first));
    assert_ne!(second, first);
}

/// One read of the object table, given an id whose place is empty: the setup
/// runs with the mode off, then the mode is set to `every` for the read.
type Read = fn(&mut Vm, bool) -> String;

fn set_mode(vm: &mut Vm, every: bool) {
    vm.inner.gc_every_allocation = every;
}

/// A compiled function with a property cache place, which is set to `ic`.
fn function_with_ic(vm: &mut Vm, ic: PropertyIC) -> FuncId {
    let JsValue::Object(function) = vm.eval("(function (o) { return o.x; })").unwrap() else {
        panic!("expected a function")
    };
    let ObjectKind::Function(function) = &vm.inner.get_object(function).kind else {
        panic!("expected a function")
    };
    let func_id = function.func_id;
    vm.inner.compiled_functions[func_id.0 as usize].ic_slots[0] = Some(ic);
    func_id
}

fn own_ic() -> PropertyIC {
    PropertyIC {
        receiver_layout: LayoutId::Shape(ROOT_SHAPE),
        slot: 0,
        holder: ICHolder::Own,
    }
}

/// A key whose lookup reads no typed array index first.
fn symbol_key(vm: &mut Vm) -> PropertyKey {
    PropertyKey::Symbol(vm.inner.alloc_symbol(None))
}

fn read_typeof(vm: &mut Vm, every: bool) -> String {
    let id = freed(vm);
    set_mode(vm, every);
    let answer = super::super::coerce::typeof_str(&vm.inner, JsValue::Object(id));
    vm.inner.strings.get_utf8(answer)
}

fn read_ic_receiver(vm: &mut Vm, every: bool) -> String {
    let func_id = function_with_ic(vm, own_ic());
    let id = freed(vm);
    set_mode(vm, every);
    format!("{}", vm.inner.ic_guard(func_id, 0, id).is_some())
}

fn read_ic_prototype(vm: &mut Vm, every: bool) -> String {
    let proto_id = freed(vm);
    let holder = ICHolder::Proto {
        proto_layout: LayoutId::Shape(ROOT_SHAPE),
        proto_id,
    };
    let func_id = function_with_ic(vm, PropertyIC { holder, ..own_ic() });
    // `function_with_ic` allocates, and without reuse the id stays freed.
    vm.inner.objects[proto_id.0 as usize] = None;
    let receiver = vm.inner.alloc_object(ordinary(Some(proto_id)));
    vm.inner.objects[proto_id.0 as usize] = None;
    set_mode(vm, every);
    format!("{}", vm.inner.ic_guard(func_id, 0, receiver).is_some())
}

fn read_ic_global(vm: &mut Vm, every: bool) -> String {
    let func_id = function_with_ic(vm, own_ic());
    vm.inner.objects[vm.inner.global_object.0 as usize] = None;
    set_mode(vm, every);
    format!("{}", vm.inner.ic_global_data(func_id, 0).is_some())
}

fn read_call_args(vm: &mut Vm, every: bool) -> String {
    let id = freed(vm);
    set_mode(vm, every);
    vm.inner.stack.push(JsValue::Object(id));
    format!("{}", vm.inner.lay_out_call_args().is_err())
}

fn read_own_data(vm: &mut Vm, every: bool) -> String {
    let name = vm.inner.strings.intern("x");
    let id = freed(vm);
    set_mode(vm, every);
    format!("{:?}", vm.inner.own_data(id, name))
}

#[cfg(feature = "engine")]
fn read_typed_index(vm: &mut Vm, every: bool) -> String {
    let key = PropertyKey::String(vm.inner.strings.intern("0"));
    let id = freed(vm);
    set_mode(vm, every);
    format!("{}", vm.inner.typed_index(id, key).is_none())
}

fn read_walk(vm: &mut Vm, every: bool) -> String {
    let key = symbol_key(vm);
    let id = freed(vm);
    set_mode(vm, every);
    let found = walk_property(
        &vm.inner,
        id,
        key,
        |_| (),
        |_, _| Ok::<_, VmError>(HolderAnswer::Absent),
    );
    format!("{}", found.unwrap().is_none())
}

fn read_set_prop_ic(vm: &mut Vm, every: bool) -> String {
    let key = symbol_key(vm);
    let id = freed(vm);
    set_mode(vm, every);
    format!("{}", vm.inner.collect_set_prop_ic(id, key).is_none())
}

fn read_call_ic(vm: &mut Vm, every: bool) -> String {
    let id = freed(vm);
    set_mode(vm, every);
    format!("{}", vm.inner.collect_call_ic(id).is_none())
}

fn read_inherited_start(vm: &mut Vm, every: bool) -> String {
    let key = symbol_key(vm);
    let id = freed(vm);
    set_mode(vm, every);
    let found = super::super::property_lookup::find_inherited_property(&mut vm.inner, id, key);
    format!("{}", found.is_ok())
}

fn read_inherited_holder(vm: &mut Vm, every: bool) -> String {
    let key = symbol_key(vm);
    let proto = freed(vm);
    let id = vm.inner.alloc_object(ordinary(Some(proto)));
    set_mode(vm, every);
    let found = super::super::property_lookup::find_inherited_property(&mut vm.inner, id, key);
    format!("{}", found.is_ok())
}

fn read_rejections(vm: &mut Vm, every: bool) -> String {
    let id = freed(vm);
    set_mode(vm, every);
    super::super::natives_promise::report_rejected_promises(&mut vm.inner, &[id]);
    "skipped".to_owned()
}

fn read_timer_callback(vm: &mut Vm, every: bool) -> String {
    let id = freed(vm);
    set_mode(vm, every);
    format!("{}", vm.inner.fire_current_timer(id, &[]).is_ok())
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or_default()
}

/// The reads that accept an empty place, each with its answer without the
/// mode. `None` is a read whose call panics on the place before it gets there.
const READS: &[(&str, Read, Option<&str>)] = &[
    ("typeof_str", read_typeof, Some("object")),
    ("ic_guard receiver", read_ic_receiver, Some("false")),
    ("ic_guard prototype", read_ic_prototype, Some("false")),
    ("ic_global_data", read_ic_global, Some("false")),
    ("lay_out_call_args", read_call_args, Some("true")),
    ("own_data", read_own_data, Some("None")),
    #[cfg(feature = "engine")]
    ("typed_index", read_typed_index, Some("true")),
    ("walk_property", read_walk, Some("true")),
    ("collect_set_prop_ic", read_set_prop_ic, None),
    ("collect_call_ic", read_call_ic, Some("true")),
    (
        "find_inherited_property start",
        read_inherited_start,
        Some("true"),
    ),
    // With `engine`, the window check before this read takes the object first.
    (
        "find_inherited_property holder",
        read_inherited_holder,
        if cfg!(feature = "engine") {
            None
        } else {
            Some("true")
        },
    ),
    ("report_rejected_promises", read_rejections, Some("skipped")),
    ("fire_current_timer", read_timer_callback, Some("true")),
];

#[test]
fn each_read_of_an_empty_place_panics_in_the_mode_only() {
    for &(name, read, without) in READS {
        let run = |every| {
            let mut vm = Vm::new();
            vm.inner.gc_every_allocation = false;
            catch_unwind(AssertUnwindSafe(|| read(&mut vm, every)))
        };
        match (run(false), without) {
            (Ok(answer), Some(expected)) => assert_eq!(answer, expected, "{name}"),
            (Err(payload), None) => {
                let message = panic_message(&*payload);
                assert!(message.contains("already freed"), "{name}: {message}");
            }
            (result, _) => panic!("{name} without the mode: {:?}", result.ok()),
        }
        let payload = run(true).expect_err(name);
        let message = panic_message(&*payload);
        let expected = without.map_or("already freed", |_| "empty place");
        assert!(message.contains(expected), "{name}: {message}");
    }
}

const SCRIPT: &str = "
    var out = [];
    var counter = (function () { var n = 0; return function () { n += 1; return n; }; })();
    counter();
    out.push(counter());
    function* gen() { var a = { v: 1 }; yield a.v; var b = [a, { v: 2 }]; yield b[1].v; }
    var g = gen();
    out.push(g.next().value);
    out.push(g.next().value);
    var kept = { v: 3 };
    var seen = new WeakSet();
    seen.add(kept);
    seen.add({});
    var map = new WeakMap();
    map.set(kept, { w: 5 });
    map.set({}, { w: 6 });
    class A { constructor() { this.x = 6; } get y() { return this.x + 1; } }
    class B extends A {}
    out.push(new B().y);
    out.push(map.get(kept).w);
    var literal = { list: [1, [2, { z: 8 }]] };
    out.push(literal.list[1][1].z);
    var settled = 0;
    Promise.resolve({ p: 9 }).then(function (o) { settled = o.p; });
";

const LATER: &str = "[out.join(), settled, seen.has(kept), map.get(kept).w].join(';');";

const EXPECTED: &str = "2,1,2,7,5,8;9;true;5";

fn run_script(vm: &mut Vm) {
    vm.eval(SCRIPT).unwrap();
    let JsValue::String(answer) = vm.eval(LATER).unwrap() else {
        panic!("expected a string")
    };
    assert_eq!(vm.get_string(answer), EXPECTED);
}

#[test]
fn a_script_gives_its_values_in_the_mode() {
    let mut vm = Vm::new();
    collect_before_every_allocation(&mut vm);
    run_script(&mut vm);
}

#[test]
fn without_the_mode_the_script_collects_only_at_the_threshold() {
    let mut vm = Vm::new();
    let from_environment =
        gc_every_allocation_from(std::env::var_os(GC_EVERY_ALLOCATION_VAR).as_deref());
    assert_eq!(vm.inner.gc_every_allocation, from_environment);
    vm.inner.gc_every_allocation = false;
    // A collection sets the threshold from the live count, so a threshold that
    // stays out of reach says that none ran.
    vm.inner.gc_threshold = usize::MAX;
    run_script(&mut vm);
    assert_eq!(vm.inner.gc_threshold, usize::MAX);

    collect_before_every_allocation(&mut vm);
    alloc(&mut vm);
    assert_ne!(vm.inner.gc_threshold, usize::MAX);
}

#[test]
fn the_mode_is_off_unless_the_variable_is_set() {
    assert!(!gc_every_allocation_from(None));
    assert!(gc_every_allocation_from(Some(OsStr::new("1"))));
    assert!(gc_every_allocation_from(Some(OsStr::new(""))));
}
