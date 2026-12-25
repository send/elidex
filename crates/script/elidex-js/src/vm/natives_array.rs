//! Array construction and conversion helpers (ECMA-262 §23.1).
//! Array.prototype reads share the algorithms in `array_like`.

use super::ops::DENSE_ARRAY_LEN_LIMIT;
use super::value::{JsValue, NativeContext, ObjectId, VmError};

/// Wrap a `usize` index as `JsValue::Number`, suppressing the precision-loss
/// lint in a single place instead of scattering `#[allow]` on every call site.
#[inline]
#[allow(clippy::cast_precision_loss)]
pub(super) fn index_to_number(i: usize) -> JsValue {
    JsValue::Number(i as f64)
}

// ---------------------------------------------------------------------------
// Helpers (pub(super) so natives_array_hof.rs can reuse)
// ---------------------------------------------------------------------------

/// Get array elements length. TypeError for non-Array objects.
pub(super) fn array_len(ctx: &NativeContext<'_>, id: ObjectId) -> Result<usize, VmError> {
    ctx.get_object(id)
        .kind
        .array_len()
        .ok_or_else(|| VmError::type_error("Array.prototype method called on non-array"))
}

/// Create a new Array object with given elements.
pub(super) fn create_array(ctx: &mut NativeContext<'_>, elements: Vec<JsValue>) -> JsValue {
    JsValue::Object(ctx.vm.create_array_object(elements))
}

/// Guard against exceeding the dense array limit.
pub(super) fn check_len(new_len: usize) -> Result<(), VmError> {
    if new_len >= DENSE_ARRAY_LEN_LIMIT {
        return Err(VmError::range_error("Invalid array length"));
    }
    Ok(())
}

// String conversion helpers
// ---------------------------------------------------------------------------

/// `Array.prototype.toString()` — §23.1.3.36: `Get(O, "join")`, call it
/// if callable, otherwise fall back to `Object.prototype.toString`.
/// Honors user-installed `.join` override (`arr.join = () => 'x'; '' + arr`
/// yields `'x'`).
pub(super) fn native_array_to_string(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let join_fn = ctx
        .vm
        .get_element(this, JsValue::String(ctx.vm.well_known.join))?;
    if let JsValue::Object(fn_id) = join_fn {
        if ctx.get_object(fn_id).kind.is_callable() {
            return ctx.call_function(fn_id, this, &[]);
        }
    }
    // §23.1.3.36 step 4: Non-callable join → delegate to
    // Object.prototype.toString, which yields kind-specific tags
    // (e.g. Array → "[object Array]") and honors @@toStringTag.
    super::natives_symbol::native_object_prototype_to_string(ctx, this, &[])
}

/// Invoke an element’s toLocaleString with the two ECMA-402 arguments.
pub(super) fn locale_string(
    ctx: &mut NativeContext<'_>,
    v: JsValue,
    invoke_args: &[JsValue],
) -> Result<super::value::StringId, VmError> {
    let to_locale_key = super::value::PropertyKey::String(ctx.vm.well_known.to_locale_string);
    let mut frame = ctx.vm.push_stack_scope();
    frame.stack.push(v);
    let mut sub_ctx = NativeContext::new_call(&mut frame);
    let method = sub_ctx.vm.get_v(v, to_locale_key)?;
    let result = match method {
        JsValue::Object(id) if sub_ctx.get_object(id).kind.is_callable() => {
            sub_ctx.call_function(id, v, invoke_args)?
        }
        _ => {
            return Err(VmError::type_error(
                "element's toLocaleString is not callable",
            ))
        }
    };
    sub_ctx.to_string_val(result)
}
