use super::{require_html_element_receiver, JsValue, NativeContext, VmError};

// HTML §3.2.7. A borrowed accessor can receive an SVG element, so
// check the namespace before invoking user code through ToString.
fn rendered_text_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    name: &'static str,
) -> Result<elidex_ecs::Entity, VmError> {
    let entity = require_html_element_receiver(ctx, this, name)?;
    if !ctx.host().dom().is_html_namespace(entity) {
        return Err(VmError::type_error("Expected an HTMLElement"));
    }
    Ok(entity)
}

pub(super) fn rendered_text_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = rendered_text_receiver(ctx, this, "innerText")?;
    super::super::dom_bridge::invoke_dom_api(ctx, "innerText.get", entity, &[])
}

pub(super) fn inner_text_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    set_rendered_text(ctx, this, args, "innerText.set")
}

pub(super) fn outer_text_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    set_rendered_text(ctx, this, args, "outerText.set")
}

fn set_rendered_text(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    name: &'static str,
) -> Result<JsValue, VmError> {
    let entity = rendered_text_receiver(ctx, this, name)?;
    // HTML §3.2.7 uses [LegacyNullToEmptyString] for both attributes.
    let value = if matches!(args.first(), Some(JsValue::Null)) {
        ctx.vm.well_known.empty
    } else {
        super::super::dom_bridge::coerce_first_arg_to_string_id(ctx, args)?
    };
    super::super::dom_bridge::invoke_dom_api(ctx, name, entity, &[JsValue::String(value)])
}
