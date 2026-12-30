//! `import()` (ECMA-262 EvaluateImportCall), as far as it goes with no module
//! loader: the call returns a promise, and the promise is rejected.

use super::coerce::to_string;
use super::natives_promise::{create_promise, reject_with_error};
use super::value::{JsValue, VmError};
use super::VmInner;

/// Steps 7-9 and 14, on the operands `[specifier options]` that the bytecode
/// evaluated (steps 3-6).  Leaves the promise in their place.
///
/// - Step 9: an abrupt ToString of the specifier rejects the promise with the
///   thrown value.
/// - Otherwise the promise is rejected with a TypeError (VM-defined: there is
///   no loader, so no step 13).  The options are not looked at (steps 10-11).
///
/// The operands stay on the stack, and the promise goes above them, so a
/// collection during ToString or the making of the error finds all three.
pub(super) fn evaluate_import_call(vm: &mut VmInner) {
    let base = vm.stack.len() - 2;
    let specifier = vm.stack[base];
    let promise = create_promise(vm);
    vm.stack.push(JsValue::Object(promise));
    // Nothing allocates between a throw of ToString and the rejection, which
    // stores the thrown value in the promise.
    let error = match to_string(vm, specifier) {
        Ok(_) => VmError::type_error("dynamic import is not supported"),
        Err(error) => error,
    };
    // The promise is new, so nothing has claimed it.
    let _ = reject_with_error(vm, promise, &error);
    vm.stack.truncate(base);
    vm.stack.push(JsValue::Object(promise));
}
