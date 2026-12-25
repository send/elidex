//! IndexedDB value / key / error marshalling (W3C IDB §7 ECMAScript
//! binding + §5.11 clone + §3 Exceptions).
//!
//! Marshalling only (CLAUDE.md Layering mandate): `JsValue` ↔ `IdbKey` /
//! value conversion + `BackendError` → `DOMException` mapping.  All key
//! encoding / ordering / conversion and key-path evaluation lives in the
//! `elidex-indexeddb` backend (`key.rs` / `key_convert.rs` / `key_path.rs`),
//! which reads a key argument through [`KeyArgument`] and a clone through
//! [`JsCloneValue`].
//!
//! Every type of key of §2.4 can be given and is given back.  A *value* that holds a
//! Date or a buffer, and so an in-line or index key of those types, waits on
//! `#11-idb-structured-clone-storage` (see [`reject_non_json_storable`]).

#![cfg(feature = "engine")]

use super::super::super::array_index::{OwnKey, OwnSnapshot};
use super::super::super::collections::Brand;
use super::super::super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, Property, PropertyKey, PropertyValue, StringId,
    VmError,
};
use super::super::super::VmInner;
use super::super::array_buffer::buffer_source_to_vec;
use super::super::array_buffer::create_array_buffer_from_bytes;
use super::super::blob::BlobData;
use super::super::file::FileSideData;
use elidex_indexeddb::key_convert::{convert_value_to_key, Converted, KeyInput, KeySource};
use elidex_indexeddb::key_path::{KeyPathValue, ValueKind};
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

/// The [`KeyPathValue`] reader over a structured clone, which holds own data
/// properties only: no read runs script.
pub(crate) struct JsCloneValue<'a>(pub(crate) &'a mut VmInner);

impl KeyPathValue for JsCloneValue<'_> {
    type Value = JsValue;
    type Identity = ObjectId;

    fn kind(&mut self, v: JsValue) -> ValueKind {
        let id = match v {
            JsValue::Undefined | JsValue::Empty => return ValueKind::Undefined,
            JsValue::Number(n) => return ValueKind::Number(n),
            JsValue::String(_) => return ValueKind::String,
            JsValue::Object(id) => id,
            JsValue::Null | JsValue::Boolean(_) | JsValue::BigInt(_) | JsValue::Symbol(_) => {
                return ValueKind::Other
            }
        };
        match self.0.get_object(id).kind {
            ObjectKind::Array { .. } => ValueKind::Array,
            ObjectKind::Date(ms) => ValueKind::Date(ms),
            ObjectKind::ArrayBuffer
            | ObjectKind::TypedArray { .. }
            | ObjectKind::DataView { .. } => ValueKind::Binary,
            ObjectKind::Blob => ValueKind::Blob,
            ObjectKind::File => ValueKind::File,
            _ => ValueKind::Object,
        }
    }

    #[allow(clippy::cast_precision_loss)] // lengths are far below 2^53
    fn own_property(&mut self, v: JsValue, name: &str) -> Option<JsValue> {
        let JsValue::Object(id) = v else { return None };
        // ECMA-262 §10.4.3.4 StringCreate step 8: the own `length` of a String
        // wrapper, which the VM does not store.
        if name == "length" {
            if let ObjectKind::StringWrapper(s) = self.0.get_object(id).kind {
                return Some(JsValue::Number(self.0.strings.get(s).len() as f64));
            }
        }
        // A key path identifier is never an array index (§2.5); elements are
        // read by `element`.  A name never interned names no property.
        let key = OwnKey::Named(PropertyKey::String(self.0.strings.lookup(name)?));
        match key.ordinary(self.0, id)?.slot {
            PropertyValue::Data(value) => Some(value),
            PropertyValue::Accessor { .. } => None,
        }
    }

    fn has_element(&mut self, v: JsValue, index: u32) -> bool {
        own_element(self.0, v, index).is_some()
    }

    fn element(&mut self, v: JsValue, index: u32) -> JsValue {
        match own_element(self.0, v, index).map(|p| p.slot) {
            Some(PropertyValue::Data(value)) => value,
            Some(PropertyValue::Accessor { .. }) | None => JsValue::Undefined,
        }
    }

    fn present_indices(&mut self, v: JsValue) -> Vec<u32> {
        let JsValue::Object(id) = v else {
            return Vec::new();
        };
        let keys = OwnSnapshot::new(self.0, id).map(OwnSnapshot::into_keys);
        keys.into_iter()
            .flatten()
            .filter_map(|key| match key {
                OwnKey::Dense(i) => u32::try_from(i).ok(),
                OwnKey::Named(_) => None,
            })
            .collect()
    }

    fn identity(&mut self, v: JsValue) -> Option<ObjectId> {
        match v {
            JsValue::Object(id) => Some(id),
            _ => None,
        }
    }

    fn stored_as_object(&mut self, v: JsValue) -> bool {
        let JsValue::Object(id) = v else { return false };
        !matches!(
            self.0.get_object(id).kind,
            ObjectKind::Array { .. }
                | ObjectKind::NumberWrapper(_)
                | ObjectKind::StringWrapper(_)
                | ObjectKind::BooleanWrapper(_)
                | ObjectKind::BigIntWrapper(_)
        )
    }

    fn string_utf16_len(&mut self, v: JsValue) -> usize {
        match v {
            JsValue::String(s) => self.0.strings.get(s).len(),
            _ => 0,
        }
    }

    fn array_length(&mut self, v: JsValue) -> u32 {
        match v {
            JsValue::Object(id) => array_length(self.0, id).unwrap_or(0),
            _ => 0,
        }
    }

    fn string_key(&mut self, v: JsValue) -> Vec<u16> {
        match v {
            JsValue::String(s) => self.0.strings.get(s).to_vec(),
            _ => Vec::new(),
        }
    }

    fn binary_key(&mut self, v: JsValue) -> Option<Vec<u8>> {
        buffer_source_to_vec(self.0, v).ok()
    }

    #[allow(clippy::cast_precision_loss)] // sizes are far below 2^53
    fn blob_size(&mut self, v: JsValue) -> f64 {
        self.blob(v).map_or(0.0, |blob| blob.bytes.len() as f64)
    }

    fn blob_type(&mut self, v: JsValue) -> String {
        self.blob(v)
            .map_or_else(String::new, |blob| self.0.strings.get_utf8(blob.type_sid))
    }

    fn file_name(&mut self, v: JsValue) -> String {
        self.file(v)
            .map_or_else(String::new, |file| self.0.strings.get_utf8(file.name))
    }

    fn file_last_modified(&mut self, v: JsValue) -> f64 {
        self.file(v).map_or(0.0, |file| file.last_modified_ms)
    }
}

impl JsCloneValue<'_> {
    /// The bytes and type of a Blob or File.
    fn blob(&self, v: JsValue) -> Option<&BlobData> {
        let JsValue::Object(id) = v else { return None };
        self.0.blob_data.get(&id)
    }

    fn file(&self, v: JsValue) -> Option<&FileSideData> {
        let JsValue::Object(id) = v else { return None };
        self.0.file_data.get(&id)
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
        IdbKey::Array(items) => converted_array(vm, items, idb_key_to_js),
    }
}

/// An array of `items`, each converted by `convert`.  The converted values stay
/// rooted on the VM stack while later ones are allocated.
pub(super) fn converted_array<T>(
    vm: &mut VmInner,
    items: &[T],
    convert: impl Fn(&mut VmInner, &T) -> JsValue,
) -> JsValue {
    let mut roots = vm.push_stack_scope();
    let base = roots.stack.len();
    for item in items {
        let value = convert(&mut roots, item);
        roots.stack.push(value);
    }
    let elems = roots.stack.split_off(base);
    JsValue::Object(roots.create_array_object(elems))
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

/// Walk the structured-cloned graph and reject every object whose kind is not
/// one the JSON storage form is known to hold: a plain object, an Array, and a
/// Number (finite), String or Boolean object.  The JSON copy would silently
/// corrupt another kind (→ `{}` / index-keyed object), so it must throw
/// `DataCloneError` until `#11-idb-structured-clone-storage` lands.  Operates
/// on the CLONE (plain data — no accessors), so traversal runs no user hooks.
/// `seen` breaks reference cycles: a back-edge is left for the JSON copy to
/// reject as a circular structure (also surfaced as `DataCloneError`).
fn reject_non_json_storable(
    ctx: &mut NativeContext<'_>,
    value: JsValue,
    seen: &mut std::collections::HashSet<ObjectId>,
) -> Result<(), VmError> {
    // The clone can be deeper than the native stack: the serializer does not
    // recurse, and this walk does.
    crate::stack_guard::ensure_stack().map_err(|_| VmError::resource_limit())?;
    // Classify into an owned result first so the `&Object` borrow is released
    // before `dom_exc` / the recursion re-borrow `ctx`.
    enum Kind {
        Array(usize),
        Ordinary,
        Reject(&'static str),
        Leaf,
    }
    let id = match value {
        JsValue::Object(id) => id,
        // §5.11 v1 JSON storage: these structured-cloneable PRIMITIVES are not
        // faithfully JSON-representable, so `JSON.stringify` would silently
        // corrupt them — a nested `undefined` property is dropped, `NaN` /
        // `±Infinity` become `null`, and a `BigInt` throws.  Reject to match
        // both the no-silent-corruption stance and the existing top-level
        // `undefined` rejection (the `None` arm of `clone_to_json`).  `-0` is
        // intentionally NOT rejected: JSON stores it as `0` and `-0 === 0`, a
        // negligible loss (faithful preservation is part of
        // `#11-idb-structured-clone-storage`).
        JsValue::Undefined => return Err(reject_unstorable(ctx, "undefined")),
        JsValue::Number(n) if !n.is_finite() => {
            let label = if n.is_nan() {
                "NaN"
            } else if n > 0.0 {
                "Infinity"
            } else {
                "-Infinity"
            };
            return Err(reject_unstorable(ctx, label));
        }
        JsValue::BigInt(_) => return Err(reject_unstorable(ctx, "a BigInt")),
        // The clone step refuses a Symbol before this.
        JsValue::Symbol(_) => return Err(reject_unstorable(ctx, "a Symbol")),
        // An absent element of an Array: the walk below does not reach it.
        JsValue::Empty => return Err(reject_unstorable(ctx, "an empty slot")),
        // Faithfully JSON-representable primitives (null / boolean / string /
        // finite number, incl. `-0`) are leaves.
        JsValue::Null | JsValue::Boolean(_) | JsValue::String(_) | JsValue::Number(_) => {
            return Ok(())
        }
    };
    if !seen.insert(id) {
        return Ok(());
    }
    let obj = ctx.vm.get_object(id);
    let kind = match &obj.kind {
        // JSON-representable containers: recurse their stored data values.
        // The JSON copy holds an Array's elements only, so an Array with
        // another own enumerable string-keyed property is refused below.
        kind @ ObjectKind::Array { .. } => Kind::Array(kind.array_len().expect("Array")),
        ObjectKind::Ordinary => Kind::Ordinary,
        // Stored as their primitive.
        ObjectKind::NumberWrapper(n) if n.is_finite() => Kind::Leaf,
        ObjectKind::StringWrapper(_) | ObjectKind::BooleanWrapper(_) => Kind::Leaf,
        // Every other kind is refused, so that one that is added later is not
        // stored as something else (JSON writes most of them as `{}`).
        kind => Kind::Reject(unstorable_label(kind)),
    };
    let children: Vec<JsValue> = match kind {
        Kind::Reject(label) => return Err(reject_unstorable(ctx, label)),
        Kind::Array(len) => {
            for key in OwnSnapshot::new(ctx.vm, id)?.into_keys() {
                match key {
                    // Only present indices can contribute children to this
                    // cloned data graph.
                    OwnKey::Dense(i) if i < len => {
                        if let Some(prop) = key.ordinary(ctx.vm, id) {
                            let child = key.get(ctx.vm, id, prop)?;
                            reject_non_json_storable(ctx, child, seen)?;
                        }
                    }
                    OwnKey::Named(PropertyKey::String(name))
                        if key.ordinary(ctx.vm, id).is_some_and(|p| p.enumerable) =>
                    {
                        let name = ctx.vm.strings.get_utf8(name);
                        return Err(reject_unstorable(
                            ctx,
                            &format!("an Array with a property named '{name}'"),
                        ));
                    }
                    _ => {}
                }
            }
            return Ok(());
        }
        Kind::Ordinary => ctx
            .vm
            .get_object(id)
            .storage
            .iter_properties(&ctx.vm.shapes)
            .filter_map(|(_, val, attrs)| {
                if !attrs.enumerable || attrs.is_accessor {
                    return None;
                }
                match val {
                    PropertyValue::Data(v) => Some(*v),
                    PropertyValue::Accessor { .. } => None,
                }
            })
            .collect(),
        Kind::Leaf => return Ok(()),
    };
    for child in children {
        reject_non_json_storable(ctx, child, seen)?;
    }
    Ok(())
}

/// What the refusal of [`reject_non_json_storable`] calls an object.
fn unstorable_label(kind: &ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Collection(store) => match store.brand {
            Brand::Map => "a Map",
            Brand::Set => "a Set",
        },
        ObjectKind::Error => "an Error",
        ObjectKind::Date(_) => "a Date",
        ObjectKind::NumberWrapper(_) => "a Number object holding NaN or an infinity",
        ObjectKind::BigIntWrapper(_) => "a BigInt object",
        ObjectKind::RegExp { .. } => "a RegExp",
        ObjectKind::ArrayBuffer => "an ArrayBuffer",
        ObjectKind::Blob => "a Blob",
        ObjectKind::TypedArray { .. } => "a typed array",
        ObjectKind::DataView { .. } => "a DataView",
        ObjectKind::CryptoKey => "a CryptoKey",
        _ => "an object of this kind",
    }
}

/// Build the `DataCloneError` for a cloneable-but-not-JSON-storable value.  The
/// refusal and its message are VM-defined: the spec stores every such value.
pub(super) fn reject_unstorable(ctx: &mut NativeContext<'_>, label: &str) -> VmError {
    dom_exc(
        ctx,
        "DataCloneError",
        format!(
            "{label} is not yet storable in IndexedDB \
             (structured-clone storage of this type is deferred)"
        ),
    )
}

/// W3C IDB §5.11 "clone a value" steps 3-4 (the caller does steps 2 and 5,
/// which make the transaction inactive around them).  The clone is left on the
/// VM stack: the caller's stack scope keeps it alive until [`clone_to_json`] is
/// done.
///
/// # Errors
///
/// What the clone throws: a getter's exception, or `DataCloneError` for an
/// unsupported type anywhere in the graph.
pub(crate) fn clone_for_storage(vm: &mut VmInner, val: JsValue) -> Result<JsValue, VmError> {
    let clone = super::super::serialized_value::structured_clone(vm, val)?;
    vm.stack.push(clone);
    Ok(clone)
}

/// The JSON storage form of a clone made by [`clone_for_storage`]; runs no
/// script.  Storing the clone itself is `#11-idb-structured-clone-storage`.
///
/// # Errors
///
/// `DataCloneError` (VM-defined) for a clone the JSON form cannot hold: see
/// [`reject_non_json_storable`], a cycle, or nesting beyond the JSON depth cap.
/// Primitive wrappers are stored as their primitive (a non-finite Number
/// wrapper is refused).
pub(crate) fn clone_to_json(
    ctx: &mut NativeContext<'_>,
    clone: JsValue,
) -> Result<String, VmError> {
    reject_non_json_storable(ctx, clone, &mut std::collections::HashSet::new())?;
    match super::super::super::natives_json::stringify_data_graph(ctx, clone) {
        Ok(Some(json)) => Ok(json),
        Ok(None) | Err(_) => Err(dom_exc(
            ctx,
            "DataCloneError",
            "value could not be cloned for IndexedDB storage (not JSON-representable)",
        )),
    }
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

/// Deserialize a backend JSON value blob back to a `JsValue` (read path).
pub(crate) fn json_to_js(vm: &mut VmInner, json: &str) -> JsValue {
    super::super::super::natives_json::parse_json_str(vm, json).unwrap_or(JsValue::Undefined)
}
