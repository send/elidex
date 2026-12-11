//! `CharacterData.prototype` intrinsic (WHATWG DOM §4.10).
//!
//! Sits between `Node.prototype` and Text / Comment wrappers:
//!
//! ```text
//! comment wrapper
//!   → CharacterData.prototype   (this intrinsic)
//!     → Node.prototype
//!       → EventTarget.prototype
//!         → Object.prototype
//!
//! text wrapper
//!   → Text.prototype            (`vm/host/text_proto.rs`)
//!     → CharacterData.prototype (this intrinsic)
//!       → Node.prototype
//!         → EventTarget.prototype
//!           → Object.prototype
//! ```
//!
//! Implemented members:
//!
//! - Accessors: `data` (read/write), `length` (read-only, UTF-16
//!   code unit count).
//! - Methods:   `appendData`, `insertData`, `deleteData`,
//!   `replaceData`, `substringData`.
//!
//! Web IDL receiver and argument checks precede dispatch to the registered
//! DOM handler. CharacterData storage and UTF-16 operations live in the DOM layer.

#![cfg(feature = "engine")]

use super::super::shape;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyStorage, VmError,
};
use super::super::wrapper_intern::{WrapperKey, WrapperKind};
use super::super::{NativeFn, VmInner};
use super::event_target::{primary_host_entity, require_receiver};

use elidex_ecs::{Entity, NodeKind};

impl VmInner {
    /// Allocate `CharacterData.prototype` whose parent is
    /// `Node.prototype`.  Must run after `register_node_prototype`.
    pub(in crate::vm) fn register_character_data_prototype(&mut self) {
        let node_proto = self
            .node_prototype
            .expect("register_character_data_prototype called before register_node_prototype");
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(node_proto),
            extensible: true,
        });
        self.character_data_prototype = Some(proto_id);
        self.install_character_data_accessors(proto_id);
        self.install_character_data_methods(proto_id);
        // ChildNode mixin (WHATWG §5.2.2) — `before` / `after` /
        // `replaceWith` / `remove` are installed identically on
        // `Element.prototype`.
        self.install_child_node_mixin(proto_id);
    }

    fn install_character_data_accessors(&mut self, proto_id: ObjectId) {
        // `data` (RW).
        self.install_accessor_pair(
            proto_id,
            self.well_known.data,
            native_char_data_get_data,
            Some(native_char_data_set_data),
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        // `length` (RO) — UTF-16 code unit count.
        self.install_accessor_pair(
            proto_id,
            self.well_known.length,
            native_char_data_get_length,
            None,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
    }

    fn install_character_data_methods(&mut self, proto_id: ObjectId) {
        for (name_sid, func) in [
            (
                self.well_known.append_data,
                native_char_data_append_data as NativeFn,
            ),
            (self.well_known.insert_data, native_char_data_insert_data),
            (self.well_known.delete_data, native_char_data_delete_data),
            (self.well_known.replace_data, native_char_data_replace_data),
            (
                self.well_known.substring_data,
                native_char_data_substring_data,
            ),
        ] {
            self.install_native_method(proto_id, name_sid, func, shape::PropertyAttrs::METHOD);
        }
    }
}

// ---------------------------------------------------------------------------
// VM-boundary helpers
// ---------------------------------------------------------------------------

/// Check the primary wrapper before DOM access. Retained primary wrappers
/// preserve the VM's per-member fallback while the document is unbound.
fn character_data_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<Option<Entity>, VmError> {
    let wrong_receiver = || VmError::type_error("CharacterData requires a CharacterData receiver");
    if ctx.vm.is_bound() {
        let entity = require_receiver(ctx, this, "CharacterData", method, |kind| {
            matches!(
                kind,
                NodeKind::Text
                    | NodeKind::CdataSection
                    | NodeKind::Comment
                    | NodeKind::ProcessingInstruction
            )
        })?
        .ok_or_else(wrong_receiver)?;
        return Ok(Some(entity));
    }
    let JsValue::Object(id) = this else {
        return Err(wrong_receiver());
    };
    let entity = primary_host_entity(ctx.vm, id).ok_or_else(wrong_receiver)?;
    let key = WrapperKey::entity(entity, WrapperKind::CharacterDataNode);
    if ctx.vm.get_wrapper(key) == Some(id) {
        Ok(None)
    } else {
        Err(wrong_receiver())
    }
}

fn require_arguments(args: &[JsValue], count: usize, method: &str) -> Result<(), VmError> {
    if args.len() < count {
        return Err(VmError::type_error(format!(
            "{method} requires {count} arguments"
        )));
    }
    Ok(())
}

/// Coerce the arg at `idx` via WebIDL `unsigned long` (ToUint32,
/// ECMA-262 §7.1.9) — the spec-mandated conversion for CharacterData
/// offsets.  Unlike a naive `to_number + floor`, this wraps
/// out-of-range / negative inputs mod 2^32 before range-checking
/// against the data length (WebIDL `unsigned long`, ToUint32).  Returns the
/// uint32 packaged as a `JsValue::Number` so the caller can hand it
/// straight to the handler dispatch (the dom-api `require_usize_arg`
/// extracts via `JsValue::Number(n) as usize`).
fn coerce_offset_arg(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    idx: usize,
) -> Result<JsValue, VmError> {
    let arg = args.get(idx).copied().unwrap_or(JsValue::Undefined);
    let n = super::super::coerce::to_uint32(ctx.vm, arg)?;
    Ok(JsValue::Number(f64::from(n)))
}

/// Coerce the arg at `idx` to a string (ToString) and rewrap as
/// `JsValue::String(StringId)` so the bridge's `prepare_arg` can
/// materialize it as a primitive `String` for the handler.
fn coerce_string_arg(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    idx: usize,
) -> Result<JsValue, VmError> {
    let arg = args.get(idx).copied().unwrap_or(JsValue::Undefined);
    let sid = super::super::coerce::to_string(ctx.vm, arg)?;
    Ok(JsValue::String(sid))
}

// ---------------------------------------------------------------------------
// Natives: accessors
// ---------------------------------------------------------------------------

fn native_char_data_get_data(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = character_data_receiver(ctx, this, "data")? else {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    };
    super::dom_bridge::invoke_dom_api(ctx, "data.get", entity, &[])
}

fn native_char_data_set_data(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = character_data_receiver(ctx, this, "data")? else {
        return Ok(JsValue::Undefined);
    };
    // DOM §4.10 annotates data with Web IDL LegacyNullToEmptyString.
    let coerced = if matches!(args.first(), Some(JsValue::Null)) {
        JsValue::String(ctx.vm.well_known.empty)
    } else {
        coerce_string_arg(ctx, args, 0)?
    };
    super::dom_bridge::invoke_dom_api(ctx, "data.set", entity, &[coerced])
}

fn native_char_data_get_length(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = character_data_receiver(ctx, this, "length")? else {
        return Ok(JsValue::Number(0.0));
    };
    super::dom_bridge::invoke_dom_api(ctx, "length.get", entity, &[])
}

// ---------------------------------------------------------------------------
// Natives: methods
// ---------------------------------------------------------------------------

fn native_char_data_append_data(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = character_data_receiver(ctx, this, "appendData")? else {
        return Ok(JsValue::Undefined);
    };
    require_arguments(args, 1, "appendData")?;
    let data_arg = coerce_string_arg(ctx, args, 0)?;
    super::dom_bridge::invoke_dom_api(ctx, "appendData", entity, &[data_arg])
}

fn native_char_data_insert_data(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = character_data_receiver(ctx, this, "insertData")? else {
        return Ok(JsValue::Undefined);
    };
    require_arguments(args, 2, "insertData")?;
    let offset_arg = coerce_offset_arg(ctx, args, 0)?;
    let data_arg = coerce_string_arg(ctx, args, 1)?;
    super::dom_bridge::invoke_dom_api(ctx, "insertData", entity, &[offset_arg, data_arg])
}

fn native_char_data_delete_data(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = character_data_receiver(ctx, this, "deleteData")? else {
        return Ok(JsValue::Undefined);
    };
    require_arguments(args, 2, "deleteData")?;
    let offset_arg = coerce_offset_arg(ctx, args, 0)?;
    let count_arg = coerce_offset_arg(ctx, args, 1)?;
    super::dom_bridge::invoke_dom_api(ctx, "deleteData", entity, &[offset_arg, count_arg])
}

fn native_char_data_replace_data(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = character_data_receiver(ctx, this, "replaceData")? else {
        return Ok(JsValue::Undefined);
    };
    require_arguments(args, 3, "replaceData")?;
    let offset_arg = coerce_offset_arg(ctx, args, 0)?;
    let count_arg = coerce_offset_arg(ctx, args, 1)?;
    let data_arg = coerce_string_arg(ctx, args, 2)?;
    super::dom_bridge::invoke_dom_api(
        ctx,
        "replaceData",
        entity,
        &[offset_arg, count_arg, data_arg],
    )
}

fn native_char_data_substring_data(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = character_data_receiver(ctx, this, "substringData")? else {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    };
    require_arguments(args, 2, "substringData")?;
    let offset_arg = coerce_offset_arg(ctx, args, 0)?;
    let count_arg = coerce_offset_arg(ctx, args, 1)?;
    super::dom_bridge::invoke_dom_api(ctx, "substringData", entity, &[offset_arg, count_arg])
}
