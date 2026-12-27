# `DOMStringList` and the name lists of IndexedDB (`#11-idb-domstringlist`)

`IDBDatabase.objectStoreNames`, `IDBTransaction.objectStoreNames` and `IDBObjectStore.indexNames` return an Array. They
are `DOMStringList`s in the specification. One pull request adds the interface and uses it for the three.

## Specification

| Section | What it asks | Where |
|---|---|---|
| HTML §2.6.5 The DOMStringList interface | `[Exposed=(Window,Worker)]`, no constructor; `length`, `item` (null past the end), `contains`; indexed properties over the associated list | `vm/host/dom_string_list.rs`, `vm/host/legacy_own.rs` |
| IndexedDB §2 "create a sorted name list" | ascending order by code unit less than; a new `DOMStringList` | `elidex_indexeddb::sort_names`, `vm/host/indexeddb/value.rs` `sorted_name_list` |
| IndexedDB §4.4, §4.5, §4.10 | the three getters return such a list | `database.rs`, `object_store.rs`, `txn.rs` |
| HTML §2.7.4 StructuredSerializeInternal | the interface is not `[Serializable]`: `DataCloneError` | `serialized_value/classify.rs` |

## Decisions

- **The interface is one and is not part of IndexedDB** (specification: HTML defines it).
- **The associated list is in the object**, `ObjectKind::DOMStringList(Box<[StringId]>)`. It never changes and a
  `StringId` is permanent, so there is no side table, nothing for the collector to trace or prune, and no write path
  after creation.
- **The order is in `elidex-indexeddb`**, because the algorithm does not depend on the script engine. The names were in
  the order of `str`, which differs from code units where U+E000 to U+FFFF meets a surrogate pair.
- **Indexed properties use `legacy_own.rs`**, as `FileList` and `TouchList` do.

## Tests

`vm/tests/tests_indexeddb_name_lists.rs`: the six lists of an upgrade and of a normal transaction (type, order, members,
read-only indexed properties, clone, missing arguments, wrong receiver) and that a list does not change.
`tests_global_object_record.rs` holds that every kind of global has the interface.

## Not in this pull request

`#11-idb-connection-object-store-set`: a connection has its object store set (§2.1.1) and a store handle its index set,
which do not follow an upgrade by a later connection. The getters read the database each time, before and after this
change.
