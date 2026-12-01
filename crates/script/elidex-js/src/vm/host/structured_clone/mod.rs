//! HTML §2.7.11 `structuredClone(value, options?)`. For an empty transfer list,
//! the VM combines StructuredSerialize (§2.7.5) and StructuredDeserialize
//! (§2.7.7) in a single recursive pass.
//!
//! Phase 2 is *same-realm* only — every produced object's prototype
//! is the target realm's corresponding intrinsic (which here equals
//! the source realm's, since there is exactly one realm).  Cross-
//! realm / worker clone lands with the cross-window postMessage
//! tranche (plan §Deferred #15 / PR5d).
//!
//! ## Algorithm
//!
//! - Primitive values other than Symbols pass through. Object values dispatch
//!   on [`ObjectKind`]. Unsupported kinds produce `DataCloneError`; HTML
//!   §2.7.4 checks Symbols at step 6, platform objects at step 21, and
//!   callable objects at step 22.
//! - A cycle memo (source `ObjectId` → cloned `ObjectId`) makes
//!   `a.self = a` round-trip and shared references observe the same
//!   cloned identity on the output side.  **Memo insert happens
//!   before the recursive content walk** so self-references resolve
//!   against the just-allocated placeholder rather than re-cloning.
//!
//! ## GC contract
//!
//! [`clone_value`] runs under the native-call invariant
//! (`vm.gc_enabled == false`) — intermediate allocations cannot be
//! swept mid-clone and therefore do not need temp-root protection.
//! A `debug_assert!` captures the precondition; when the GC safety
//! token refactor lands (see `project_gc_safety_token.md`), the
//! assert becomes a type-level proof.
//!
//! ## Deferred types
//!
//! - Date / Map / Set — VM not yet implemented (§Deferred #10).
//! - TypedArray / DataView — PR5-typed-array (§Deferred #11).
//! - File / FileList — §Deferred #12.
//! - ImageData / ImageBitmap — §Deferred #13.
//! - Transferable objects (MessagePort / OffscreenCanvas) — §Deferred
//!   #14.  The `options.transfer` slot is therefore restricted to
//!   `undefined` / `[]`; a non-empty transfer list throws
//!   `DataCloneError` until the Phase 3 wiring lands.

#![cfg(feature = "engine")]

use std::collections::HashMap;

use super::super::value::{JsValue, NativeContext, ObjectId, ObjectKind, PropertyKey, VmError};
use super::super::VmInner;

mod classify;
mod clone;

use classify::{classify, CloneKind};
use clone::{
    alloc_wrapper, clone_array, clone_array_buffer, clone_blob, clone_crypto_key, clone_data_view,
    clone_error, clone_ordinary, clone_regexp, clone_typed_array, data_clone_error,
    is_error_like_proto,
};

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Clone `input` using the fused no-transfer path described above.
///
/// Returns the cloned value on success, or a
/// `DOMException("DataCloneError")` when the input contains an
/// unsupported type.  Primitive inputs pass through unchanged.
///
/// # Panics (debug builds)
///
/// Panics if `vm.gc_enabled` is `true` — clone allocates without
/// temp-rooting intermediates, which is safe only while the GC is
/// disabled (the guarantee held by every native-function entry).
pub(crate) fn clone_value(vm: &mut VmInner, input: JsValue) -> Result<JsValue, VmError> {
    debug_assert!(
        !vm.gc_enabled,
        "clone_value requires gc_enabled == false (native-call invariant); allocations here are not temp-rooted",
    );
    let mut memo: HashMap<ObjectId, ObjectId> = HashMap::new();
    clone_recursive(vm, input, &mut memo)
}

// ---------------------------------------------------------------------------
// Recursive worker
// ---------------------------------------------------------------------------

pub(super) fn clone_recursive(
    vm: &mut VmInner,
    input: JsValue,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<JsValue, VmError> {
    let src_id = match input {
        // Strings and BigInts use permanent pool handles.
        JsValue::Empty
        | JsValue::Undefined
        | JsValue::Null
        | JsValue::Boolean(_)
        | JsValue::Number(_)
        | JsValue::String(_)
        | JsValue::BigInt(_) => return Ok(input),
        // HTML §2.7.4 step 6 rejects Symbol primitives.
        JsValue::Symbol(_) => return Err(data_clone_error(vm, "Symbol")),
        JsValue::Object(id) => id,
    };

    if let Some(&cloned) = memo.get(&src_id) {
        return Ok(JsValue::Object(cloned));
    }

    // Snapshot the fields we need from the source object up-front so
    // the subsequent `alloc_object` (which takes `&mut vm`) does not
    // run while we still hold a `&Object` borrow.
    let src_obj = vm.get_object(src_id);
    let src_proto = src_obj.prototype;
    let kind_kind = classify(&src_obj.kind);

    match kind_kind {
        // An `Ordinary` object whose prototype is `error_prototype`
        // (or any Error-subclass prototype that chains to it) is a
        // user-constructed `new Error(...) / new TypeError(...)` —
        // the elidex ctors allocate Ordinary with `ObjectKind::Ordinary`
        // rather than `ObjectKind::Error`, so we detect them by
        // prototype identity.  Routing through `clone_error`
        // preserves the proto chain so `instanceof TypeError` holds
        // on the clone; a plain `{}` still falls through to
        // `clone_ordinary`.
        CloneKind::Ordinary if is_error_like_proto(vm, src_proto) => {
            clone_error(vm, src_id, src_proto, memo)
        }
        CloneKind::Ordinary => clone_ordinary(vm, src_id, memo),
        CloneKind::Array => clone_array(vm, src_id, memo),
        CloneKind::RegExp => {
            let new_id = clone_regexp(vm, src_id)?;
            if let JsValue::Object(id) = new_id {
                memo.insert(src_id, id);
            }
            Ok(new_id)
        }
        CloneKind::Error => clone_error(vm, src_id, src_proto, memo),
        CloneKind::NumberWrapper(n) => Ok(JsValue::Object(alloc_memoized_wrapper(
            vm,
            src_id,
            ObjectKind::NumberWrapper(n),
            vm.number_prototype,
            memo,
        ))),
        // HTML §2.7.4 step 12 records [[DateValue]]; §2.7.7 step 11 creates the new Date.
        CloneKind::Date(t) => Ok(JsValue::Object(alloc_memoized_wrapper(
            vm,
            src_id,
            ObjectKind::Date(t),
            vm.date_prototype,
            memo,
        ))),
        CloneKind::StringWrapper(sid) => Ok(JsValue::Object(alloc_memoized_wrapper(
            vm,
            src_id,
            ObjectKind::StringWrapper(sid),
            vm.string_prototype,
            memo,
        ))),
        CloneKind::BooleanWrapper(b) => Ok(JsValue::Object(alloc_memoized_wrapper(
            vm,
            src_id,
            ObjectKind::BooleanWrapper(b),
            vm.boolean_prototype,
            memo,
        ))),
        CloneKind::BigIntWrapper(id) => Ok(JsValue::Object(alloc_memoized_wrapper(
            vm,
            src_id,
            ObjectKind::BigIntWrapper(id),
            vm.bigint_prototype,
            memo,
        ))),
        CloneKind::ArrayBuffer => Ok(JsValue::Object(clone_array_buffer(vm, src_id, memo)?)),
        CloneKind::Blob => Ok(JsValue::Object(clone_blob(vm, src_id, memo))),
        CloneKind::TypedArray => Ok(JsValue::Object(clone_typed_array(vm, src_id, memo)?)),
        CloneKind::DataView => Ok(JsValue::Object(clone_data_view(vm, src_id, memo)?)),
        CloneKind::CryptoKey => Ok(JsValue::Object(clone_crypto_key(vm, src_id, memo)?)),
        CloneKind::Unclonable(label) => Err(data_clone_error(vm, label)),
    }
}

/// Memoize this wrapper so repeated source references share one clone.
/// HTML §2.7.4 steps 2 and 27 reuse and record serialized objects; §2.7.7
/// steps 2 and 24 do the same when rebuilding them.
fn alloc_memoized_wrapper(
    vm: &mut VmInner,
    src: ObjectId,
    kind: ObjectKind,
    proto: Option<ObjectId>,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> ObjectId {
    let new_id = alloc_wrapper(vm, kind, proto);
    memo.insert(src, new_id);
    new_id
}

// ---------------------------------------------------------------------------
// Global registration
// ---------------------------------------------------------------------------

impl VmInner {
    /// Install `window.structuredClone` — runs during
    /// `register_globals()` after `register_blob_global()` /
    /// `register_array_buffer_global()` so the wrapper-allocation
    /// helpers have their prototypes in place.
    pub(in crate::vm) fn register_structured_clone_global(&mut self) {
        let name = "structuredClone";
        let fn_id = self.create_native_function(name, native_structured_clone);
        let name_sid = self.strings.intern(name);
        self.globals.insert(name_sid, JsValue::Object(fn_id));
    }
}

/// HTML §2.7.11 `structuredClone(value, options?)` binding.
///
/// Binding-level checks: missing `value` → sync `TypeError`,
/// non-empty `options.transfer` → sync `DataCloneError`
/// (transferable objects are deferred to Phase 3; a non-empty list
/// is therefore never satisfiable).
///
/// All post-binding failures (unsupported `ObjectKind` inside
/// `value`) throw `DOMException("DataCloneError")` synchronously —
/// structuredClone is itself synchronous (no Promise wrapping), so
/// the error surface is the standard throw path.
pub(super) fn native_structured_clone(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(&value) = args.first() else {
        return Err(VmError::type_error(
            "Failed to execute 'structuredClone' on 'Window': 1 argument required, but only 0 present.",
        ));
    };

    // `options.transfer` validation — `undefined` / missing is the
    // only pass through path in Phase 2.  Empty array is also OK.
    // Any other truthy object triggers DataCloneError (transferable
    // semantics not yet wired).
    let options = args.get(1).copied().unwrap_or(JsValue::Undefined);
    validate_transfer(ctx, options)?;

    clone_value(ctx.vm, value)
}

fn validate_transfer(ctx: &mut NativeContext<'_>, options: JsValue) -> Result<(), VmError> {
    match options {
        JsValue::Undefined | JsValue::Null => Ok(()),
        JsValue::Object(opts_id) => {
            // WebIDL dictionary conversion: ordinary `Get` walks
            // proto chain and fires getters — a `storage.get` direct
            // read would silently skip accessor-defined / inherited
            // `transfer` entries.
            let transfer_key = PropertyKey::String(ctx.vm.strings.intern("transfer"));
            let transfer_val = ctx.vm.get_property_value(opts_id, transfer_key)?;
            ensure_empty_transfer_list(
                ctx,
                transfer_val,
                "Failed to execute 'structuredClone' on 'Window'",
            )
        }
        _ => Err(VmError::type_error(
            "Failed to execute 'structuredClone' on 'Window': The provided value is not of type 'StructuredSerializeOptions'.",
        )),
    }
}

/// Validate a transfer-list argument as a WebIDL
/// `sequence<object>` that resolves to an empty list.
///
/// Phase 2 restriction: real transferable objects are not yet
/// supported, so a non-empty list throws `DataCloneError`.  A
/// non-iterable Object (e.g. a plain `{}`, or an Object whose
/// `@@iterator` is undefined) throws `TypeError` per WebIDL §3.2.21
/// step 3, mirroring the TypeError thrown for non-Object
/// primitives.  Shared by `structuredClone`'s
/// `StructuredSerializeOptions.transfer` and
/// `window.postMessage`'s transfer argument (legacy and dict form).
pub(super) fn ensure_empty_transfer_list(
    ctx: &mut NativeContext<'_>,
    transfer: JsValue,
    err_prefix: &str,
) -> Result<(), VmError> {
    match transfer {
        JsValue::Undefined | JsValue::Null => Ok(()),
        JsValue::Object(obj_id) => {
            // ⚠ Dense-Array read, so an Array whose `Symbol.iterator` is
            // overridden does not go through §3.2.21 step 2's `GetMethod`.
            // Slot: `#11-webidl-sequence-dense-array-fast-path`.
            if let ObjectKind::Array { elements } = &ctx.vm.get_object(obj_id).kind {
                if elements.is_empty() {
                    return Ok(());
                }
                return Err(VmError::dom_exception(
                    ctx.vm.well_known.dom_exc_data_clone_error,
                    format!("{err_prefix}: Transferable objects are not yet supported."),
                ));
            }
            // Non-Array object → probe `@@iterator` (WebIDL §3.2.21
            // step 2-3).  Missing `@@iterator` → TypeError, not
            // DataCloneError.
            let iter_key = PropertyKey::Symbol(ctx.vm.well_known_symbols.iterator);
            let iter_method = ctx.vm.get_property_value(obj_id, iter_key)?;
            let iter_fn = match iter_method {
                JsValue::Undefined | JsValue::Null => {
                    return Err(VmError::type_error(format!(
                        "{err_prefix}: transfer is not iterable"
                    )));
                }
                JsValue::Object(id) if ctx.vm.get_object(id).kind.is_callable() => iter_method,
                _ => {
                    return Err(VmError::type_error(format!(
                        "{err_prefix}: @@iterator is not callable"
                    )));
                }
            };
            // Invoke the iterator and probe just the first `next()`.
            // Empty iterable → OK; non-empty → DataCloneError (Phase
            // 2 does not support transferables).
            let iter = ctx.vm.call_value(iter_fn, transfer, &[])?;
            if !matches!(iter, JsValue::Object(_)) {
                return Err(VmError::type_error(format!(
                    "{err_prefix}: @@iterator must return an object"
                )));
            }
            // A throw from `iter_next` itself means the iterator's
            // own `.next()` raised — per ECMA-262 §7.4.9 / §7.4.10
            // (IteratorStep / IteratorStepValue), the spec sets
            // `iteratorRecord.[[Done]] = true` and propagates the
            // completion WITHOUT invoking `IteratorClose`.  WebIDL
            // §3.2.21.1 "Creating a sequence from an iterable" inherits
            // that behaviour via `?`.  Same convention documented
            // in `headers.rs` (`parse_init`) and `blob.rs`
            // (`blob_ctor_parts`); propagating the error via `?`
            // is spec-compliant.
            if ctx.vm.iter_next(iter)?.is_none() {
                Ok(())
            } else {
                // Non-empty iteration is an abrupt completion
                // from OUR loop body (not the iterator
                // itself), so `IteratorClose` must run before
                // surfacing the Phase 2 limitation (§7.4.11
                // IteratorClose).  A `.return()` throw takes
                // precedence over the triggering abrupt.
                if let Some(close_err) = ctx.vm.iter_close(iter).err() {
                    return Err(close_err);
                }
                Err(VmError::dom_exception(
                    ctx.vm.well_known.dom_exc_data_clone_error,
                    format!("{err_prefix}: Transferable objects are not yet supported."),
                ))
            }
        }
        _ => Err(VmError::type_error(format!(
            "{err_prefix}: transfer is not iterable"
        ))),
    }
}
