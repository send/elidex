//! GC-window pin for `VmInner::eval`'s result across the post-script drains
//! (PM 1301).
//!
//! `eval` holds the `run_script` result in a Rust local while
//! `drain_microtasks` (and with `engine` tasks / CE reactions) run user JS.
//! Unrooted, a collection there frees a value reachable only through that
//! result: the `Ok` completion value, or the thrown value of an `Err` that
//! `exception_text` reads afterwards.
//!
//! Placement: the script queues a microtask whose body arms the in-band GC
//! probe (`__armGc`) and then allocates, so the collection lands at the first
//! allocation; the further allocations reuse the freed slots (a freed
//! thrown error would then read as some other object), inside the checkpoint, deterministically.  The completion /
//! thrown value is created inline in the script, so only the result holds it.
//! The microtask first throws and catches a primitive: `current_exception` (a
//! GC root) holds the last handled throw, so without that the uncaught value
//! would be kept alive by it, not by the result.
//! Red without the root: the `stack.push(rooted)` in `VmInner::eval` removed.

use super::Vm;
use crate::vm::value::{JsValue, NativeContext, VmError};

fn native_arm_gc(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    ctx.vm.force_gc_before_next_alloc = true;
    Ok(JsValue::Undefined)
}

/// Install the in-band GC probe `__armGc` as a global.
pub(super) fn install_arm_gc(vm: &mut Vm) {
    let arm = vm.inner.create_native_function("__armGc", native_arm_gc);
    vm.set_global("__armGc", JsValue::Object(arm));
}

fn vm_with_arm_gc() -> Vm {
    let mut vm = Vm::new();
    install_arm_gc(&mut vm);
    vm
}

/// The microtask that places the collection.
pub(super) const QUEUE_GC_MICROTASK: &str = "queueMicrotask(function () { \
         try { throw 0; } catch (e) {} \
         __armGc(); \
         globalThis.junk = []; \
         for (var i = 0; i < 64; i++) { globalThis.junk.push({ i: i, s: 'zz' + i }); } \
     });";

#[test]
fn eval_ok_result_survives_post_script_drain_gc() {
    let mut vm = vm_with_arm_gc();
    let v = vm
        .eval(&format!("{QUEUE_GC_MICROTASK} ({{ marker: 'kept' }})"))
        .unwrap();
    assert!(
        !vm.inner.force_gc_before_next_alloc,
        "no collection was placed — the checkpoint never allocated"
    );
    let JsValue::Object(id) = v else {
        panic!("expected an object completion, got {v:?}");
    };
    vm.set_global("result", JsValue::Object(id));
    assert_eq!(
        vm.eval("result.marker === 'kept'").unwrap(),
        JsValue::Boolean(true)
    );
}

#[test]
fn eval_thrown_value_survives_post_script_drain_gc() {
    let mut vm = vm_with_arm_gc();
    let err = vm
        .eval(&format!("{QUEUE_GC_MICROTASK} throw new TypeError('x');"))
        .unwrap_err();
    assert!(
        !vm.inner.force_gc_before_next_alloc,
        "no collection was placed — the checkpoint never allocated"
    );
    assert_eq!(vm.inner.exception_text(&err), "Uncaught TypeError: x");
}
