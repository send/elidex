//! Function.prototype methods (ECMA-262 §20.2.3).
//!
//! - `call(thisArg, ...args)` — §20.2.3.3
//! - `apply(thisArg, argsArray)` — §20.2.3.1
//! - `bind(thisArg, ...args)` — §20.2.3.2
//! - `toString()` — §20.2.3.5

use super::array_index::OwnKey;
use super::coerce::to_integer_or_infinity;
use super::shape::{self, PropertyAttrs};
use super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyStorage, StringId, VmError,
};

/// Validate that `this` is a callable object, returning its `ObjectId`.
fn require_callable_this(ctx: &NativeContext<'_>, this: JsValue) -> Result<ObjectId, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error("not a function"));
    };
    if !ctx.get_object(id).kind.is_callable() {
        return Err(VmError::type_error("not a function"));
    }
    Ok(id)
}

/// Extract the display name from a function object kind.
/// Return the function's display name as WTF-16 code units, preserving lone
/// surrogates that may appear in user-defined function names.
fn function_display_name_u16(ctx: &NativeContext<'_>, kind: &ObjectKind) -> Vec<u16> {
    match kind {
        ObjectKind::Function(fo) => {
            let name = ctx.vm.initial_function_name(fo.func_id);
            ctx.vm.strings.get(name).to_vec()
        }
        ObjectKind::NativeFunction(nf) => ctx.vm.strings.get(nf.name).to_vec(),
        _ => Vec::new(),
    }
}

/// `Function.prototype.call(thisArg, ...args)` — ECMA-262 §20.2.3.3
pub(super) fn native_function_call(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let callee_id = require_callable_this(ctx, this)?;
    let this_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let call_args = if args.len() > 1 { &args[1..] } else { &[] };
    ctx.call_function(callee_id, this_arg, call_args)
}

/// `Function.prototype.apply(thisArg, argsArray)` — ECMA-262 §20.2.3.1
pub(super) fn native_function_apply(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let callee_id = require_callable_this(ctx, this)?;
    let this_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let args_array = args.get(1).copied().unwrap_or(JsValue::Undefined);

    if args_array.is_nullish() {
        return ctx.call_function(callee_id, this_arg, &[]);
    }

    let call_args = create_list_from_array_like(ctx, args_array)?;
    ctx.call_function(callee_id, this_arg, &call_args)
}

/// `Function.prototype.bind(thisArg, ...args)` — ECMA-262 §20.2.3.2
pub(super) fn native_function_bind(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let target_id = require_callable_this(ctx, this)?;
    let bound_this = args.first().copied().unwrap_or(JsValue::Undefined);
    let bound_args: Vec<JsValue> = if args.len() > 1 {
        args[1..].to_vec()
    } else {
        Vec::new()
    };

    let (target_length, target_name) = target_function_length_name(ctx, target_id)?;
    // §20.2.3.2 step 6.b.  +∞ stays +∞ and -∞ ends at 0; the addition turns a
    // -0 into +0.
    #[allow(clippy::cast_precision_loss)]
    let bound_length = (target_length - bound_args.len() as f64).max(0.0) + 0.0;
    // Step 10, SetFunctionName with the prefix "bound"; in WTF-16 so names with
    // lone surrogates round-trip losslessly.
    let mut name_units: Vec<u16> = "bound ".encode_utf16().collect();
    name_units.extend_from_slice(ctx.vm.strings.get(target_name));
    let name_id = ctx.vm.strings.intern_utf16(&name_units);

    let func_proto = ctx.vm.function_prototype;
    let bound_id = ctx.alloc_object(Object {
        kind: ObjectKind::BoundFunction {
            target: target_id,
            bound_this,
            bound_args,
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: func_proto,
        extensible: true,
    });

    let length_key = super::value::PropertyKey::String(ctx.vm.well_known.length);
    ctx.vm.define_shaped_property(
        bound_id,
        length_key,
        super::value::PropertyValue::Data(JsValue::Number(bound_length)),
        PropertyAttrs::READONLY_CONFIGURABLE,
    );
    let name_key = super::value::PropertyKey::String(ctx.vm.well_known.name);
    ctx.vm.define_shaped_property(
        bound_id,
        name_key,
        super::value::PropertyValue::Data(JsValue::String(name_id)),
        PropertyAttrs::READONLY_CONFIGURABLE,
    );

    Ok(JsValue::Object(bound_id))
}

/// What `bind` reads from its target (ECMA-262 §20.2.3.2 steps 4 to 9): the
/// length before the bound arguments are subtracted, and the name without the
/// prefix.  Exceptions from the getters propagate.
fn target_function_length_name(
    ctx: &mut NativeContext<'_>,
    target_id: ObjectId,
) -> Result<(f64, StringId), VmError> {
    let length_key = super::value::PropertyKey::String(ctx.vm.well_known.length);
    let name_key = super::value::PropertyKey::String(ctx.vm.well_known.name);

    // Steps 4 to 6: only an own `length` that is a Number counts.
    let mut length = 0.0;
    if OwnKey::Named(length_key)
        .current(ctx.vm, target_id)?
        .is_some()
    {
        if let JsValue::Number(n) = ctx.get_property_value(target_id, length_key)? {
            length = to_integer_or_infinity(n);
        }
    }
    // Steps 8 and 9: `name` may be inherited.
    let name = match ctx.get_property_value(target_id, name_key)? {
        JsValue::String(name) => name,
        _ => ctx.vm.well_known.empty,
    };
    Ok((length, name))
}

/// `Function.prototype.toString()` — ECMA-262 §20.2.3.5
pub(super) fn native_function_to_string(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(obj_id) = this else {
        return Err(VmError::type_error(
            "Function.prototype.toString requires a function",
        ));
    };
    if !ctx.get_object(obj_id).kind.is_callable() {
        return Err(VmError::type_error(
            "Function.prototype.toString requires a function",
        ));
    }
    // Unwrap BoundFunction chain iteratively, counting "bound " prefixes.
    // Attacker-controlled bind depth would otherwise drive O(N²) name
    // string construction; cap via MAX_BIND_CHAIN_DEPTH (same policy as
    // call / construct paths).
    let mut current = obj_id;
    let mut bound_depth = 0usize;
    while let ObjectKind::BoundFunction { target, .. } = &ctx.get_object(current).kind {
        bound_depth += 1;
        if bound_depth > crate::vm::MAX_BIND_CHAIN_DEPTH {
            return Err(VmError::range_error("Maximum bind chain depth exceeded"));
        }
        current = *target;
    }
    let base_name = function_display_name_u16(ctx, &ctx.get_object(current).kind);
    // Assemble in WTF-16 so user-defined names with lone surrogates
    // round-trip losslessly.  Pre-compute "bound " once instead of
    // re-encoding per iteration.
    let bound_prefix: Vec<u16> = "bound ".encode_utf16().collect();
    let suffix: Vec<u16> = "() { [native code] }".encode_utf16().collect();
    let total = "function ".encode_utf16().count()
        + bound_prefix.len() * bound_depth
        + base_name.len()
        + suffix.len();
    let mut units: Vec<u16> = Vec::with_capacity(total);
    units.extend("function ".encode_utf16());
    for _ in 0..bound_depth {
        units.extend_from_slice(&bound_prefix);
    }
    units.extend_from_slice(&base_name);
    units.extend_from_slice(&suffix);
    let sid = ctx.vm.strings.intern_utf16(&units);
    Ok(JsValue::String(sid))
}

/// ECMA-262 §7.3.19 CreateListFromArrayLike for call arguments.
fn create_list_from_array_like(
    ctx: &mut NativeContext<'_>,
    source: JsValue,
) -> Result<Vec<JsValue>, VmError> {
    let JsValue::Object(id) = source else {
        return Err(VmError::type_error(
            "CreateListFromArrayLike called on non-object",
        ));
    };
    let len = match ctx.get_object(id).kind.array_len() {
        Some(len) => len as u64,
        None => super::array_like::length(ctx.vm, id)?,
    };
    let count = super::ops::checked_arg_count(0, usize::try_from(len).unwrap_or(usize::MAX))?;
    // Only a complete run excludes named descriptors and inherited getters.
    let run = super::array_length::dense_run(&ctx.get_object(id).kind, 0..len, false);
    if run.len() == count {
        return Ok(run.to_vec());
    }

    // Each Get can delete a previously read object and trigger collection.
    let mut frame = ctx.vm.push_stack_scope();
    frame.stack.push(source);
    let start = frame.stack.len();
    for i in 0..len {
        let value = frame.get_element(source, super::array_like::number(i))?;
        frame.stack.push(value);
    }
    Ok(frame.stack[start..].to_vec())
}
