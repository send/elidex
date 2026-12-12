//! HTML §2.6.1 reflection shared by input and textarea. Attribute writes
//! reach the form reconciler through the DOM mutation dispatcher.

#![cfg(feature = "engine")]

use elidex_ecs::Entity;

use super::super::value::{JsValue, NativeContext, VmError};

/// `fn`-pointer alias for a per-interface brand check that returns
/// the bound entity on success or `None` when the receiver is bound
/// to a non-element prototype path.  Both
/// `html_input_proto::require_input_receiver` and
/// `html_textarea_proto::require_textarea_receiver` satisfy this
/// signature.
pub(super) type RequireReceiver =
    fn(&mut NativeContext<'_>, JsValue, &str) -> Result<Option<Entity>, VmError>;

/// Reflected boolean setter (HTML §2.6.1). True sets the content attribute
/// to the empty string and false removes it.
///
/// `attr` is the lowercase content-attribute name written through to
/// `EcsDom::set_attribute` (e.g. `"readonly"` even for the IDL alias
/// `readOnly`).  `FormControlState` mirroring is done downstream by
/// the [`FormControlReconciler`](elidex_form::FormControlReconciler)
/// consumer of the `MutationEvent::AttributeChange` fired by the
/// chokepoint.
pub(super) fn bool_attr_reflect(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    method: &str,
    attr: &str,
    require: RequireReceiver,
) -> Result<JsValue, VmError> {
    let Some(entity) = require(ctx, this, method)? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let flag = super::super::coerce::to_boolean(ctx.vm, val);
    if flag {
        super::element_attrs::attr_set(ctx, entity, attr, "");
    } else {
        super::element_attrs::attr_remove(ctx, entity, attr);
    }
    Ok(JsValue::Undefined)
}

/// HTML §2.6.1 long getter limited to non-negative numbers.
pub(super) fn length_attr_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &str,
    attr: &str,
    require: RequireReceiver,
) -> Result<JsValue, VmError> {
    let Some(entity) = require(ctx, this, method)? else {
        return Ok(JsValue::Number(-1.0));
    };
    let raw = ctx.host().dom().get_attribute(entity, attr);
    Ok(JsValue::Number(f64::from(
        elidex_form::reflected_nonnegative(
            raw.as_ref()
                .map(elidex_plugin::DomString::to_scalar)
                .as_deref(),
            -1,
        ),
    )))
}

/// HTML §2.6.1 long setter limited to non-negative numbers, steps 1–2.
pub(super) fn length_attr_reflect(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    method: &str,
    attr: &str,
    require: RequireReceiver,
) -> Result<JsValue, VmError> {
    let Some(entity) = require(ctx, this, method)? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let n = super::super::coerce::to_int32(ctx.vm, val)?;
    if n < 0 {
        return Err(VmError::dom_exception(
            ctx.vm.well_known.dom_exc_index_size_error,
            format!("{method} must be non-negative."),
        ));
    }
    super::element_attrs::attr_set(ctx, entity, attr, n.to_string());
    Ok(JsValue::Undefined)
}
