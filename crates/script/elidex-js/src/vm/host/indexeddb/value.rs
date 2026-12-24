//! IndexedDB value / key / error marshalling (W3C IDB §7 ECMAScript
//! binding + §5.11 clone + §3 Exceptions).
//!
//! Marshalling only (CLAUDE.md Layering mandate): `JsValue` ↔ `IdbKey` /
//! value conversion + `BackendError` → `DOMException` mapping.  All key
//! encoding / ordering / key-path evaluation lives in the
//! `elidex-indexeddb` backend (`key.rs` / `key_path.rs`), which reads a clone
//! through [`JsCloneValue`].
//!
//! Note: keys are Number / String / Array (§7.4).  `Date` keys (backend
//! `IdbKey::Date`) stay unsupported even though the VM now has a `Date`
//! builtin: index keys are read from the stored JSON, which holds no Date, and
//! [`idb_key_to_js`] has no Date form.  An in-line `Date` key is valid in
//! §4.5 "add or put" step 11, which reads the clone, and the value is then
//! refused as not storable; an explicit one is refused by [`js_to_idb_key`].
//! `Date` keys and buffer-source keys (no backend variant) both wait on
//! `#11-idb-binary-key`; a `Date` *value* likewise waits
//! on `#11-idb-structured-clone-storage` (see `reject_non_json_storable`).

#![cfg(feature = "engine")]

use super::super::super::array_index::{OwnKey, OwnSnapshot};
use super::super::super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, PropertyKey, PropertyValue, StringId, VmError,
};
use super::super::super::VmInner;
use super::super::blob::BlobData;
use super::super::file::FileSideData;
use elidex_indexeddb::key_path::{KeyPathValue, ValueKind};
use elidex_indexeddb::KeyQuery;

/// Maximum nested-array key depth (matches the backend `key.rs` bound).
const MAX_KEY_DEPTH: usize = 64;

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

/// W3C IDB §7.4 "convert a value to a key": Number / String / Array →
/// `IdbKey`; anything else (undefined / null / boolean / NaN / object) →
/// `DataError`.
pub(crate) fn js_to_idb_key(
    ctx: &mut NativeContext<'_>,
    val: JsValue,
) -> Result<elidex_indexeddb::IdbKey, VmError> {
    js_to_idb_key_depth(ctx, val, 0)
}

fn js_to_idb_key_depth(
    ctx: &mut NativeContext<'_>,
    val: JsValue,
    depth: usize,
) -> Result<elidex_indexeddb::IdbKey, VmError> {
    match val {
        JsValue::Number(n) => {
            if n.is_nan() {
                return Err(dom_exc(ctx, "DataError", "NaN is not a valid key"));
            }
            Ok(elidex_indexeddb::IdbKey::Number(n))
        }
        JsValue::String(sid) => {
            // The backend stores string keys as UTF-8, so a lossy WTF-16→UTF-8
            // conversion of an unpaired surrogate (→ U+FFFD) would alias
            // distinct keys.  Reject such keys with `DataError` rather than
            // silently aliasing — same defensive stance as the `MAX_KEY_DEPTH`
            // array-depth rejection below (a faithful WTF-16 key store is
            // deferred to `#11-idb-binary-key`).
            match String::from_utf16(ctx.get_u16(sid)) {
                Ok(key) => Ok(elidex_indexeddb::IdbKey::String(key)),
                Err(_) => Err(dom_exc(
                    ctx,
                    "DataError",
                    "string key contains an unpaired surrogate (not representable)",
                )),
            }
        }
        JsValue::Object(id) => {
            let length = ctx.get_object(id).kind.array_len();
            match length {
                Some(len) => {
                    // The backend serializes a nested array key only while its
                    // depth is `< MAX_KEY_DEPTH`; a deeper array is silently
                    // serialized as empty (truncated), which would alias
                    // distinct keys.  Reject here so the backend never
                    // truncates (matches `elidex_indexeddb` `key.rs`
                    // `serialize_into`'s `depth < MAX_KEY_DEPTH` guard).
                    if depth >= MAX_KEY_DEPTH {
                        return Err(dom_exc(
                            ctx,
                            "DataError",
                            "key array nesting exceeds the maximum depth",
                        ));
                    }
                    // IndexedDB §7.4: snapshot length, then HasOwnProperty and Get
                    // in order. A getter can mutate later indices or trigger GC.
                    let mut roots = ctx.vm.push_stack_scope();
                    roots.stack.push(val);
                    let ctx = &mut NativeContext::new_call(&mut roots);
                    let mut keys = Vec::with_capacity(len.min(1024));
                    for i in 0..len {
                        let key = crate::vm::array_index::OwnKey::Dense(i);
                        let Some(prop) = key.ordinary(ctx.vm, id) else {
                            return Err(dom_exc(ctx, "DataError", "key array contains a hole"));
                        };
                        let elem = key.get(ctx.vm, id, prop)?;
                        keys.push(js_to_idb_key_depth(ctx, elem, depth + 1)?);
                    }
                    Ok(elidex_indexeddb::IdbKey::Array(keys))
                }
                None => Err(dom_exc(ctx, "DataError", "value is not a valid key")),
            }
        }
        // §7.4 also admits Date and buffer-source (ArrayBuffer / typed-array /
        // DataView) keys.  Date keys need the backend's key routes to carry an
        // `IdbKey::Date` (see the module note); binary keys need a backend
        // `IdbKey::Binary` variant (`elidex-indexeddb` `key.rs` reserves
        // `TAG_BINARY` but rejects it) — both deferred to `#11-idb-binary-key`.
        // Until then both → DataError (a Date / buffer source is an
        // `ObjectKind` the Object arm above does not admit).
        _ => Err(dom_exc(ctx, "DataError", "value is not a valid key")),
    }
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

    fn element(&mut self, v: JsValue, index: usize) -> Option<JsValue> {
        let JsValue::Object(id) = v else { return None };
        match OwnKey::Dense(index).ordinary(self.0, id)?.slot {
            PropertyValue::Data(value) => Some(value),
            PropertyValue::Accessor { .. } => None,
        }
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

    fn array_length(&mut self, v: JsValue) -> usize {
        match v {
            JsValue::Object(id) => self.0.get_object(id).kind.array_len().unwrap_or(0),
            _ => 0,
        }
    }

    fn string_key(&mut self, v: JsValue) -> Option<String> {
        match v {
            JsValue::String(s) => String::from_utf16(self.0.strings.get(s)).ok(),
            _ => None,
        }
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

/// W3C IDB §7.3 "convert a key to a value": `IdbKey` → `JsValue`.  An
/// `IdbKey::Date` is unreachable — no route stores one (`convert_to_key` can
/// produce one, and `holds_date` stops it from being stored) — so the arm
/// degrades it to its numeric ms value defensively rather than materializing a
/// `Date` object.
pub(crate) fn idb_key_to_js(vm: &mut VmInner, key: &elidex_indexeddb::IdbKey) -> JsValue {
    match key {
        elidex_indexeddb::IdbKey::Number(n) | elidex_indexeddb::IdbKey::Date(n) => {
            JsValue::Number(*n)
        }
        elidex_indexeddb::IdbKey::String(s) => JsValue::String(vm.strings.intern(s)),
        elidex_indexeddb::IdbKey::Array(items) => converted_array(vm, items, idb_key_to_js),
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

/// Walk the structured-cloned graph and reject any object kind that is
/// cloneable but NOT faithfully JSON-representable (the v1 IDB storage format
/// is `serde_json` TEXT).  Such kinds would be silently corrupted by
/// the JSON copy (→ `{}` / index-keyed object), so they must throw
/// `DataCloneError` until `#11-idb-structured-clone-storage` lands.  Operates
/// on the CLONE (plain data — no accessors), so traversal runs no user hooks.
/// `seen` breaks reference cycles: a back-edge is left for the JSON copy to
/// reject as a circular structure (also surfaced as `DataCloneError`).
fn reject_non_json_storable(
    ctx: &mut NativeContext<'_>,
    value: JsValue,
    seen: &mut std::collections::HashSet<ObjectId>,
) -> Result<(), VmError> {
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
        // Faithfully JSON-representable primitives (null / boolean / string /
        // finite number, incl. `-0`) are leaves.
        _ => return Ok(()),
    };
    if !seen.insert(id) {
        return Ok(());
    }
    let obj = ctx.vm.get_object(id);
    let proto = obj.prototype;
    let kind = match &obj.kind {
        // JSON-representable containers: recurse their stored data values.
        // The JSON copy holds an Array's elements only, so an Array with
        // another own enumerable string-keyed property is refused below.
        kind @ ObjectKind::Array { .. } => Kind::Array(kind.array_len().expect("Array")),
        // An ordinary object is JSON-representable UNLESS it is error-like (its
        // meaningful state — `message` / `name` — lives in non-enumerable
        // properties that `JSON.stringify` drops); decided below via `proto`.
        ObjectKind::Ordinary => Kind::Ordinary,
        // Cloneable but not JSON-representable → silent corruption under
        // `JSON.stringify`.  Reject upfront with the spec-correct type name.
        ObjectKind::Error { .. } => Kind::Reject("an Error"),
        // A Date is structured-cloneable but not JSON-representable: the JSON
        // copy would store `{}`.  Reject upfront — same stance as the other
        // cloneable-but-not-JSON kinds here — until
        // `#11-idb-structured-clone-storage` lands.
        ObjectKind::Date(_) => Kind::Reject("a Date"),
        // Stored as its primitive, which JSON writes as `null`.
        ObjectKind::NumberWrapper(n) if !n.is_finite() => {
            Kind::Reject("a Number object holding NaN or an infinity")
        }
        ObjectKind::RegExp { .. } => Kind::Reject("a RegExp"),
        ObjectKind::ArrayBuffer => Kind::Reject("an ArrayBuffer"),
        ObjectKind::Blob => Kind::Reject("a Blob"),
        ObjectKind::TypedArray { .. } => Kind::Reject("a typed array"),
        ObjectKind::DataView { .. } => Kind::Reject("a DataView"),
        // Primitive wrappers (Number/String/Boolean) JSON-serialize as their
        // primitive; everything else either can't reach here (unclonable, so
        // `clone_value` already threw) or is a leaf.
        _ => Kind::Leaf,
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
        Kind::Ordinary => {
            // `new Error(...)` / `new TypeError(...)` allocate `Ordinary` with
            // an error prototype (not `ObjectKind::Error`), so detect them by
            // walking the prototype chain to `Error.prototype`.
            if is_error_like(ctx.vm, proto) {
                return Err(reject_unstorable(ctx, "an Error"));
            }
            ctx.vm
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
                .collect()
        }
        Kind::Leaf => return Ok(()),
    };
    for child in children {
        reject_non_json_storable(ctx, child, seen)?;
    }
    Ok(())
}

/// Build the `DataCloneError` for a cloneable-but-not-JSON-storable value.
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

/// Whether `proto`'s prototype chain reaches `Error.prototype` (or
/// `AggregateError.prototype`) — i.e. the object is an `Error` instance or a
/// subclass thereof.
fn is_error_like(vm: &VmInner, mut proto: Option<ObjectId>) -> bool {
    while let Some(p) = proto {
        if vm.error_prototype == Some(p) || vm.aggregate_error_prototype == Some(p) {
            return true;
        }
        proto = vm.get_object(p).prototype;
    }
    false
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
    let clone = super::super::structured_clone::clone_value(vm, val)?;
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
