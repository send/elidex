//! Native methods installed on Event objects (`ObjectKind::Event`).
//!
//! All four methods read `this` as the Event object and match on
//! `ObjectKind::Event` to locate the internal-slot flag fields.  This
//! mirrors how `Promise.prototype.then` matches on `ObjectKind::Promise`
//! and `Generator.prototype.next` matches on `ObjectKind::Generator` —
//! no closure capture, no per-instance state in the native `fn`
//! pointer, and the flag fields live in the canonical internal-slot
//! location rather than as hidden JS properties.
//!
//! Event members return fallback values on incompatible receivers
//! (#11-event-members-receiver-brand).

use super::value::{JsValue, NativeContext, ObjectKind, VmError};

/// Accessor getter for `Event.prototype.defaultPrevented`.
///
/// DOM §2.2 returns true when the event's canceled flag is set.
pub(super) fn native_event_get_default_prevented(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    if let JsValue::Object(id) = this {
        if let ObjectKind::Event {
            default_prevented, ..
        } = &ctx.vm.get_object(id).kind
        {
            return Ok(JsValue::Boolean(*default_prevented));
        }
    }
    // Borrowing the getter with an incompatible receiver reaches this fallback
    // (#11-event-members-receiver-brand).
    Ok(JsValue::Boolean(false))
}

/// DOM §2.2 `preventDefault()` sets the canceled flag when the event is
/// cancelable and its in-passive-listener flag is unset. When cancellation
/// has no effect, the specification encourages logging the reason.
pub(super) fn native_event_prevent_default(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    if let JsValue::Object(id) = this {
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
    }
    Ok(JsValue::Undefined)
}

/// DOM §2.2 `stopPropagation()` sets the event's stop propagation flag.
pub(super) fn native_event_stop_propagation(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    if let JsValue::Object(id) = this {
        if let ObjectKind::Event {
            propagation_stopped,
            ..
        } = &mut ctx.vm.get_object_mut(id).kind
        {
            *propagation_stopped = true;
        }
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
    if let JsValue::Object(id) = this {
        if let ObjectKind::Event {
            propagation_stopped,
            immediate_propagation_stopped,
            ..
        } = &mut ctx.vm.get_object_mut(id).kind
        {
            *propagation_stopped = true;
            *immediate_propagation_stopped = true;
        }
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
    let mut vm = ctx.vm.push_temp_root(this);
    let elements = match this {
        JsValue::Object(id) => match vm.get_object(id).kind {
            ObjectKind::Event {
                composed_path: Some(path),
                ..
            } => {
                // seed_composed_path builds a private, packed list of wrappers.
                // No script can edit that list or install indexed accessors.
                let kind = &vm.get_object(path).kind;
                super::array_length::dense_run(kind, 0..u64::MAX, false).to_vec()
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    Ok(JsValue::Object(vm.create_array_object(elements)))
}
