//! Web IDL §3.7.6–7 Event members use one internal receiver check.
use super::event_state::EventInterface;
use super::host::events::{require_event_subclass_receiver, BrandCheckKind};
use super::value::{JsValue, NativeContext, ObjectId, ObjectKind, VmError};

fn operation(ctx: &NativeContext<'_>, this: JsValue, member: &str) -> Result<ObjectId, VmError> {
    require_event_subclass_receiver(
        ctx,
        this,
        EventInterface::Event,
        "Event",
        || member,
        BrandCheckKind::Operation,
    )
}

/// DOM §2.2 getters read the internal state even under page shadows.
pub(super) fn native_event_attribute(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let name = ctx.bound_key().expect("bound Event getter");
    let key = &ctx.vm.well_known;
    let id = require_event_subclass_receiver(
        ctx,
        this,
        EventInterface::Event,
        "Event",
        || ctx.get_utf8(name),
        BrandCheckKind::Attribute("read"),
    )?;
    let kind = &ctx.vm.get_object(id).kind;
    let ObjectKind::Event {
        state,
        type_sid,
        bubbles,
        cancelable,
        composed,
        default_prevented,
        ..
    } = kind
    else {
        unreachable!()
    };
    Ok(if name == key.event_type {
        JsValue::String(*type_sid)
    } else if name == key.target || name == key.src_element {
        state.target.map_or(JsValue::Null, JsValue::Object)
    } else if name == key.current_target {
        state.current.map_or(JsValue::Null, JsValue::Object)
    } else if name == key.event_phase {
        JsValue::Number(f64::from(state.phase as u8))
    } else if name == key.bubbles {
        JsValue::Boolean(*bubbles)
    } else if name == key.cancelable {
        JsValue::Boolean(*cancelable)
    } else if name == key.default_prevented {
        JsValue::Boolean(*default_prevented)
    } else if name == key.composed {
        JsValue::Boolean(*composed)
    } else if name == key.time_stamp {
        JsValue::Number(state.timestamp)
    } else {
        debug_assert_eq!(name, key.is_trusted);
        JsValue::Boolean(state.trusted)
    })
}

/// DOM §2.2 `preventDefault()` sets the canceled flag when the event is
/// cancelable and its in-passive-listener flag is unset. When cancellation
/// has no effect, the specification encourages logging the reason.
pub(super) fn native_event_prevent_default(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = operation(ctx, this, "preventDefault")?;
    if let ObjectKind::Event {
        default_prevented,
        cancelable,
        passive,
        ..
    } = &mut ctx.vm.get_object_mut(id).kind
    {
        if *cancelable && !*passive {
            *default_prevented = true;
        }
    }
    Ok(JsValue::Undefined)
}

/// DOM §2.2 `stopPropagation()` sets the event's stop propagation flag.
pub(super) fn native_event_stop_propagation(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = operation(ctx, this, "stopPropagation")?;
    if let ObjectKind::Event {
        propagation_stopped,
        ..
    } = &mut ctx.vm.get_object_mut(id).kind
    {
        *propagation_stopped = true;
    }
    Ok(JsValue::Undefined)
}

/// DOM §2.2 `stopImmediatePropagation()` sets the event's stop propagation
/// and stop immediate propagation flags.
pub(super) fn native_event_stop_immediate_propagation(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = operation(ctx, this, "stopImmediatePropagation")?;
    if let ObjectKind::Event {
        propagation_stopped,
        immediate_propagation_stopped,
        ..
    } = &mut ctx.vm.get_object_mut(id).kind
    {
        *propagation_stopped = true;
        *immediate_propagation_stopped = true;
    }
    Ok(JsValue::Undefined)
}

/// DOM §2.2 composedPath() returns a sequence. Web IDL §3.2.21 creates
/// a fresh Array for every conversion, including the empty path.
pub(super) fn native_event_composed_path(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = operation(ctx, this, "composedPath")?;
    let mut vm = ctx.vm.push_temp_root(this);
    let elements = match &vm.get_object(id).kind {
        ObjectKind::Event {
            composed_path: Some(path),
            state,
            ..
        } => {
            let path =
                super::array_length::dense_run(&vm.get_object(*path).kind, 0..u64::MAX, false);
            if state.boundaries.is_empty() {
                path.to_vec()
            } else {
                visible_path(path, &state.boundaries, state.current)
            }
        }
        _ => Vec::new(),
    };
    Ok(JsValue::Object(vm.create_array_object(elements)))
}

/// DOM §2.2 composedPath steps 3–17. Count from the outside to the
/// current invocation, then walk both ways with opposite entry edges.
fn visible_path(
    path: &[JsValue],
    edges: &[elidex_script_session::event_dispatch::ClosedBoundary],
    current: Option<ObjectId>,
) -> Vec<JsValue> {
    use elidex_script_session::event_dispatch::ClosedBoundary::{Root, Slot};
    let mut depth = 0_i32;
    let Some(index) = (0..path.len()).rev().find(|&i| {
        depth += i32::from(edges[i] == Root);
        if matches!(path[i], JsValue::Object(id) if Some(id) == current) {
            return true;
        }
        depth -= i32::from(edges[i] == Slot);
        false
    }) else {
        return Vec::new();
    };
    let mut result = Vec::new();
    let walk =
        |indices: &mut dyn Iterator<Item = usize>, enter, leave, result: &mut Vec<JsValue>| {
            let (mut level, mut limit) = (depth, depth);
            for i in indices {
                level += i32::from(edges[i] == enter);
                if level <= limit {
                    result.push(path[i]);
                }
                if edges[i] == leave {
                    level -= 1;
                    limit = limit.min(level);
                }
            }
        };
    walk(&mut (0..index).rev(), Root, Slot, &mut result);
    result.reverse();
    result.push(path[index]);
    walk(&mut (index + 1..path.len()), Slot, Root, &mut result);
    result
}
