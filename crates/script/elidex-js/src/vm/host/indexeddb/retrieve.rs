//! `getAll()` / `getAllKeys()` / `getAllRecords()` on `IDBObjectStore` and
//! `IDBIndex`: "create a request to retrieve multiple items" (W3C `IndexedDB`
//! 3.0).  Marshalling only; the retrieval is `elidex-indexeddb`'s.

#![cfg(feature = "engine")]

use elidex_indexeddb::cursor::CursorDirection;
use elidex_indexeddb::{KeyQuery, RecordSource, RequestOperation, RetrievalKind};

use super::super::super::coerce;
use super::super::super::value::{JsValue, NativeContext, ObjectId, PropertyKey, VmError};
use super::{cursor, index, object_store, request, value};

/// The converted `IDBGetAllOptions` dictionary.
struct GetAllOptions {
    query: JsValue,
    count: Option<u32>,
    direction: CursorDirection,
}

/// The method's source handle.
#[derive(Clone, Copy)]
enum SourceHandle {
    Store(ObjectId),
    Index(ObjectId),
}

/// WebIDL `[EnforceRange] unsigned long` of a `count`; `undefined` is an absent
/// one.
fn convert_count(ctx: &mut NativeContext<'_>, val: JsValue) -> Result<Option<u32>, VmError> {
    if val == JsValue::Undefined {
        return Ok(None);
    }
    let n = coerce::to_number(ctx.vm, val)?;
    coerce::enforce_range_unsigned(n, u32::MAX, "unsigned long", "IDB count").map(Some)
}

/// WebIDL conversion to `IDBGetAllOptions`, reading the members in
/// lexicographical order.
fn convert_options(ctx: &mut NativeContext<'_>, val: JsValue) -> Result<GetAllOptions, VmError> {
    let mut options = GetAllOptions {
        query: JsValue::Null,
        count: None,
        direction: CursorDirection::Next,
    };
    let id = match val {
        JsValue::Undefined | JsValue::Null => return Ok(options),
        JsValue::Object(id) => id,
        _ => return Err(VmError::type_error("IDBGetAllOptions: not an object")),
    };
    let count = member(ctx, id, "count")?;
    options.count = convert_count(ctx, count)?;
    let direction = member(ctx, id, "direction")?;
    options.direction = cursor::parse_direction(ctx, Some(direction))?;
    let query = member(ctx, id, "query")?;
    if query != JsValue::Undefined {
        options.query = query;
    }
    Ok(options)
}

fn member(ctx: &mut NativeContext<'_>, id: ObjectId, name: &str) -> Result<JsValue, VmError> {
    let key = PropertyKey::String(ctx.vm.strings.intern(name));
    ctx.vm.get_property_value(id, key)
}

fn create_request_to_retrieve_multiple_items(
    ctx: &mut NativeContext<'_>,
    handle: SourceHandle,
    kind: RetrievalKind,
    method: &str,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let first = args.first().copied().unwrap_or(JsValue::Undefined);
    // WebIDL converts the arguments before the method steps run: the options of
    // getAllRecords(), the `count` of the other two.
    let (options, count) = if kind == RetrievalKind::Record {
        (Some(convert_options(ctx, first)?), None)
    } else {
        let count = args.get(1).copied().unwrap_or(JsValue::Undefined);
        (None, convert_count(ctx, count)?)
    };
    // Steps 1-5.
    let (handle_id, txn, source) = match handle {
        SourceHandle::Store(id) => {
            let (db_name, store_name, txn) = object_store::store_ctx(ctx, id)?;
            object_store::require_store_live(ctx, &db_name, &store_name, method)?;
            object_store::require_active(ctx, txn, method)?;
            let source = RecordSource::ObjectStore {
                db_name,
                store_name,
            };
            (id, txn, source)
        }
        SourceHandle::Index(id) => {
            let (db_name, store_name, index_name, txn) = index::index_ctx(ctx, id)?;
            index::require_index_live(ctx, &db_name, &store_name, &index_name, method)?;
            object_store::require_active(ctx, txn, method)?;
            let source = RecordSource::Index {
                db_name,
                store_name,
                index_name,
            };
            (id, txn, source)
        }
    };
    // Steps 8 and 9.  `undefined` and `null` take step 9 to an unbounded range
    // in the order "next"; the `count` argument is kept for them, where step 9.2
    // would read a member the dictionary does not have.
    let (query, count, direction) = match options {
        Some(o) => (o.query, o.count, o.direction),
        None if matches!(first, JsValue::Undefined | JsValue::Null)
            || value::is_potentially_valid_key_range(ctx.vm, first) =>
        {
            (first, count, CursorDirection::Next)
        }
        None => {
            let o = convert_options(ctx, first)?;
            (o.query, o.count, o.direction)
        }
    };
    let range = value::value_to_key_range(ctx, query, false)?.map(KeyQuery::into_range);
    let op = RequestOperation::GetAll {
        source,
        kind,
        range,
        direction,
        count,
    };
    // A getter run above may have aborted the transaction; `issue` checks again.
    request::issue(ctx, handle_id, txn, op, None)
}

fn on_store(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    kind: RetrievalKind,
    method: &str,
) -> Result<JsValue, VmError> {
    let id = object_store::require_store_this(ctx, this, method)?;
    create_request_to_retrieve_multiple_items(ctx, SourceHandle::Store(id), kind, method, args)
}

fn on_index(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    kind: RetrievalKind,
    method: &str,
) -> Result<JsValue, VmError> {
    let id = index::require_index_this(ctx, this, method)?;
    create_request_to_retrieve_multiple_items(ctx, SourceHandle::Index(id), kind, method, args)
}

pub(super) fn native_os_get_all(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    on_store(ctx, this, args, RetrievalKind::Value, "getAll")
}

pub(super) fn native_os_get_all_keys(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    on_store(ctx, this, args, RetrievalKind::Key, "getAllKeys")
}

pub(super) fn native_os_get_all_records(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    on_store(ctx, this, args, RetrievalKind::Record, "getAllRecords")
}

pub(super) fn native_index_get_all(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    on_index(ctx, this, args, RetrievalKind::Value, "getAll")
}

pub(super) fn native_index_get_all_keys(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    on_index(ctx, this, args, RetrievalKind::Key, "getAllKeys")
}

pub(super) fn native_index_get_all_records(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    on_index(ctx, this, args, RetrievalKind::Record, "getAllRecords")
}
