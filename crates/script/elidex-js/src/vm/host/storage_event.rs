//! `StorageEvent` interface (WHATWG HTML §12.2.4) — VM thin binding.
//!
//! The five prototype getters read the event’s typed storage data.
//!
//! ## Dispatch
//!
//! For localStorage changes, `enqueue_local_storage_change` queues a broadcast
//! (HTML §12.2.1). The shell event loop drains the tab runtime's queue.
//! The browser thread filters other tabs by their top-level origin in
//! `drain_content_messages`. Each recipient content thread calls
//! `dispatch_storage_event`. Per-document recipient selection is missing
//! (`#11-storage-broadcast-per-document-recipient`).
//!
//! Mode-aware delivery is tracked in `#11-storage-event-mode-aware-delivery`,
//! sessionStorage delivery in `#11-browsing-context-model-window-open-postmessage`,
//! and the event's currently null `storageArea` in `#11-storage-extras`.

#![cfg(feature = "engine")]

use super::super::value::{JsValue, NativeContext, ObjectId, PropertyKey, StringId, VmError};
use super::super::VmInner;
use crate::vm::event_state::EventInterface;

use super::events::{parse_event_init, type_arg};
use super::events_extras::register_event_subclass;

impl VmInner {
    /// Allocate `StorageEvent.prototype` chained to `Event.prototype`,
    /// install the five getters and expose the constructor on the global.
    ///
    /// Called from `register_globals()` after `register_event_global`.
    pub(in crate::vm) fn register_storage_event_global(&mut self) {
        register_event_subclass(
            self,
            "StorageEvent",
            native_storage_event_constructor,
            self.well_known.storage_event_global,
            |vm, id| {
                vm.storage_event_prototype = Some(id);
                super::event_attributes::install_storage(vm, id);
            },
        );
    }
}

/// Read a string init-dict member.  WHATWG `DOMString?` semantics:
/// missing / `undefined` → `null`; any other value coerces via
/// ToString.
fn read_string_or_null(
    ctx: &mut NativeContext<'_>,
    opts_id: Option<ObjectId>,
    key: StringId,
) -> Result<JsValue, VmError> {
    let Some(opts_id) = opts_id else {
        return Ok(JsValue::Null);
    };
    let v = ctx
        .vm
        .get_property_value(opts_id, PropertyKey::String(key))?;
    Ok(super::dom_bridge::nullable_dom_string(ctx, v)?.map_or(JsValue::Null, JsValue::String))
}

/// Read the non-nullable `url` member — defaults to `""` when missing.
fn read_url(
    ctx: &mut NativeContext<'_>,
    opts_id: Option<ObjectId>,
    key: StringId,
) -> Result<JsValue, VmError> {
    let Some(opts_id) = opts_id else {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    };
    let v = ctx
        .vm
        .get_property_value(opts_id, PropertyKey::String(key))?;
    if matches!(v, JsValue::Undefined) {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    }
    let sid = super::super::coerce::to_string(ctx.vm, v)?;
    Ok(JsValue::String(sid))
}

/// Read the `storageArea` member — `null` default; missing /
/// `undefined` collapse to `null`, every other value (including
/// non-Storage Objects) is preserved verbatim.  WebIDL spells the
/// type as `Storage?`, but Chrome / Firefox / Safari all accept
/// arbitrary values here without brand-checking, and round-tripping
/// the user-supplied value is a strict superset of the spec
/// behaviour for the `Storage` / `null` cases.  No brand check is
/// performed in this implementation either.
fn read_storage_area(
    ctx: &mut NativeContext<'_>,
    opts_id: Option<ObjectId>,
    key: StringId,
) -> Result<JsValue, VmError> {
    let Some(opts_id) = opts_id else {
        return Ok(JsValue::Null);
    };
    let v = ctx
        .vm
        .get_property_value(opts_id, PropertyKey::String(key))?;
    Ok(match v {
        JsValue::Undefined => JsValue::Null,
        _ => v,
    })
}

fn native_storage_event_constructor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let mode = ctx.mode;
    // Pre-`install_host_data` reachability: every `host()` access is
    // gated by `host_if_bound` further down.  The constructor itself
    // does not touch HostData (no DOM wrappers, no per-VM side table),
    // so it works pre-init the same way `new Event(...)` does.
    let type_sid = type_arg(ctx, args, "StorageEvent")?;
    let init_arg = args.get(1).copied().unwrap_or(JsValue::Undefined);
    let base = parse_event_init(ctx, init_arg, "StorageEvent")?;
    let opts_id = match init_arg {
        JsValue::Object(id) => Some(id),
        _ => None,
    };
    let key_val = read_string_or_null(ctx, opts_id, ctx.vm.well_known.key)?;
    let old_val = read_string_or_null(ctx, opts_id, ctx.vm.well_known.old_value)?;
    let new_val = read_string_or_null(ctx, opts_id, ctx.vm.well_known.new_value)?;
    let url_val = read_url(ctx, opts_id, ctx.vm.well_known.url)?;
    let storage_area_val = read_storage_area(ctx, opts_id, ctx.vm.well_known.storage_area)?;

    let data = crate::vm::event_state::EventData::Storage {
        key: key_val,
        old_value: old_val,
        new_value: new_val,
        url: url_val,
        storage_area: storage_area_val,
    };
    let id = ctx.vm.typed_event(
        Some((this, mode)),
        type_sid,
        base,
        EventInterface::Storage,
        data,
    );
    Ok(JsValue::Object(id))
}
