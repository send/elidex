//! IndexedDB key / error marshalling (W3C IDB §7 ECMAScript binding +
//! §3 Exceptions).
//!
//! Marshalling only (CLAUDE.md Layering mandate): `JsValue` ↔ `IdbKey`
//! conversion + `BackendError` → `DOMException` mapping.  All key encoding /
//! ordering / conversion and key-path evaluation lives in the `elidex-indexeddb`
//! backend (`key.rs` / `key_convert.rs` / `key_path.rs`), which reads a key
//! argument through [`KeyArgument`].  A value is stored as the record that
//! `vm/host/serialized_value` makes of it.

#![cfg(feature = "engine")]

use std::convert::Infallible;

use super::super::super::array_index::OwnKey;
use super::super::super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, Property, StringId, VmError,
};
use super::super::super::VmInner;
use super::super::array_buffer::buffer_source_to_vec;
use super::super::array_buffer::create_array_buffer_from_bytes;
use elidex_indexeddb::key_convert::{convert_value_to_key, Converted, KeyInput, KeySource};
use elidex_indexeddb::{IdbKey, KeyQuery};

/// Map a backend [`elidex_indexeddb::BackendError`] to a `DOMException`
/// wrapper `ObjectId` with the spec-mandated `name` (W3C IDB §3).
pub(super) fn backend_error_to_dom_exception(
    vm: &mut VmInner,
    err: &elidex_indexeddb::BackendError,
) -> ObjectId {
    let name_sid = vm.strings.intern(err.dom_exception_name());
    dom_exception_object(vm, name_sid, &err.to_string())
}

/// Create a sorted name list (§2) with `names`: a new `DOMStringList`.
pub(super) fn sorted_name_list(vm: &mut VmInner, mut names: Vec<String>) -> JsValue {
    elidex_indexeddb::sort_names(&mut names);
    let strings = names.iter().map(|name| vm.strings.intern(name)).collect();
    JsValue::Object(vm.create_dom_string_list(strings))
}

/// A new `DOMException` wrapper.
pub(super) fn dom_exception_object(vm: &mut VmInner, name: StringId, message: &str) -> ObjectId {
    match vm.build_dom_exception(name, message) {
        JsValue::Object(id) => id,
        _ => unreachable!("build_dom_exception returned a non-object"),
    }
}

/// Build a synchronously-thrown `DOMException`-tagged [`VmError`] (e.g.
/// `DataError` for an invalid key, `TransactionInactiveError`).
pub(crate) fn dom_exc(
    ctx: &mut NativeContext<'_>,
    name: &str,
    message: impl Into<String>,
) -> VmError {
    let sid = ctx.vm.strings.intern(name);
    VmError::dom_exception(sid, message.into())
}

/// Map a [`elidex_indexeddb::BackendError`] to a synchronously-thrown
/// `DOMException` [`VmError`] — for schema operations (`createObjectStore`
/// / `deleteObjectStore`) that throw directly rather than returning a
/// request (W3C IDB §4.4 / §4.5).
pub(crate) fn backend_error_as_throw(
    ctx: &mut NativeContext<'_>,
    err: &elidex_indexeddb::BackendError,
) -> VmError {
    dom_exc(ctx, err.dom_exception_name(), err.to_string())
}

/// Classify an existence-probe error from a store / index liveness guard: a
/// `NotFoundError` means the store / index was deleted (the §4.5 / §4.6
/// "has been deleted" → `InvalidStateError` case, with `deleted_msg`); any
/// OTHER backend error is a genuine failure (`UnknownError`, …) and must
/// surface as itself, never be masked as a deletion.
pub(super) fn deleted_or_throw(
    ctx: &mut NativeContext<'_>,
    err: &elidex_indexeddb::BackendError,
    deleted_msg: &str,
) -> VmError {
    match err {
        elidex_indexeddb::BackendError::NotFoundError(_) => {
            dom_exc(ctx, "InvalidStateError", deleted_msg.to_string())
        }
        other => backend_error_as_throw(ctx, other),
    }
}

/// W3C IDB §7.4 "convert a value to a key" for a key argument: "invalid value"
/// and "invalid type" are a `DataError`, and what a getter throws is thrown.
pub(crate) fn js_to_idb_key(ctx: &mut NativeContext<'_>, val: JsValue) -> Result<IdbKey, VmError> {
    let converted = {
        let mut roots = ctx.vm.push_stack_scope();
        roots.stack.push(val);
        convert_value_to_key(&mut KeyArgument(&mut roots), val)?
    };
    match converted {
        Converted::Key(key) => Ok(key),
        Converted::InvalidValue => Err(dom_exc(
            ctx,
            "DataError",
            "NaN, an invalid Date, a detached buffer, or an array that has a hole, \
             an invalid entry, a cycle or too many levels is not a valid key",
        )),
        Converted::InvalidType => Err(dom_exc(ctx, "DataError", "value is not a valid key")),
    }
}

/// A key argument, whose Arrays can have getters.  The caller holds a stack
/// scope for the whole conversion, in which the input and every object read stay
/// rooted: the id of a collected Array could be given to another one, which
/// would then be in `seen`.
struct KeyArgument<'a>(&'a mut VmInner);

impl KeySource for KeyArgument<'_> {
    type Value = JsValue;
    type Id = ObjectId;
    type Error = VmError;

    fn kind(&mut self, v: JsValue) -> KeyInput<ObjectId> {
        let id = match v {
            JsValue::Number(n) => return KeyInput::Number(n),
            JsValue::String(s) => return KeyInput::String(self.0.strings.get(s).to_vec()),
            JsValue::Object(id) => id,
            _ => return KeyInput::Other,
        };
        if let Some(length) = array_length(self.0, id) {
            return KeyInput::Array { id, length };
        }
        match self.0.get_object(id).kind {
            ObjectKind::Date(ms) => KeyInput::Date(ms),
            ObjectKind::ArrayBuffer
            | ObjectKind::TypedArray { .. }
            | ObjectKind::DataView { .. } => KeyInput::Binary(buffer_source_to_vec(self.0, v).ok()),
            _ => KeyInput::Other,
        }
    }

    fn has_own_index(&mut self, array: JsValue, index: u32) -> Result<bool, VmError> {
        Ok(own_element(self.0, array, index).is_some())
    }

    fn get_index(&mut self, array: JsValue, index: u32) -> Result<JsValue, VmError> {
        let entry = self
            .0
            .get_element(array, JsValue::Number(f64::from(index)))?;
        if matches!(entry, JsValue::Object(_)) {
            self.0.stack.push(entry);
        }
        Ok(entry)
    }
}

/// The `length` of an Array; `None` for any other object.
fn array_length(vm: &VmInner, id: ObjectId) -> Option<u32> {
    let length = vm.get_object(id).kind.array_len()?;
    // ECMA-262 §10.4.2: an Array's length is below 2^32.
    Some(u32::try_from(length).unwrap_or(u32::MAX))
}

/// The own property `index` of an Array.
fn own_element(vm: &mut VmInner, array: JsValue, index: u32) -> Option<Property> {
    let JsValue::Object(id) = array else {
        return None;
    };
    OwnKey::Dense(index as usize).ordinary(vm, id)
}

/// "Is a potentially valid key range" (W3C IDB): a key range, or a value of a
/// type that "convert a value to a key" does not call "invalid type".  Decided
/// by the type alone: VM-defined, where step 2 converts the value, which would
/// run an array's getters once more than the conversion that follows.
pub(super) fn is_potentially_valid_key_range(vm: &VmInner, val: JsValue) -> bool {
    match val {
        JsValue::Number(_) | JsValue::String(_) => true,
        JsValue::Object(id) => matches!(
            vm.get_object(id).kind,
            ObjectKind::IdbKeyRange
                | ObjectKind::Array { .. }
                | ObjectKind::Date(_)
                | ObjectKind::ArrayBuffer
                | ObjectKind::TypedArray { .. }
                | ObjectKind::DataView { .. }
        ),
        _ => false,
    }
}

/// W3C IDB §7.3 "convert a key to a value".  An object result (a Date, an
/// `ArrayBuffer`, an Array) is new and in no root: the caller roots it before it
/// allocates again.
pub(crate) fn idb_key_to_js(vm: &mut VmInner, key: &IdbKey) -> JsValue {
    match key {
        IdbKey::Number(n) => JsValue::Number(*n),
        IdbKey::Date(ms) => JsValue::Object(vm.create_date(*ms)),
        IdbKey::String(units) => JsValue::String(vm.strings.intern_utf16(units)),
        IdbKey::Binary(bytes) => JsValue::Object(create_array_buffer_from_bytes(vm, bytes.clone())),
        IdbKey::Array(items) => idb_keys_to_js(vm, items),
    }
}

/// An array of the values of `keys`, in no root as [`idb_key_to_js`]'s result
/// is.
pub(super) fn idb_keys_to_js(vm: &mut VmInner, keys: &[IdbKey]) -> JsValue {
    let Ok(array) = converted_array(vm, keys, |vm, key| {
        Ok::<_, Infallible>(idb_key_to_js(vm, key))
    });
    array
}

/// An array of `items`, each converted by `convert`; the first error of
/// `convert` gives no array.  The converted values stay rooted on the VM stack
/// while later ones are allocated.
pub(super) fn converted_array<T, E>(
    vm: &mut VmInner,
    items: impl IntoIterator<Item = T>,
    mut convert: impl FnMut(&mut VmInner, T) -> Result<JsValue, E>,
) -> Result<JsValue, E> {
    let mut roots = vm.push_stack_scope();
    let base = roots.stack.len();
    for item in items {
        let value = convert(&mut roots, item)?;
        roots.stack.push(value);
    }
    let elems = roots.stack.split_off(base);
    Ok(JsValue::Object(roots.create_array_object(elems)))
}

/// W3C IDB "convert a value to a key range" with `val` (a missing argument is
/// undefined) and the null disallowed flag; `None` is the unbounded key range.
pub(crate) fn value_to_key_range(
    ctx: &mut NativeContext<'_>,
    val: JsValue,
    null_disallowed: bool,
) -> Result<Option<KeyQuery>, VmError> {
    // Step 1: a key range is returned as it is.
    if let JsValue::Object(id) = val {
        if matches!(ctx.get_object(id).kind, ObjectKind::IdbKeyRange) {
            let range = ctx
                .vm
                .idb_key_range_states
                .get(&id)
                .cloned()
                .ok_or_else(|| VmError::type_error("IDBKeyRange state missing"))?;
            return Ok(Some(KeyQuery::Range(range)));
        }
    }
    // Step 2: undefined or null.
    if matches!(val, JsValue::Undefined | JsValue::Null) {
        return if null_disallowed {
            Err(dom_exc(ctx, "DataError", "a key or key range is required"))
        } else {
            Ok(None)
        };
    }
    // Steps 3-5: the range containing only the key.
    Ok(Some(KeyQuery::Key(js_to_idb_key(ctx, val)?)))
}

/// [`value_to_key_range`] with the null disallowed flag set, which leaves no
/// unbounded result.
pub(crate) fn value_to_bounded_key_range(
    ctx: &mut NativeContext<'_>,
    val: JsValue,
) -> Result<KeyQuery, VmError> {
    let Some(query) = value_to_key_range(ctx, val, true)? else {
        unreachable!("step 2 throws for every value that would give an unbounded range")
    };
    Ok(query)
}

/// WebIDL required-argument arity check — overload resolution rejects a call
/// with too few arguments with a `TypeError` *before* any coercion runs
/// (`open()`, `store.add()`, `IDBKeyRange.only()`, … all have a required
/// first argument).  Returns the argument at `index`; an explicit `undefined`
/// at that position IS a supplied argument and is returned for normal
/// coercion.  `required` is the operation's total required-argument count
/// (for the diagnostic message).
pub(crate) fn require_arg(
    args: &[JsValue],
    index: usize,
    interface: &str,
    method: &str,
    required: usize,
) -> Result<JsValue, VmError> {
    args.get(index).copied().ok_or_else(|| {
        VmError::type_error(format!(
            "Failed to execute '{method}' on '{interface}': \
             {required} argument{} required, but only {} present.",
            if required == 1 { "" } else { "s" },
            args.len()
        ))
    })
}
