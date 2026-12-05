//! DOM §4.2.9 Slottable, included by Element and Text.

use super::super::value::{JsValue, NativeContext, VmError};
use super::event_target::{require_receiver, this_is_node_wrapper};
use elidex_ecs::NodeKind;

pub(super) fn element_assigned_slot(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    assigned_slot(ctx, this, "Element", |kind| kind == NodeKind::Element)
}

pub(super) fn text_assigned_slot(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    assigned_slot(ctx, this, "Text", |kind| {
        matches!(kind, NodeKind::Text | NodeKind::CdataSection)
    })
}

fn assigned_slot(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    interface: &str,
    matches_interface: impl FnOnce(NodeKind) -> bool,
) -> Result<JsValue, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error("Illegal invocation"));
    };
    if !this_is_node_wrapper(ctx.vm, this) {
        return Err(VmError::type_error(format!(
            "Failed to read 'assignedSlot' on '{interface}': Illegal invocation"
        )));
    }
    let Some(node) = require_receiver(ctx, this, interface, "assignedSlot", matches_interface)?
    else {
        return Ok(JsValue::Null);
    };
    if super::canvas::is_canvas_2d_context_wrapper(ctx.vm, id, node) {
        return Err(VmError::type_error("Illegal invocation"));
    }
    // DOM §4.2.9: find a slot given this and true (open roots only).
    let slot = ctx.host().dom().current_assigned_slot(node, true);
    Ok(slot.map_or(JsValue::Null, |slot| {
        JsValue::Object(ctx.vm.create_element_wrapper(slot))
    }))
}
