//! `import()` (ECMA-262 EvaluateImportCall), as far as it goes with no module
//! loader: the call returns a promise, and the promise is rejected.

use super::array_index::OwnSnapshot;
use super::coerce::to_string;
use super::natives_promise::{create_promise, reject_with_error};
use super::value::{JsValue, PropertyKey, VmError};
use super::VmInner;

/// Steps 7-11 and 14, on the operands `[specifier options]` that the bytecode
/// evaluated (steps 3-6).  Leaves the promise in their place.
///
/// - Step 9: an abrupt ToString of the specifier rejects the promise with the
///   thrown value.
/// - Steps 10-11: so do the options, see [`check_import_options`].
/// - Otherwise the promise is rejected with a TypeError (VM-defined: step 13
///   is not implemented, so the module loader is not asked).
///
/// The operands stay on the stack, and the promise goes above them, so a
/// collection during ToString, a getter of the options or the making of the
/// error finds all three.
pub(super) fn evaluate_import_call(vm: &mut VmInner) {
    let base = vm.stack.len() - 2;
    let (specifier, options) = (vm.stack[base], vm.stack[base + 1]);
    let promise = create_promise(vm);
    vm.stack.push(JsValue::Object(promise));
    // Nothing allocates between a throw of script and the rejection, which
    // stores the thrown value in the promise.
    let error = match to_string(vm, specifier).and_then(|_| check_import_options(vm, options)) {
        Ok(()) => VmError::type_error("dynamic import is not supported"),
        Err(error) => error,
    };
    // The promise is new, so nothing has claimed it.
    let _ = reject_with_error(vm, promise, &error);
    vm.stack.truncate(base);
    vm.stack.push(JsValue::Object(promise));
}

/// Step 11: read the `with` attributes of `options`, every value before the
/// first check of one (step 11.4.2).  The attributes are not kept: with no
/// loader none is supported (step 11.5), and that TypeError is the one that
/// the caller makes in any case.
fn check_import_options(vm: &mut VmInner, options: JsValue) -> Result<(), VmError> {
    let options = match options {
        JsValue::Undefined => return Ok(()),
        JsValue::Object(id) => id,
        _ => {
            return Err(VmError::type_error(
                "The options of import() must be an object",
            ))
        }
    };
    let with = PropertyKey::String(vm.strings.intern("with"));
    let attributes = match vm.get_property_value(options, with)? {
        JsValue::Undefined => return Ok(()),
        JsValue::Object(id) => id,
        _ => {
            return Err(VmError::type_error(
                "The 'with' option of import() must be an object",
            ))
        }
    };
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(attributes));
    let mut keys = OwnSnapshot::capture(&mut scope, attributes)?;
    let mut all_strings = true;
    while let Some((_, value)) = keys.next_value(&mut scope, true)? {
        all_strings &= matches!(value, JsValue::String(_));
    }
    if all_strings {
        Ok(())
    } else {
        Err(VmError::type_error(
            "An import attribute must have a string value",
        ))
    }
}
