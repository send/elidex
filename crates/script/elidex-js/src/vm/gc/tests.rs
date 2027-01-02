//! Unit tests for the tracing mark-and-sweep GC.
//!
//! Extracted from `vm/gc.rs` to keep that file under the project's
//! 1000-line convention.  Tests live as a child module of
//! [`super`] (declared via `#[cfg(test)] mod tests;` in
//! `vm/gc/mod.rs`), so `super::super::*` resolves to `crate::vm`
//! and the helpers below can reach `gc::collect_garbage` and the
//! surrounding object/upvalue machinery without re-export plumbing.

#![cfg(test)]

use super::super::coroutine_types::{FrameCompletion, GeneratorStatus, SuspendedFrame};
use super::super::frame::{CallFrame, FrameThisEnv, HandlerEntry, Upvalue, UpvalueState};
use super::super::shape;
use super::super::tests::forged_frame;
use super::super::value::{
    CallMode, FunctionObject, GeneratorState, JsValue, Object, ObjectId, ObjectKind, Property,
    PropertyStorage, UpvalueId,
};
use super::super::Vm;

/// Helper: create a VM and return mutable access to inner.
fn test_vm() -> Vm {
    Vm::new()
}

/// Helper: create an ordinary Object with a given prototype.
fn ordinary(proto: Option<super::super::value::ObjectId>) -> Object {
    Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    }
}

// ── Basic correctness ─────────────────────────────────

#[test]
fn gc_collects_unreachable_object() {
    let mut vm = test_vm();
    let id = vm.inner.alloc_object(ordinary(None));
    // Object is not referenced by any root.
    vm.inner.gc_enabled = true;
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[id.0 as usize].is_none());
}

#[test]
fn gc_retains_reachable_from_stack() {
    let mut vm = test_vm();
    let id = vm.inner.alloc_object(ordinary(None));
    vm.inner.stack.push(JsValue::Object(id));
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[id.0 as usize].is_some());
    vm.inner.stack.pop();
}

#[test]
fn gc_retains_reachable_from_global() {
    let mut vm = test_vm();
    let id = vm.inner.alloc_object(ordinary(None));
    vm.set_global("test_global", JsValue::Object(id));
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[id.0 as usize].is_some());
}

#[test]
fn gc_traces_prototype_chain() {
    let mut vm = test_vm();
    let parent = vm.inner.alloc_object(ordinary(None));
    let child = vm.inner.alloc_object(ordinary(Some(parent)));
    // Root the child only.
    vm.inner.stack.push(JsValue::Object(child));
    vm.inner.collect_garbage();
    assert!(
        vm.inner.objects[parent.0 as usize].is_some(),
        "parent should survive via prototype chain"
    );
    assert!(vm.inner.objects[child.0 as usize].is_some());
    vm.inner.stack.pop();
}

/// The `DOMRectReadOnly` / `DOMRect` prototypes must survive GC even
/// after their global constructors are deleted, because `VmInner`
/// retains their `ObjectId`s for host-side allocation.  Without a
/// proto-root entry the only strong path is the (deletable) global →
/// ctor → `.prototype`, so deleting the globals would leave a dangling
/// id; this guards that the prototypes are in the proto-root set.
#[cfg(feature = "engine")]
#[test]
fn gc_roots_dom_rect_prototypes_after_global_deletion() {
    let mut vm = test_vm();
    let ro = vm.inner.dom_rect_readonly_prototype.expect("ro proto set");
    let rw = vm.inner.dom_rect_prototype.expect("rw proto set");
    // Sever the only JS-reachable path to the proto↔ctor cycle.
    vm.eval("delete globalThis.DOMRect; delete globalThis.DOMRectReadOnly;")
        .unwrap();
    vm.inner.gc_enabled = true;
    vm.inner.collect_garbage();
    assert!(
        vm.inner.objects[ro.0 as usize].is_some(),
        "DOMRectReadOnly.prototype must survive GC via proto-roots"
    );
    assert!(
        vm.inner.objects[rw.0 as usize].is_some(),
        "DOMRect.prototype must survive GC via proto-roots"
    );
}

#[test]
fn gc_collects_unreachable_upvalue() {
    let mut vm = test_vm();
    let obj = vm.inner.alloc_object(ordinary(None));
    let uv_id = vm.inner.alloc_upvalue(Upvalue {
        state: UpvalueState::Closed(JsValue::Object(obj)),
    });
    // Neither the upvalue nor the object is rooted.
    let _ = uv_id;
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[obj.0 as usize].is_none());
}

// ── Object graph traversal ────────────────────────────

#[test]
fn gc_traces_array_elements() {
    let mut vm = test_vm();
    let elem = vm.inner.alloc_object(ordinary(None));
    let arr = vm.inner.create_array_object(vec![JsValue::Object(elem)]);
    vm.inner.stack.push(JsValue::Object(arr));
    vm.inner.collect_garbage();
    assert!(
        vm.inner.objects[elem.0 as usize].is_some(),
        "element should survive via array"
    );
    vm.inner.stack.pop();
}

#[test]
fn gc_traces_function_upvalues() {
    let mut vm = test_vm();
    let captured = vm.inner.alloc_object(ordinary(None));
    let uv_id = vm.inner.alloc_upvalue(Upvalue {
        state: UpvalueState::Closed(JsValue::Object(captured)),
    });
    let func_id = vm
        .inner
        .register_function(crate::bytecode::compiled::CompiledFunction::new());
    let func = vm.inner.alloc_object(Object {
        kind: ObjectKind::Function(FunctionObject {
            func_id,
            upvalue_ids: vec![uv_id].into(),
            this_mode: super::super::value::ThisMode::Strict,
            this_env: None,
            instance_elements: None,
        }),
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: None,
        extensible: true,
    });
    vm.inner.stack.push(JsValue::Object(func));
    vm.inner.collect_garbage();
    assert!(
        vm.inner.objects[captured.0 as usize].is_some(),
        "captured object should survive via upvalue"
    );
    vm.inner.stack.pop();
}

#[test]
fn gc_traces_bound_function() {
    let mut vm = test_vm();
    let target = vm.inner.alloc_object(ordinary(None));
    let arg_obj = vm.inner.alloc_object(ordinary(None));
    let bound = vm.inner.alloc_object(Object {
        kind: ObjectKind::BoundFunction {
            target,
            bound_this: JsValue::Undefined,
            bound_args: vec![JsValue::Object(arg_obj)],
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: None,
        extensible: true,
    });
    vm.inner.stack.push(JsValue::Object(bound));
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[target.0 as usize].is_some());
    assert!(vm.inner.objects[arg_obj.0 as usize].is_some());
    vm.inner.stack.pop();
}

#[test]
fn gc_traces_accessor_property() {
    let mut vm = test_vm();
    let getter = vm.inner.alloc_object(ordinary(None));
    let setter = vm.inner.alloc_object(ordinary(None));
    let key = super::super::value::PropertyKey::String(vm.inner.strings.intern("x"));
    let accessors = Property::accessor(Some(getter), Some(setter), true);
    let obj = vm.inner.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::Dictionary(allocator_api2::boxed::Box::new(
            [(key, accessors)].into_iter().collect(),
        )),
        prototype: None,
        extensible: true,
    });
    vm.inner.stack.push(JsValue::Object(obj));
    vm.inner.collect_garbage();
    assert!(
        vm.inner.objects[getter.0 as usize].is_some(),
        "getter should survive via accessor"
    );
    assert!(vm.inner.objects[setter.0 as usize].is_some());
    vm.inner.stack.pop();
}

// ── Sweep + free list ─────────────────────────────────

#[test]
fn gc_free_list_reuse() {
    let mut vm = test_vm();
    let id1 = vm.inner.alloc_object(ordinary(None));
    let idx = id1.0;
    // Not rooted → will be collected.
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[idx as usize].is_none());
    // Allocate again — should reuse the freed slot.
    let id2 = vm.inner.alloc_object(ordinary(None));
    assert_eq!(id2.0, idx, "freed slot should be reused");
}

#[test]
fn gc_preserves_already_free_slots() {
    let mut vm = test_vm();
    let _initial_free = vm.inner.free_objects.len();
    // Manually free a slot.
    let id = vm.inner.alloc_object(ordinary(None));
    vm.inner.objects[id.0 as usize] = None;
    vm.inner.collect_garbage();
    // The manually freed slot + any other free slots should be on the free list.
    assert!(vm.inner.free_objects.contains(&id.0));
}

// ── IC invalidation ───────────────────────────────────

#[test]
fn gc_invalidates_call_ic() {
    use crate::bytecode::compiled::CompiledFunction;

    let mut vm = test_vm();
    let callee = vm.inner.alloc_object(ordinary(None));
    // Ensure at least one compiled function exists.
    if vm.inner.compiled_functions.is_empty() {
        vm.inner.compiled_functions.push(CompiledFunction::new());
    }
    // Set up a call IC referencing the callee (not rooted).
    let cf = vm
        .inner
        .compiled_functions
        .first_mut()
        .expect("compiled_functions must not be empty");
    cf.call_ic_slots.push(Some(super::super::ic::CallIC {
        callee,
        func_id: super::super::value::FuncId(0),
        this_mode: super::super::value::ThisMode::Strict,
        upvalue_ids: std::sync::Arc::from([]),
        this_env: None,
    }));
    vm.inner.collect_garbage();
    // The callee was collected → IC should be invalidated.
    let cf = vm
        .inner
        .compiled_functions
        .first()
        .expect("compiled_functions must not be empty");
    let slot = cf
        .call_ic_slots
        .last()
        .expect("call_ic_slots must not be empty");
    assert!(
        slot.is_none(),
        "call IC should be invalidated after callee collected"
    );
}

#[test]
fn gc_invalidates_proto_ic() {
    use crate::bytecode::compiled::CompiledFunction;

    let mut vm = test_vm();
    let proto = vm.inner.alloc_object(ordinary(None));
    // Ensure at least one compiled function exists.
    if vm.inner.compiled_functions.is_empty() {
        vm.inner.compiled_functions.push(CompiledFunction::new());
    }
    let cf = vm
        .inner
        .compiled_functions
        .first_mut()
        .expect("compiled_functions must not be empty");
    cf.ic_slots.push(Some(super::super::ic::PropertyIC {
        receiver_layout: super::super::ic::LayoutId::Shape(shape::ROOT_SHAPE),
        slot: 0,
        holder: super::super::ic::ICHolder::Proto {
            proto_layout: super::super::ic::LayoutId::Shape(shape::ROOT_SHAPE),
            proto_id: proto,
        },
    }));
    vm.inner.collect_garbage();
    let cf = vm
        .inner
        .compiled_functions
        .first()
        .expect("compiled_functions must not be empty");
    let slot = cf.ic_slots.last().expect("ic_slots must not be empty");
    assert!(
        slot.is_none(),
        "proto IC should be invalidated after proto collected"
    );
}

// ── E2E ───────────────────────────────────────────────

#[test]
fn gc_heap_bounded_in_loop() {
    let mut vm = test_vm();
    // Exclude permanent intrinsics. Run past several automatic collections
    // so a VM that only collects at the first allocation fails this test.
    vm.inner.collect_garbage();
    let baseline = vm.inner.objects.len() - vm.inner.free_objects.len();
    // Allow one allocation interval and the loop's surviving binding.
    let interval = vm
        .inner
        .gc_threshold
        .div_ceil(super::super::VmInner::object_alloc_estimate());
    vm.inner.gc_enabled = true;
    let result = vm.eval(
        "var sum = 0; for (var i = 0; i < 10000; i++) { var obj = {x: i}; sum += obj.x; } sum;",
    );
    assert_eq!(result.unwrap(), JsValue::Number(49_995_000.0));
    let live = vm.inner.objects.iter().flatten().count();
    assert!(
        live <= baseline + interval + 1 && live < baseline + 10_000,
        "heap grew from {baseline} to {live} live objects (interval {interval})"
    );
}

#[test]
fn gc_correctness_under_stress() {
    let mut vm = test_vm();
    vm.inner.gc_threshold = 128;
    vm.inner.gc_enabled = true;
    let result = vm.eval(
        "
        function make(n) {
            if (n <= 0) return {val: 0};
            var child = make(n - 1);
            return {val: n, child: child};
        }
        var tree = make(20);
        var sum = 0;
        var node = tree;
        while (node !== undefined) {
            sum += node.val;
            node = node.child;
        }
        sum;
    ",
    );
    // 0 + 1 + 2 + ... + 20 = 210
    assert_eq!(result.unwrap(), JsValue::Number(210.0));
}

// ── Frame-root neutrality cells (R-0b) ────────────────
//
// Each cell builds a `CallFrame` with the shared `forged_frame` helper
// (`vm/tests/helpers.rs`) whose only reference to a fresh
// object is one handle field, runs a collection, and asks whether the object
// is still allocated.  Two residencies: a live frame on `VmInner::frames`,
// and a frame stored in a rooted `Generator`'s `SuspendedFrame`.  The
// negative controls clear the handle: the object must then be collected, so
// the cells can see a collection.

/// The frame handles under test (one per GC-relevant `CallFrame` field, with
/// `HandlerEntry::Finally` split by variant).
#[derive(Clone, Copy, Debug)]
enum Handle {
    This,
    UpvalueIds,
    LocalUpvalueIds,
    SharedUpvalues,
    ActualArgs,
    NewInstance,
    ModeConstruct,
    HomeClass,
    Generator,
    PendingReturn,
    PendingThrow,
    PendingNormal,
}

/// A `SuspendedFrame` holding `frame` and nothing else.
fn suspended(frame: CallFrame) -> SuspendedFrame {
    SuspendedFrame {
        frame,
        stack_slice: Vec::new(),
        upvalue_slots: Vec::new(),
    }
}

/// A `Generator` object holding `suspended`.
fn alloc_generator(vm: &mut Vm, suspended: Option<SuspendedFrame>) -> ObjectId {
    vm.inner.alloc_object(Object {
        kind: ObjectKind::Generator(Box::new(GeneratorState {
            status: GeneratorStatus::SuspendedYield,
            suspended,
            wrapper: None,
        })),
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: None,
        extensible: true,
    })
}

/// A closed upvalue holding `obj`.
fn closed_upvalue(vm: &mut Vm, obj: ObjectId) -> UpvalueId {
    vm.inner.alloc_upvalue(Upvalue {
        state: UpvalueState::Closed(JsValue::Object(obj)),
    })
}

/// A fresh object plus a frame whose only reference to it is `handle`
/// (set iff `place`).  For `Handle::Generator` the object is a generator.
fn frame_holding(vm: &mut Vm, handle: Handle, place: bool) -> (ObjectId, CallFrame) {
    let obj = if matches!(handle, Handle::Generator) {
        alloc_generator(vm, None)
    } else {
        vm.inner.alloc_object(ordinary(None))
    };
    let mut f = forged_frame(0, Vec::new());
    if place {
        match handle {
            Handle::This => f.this_env = FrameThisEnv::bound(JsValue::Object(obj)),
            Handle::UpvalueIds => {
                let uv = closed_upvalue(vm, obj);
                f.upvalue_ids = std::sync::Arc::from([uv]);
            }
            Handle::LocalUpvalueIds => {
                let uv = closed_upvalue(vm, obj);
                f.local_upvalue_ids = vec![uv];
            }
            Handle::SharedUpvalues => {
                let uv = closed_upvalue(vm, obj);
                f.shared_upvalues = vec![None, Some(uv)];
            }
            Handle::ActualArgs => f.actual_args = Some(vec![JsValue::Object(obj)]),
            Handle::NewInstance => f.new_instance = Some(obj),
            Handle::ModeConstruct => f.mode = CallMode::Construct { new_target: obj },
            Handle::HomeClass => f.home_class = Some(obj),
            Handle::Generator => f.generator = Some(obj),
            Handle::PendingReturn => {
                f.exception_handlers
                    .push(HandlerEntry::Finally(FrameCompletion::Return(
                        JsValue::Object(obj),
                    )));
            }
            Handle::PendingNormal => {
                f.exception_handlers
                    .push(HandlerEntry::Finally(FrameCompletion::Normal(
                        JsValue::Object(obj),
                    )));
            }
            Handle::PendingThrow => {
                f.exception_handlers
                    .push(HandlerEntry::Finally(FrameCompletion::Throw(
                        JsValue::Object(obj),
                        crate::vm::value::ThrowScript::UNSET,
                    )));
            }
        }
    }
    (obj, f)
}

/// Root `gen_id` through a global.
fn root_via_global(vm: &mut Vm, gen_id: ObjectId) {
    vm.set_global("frame_root_cell_generator", JsValue::Object(gen_id));
}

/// Collect and report whether `obj` is still allocated.
fn collect_and_alive(vm: &mut Vm, obj: ObjectId) -> bool {
    vm.inner.gc_enabled = true;
    vm.inner.collect_garbage();
    vm.inner.objects[obj.0 as usize].is_some()
}

/// Live residency: the frame is pushed on `VmInner::frames`.
fn live_frame_keeps(handle: Handle, place: bool) -> bool {
    let mut vm = test_vm();
    let (obj, f) = frame_holding(&mut vm, handle, place);
    vm.inner.frames.push(f);
    collect_and_alive(&mut vm, obj)
}

/// Suspended residency: the frame sits in a `Generator`'s `SuspendedFrame`,
/// the generator rooted through a global.
fn suspended_frame_keeps(handle: Handle, place: bool) -> bool {
    let mut vm = test_vm();
    let (obj, f) = frame_holding(&mut vm, handle, place);
    let gen_id = alloc_generator(&mut vm, Some(suspended(f)));
    root_via_global(&mut vm, gen_id);
    collect_and_alive(&mut vm, obj)
}

const LIVE_HANDLES: [Handle; 12] = [
    Handle::This,
    Handle::UpvalueIds,
    Handle::LocalUpvalueIds,
    Handle::SharedUpvalues,
    Handle::ActualArgs,
    Handle::NewInstance,
    Handle::ModeConstruct,
    Handle::HomeClass,
    Handle::Generator,
    Handle::PendingReturn,
    Handle::PendingThrow,
    // D-3: `Normal` is never stored by a writer; marked as the fail-safe.
    Handle::PendingNormal,
];

/// The suspended column: `Handle::Generator` is not in this list because that
/// row would build a *separate* generator; it is covered by its own test,
/// `suspended_frame_foreign_generator_is_rooted`.
const SUSPENDED_HANDLES: [Handle; 11] = [
    Handle::This,
    Handle::UpvalueIds,
    Handle::LocalUpvalueIds,
    Handle::SharedUpvalues,
    Handle::ActualArgs,
    Handle::NewInstance,
    Handle::ModeConstruct,
    Handle::HomeClass,
    Handle::PendingReturn,
    Handle::PendingThrow,
    // D-3: `Normal` is never stored by a writer; marked as the fail-safe.
    Handle::PendingNormal,
];

#[test]
fn live_frame_handles_survive_collection() {
    for h in LIVE_HANDLES {
        assert!(live_frame_keeps(h, true), "live frame {h:?} must be rooted");
    }
}

#[test]
fn live_frame_negative_control_collects() {
    for h in LIVE_HANDLES {
        assert!(
            !live_frame_keeps(h, false),
            "live frame {h:?} cleared: the object must be collected"
        );
    }
}

#[test]
fn suspended_frame_handles_survive_collection() {
    for h in SUSPENDED_HANDLES {
        assert!(
            suspended_frame_keeps(h, true),
            "suspended frame {h:?} must be rooted"
        );
    }
}

#[test]
fn suspended_frame_negative_control_collects() {
    for h in SUSPENDED_HANDLES {
        assert!(
            !suspended_frame_keeps(h, false),
            "suspended frame {h:?} cleared: the object must be collected"
        );
    }
}

/// Smoke check, not a neutrality cell: the suspended frame's `generator` is
/// its owner, which survives through the global whether or not the field is
/// marked.  Proves only that marking the owner from inside its own arm
/// neither panics nor loops.
#[test]
fn suspended_frame_owner_generator_smoke() {
    let mut vm = test_vm();
    let gen_id = alloc_generator(&mut vm, None);
    let mut f = forged_frame(0, Vec::new());
    f.generator = Some(gen_id);
    let ObjectKind::Generator(state) = &mut vm.inner.get_object_mut(gen_id).kind else {
        unreachable!("alloc_generator allocates a Generator");
    };
    state.suspended = Some(suspended(f));
    root_via_global(&mut vm, gen_id);
    assert!(collect_and_alive(&mut vm, gen_id));
}

/// D-2's fail-safe: a suspended frame whose `generator` is a *foreign*
/// generator (no writer produces this) still roots it.  Unlike the owner
/// smoke check, this cell can see `generator` marked in a suspended frame.
#[test]
fn suspended_frame_foreign_generator_is_rooted() {
    assert!(suspended_frame_keeps(Handle::Generator, true));
    assert!(
        !suspended_frame_keeps(Handle::Generator, false),
        "negative control: cleared field, the foreign generator is collected"
    );
}

/// D-2's rule for `upvalue_slots`: an id that the frame does not track (no
/// writer produces this) is still marked; observable through the object its
/// upvalue's `Closed` value holds.
fn upvalue_slots_keep(place: bool) -> bool {
    let mut vm = test_vm();
    let obj = vm.inner.alloc_object(ordinary(None));
    let uv = closed_upvalue(&mut vm, obj);
    let gen_id = alloc_generator(
        &mut vm,
        Some(SuspendedFrame {
            upvalue_slots: if place { vec![(uv, 0)] } else { Vec::new() },
            ..suspended(forged_frame(0, Vec::new()))
        }),
    );
    root_via_global(&mut vm, gen_id);
    collect_and_alive(&mut vm, obj)
}

#[test]
fn suspended_upvalue_slots_outside_local_ids_are_rooted() {
    assert!(upvalue_slots_keep(true));
    assert!(
        !upvalue_slots_keep(false),
        "negative control: id removed from upvalue_slots, the object is collected"
    );
}

/// Pins `SuspendedFrame`'s own `stack_slice` loop in the `Generator` arm of
/// `trace`; that loop stays outside `mark_frame` (plan §1 "Out").  Observable
/// through an ordinary object referenced only from the slice.
fn stack_slice_keeps(place: bool) -> bool {
    let mut vm = test_vm();
    let obj = vm.inner.alloc_object(ordinary(None));
    let gen_id = alloc_generator(
        &mut vm,
        Some(SuspendedFrame {
            stack_slice: if place {
                vec![JsValue::Object(obj)]
            } else {
                Vec::new()
            },
            ..suspended(forged_frame(0, Vec::new()))
        }),
    );
    root_via_global(&mut vm, gen_id);
    collect_and_alive(&mut vm, obj)
}

#[test]
fn suspended_stack_slice_is_rooted() {
    assert!(stack_slice_keeps(true));
    assert!(
        !stack_slice_keeps(false),
        "negative control: value removed from stack_slice, the object is collected"
    );
}

// ── Global object ─────────────────────────────────────

/// The global object is a root, and with it every value of a global name.
#[test]
fn gc_keeps_the_values_of_global_names() {
    let mut vm = test_vm();
    vm.eval("globalThis.kept = {n: 7};").unwrap();
    vm.inner.gc_enabled = true;
    vm.inner.collect_garbage();
    let global = vm.inner.global_object;
    assert!(vm.inner.objects[global.0 as usize].is_some());
    let result = vm
        .eval("Array.of(parseInt('3'), kept.n).join('|') === '3|7';")
        .unwrap();
    assert!(matches!(result, JsValue::Boolean(true)), "{result:?}");
}

/// Deleting the property drops the only path to its value.
#[test]
fn gc_collects_the_value_of_a_deleted_global() {
    let mut vm = test_vm();
    vm.eval("globalThis.only = {}; 0;").unwrap();
    let Some(JsValue::Object(id)) = vm.get_global("only") else {
        panic!("an object was stored");
    };
    assert!(collect_and_alive(&mut vm, id));
    vm.eval("delete globalThis.only;").unwrap();
    assert!(!collect_and_alive(&mut vm, id));
}

/// `associated_document` roots its object by itself, not only through the
/// wrapper cache.
#[cfg(feature = "engine")]
#[test]
fn associated_document_is_a_root() {
    let mut vm = test_vm();
    let id = vm.inner.alloc_object(ordinary(None));
    vm.inner.associated_document = Some(id);
    assert!(collect_and_alive(&mut vm, id));
    vm.inner.associated_document = None;
    assert!(!collect_and_alive(&mut vm, id));
}

/// Every field of `VmInner` that is one optional object id, with its value.
#[cfg(feature = "engine")]
fn single_object_fields(vm: &super::super::VmInner) -> Vec<(&'static str, Option<ObjectId>)> {
    macro_rules! read {
        ($($field:ident),* $(,)?) => { vec![$((stringify!($field), vm.$field)),*] };
    }
    let fields = read! {
        string_prototype, symbol_prototype, object_prototype, array_prototype, number_prototype,
        date_prototype, boolean_prototype, bigint_prototype, function_prototype,
        function_has_instance, regexp_prototype, regexp_constructor, regexp_exec, map_iterator_prototype,
        set_iterator_prototype,
        map_prototype, set_prototype, weak_map_prototype, weak_set_prototype,
        iterator_prototype, async_iterator_prototype, async_from_sync_prototype,
        array_iterator_prototype, string_iterator_prototype, regexp_iterator_prototype, html_element_constructor,
        object_constructor, promise_resolve, promise_then, promise_species, promise_constructor,
        promise_prototype, generator_prototype,
        event_target_prototype, node_prototype, element_prototype, character_data_prototype,
        text_prototype, cdata_section_prototype, document_type_prototype,
        html_element_prototype, svg_element_prototype, svg_animated_string_prototype, svg_graphics_prototype,
        svg_svg_prototype, svg_a_prototype, svg_style_prototype, svg_script_prototype, mathml_element_prototype,
        html_collection_prototype, node_list_prototype,
        named_node_map_prototype, dom_token_list_prototype, dom_string_map_prototype,
        attr_prototype, shadow_root_prototype, document_fragment_prototype, document_prototype,
        document_unforgeables,
        html_slot_prototype, css_style_declaration_prototype, css_stylesheet_prototype,
        css_rule_list_prototype, css_style_rule_prototype, css_media_rule_prototype,
        css_supports_rule_prototype, css_media_list_prototype, style_sheet_list_prototype,
        mutation_observer_prototype, resize_observer_prototype, intersection_observer_prototype,
        range_prototype, static_range_prototype, tree_walker_prototype, node_iterator_prototype,
        selection_prototype, storage_prototype, storage_event_prototype, storage_local_instance,
        storage_session_instance, crypto_prototype, subtle_crypto_prototype,
        crypto_key_prototype, websocket_prototype, event_source_prototype, crypto_instance,
        subtle_crypto_instance, screen_prototype, screen_instance, location_instance, navigator_instance, associated_document,
        visual_viewport_prototype,
        visual_viewport_instance, custom_element_registry_prototype,
        custom_element_registry_instance, html_iframe_prototype, html_label_prototype,
        html_optgroup_prototype, html_legend_prototype, html_option_prototype,
        html_fieldset_prototype, html_form_prototype, html_button_prototype,
        html_textarea_prototype, html_select_prototype, html_input_prototype,
        html_anchor_prototype, html_area_prototype, html_image_prototype, html_script_prototype,
        html_link_prototype, html_canvas_prototype, canvas_rendering_context_2d_prototype,
        image_data_prototype, offscreen_canvas_prototype,
        offscreen_canvas_rendering_context_2d_prototype, html_html_prototype,
        html_head_prototype, html_body_prototype, html_title_prototype, html_base_prototype,
        html_meta_prototype, html_style_prototype, html_div_prototype, html_span_prototype,
        html_br_prototype, html_hr_prototype, html_pre_prototype, html_p_prototype,
        html_heading_prototype, html_quote_prototype, html_olist_prototype,
        html_ulist_prototype, html_li_prototype, html_dlist_prototype, html_menu_prototype,
        html_map_prototype, html_picture_prototype, html_unknown_element_prototype,
        html_data_prototype, html_time_prototype,
        html_table_prototype, html_table_section_prototype, html_table_row_prototype,
        html_table_cell_prototype, html_table_caption_prototype, html_table_col_prototype,
        html_dialog_prototype, html_details_prototype, html_template_prototype,
        html_datalist_prototype, html_output_prototype, html_progress_prototype,
        html_meter_prototype, html_form_controls_collection_prototype,
        html_options_collection_prototype, validity_state_prototype, dom_exception_prototype,
        dom_rect_readonly_prototype, dom_rect_prototype, window_prototype,
        worker_scope_prototype, abort_signal_prototype,
        media_query_list_prototype, media_query_list_event_prototype, event_prototype, event_trust_getter,
        custom_event_prototype, ui_event_prototype, mouse_event_prototype,
        keyboard_event_prototype, focus_event_prototype, input_event_prototype,
        promise_rejection_event_prototype, error_event_prototype, hash_change_event_prototype,
        pop_state_event_prototype, animation_event_prototype, transition_event_prototype,
        close_event_prototype, submit_event_prototype, formdata_event_prototype,
        toggle_event_prototype, composition_event_prototype, clipboard_event_prototype,
        progress_event_prototype, before_unload_event_prototype, message_event_prototype,
        wheel_event_prototype, page_transition_event_prototype, pointer_event_prototype,
        drag_event_prototype, touch_event_prototype, touch_prototype, touch_list_prototype,
        data_transfer_prototype, data_transfer_item_prototype,
        data_transfer_item_list_prototype, headers_prototype, headers_iterator_prototype,
        params_iterator_prototype, form_iterator_prototype, request_prototype,
        response_prototype, wasm_module_prototype, wasm_instance_prototype,
        wasm_memory_prototype, wasm_table_prototype, wasm_global_prototype,
        array_buffer_prototype, blob_prototype, file_prototype, typed_array_prototype, data_view_prototype,
        text_encoder_prototype, text_decoder_prototype, file_list_prototype,
        dom_string_list_prototype,
        url_search_params_prototype, url_prototype, form_data_prototype,
        readable_stream_prototype, readable_stream_default_reader_prototype,
        readable_stream_default_controller_prototype, count_queuing_strategy_prototype,
        byte_length_queuing_strategy_prototype, idb_factory_prototype, idb_request_prototype,
        idb_open_db_request_prototype, idb_database_prototype, idb_object_store_prototype,
        idb_transaction_prototype, idb_key_range_prototype, idb_record_prototype,
        idb_index_prototype, idb_cursor_prototype, idb_cursor_with_value_prototype,
        idb_version_change_event_prototype, cache_storage_prototype, cache_prototype,
        service_worker_scope_prototype, extendable_event_prototype, fetch_event_prototype,
        clients_prototype, client_prototype, sw_ready_promise, sw_container,
        sw_registration_prototype, sw_worker_prototype
    };
    // The list is complete: compare it with the declaration.
    let declared: Vec<&str> = include_str!("../mod.rs")
        .lines()
        .filter_map(|line| line.strip_suffix(": Option<ObjectId>,"))
        .filter_map(|line| line.rsplit(' ').next())
        .collect();
    let listed: Vec<&str> = fields.iter().map(|(name, _)| *name).collect();
    assert_eq!(listed, declared);
    fields
}

/// Script can delete every configurable global. The objects `VmInner` refers
/// to by id do not depend on those properties: the collector traces builtin
/// prototypes and host objects from the fields themselves.
#[cfg(feature = "engine")]
#[test]
fn gc_keeps_vm_held_objects_after_all_globals_are_deleted() {
    let url = |s: &str| url::Url::parse(s).unwrap();
    let credentials = elidex_net::CredentialsMode::SameOrigin;
    let script = || url("https://example.com/app/worker.js");
    let vms = vec![
        ("window", Vm::new()),
        (
            "worker",
            Vm::new_worker(
                String::new(),
                script(),
                true,
                credentials,
                elidex_plugin::EngineMode::BrowserCompat,
            ),
        ),
        (
            "service worker",
            Vm::new_service_worker(
                url("https://example.com/"),
                script(),
                true,
                credentials,
                elidex_plugin::EngineMode::BrowserCompat,
            ),
        ),
    ];
    for (kind, mut vm) in vms {
        let left = vm
            .eval(
                "(() => {
                   const {getOwnPropertyNames, getOwnPropertyDescriptor, getPrototypeOf} = Object;
                   const global = globalThis;
                   for (const target of [getPrototypeOf(global), global]) {
                     for (const name of getOwnPropertyNames(target)) {
                       if (getOwnPropertyDescriptor(target, name).configurable) delete target[name];
                     }
                   }
                   return getOwnPropertyNames(global).length;
                 })()",
            )
            .unwrap();
        // `undefined`, `NaN` and `Infinity`, and a Window's `window`,
        // `document`, `location` and `top`.
        let expected = if kind == "window" { 7.0 } else { 3.0 };
        assert_eq!(left, JsValue::Number(expected), "{kind}");
        vm.inner.completion_value = JsValue::Undefined;
        vm.inner.gc_enabled = true;
        vm.inner.collect_garbage();
        let lost: Vec<_> = single_object_fields(&vm.inner)
            .into_iter()
            .filter_map(|(name, id)| Some((name, id?)))
            .filter(|(_, id)| vm.inner.objects[id.0 as usize].is_none())
            .map(|(name, _)| name)
            .collect();
        assert!(lost.is_empty(), "{kind}: {lost:?}");
        // The error prototypes are in an array, which the list does not read.
        let lost: Vec<_> = (0..vm.inner.error_prototypes.len())
            .filter(|&class| {
                !matches!(vm.inner.error_prototypes[class],
                    Some(id) if vm.inner.objects[id.0 as usize].is_some())
            })
            .collect();
        assert!(lost.is_empty(), "{kind}: error classes {lost:?}");
    }
}
