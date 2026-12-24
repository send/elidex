# The serialized value: one record type, one serializer, and IndexedDB storage on it

**Rev 3** (2026-12-25). Base `bebc18dd8` (origin/main). Program plan with per-PR sections; each PR gets its own
`/elidex-plan-review` pass on its section before it starts. Slots: `#11-vm-structured-clone-layering-seam` (umbrella,
Owner VM P4; its children S1, S2a-1 and S2a-2 are written by the CI/tools lane), `#11-idb-structured-clone-storage`,
`#11-idb-binary-key`, `#11-structured-clone-ordinary-platform-objects`,
`#11-vm-ordinary-object-construction-states-its-kind` (§7).
Paths that start with `vm/` are relative to `crates/script/elidex-js/src/`. Nothing in this memo was built or run; a
fact that needs a run is marked *not run*.

## §0. What changes and why

HTML §2.7.4 to §2.7.7 define structured cloning as two operations with a record between them: serialize a value to a
realm-independent record, deserialize a record to a new value. elidex has no such record. `clone_value`
(`vm/host/structured_clone.rs`) copies a `JsValue` graph straight to another `JsValue` graph, and every place that
needs the value to leave the VM writes JSON instead: IndexedDB (`clone_to_json` in `vm/host/indexeddb/value.rs`),
`history.state` (`vm/host/structured_serialize.rs`) and worker messages (`serialize_message` in
`vm/host/worker_scope.rs`). JSON cannot hold most of what the algorithm clones, so IndexedDB refuses Date, Map,
typed arrays, Blob, `undefined`, NaN, BigInt and cycles, changes holes to `null`, copies shared references, and
turns `-0` into `0`; a store with an index also fails on an unpaired surrogate or 200 levels of nesting, because the
backend parses the JSON again to compute index keys.

This program adds the record as a Rust type in a new small crate with no dependency on the VM, writes the VM's one
serializer and one deserializer against it, and makes IndexedDB store the record's versioned bytes. Key extraction,
index keys and key injection then run on the record, in the backend, with no JSON and no VM. Date and binary keys
follow from the same change: once a value can hold a Date or a buffer, a key path can yield one.

Two more defects are closed on the way because the serializer is where they live. Twenty interfaces are built as
plain objects (`ObjectKind::Ordinary`), so the clone copies them as plain objects where HTML §2.7.4 step 21 throws
`DataCloneError`; and nothing stops the twenty-first from doing the same.

## §1. Scope, order, settled input

**The children, their names, and the edges between them.** This table is the one place they are stated; the rest of
the memo refers to it. Production lines are estimates read off the code (§5); tests are extra; "moved" is code that
changes file and not content.

| Name | Content | Adds | Deletes | Needs | Closes |
|---|---|---|---|---|---|
| S1 | crate `elidex-serialized-value` (NEW): record type, builder, validation, bytes codec | 760 | 0 | — | — |
| KEY | `IdbKey` gains binary, string keys become UTF-16; explicit Date / binary keys at every entry point | 200 | 30 | — | part of `#11-idb-binary-key` |
| S2a-1 | the VM's serializer and deserializer; every caller of `clone_value` moved to them; `clone_value` deleted | 970 + 285 moved | 590 + 285 moved | S1 | — |
| S2a-2 | the platform-object kind, the census, and the steps of DOMException, DOMRect, DOMRectReadOnly, ImageData | 305 | 20 | S2a-1 | `#11-structured-clone-ordinary-platform-objects`, `#11-domrect-serializable`, `#11-imagedata-serializable`, `#11-domexception-serializable` |
| S2b | IndexedDB stores the bytes; key path, index keys and injection on the record; JSON path deleted | 560 | 575 | S2a-2, KEY | `#11-idb-structured-clone-storage`, `#11-idb-binary-key` |
| P0 | mechanical: every ordinary object under `vm/` is made by a constructor that states what it is | 280 | 1,000 | S2b | `#11-vm-ordinary-object-construction-states-its-kind` |

**Order: S1 and KEY → S2a-1 → S2a-2 → S2b → P0.** S1 merges directly before S2a-1, once S2a-1's PR exists. KEY may
land at any point before S2b. S2a-1 lands before E2 of the native-error program (§4.8). P0 lands after S2b, in a slot
agreed with the other lanes and in a form agreed with VM P4.

**S2a as one PR or two.** As one PR it adds 1,275 production lines of new code and re-adds 285 moved lines
(`classify`), which a diff counts as 1,560 added; it deletes 610 and the 285. That passes 1,300, so the plan cuts
it, and cuts it so that there is never a second serializer: S2a-1 writes the serializer and the deserializer, moves
all four callers and deletes `clone_value` while IndexedDB still stores JSON; S2a-2 adds the kind, the census and
the four serializable interfaces. The line between them is fixed by one rule: an interface's kind changes in the
same PR as its steps, so no page that clones a DOMException today gets an exception in between.

**Why the other cuts (from the edge matrix, §2.3).**
- *S2b apart from S2a.* The cut is at the crate boundary: S2a is everything inside the VM, S2b everything inside
  `elidex-indexeddb` plus the call sites. After S2a-1 `clone_for_storage` is deserialize(serialize(value)), which is
  IndexedDB §5.11 steps 3 and 4 as written, so the whole IndexedDB suite runs both directions before the storage
  form changes. S2b removes the deserialize half from the write path (§4.3).
- *KEY before S2b.* If values were stored first, a record whose index key path yields a Date or a buffer would be
  stored with no index entry: today that `put` is refused loudly, and it would become silently wrong until the keys
  exist. With KEY first there is no such state: explicit keys work after KEY, in-line and index keys work when S2b
  lands the record reader, and no temporary refusal is written.
- *P0 last.* It rewrites the creation of every ordinary object under `vm/` (the count is in §4.2), which meets every
  lane that edits `vm/` and shares a surface with the native-construct work (the receiver `do_new` makes,
  `promote_to_error`). Nothing before it depends on it: from S2a-2 the census catches what exists (§4.2).

**Who writes what.** Moving `structuredClone` and `window.postMessage` onto the record was a child of VM P4's
umbrella; it is now part of S2a-1 and the CI/tools lane writes it. The umbrella keeps two children (§7.1).

**Settled input** (not reopened here): the type lives in a new crate under `crates/core/`; record and bytes are
separate; the VM side is the only serializer and deserializer; the type carries every `CloneKind` from S1; one way
to carry platform objects with no dependency on an API crate; no reading path for old JSON values. Two small PRs
land first: `reject_non_json_storable` refusing every kind JSON cannot hold (branch `idb-refuse-lossy-values`), and
the U+0000 mark in string keys with unreadable keys reported as errors (branch `idb-nul-in-string-keys`).

**The four conditions set on this plan, and where each is answered.**
1. *Record and bytes are separate*: §4.1 (the record, memory form) and §4.4 (bytes, one way of writing a record). A
   worker message can carry the record itself; transfer and shared memory later add record variants that the bytes
   never encode, so the bytes version does not move.
2. *The type carries every `CloneKind`*: the table in §4.1, one row per variant of `CloneKind`.
3. *One way to carry platform objects*: §4.2, the open form (interface identifier plus named fields).
4. *A receiver for the period with two serializers*: there is no such period. S2a-1 deletes `clone_value` in the PR
   that adds the serializer. What remains are the two JSON paths, with their children (§7.1).

## §2. Coupled invariants

### §2.1 Axes

- **A. Graph fidelity.** The record reproduces identity (cycles, shared references, two views on one buffer), holes,
  own properties of Arrays, property order, UTF-16 strings, `-0`, NaN.
- **B. Bytes.** Versioned; the decoder reads untrusted input without panic and with allocation bounded by the input.
- **C. Keys.** Extraction, index keys and injection give what IndexedDB §7.1 / §7.2 give on the deserialized clone;
  key bytes sort in the order of §2.4.
- **D. Script re-entry and timing.** Getters run once, in the order of HTML §2.7.4; the transaction is inactive
  while they run; every error is thrown at the step the specification names.
- **E. GC.** The record holds no `ObjectId`. Sources stay rooted while serializing, targets while deserializing.
- **F. Platform objects.** Recognized by construction; carried in one open form; secrets marked.
- **G. Coexistence.** From S2a-1 there is one serializer and one deserializer. Two JSON paths stand in for them until
  their children land (history, worker); no JSON reader remains for IndexedDB after S2b.

### §2.2 Intersections (each pair, one line; "—" = no shared mechanism)
| Pair | Where the two meet |
|---|---|
| A × B | the decoder accepts only canonical input (§4.4), so encode(decode(b)) = b and every accepted byte string is a record the serializer could have produced |
| A × C | the key path reads a record node's own properties: §4.3 lists what each node kind owns (Array `length` and named properties, String wrapper `length`, RegExp `lastIndex`, Error `message`) |
| A × D | property order in the record is the order of the Get calls; a property deleted by an earlier getter is skipped (step 28.4.1 HasOwnProperty) |
| A × E | the serializer's memo maps `ObjectId` to `NodeId`; a source collected mid-walk could have its id reused and alias another node, so memoized sources stay on the stack scope |
| A × F | a platform node is a node like any other: it takes part in identity (two references to one Blob give one node) |
| A × G | every caller reads a kind through the one `classify`; the JSON paths do not read it at all, which is why they differ (F × G) |
| B × C | key bytes (`key_data`) and value bytes are separate columns with separate codecs; the value codec has no order requirement |
| B × D | decoding happens in the backend when the request runs, never during a getter; a decode failure is the request's `NotReadableError` (IndexedDB §6.2 step 3) |
| B × E | — (the decoder produces a record, no VM object) |
| B × F | an unknown interface identifier decodes (the codec does not know interfaces) and fails at deserialize (HTML §2.7.7 step 23.2); a `Field::Secret` (NEW) field has its own tag so storage can find it without knowing interfaces |
| B × G | the bytes carry a version; the column changes from TEXT to BLOB and no code reads the old form (§4.4) |
| C × D | in-line key errors stay synchronous: the record exists before the request does, so §4.5 step 11 runs on it in the native call |
| C × E | key extraction and injection run on the record and allocate nothing in the VM |
| C × F | a Blob's `size` / `type` are read from the platform node's fields by name (§4.3) |
| C × G | `KeyPathValue` and both its readers are deleted in S2b; one definition of "own property of a clone" remains |
| D × E | a getter can drop the last reference to a later source: the key snapshot and Map / Set snapshots are rooted before the first Get |
| D × F | serialization steps run in step 28.3, after the memory entry; none of the interfaces in scope runs script |
| D × G | `structuredClone` and `window.postMessage` take the serializer's order of effects in S2a-1, which a page can see: the order test is a `structuredClone` test (§5.3) |
| E × F | interface state lives in per-VM side tables keyed by `ObjectId`; deserialization allocates the object, roots it, then fills the table |
| E × G | — |
| F × G | the JSON shortcuts (history, worker) do not go through `classify`; a platform object there is still written as `{}` until their children land (§7.1) |

### §2.3 Edge matrix (what decided the PR cuts)

| Edge | Today | Decided by | PR |
|---|---|---|---|
| value holds Date / Map / buffer / Blob / `undefined` / NaN / BigInt / cycle | `put` throws `DataCloneError` (VM-defined) | A, B | S2b |
| hole, shared reference, wrapper object, `-0` | stored changed, no error | A | S2b |
| unpaired surrogate or deep nesting in an indexed store | request fails `UnknownError` | A, B, C | S2b |
| explicit Date / binary key (`cmp`, key range, `put` key, `get`, `delete`) | `DataError` | C | KEY |
| in-line or index key path yields Date / binary | value refused | A × C | S2b (needs KEY) |
| unpaired surrogate in a key string | `DataError` (VM-defined) | C | KEY |
| generated key injected into an Array or a wrapper | refused (`storage_can_inject`) | A × C | S2b |
| generated key injected into a node that keeps no properties (a Date) | refused | A × C | S2b (§4.3 overlay) |
| platform object built as `Ordinary` | cloned as a plain object | F | S2a-2 (the kind and the census); P0 (creation that cannot omit it) |
| `structuredClone` of 2,000 levels; getter order of `structuredClone` | `RangeError`; `clone_value`'s order | D, G | S2a-1 |
| stored bytes unreadable | not possible (JSON parse error is `Internal`) | B × D | S2b |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 2, 27 | memory hit / insert | serializer memo (`ObjectId` → `NodeId`) | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 5, 6 | primitive; Symbol throws | `Value` variants | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 8–13 | Boolean / Number / BigInt / String / Date / RegExp | `classify` arms → leaf nodes | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 14.1, 14.2 | shared buffer (not in the VM: throws); detached throws; copy | `Node::ArrayBuffer` | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 15 | out of bounds throws; DataView / typed array | `Node::View`, buffer serialized first | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 16, 17, 28.1, 28.2 | Map / Set, snapshot then entries | work-stack frames | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 18 | Error and not a platform object | `Node::Error`; accompanying data VM-defined (18.7) | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 19, 25, 28.4 | Array / plain object, own enumerable keys | `Node::Array` / `Node::Object` | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 20, 28.3 | serializable platform object | `Node::Platform`, steps table | ✓ in scope: Blob, CryptoKey (S2a-1), DOMException, DOMRect ×2, ImageData (S2a-2) | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 21 | any other platform object throws | `ObjectKind::PlatformObject` (NEW) and the dedicated kinds | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 22, 23, 24 | callable / other internal slots / exotic throw | `classify` → `Unclonable` | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 26, 29 | same-agent-cluster restriction | none: no kind in the VM sets it | ✓ (vacuous) | no |
| WHATWG HTML §2.7.6 StructuredSerializeForStorage ( value ) | 1 | forStorage = true | `serialize_for_storage` (NEW) | ✓ | yes |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 2, 24 | memory | node table = slots of the stack scope | ✓ | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 7–21 | one branch per [[Type]] | deserializer pass 1 | ✓ | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 15 | buffer allocation failure → `DataCloneError` | pass 1 | ✓ | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 22 | Error: prototype by name, `message` attributes | pass 1 | ✓ seven names | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 23, 25.4 | interface not exposed throws; deserialization steps | steps table lookup by identifier | ✓ | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 25.1–25.3 | Map / Set / properties | deserializer pass 2 | ✓ | no |
| INDEXEDDB 3 §2.4 Keys | compare two keys, 3 and 6 | type order; number / date / string / binary / array | `IdbKey` `Ord` and `serialize` | ✓ five types | yes |
| INDEXEDDB 3 §5.11 Clone a value | 2–5 | inactive around the clone | `clone_value_guarded` | ✓ | yes |
| INDEXEDDB 3 §6.1 Object store storage operation | 1.1.3, 4, 5 | inject; store; index keys | `resolve_key`, `store_record`, `update_indexes_for_put` | ✓ | yes |
| INDEXEDDB 3 §6.2 Object store retrieval operations | 3 | read error → `NotReadableError` | `BackendError::NotReadable` (NEW) | ✓ | no |
| INDEXEDDB 3 §7.1 Extract a key from a value | evaluate, 4 | String length / Array length / Blob size, type / File name, lastModified / own property | `evaluate_string` on the record | ✓ seven branches | yes |
| INDEXEDDB 3 §7.2 Inject a key into a value | check 4–5; inject 4–7 | missing hop creates `{}`; last hop CreateDataProperty | `could_inject`, `inject_key` (NEW) | ✓ | yes |
| INDEXEDDB 3 §7.3 Convert a key to a value | 3 | number / string / date / binary / array | `idb_key_to_js` | ✓ five types | no |
| INDEXEDDB 3 §7.4 Convert a value to a key | 3 | Number / Date / String / buffer source (shared, detached) / Array (seen, hole) / otherwise | `js_to_idb_key`, `convert` | ✓ six branches | yes |
| FILEAPI §3 The Blob Interface and Binary Data | serialization steps 1–3 | snapshot state, bytes, type | steps table entry "Blob" | ✓ | yes |
| Web Cryptography API §13.5 Serialization and deserialization steps | 1–5 | type, extractable, algorithm, usages, handle | steps table entry "CryptoKey" | ✓ | yes |
| Geometry Interfaces L1 §7 Structured serialization | DOMRect steps 1–4 | x, y, width, height | steps table entries (S2a-2) | ✓ DOMRect, DOMRectReadOnly; the other five interfaces of §7 are not in the VM | yes |
| Web IDL §4.4 DOMException | serialization steps 1–4 | name, message; [[Stack]] when the VM has one; no other accompanying data | steps table entry "DOMException" (S2a-2) | ✓ | yes |
| WHATWG HTML §8.11.1 The ImageData interface | serialization steps 1–5 | data by sub-serialization; width, height, colorSpace, pixelFormat | steps table entry "ImageData" (S2a-2) | ✓ | yes |
| WHATWG HTML §2.7.8 StructuredSerializeWithTransfer ( value, transferList ) | 2–5 | invalid or duplicate transferable; serialize; detached; then the VM-defined refusal of every transfer | `check_pending_transfer` on the serializer | ✓ | yes |

**Breadth**: K=6 specs, M=33 rows (the count preflight prints for this table).
**Split decision**: split is the default at this breadth, and the plan is split (§1): per child the breadth is S1
K=1 (HTML, the record's shape), KEY K=1 (IndexedDB §2.4, §7.3, §7.4), S2a-1 K=3 (HTML, File API, Web Cryptography),
S2a-2 K=3 (HTML, Geometry, Web IDL), S2b K=2 (IndexedDB §5.11 to §7.2, HTML §2.7.6); P0 touches no specification
step. Preflight has no label for IndexedDB or File API and skips those rows; each was read with `webref heading` /
`body` on 2026-12-25 (`IndexedDB-3`, `FileAPI`).

### §3.1 User-input touch audit

- Serializer: every value a page passes to `put`, `add`, `cursor.update`. Getters, `toString` of an Error's message
  and Map / Set contents are page-controlled.
- Decoder: bytes read from storage. Not page-controlled while the database is in memory; untrusted once
  `#11-idb-origin-backend-not-installed` writes them to disk, and written to that standard now (§4.4).
- Key conversion: every key argument, and array getters inside it (`js_to_idb_key`).
- `structuredClone(value, options)` and `window.postMessage(message, ...)`: the value, its getters, and the transfer
  list. Both reach the serializer from S2a-1; `check_pending_transfer` keeps its order of checks (§5.3).
- Not changed: the two JSON paths (`history.state`, worker messages); exposure unchanged.

## §4. Design decisions

Each: the recommendation, the rejected alternative, and the rank that decided (specification, then principle).
### §4.1 The record: a flat node table

```rust
pub struct SerializedValue { root: Value, strings: Vec<Str>, nodes: Vec<Node> }   // private; Builder or decode
pub struct NodeId(u32);
pub struct StrId(u32);
pub enum Value { Undefined, Null, Boolean(bool), Number(f64), BigInt(BigInt), String(StrId), Node(NodeId) }
pub enum Node {
    Object { properties: Vec<(StrId, Value)> },
    Array { length: u32, dense: Vec<Value>, sparse: Vec<(u32, Value)>, named: Vec<(StrId, Value)> },
    Boolean(bool), Number(f64), BigInt(BigInt), String(StrId),        // the four wrapper objects
    Date(f64),
    RegExp { source: StrId, flags: StrId },
    ArrayBuffer { bytes: Vec<u8> },
    View { kind: ViewKind, buffer: NodeId, byte_offset: u64, byte_length: u64, array_length: Option<u64> },
    Map { entries: Vec<(Value, Value)> },
    Set { entries: Vec<Value> },
    Error { name: ErrorName, message: Option<StrId>, stack: Option<StrId>, extra: Vec<(StrId, u8, Value)> },
    Platform { interface: StrId, fields: Vec<(StrId, Field)> },
}
pub enum Field { Value(Value), Bytes(Arc<[u8]>), Secret(Box<[u8]>) }
```

`Str` is `Box<[u16]>` (UTF-16 code units), held once in `strings` and named by `StrId` (below). `BigInt` is a sign and little-endian magnitude bytes, so the crate has no
dependency. `ViewKind` (DataView and the typed-array names) and `ErrorName` (the seven names of step 18.2) are closed
enums: ECMA-262 fixes both sets. Every name above is (NEW).

| `CloneKind` | Record | Notes |
|---|---|---|
| `Ordinary` | `Node::Object` (NEW) | properties in Get order |
| `Array` | `Node::Array` (NEW) | `dense` is the run of present elements from index 0; `sparse` holds the present indices after the first hole, ascending; a hole is an absent index; `named` holds the other own enumerable string keys |
| `Collection` | `Node::Map` (NEW) / `Node::Set` (NEW) | keys and values are `Value`, so an object key keeps its identity |
| `RegExp` | `Node::RegExp` (NEW) | the matcher is rebuilt from source and flags on deserialize |
| `Error` | `Node::Error` (NEW) | `extra` = the accompanying data `clone_error` copies today (`name` where it is an own String, `cause`, `errors`, other enumerable properties), each with its attribute bits; VM-defined under step 18.7, unchanged, defects stay with `#11-structured-clone-error-record-fidelity` |
| `NumberWrapper`, `StringWrapper`, `BooleanWrapper`, `BigIntWrapper` | `Node::Number` (NEW) and its three siblings | a node, not a `Value`: the wrapper has identity and deserializes to an object |
| `Date` | `Node::Date` (NEW) | |
| `ArrayBuffer` | `Node::ArrayBuffer` (NEW) | bytes copied at step 14.2.4 |
| `TypedArray`, `DataView` | `Node::View` (NEW) | `buffer` is the id of the buffer's node: two views on one buffer hold the same id |
| `Blob`, `CryptoKey` | `Node::Platform` (NEW) | §4.2 |
| `Unclonable` | none | throws before a node exists |

- *Cycles and shared references*: a `Value::Node(id)` may point at any node, including an enclosing one. The
  serializer reserves the id at step 27, before the children are walked.
- *Unpaired surrogates*: strings and property names are `Str`, never UTF-8.
- *Two choices made for speed, in the layout from S1* (§4.7 says why they are not left for later). A string table:
  each distinct string and property name is stored once, entered only when a value or a property that holds it is
  written (a property that an earlier getter deleted leaves no entry), so the serializer copies it once and the deserializer
  interns it once however many objects carry the same property names. A dense run: an Array without holes is one
  `Vec<Value>`, with no index stored per element. Neither changes what the record can express.
- *`-0` and NaN*: `Number(f64)` keeps the sign of zero; NaN is one canonical bit pattern (script cannot tell NaNs
  apart in a Number).
- *Depth*: no node contains another node, so decoding, key extraction, deserializing and dropping a record are loops
  over `nodes`. Two hundred or two million levels of nesting use no native stack outside the serializer (§4.5).
- *Resizable buffers and length-tracking views*: the VM has neither (`git grep -niE
  'resizable|maxByteLength|length_tracking' -- crates/script/elidex-js/src/vm` hits only the "Deferred" notes of
  `vm/host/array_buffer.rs`, verified 2026-12-25), so the record has no field for them: no field without a writer.
  The PR that gives the VM resizable buffers adds the maximum length to `Node::ArrayBuffer` and the length-tracking
  form of `Node::View` (steps 14.2.5 and 15 of HTML §2.7.4) as new node tags, with a version bump if the bytes
  have frozen by then (§4.4).

**Rejected: a tree** (`Box` children, a side list for back references). It needs ids for sharing anyway, drops
recursively, and makes every reader recursive: that is the JSON form's depth failure again. Rank: design principle
(Security by structure: the reader of untrusted bytes has no recursion to bound).
**Rejected: JSON with marker objects** — settled input.

### §4.2 Platform objects: the open form, and recognition by kind

**Carrier: open.** `Node::Platform { interface, fields }` is HTML's `{ [[Type]]: typeString }` plus whatever the
interface's serialization steps set. The crate knows no interface; the bytes version does not change when an
interface is added. The VM holds one static table, interface identifier → (serialization steps, deserialization
steps), for built-ins; this is the static-dispatch half of the plugin model, and a dynamic half is not added before
something needs it. A sub-serialization is a `Field::Value(Value::Node(id))`. An interface's deserialization steps
must accept every field set its serialization steps ever wrote; a missing mandatory field is a `DataCloneError`.
**Rejected: a closed enum of interfaces in the crate.** Every serializable interface would edit the core crate and
its bytes, and the core layer would enumerate API-layer types. Rank: design principle (Plugin-first, layering).

**Recognition: a new kind, not a mark.** The serializer asks one question of an object, "what is this", and the VM
already has one answer, `ObjectKind`, read by a `classify` that is an exhaustive `match` with no wildcard. The hole
is that twenty interfaces answer `Ordinary`. Two designs were compared:

| | New kind: `ObjectKind::PlatformObject(PlatformInterface)` (NEW) | Mark: a field on `Object`, or a side table of marked ids |
|---|---|---|
| answers to "what is this" | one (`kind`) | two: the mark, and the hundred dedicated kinds that are platform objects with no mark |
| impossible states | none | `kind: Array` with a mark; a marked `Ordinary` that fast paths still treat as plain |
| a new interface with no decision | does not compile: `classify` and `PlatformInterface::serialization` (NEW) are exhaustive | compiles; the default is "plain" |
| cost | the sites that look at the kind are audited (below) | every object grows, or one more table to clear at unbind |

**Chosen: the new kind.** `PlatformInterface` is a `Copy` enum with one variant per interface that has no state
shape of its own; state stays where it is (the per-VM side tables). It is one variant for the class, which is the
direction of the rule against a kind per interface: a later interface without its own state shape takes a
`PlatformInterface` value and no `ObjectKind` variant. `classify` gets one arm:
`PlatformObject(i)` → the steps of `i` if `i.serialization()` is `Some`, else `Unclonable(i.name())`.

**How forgetting fails: the census from S2a-2, the construction from P0.** The rule is that a forgotten mark fails to
compile or fails a test. S2a-2 writes the kind directly at the creation sites of the twenty
(`kind: ObjectKind::PlatformObject(..)` in the allocation; `promote_to_platform(id, interface)` (NEW), beside
`promote_to_error`, where the receiver was made by `do_new`).

*The census* (test `platform_object_census` (NEW), S2a-2). Walk the own properties of the global object in the window
realm and the worker realm; every function with an object `prototype` is an interface object or an ECMAScript
constructor. For each name the test needs a recipe that yields an instance, or an entry `NoInstance(reason)`; a name
with neither fails the test and is printed. The walk also takes the values: every object that a global property
holds or its getter returns (`location`, `navigator`, `performance`), and one level further, what the accessors on
that object's prototype return (`navigator.plugins`). A value of kind `Ordinary` fails unless it is in the test's
list of namespace objects (`Math`, `JSON`, `Reflect`, ...). For each instance: its kind is not `Ordinary` unless the
constructor is `Object` itself or a script-defined class, and `structuredClone(instance)` either throws
`DataCloneError` or returns an object of the same kind. `PlatformInterface::ALL` (NEW), checked against an exhaustive
`match`, is walked the same way with an exhaustive recipe function, so a variant with no recipe does not build.
Nothing is skipped silently: the test prints the count of recipes and of `NoInstance` entries, and S2a-2's
acceptance records both.

*Coverage, class by class.* Seven of the twenty have an interface object; for the other thirteen none was found
(search for the interface's name as a string and for `install_interface` calls, verified 2026-12-25; the census
corrects it). A walk of constructors alone would miss most of them, which is why the census takes values as well.

| Class | Members | Caught from S2a-2 by | A later interface of the class that omits the kind |
|---|---|---|---|
| a. has an interface object, built by a host allocation | Clients; DOMException, DOMRect, DOMRectReadOnly and ImageData made by the engine | the census, by constructor | fails the census |
| b. has an interface object, receiver made by `do_new` | CountQueuingStrategy, ByteLengthQueuingStrategy; `new` of DOMException, DOMRect, DOMRectReadOnly, ImageData | the census, by constructor: a constructible interface object is a global | fails the census |
| c. no interface object, reachable from the global object | Navigator, PluginArray, MimeTypeArray, WorkerNavigator, WorkerLocation, Location, History, Performance | the census, by value | fails the census |
| d. no interface object, handed out by a method or a callback | ResizeObserverEntry, ResizeObserverSize, IntersectionObserverEntry, MutationRecord, TextMetrics | the exhaustive recipes of `PlatformInterface::ALL` | **caught by nothing until P0** |

So between S2a-2 and P0 one hole is open and named: a new interface of class d written with an `Ordinary` literal.
For what exists at S2a-2, the review reads the `Ordinary` literals under `vm/host/` once (the count is below),
looking for an interface that is not among the twenty, and lists what it found in the PR.

*The construction* (P0, `#11-vm-ordinary-object-construction-states-its-kind`). `ObjectKind::Ordinary` becomes
`ObjectKind::Ordinary(OrdinaryToken)` (NEW), where `OrdinaryToken` is a zero-sized struct with a private field,
defined in `vm/ordinary.rs` (NEW). Rust then lets any module match `Ordinary(_)` and lets only that module build
one, so no `Object { kind: ObjectKind::Ordinary, .. }` literal can be written anywhere else: enforcement is by
visibility, with no trip-wire and no list. The module offers the constructors, each named for what the object is:

| Constructor (all NEW, on `VmInner`) | For |
|---|---|
| `alloc_ordinary_object(proto)` | an ECMAScript ordinary object: object literals, the receiver `do_new` makes, `Object.create`, JSON.parse results |
| `alloc_prototype_object(parent)` | an intrinsic or interface prototype object |
| `alloc_namespace_object()` | a namespace (`Math`, `JSON`, `WebAssembly`); `create_object_with_methods` calls it |
| `alloc_dictionary_object()` | the result WebIDL defines as a dictionary, a record or `object` (a `toJSON` result, an iterator result) |
| `alloc_platform_object(interface, proto)` | an instance of an interface; it takes over the literals S2a-2 wrote |

Measured at the base: 166 literals in 118 files under `vm/` outside tests, 144 of them in 101 files under
`vm/host/`, 7 more in 4 test files, and about 30 calls of `create_object_with_methods` (`git grep -n 'kind:
ObjectKind::Ordinary' origin/main -- crates/script/elidex-js/src/vm`, verified 2026-12-25). After P0 a class-d
interface that says nothing does not compile. What is left then is not a forgotten mark but a wrong word: a site
that calls an interface instance a dictionary or an ordinary object. It is written at the site, in one of two
function names; P0's review reads every call of `alloc_dictionary_object` and of `alloc_ordinary_object` under
`vm/host/` and lists them. The class itself disappears when its members get interface objects (§7.2), after which
the census sees them.

**Rejected: a census against the IDL** (a generated list of interface names, searched for as words in `vm/host/`,
with an exception list and a job that regenerates it). It is a text search: it misses exactly the object whose code
does not name its interface, and it is tooling to keep. The construction fails at compile, needs no list, and leaves
a smaller residue. Rank: design principle (Security by structure; One issue, one way).

**What `PlatformObject` must do where code looks at the kind** (read at `bebc18dd8`; S2a-2 re-runs the two greps):

| Site | Today for `Ordinary` | For `PlatformObject` |
|---|---|---|
| `has_plain_own_properties` (`vm/ops_property.rs`): `Ordinary \| Error` | gates five fast paths: the own-key snapshot behind `for-in`, `Object.keys` and the serializer (`vm/array_index.rs`, three sites), `define_exotic` (`vm/exotic_define.rs`), `define_own_property_or_throw` (`vm/shape_ops.rs`) | add the kind: these objects have exactly the properties in their storage with the ordinary internal methods. Left out, results are equal and the slow path runs |
| `has_virtual_names` and `legacy_own::supports` (positive lists) | false | false, no edit |
| inline caches (`vm/dispatch_ic.rs`) | keyed on shape; the kind is tested only for `Array` and `has_virtual_names` | unchanged: a read of `location.href`, `navigator.userAgent` or `performance.now` stays on the cache |
| `vm/gc/trace.rs` (exhaustive `match`) | no edges | same arm; the compiler asks. Side-table state is traced as today |
| `promote_to_error` (`vm/inner.rs`) | promotes only an `Ordinary` receiver | not promoted, which is right: the kind is the object's identity. `promote_to_platform` follows the same rule |
| `plain_array_chain` (`vm/ops_element.rs`) | tests `Object.prototype` itself | not involved |
| `vm/natives_json/stringify.rs` | tests Array, Date and the four wrappers; every other kind takes the object path | same path; a test pins that each of the twenty stringifies as today |
| `classify`, `reject_non_json_storable` | `Ordinary` arm | `classify`: the new arm. The second never sees the kind (the serializer threw) and is deleted in S2b |

The other `match`es on a kind outside `vm/host/` use positive arms for callables, wrappers and iterators and a
wildcard that means "not one of these" (`git grep -nE 'match +(&|&mut )?.*\.kind' origin/main --
crates/script/elidex-js/src/vm | grep -v tests | grep -v /host/`, verified 2026-12-25: 17 files). Of
those, `ops_element.rs`, `gc/trace.rs` and the files in the table were read; the rest were not, and S2a-2's acceptance
is that each is read and its answer for the new kind is recorded in the PR. Because three of the twenty are on hot
paths, S2a-2 measures property access (§4.7).

**The twenty** (source: read of main, three confirmed by a run): sixteen not serializable — Clients, Navigator,
PluginArray, MimeTypeArray, WorkerNavigator, WorkerLocation, Location, History, Performance, ResizeObserverEntry,
ResizeObserverSize, IntersectionObserverEntry, MutationRecord, TextMetrics, CountQueuingStrategy,
ByteLengthQueuingStrategy — throw `DataCloneError` from S2a-2. Four serializable — DOMException, DOMRect,
DOMRectReadOnly, ImageData — get the kind and their steps in S2a-2 together, so each goes from a plain-object clone
to a clone of its own interface with no exception in between. The list is evidence, not the mechanism: finding a
twenty-first is what the census is for.

**Same mechanism as `#11-vm-host-receiver-brand-check-unification`?** Yes for these objects, no shared code now: a
receiver check asks the same question and `kind == PlatformObject(i)` answers it, but that program's subject is
entity-bodied receivers (`HostObject`), whose interface comes from the entity, and it owns the form of the check;
S2a-2 changes no receiver check and adds no second form.

### §4.3 Keys on the record

**One reader remains: none as a trait.** After S2b the algorithms of `key_path.rs` (`evaluate`, `convert_to_key`,
`extract_key`, `could_inject`) take `&SerializedValue` and a `Value`. `KeyPathValue`, `JsonReader` and `JsCloneValue`
are deleted, with `storage_can_inject` and `stored_as_object`, which described JSON only.
**Rejected: keep the trait with a record reader and the VM reader** (the VM reader for the synchronous checks at
`put`). Two readers are two definitions of "own property of a deserialized clone" that must agree on every node
kind; the specification extracts from the clone, which is the record. A trait with one implementation is not kept.
Rank: specification (§4.5 step 11.1 reads the clone), then One issue, one way.

**The write path serializes once and deserializes nothing.** `native_os_put`: steps 6–8 as today; step 10 =
`serialize_for_storage` under `clone_value_guarded`'s inactive bracket; the active re-check; step 11 on the record
(`check_put_key_post`'s closure reads the record); then the record moves into `PutRecord`. `native_cursor_update`
the same with §4.9 step 9. The clone as a `JsValue` is never built: IndexedDB §5.11's clone is only read by §7.1 and
§7.2, which touch own properties of a StructuredDeserialize result, and the record defines those:

| Node | Own properties the key path can reach |
|---|---|
| `Object` | `properties` |
| `Array` | `length` (the special case of §7.1 step 4), then `named`; elements only through key conversion |
| `String` wrapper | `length` |
| `RegExp` | `lastIndex`, value 0 (a deserialized RegExp starts there) |
| `Error` | `message` when present, and `extra` |
| `Platform` "Blob" | `size`, `type` through §7.1's Blob branches, read from the fields; "File" adds `name`, `lastModified` when `#11-file-filelist-serializable` makes File reach a record |
| every other node | none |

**Injection of a generated key** (`inject_key` (NEW), replacing `inject_key_into_value` and `set_path`). The key is
known only when the backend runs the request, with no VM, and it is a Number. `inject_key` walks the path as §7.2
does and stops at the last node that exists; what is left is the *tail*: zero or more names of missing hops, then
the last name. It returns `InjectedKey { holder: NodeId, tail: Vec<Str>, key: f64 }` (NEW) and has changed nothing.
- If the holder keeps properties (`Object`; `Array`, in `named`; `Error`, in `extra`), `commit` writes it: one new
  `Node::Object` per missing hop, each the property of the one before, the first a property of the holder, the
  Number in the last. Every new node is reachable from the root, and every name goes through the record's string
  table, so a name the record already holds is not entered twice.
- If the holder keeps none (a Date, a wrapper, a Map, a buffer), nothing is added to the record, not even the
  hop objects: §7.2 creates them on the clone, and §6.1 step 4's serialization drops them with the property that
  held them. The `InjectedKey` is passed to the index-key extraction of this one store operation instead. There,
  reading the name `tail[0]` on `holder` enters the tail; each further identifier must equal the next name; the end
  of the tail yields the Number, and a path that stops inside the tail yields an object that is no key (`invalid`,
  so no index entry). The encoder never sees an `InjectedKey`, so nothing unreachable is ever encoded.

Example, key path `d.x.y`, `d` a Date, a generated key 7: the stored value's `d` is the Date and nothing else; an
index on `d.x.y` gets 7; an index on `d.x` gets no entry; the bytes decode under the canonical rule.

**Index keys** (`extract_index_keys`, `update_indexes_for_put`, `populate_index`) read the record;
`populate_index` decodes each stored value and a decode failure fails the operation.
**Cursor update** stores the record at the effective key (`put_at_cursor`), no injection.
**Reads**: the backend decodes and returns `SerializedValue` in `RequestResult::Value` / `Values` / `Records` and in
the cursor's current entry; `outcome_of`, `create_record` and the cursor snapshot call the deserializer.

### §4.4 Bytes

- **Layout, version 1.** Byte 0 is the version. Then the string table (a count, then each string as a code-unit
  count and UTF-16LE), the node count, the root `Value`, and the nodes in id order; integers are LEB128, numbers are
  8 little-endian bytes. Each node and each `Value` starts with a tag byte; `Field::Secret` has its own tag.
- **Canonical only.** The decoder rejects what the encoder never writes: a non-minimal integer, a NaN other than the
  canonical one, trailing bytes, a node unreachable from the root, a string that is unused or equal to another in
  the table, duplicate property names in an `Object`, an `Array` whose `sparse` is out of order, at or beyond
  `length`, or starts where `dense` ends (that element belongs to the run), an unknown tag or version. So
  decode(b) = Ok(r) implies encode(r) = b, which is the oracle for the tests below.
- **Untrusted input.** Every count is checked against the bytes that remain before anything is allocated, so
  allocation is at most a fixed multiple of the input length (the multiple is asserted in a test; *not run*). Every
  `NodeId` is checked against the node count. A `View` must name an `ArrayBuffer` node with a lower id, lie within
  its bytes and be aligned to its element size. The `length` of an `Array` node allocates nothing. The decoder has no recursion, no
  indexing without a bound check, no `unwrap` on input-derived data; errors are a `DecodeError` (NEW) enum.
- **Fuzzing.** The repository has no fuzz harness. S1 ships a deterministic mutation test with no new dependency: a
  seeded generator of records, their encodings, and byte mutations of those; each mutated input must decode to
  `Err` or to a record that re-encodes to the same bytes, without panic. `decode(&[u8])` in a crate with no
  dependency is the shape a fuzz target wants; adding the target is a line for
  `#11-untrusted-parsers-without-fuzz-check`, whose list this decoder joins at S1's landing.
- **Versioning.** Until `#11-idb-origin-backend-not-installed` writes to disk nothing outlives a process, so version 1
  may still change without a bump; it freezes when that slot lands, and that slot's plan carries the line.
- **The column.** `create_object_store` creates new store tables with `value BLOB NOT NULL`. No migration is
  added: nothing opens a database file today, which is also why there is no reading path for JSON values. (Clearing
  the metadata rows in a migration would be worse than none: `create_object_store` and `create_index` run `CREATE
  TABLE` without `IF NOT EXISTS`, so a left-over table would make a later store of the same name fail.) One line
  for the plan of `#11-idb-origin-backend-not-installed`: the on-disk format starts with this one, version 1 bytes
  in a BLOB column, and no earlier form was ever written to a file.
- **Blob bytes.** File API §3 serializes the byte sequence, so the bytes are in the value, inline. The risk is size:
  a large Blob is read and written whole with its record. Moving Blob bytes out of line is a decision for the plan
  of `#11-idb-origin-backend-not-installed` (quota is decided there); the format admits it as a new field tag.
- **CryptoKey material.** Web Cryptography §13.5 serializes [[handle]] with the other four slots and requires that
  the key is not deserialized as another type; a non-extractable key must stay unreadable by script, and it does
  (`[[extractable]]` round-trips). What the specification does not cover is the bytes at rest. The handle is carried
  as `Field::Secret`, so the storage layer can find secret fields without knowing interfaces. Requirement recorded
  for `#11-idb-origin-backend-not-installed`: before values reach a disk, `Secret` fields are sealed (the mechanism
  is that plan's). Nothing is written to disk today.

### §4.5 GC, getters, the transaction, error timing

- **Serializer: an explicit work stack.** Frames for properties, Map entries, Set entries and Error extras; each
  holds the source id, the node id, the key snapshot and a position. Get calls happen in exactly the order of
  steps 28.1 to 28.4, each once. Native recursion remains only inside an interface's serialization steps, which are
  bounded by the interface (ImageData → typed array → buffer), with `stack_guard::ensure_stack` kept there.
  **Rejected: recursion with the guard** as in `clone_recursive`: it keeps a `RangeError` at a depth the
  specification does not have. Rank: specification.
- **Roots while serializing.** One stack scope for the whole operation. Every memoized source is pushed (a getter
  can drop the last reference; a reused `ObjectId` would alias in the memo); key snapshots and Map / Set snapshots
  are pushed before the first Get. Strings are copied into the record when read, so the record holds no pool handle
  and no `ObjectId`.
- **Deserializer: two passes, no script.** Pass 1 allocates one object per node in id order (a view after its
  buffer, which the decoder guarantees) and pushes it on the stack scope; the scope's slots are the memory map of
  step 24. Pass 2 fills properties, entries and interface state. Deserialization runs no page code (fresh objects,
  CreateDataProperty, no setters), so the pass order is not observable; allocation can trigger a collection when
  the caller is a task (`outcome_of` runs outside a native call), which is why every node is rooted.
- **The transaction.** `clone_value_guarded` keeps its shape: inactive before the serializer, restored after only if
  still inactive, then the caller's `require_active`. §5.11 brackets deserialization too; it runs no script, so the
  bracket's end is not observable.
- **Error timing.** `put`: steps 6–7 `DataError` before any getter; step 8 key conversion; step 10 the getter's own
  exception or `DataCloneError`; step 11 `DataError`, synchronous, on the record; then the request. When the request
  runs: `ConstraintError`, and for reads `NotReadableError`. The VM-defined refusals of the JSON form
  (`reject_unstorable`) disappear.

### §4.6 Date and binary keys

- **Type.** `IdbKey::Binary(Vec<u8>)` (NEW); `IdbKey::String` holds `Vec<u16>`, so a key string with an unpaired
  surrogate is a key (§7.4 "Type(input) is String" has no further condition) and the `DataError` in `js_to_idb_key`
  goes. The string's bytes are already UTF-16 big-endian, so the bytes of every key that is accepted today
  stay the same.
- **Bytes.** Tag 0x04, then each byte, with 0x00 written as 0x00 0xFF, then a 0x00 terminator. After a terminator
  comes the end of the key, the array end (0x00) or a tag (at most 0x05), all below 0xFF, so byte comparison is
  §2.4's "byte less than" and a shorter prefix sorts first; it is the construction the U+0000 mark uses for
  strings. Date keeps tag 0x02 with the number encoding. The tag order 0x01 < 0x02 < 0x03 < 0x04 < 0x05 is §2.4's
  number < date < string < binary < array, so no stored key moves and no migration is needed.
- **In.** `js_to_idb_key`: a Date with a NaN time value is "invalid value"; a buffer source that is detached is
  "invalid value" (`DataError`), otherwise a copy of the bytes the source holds (for a view, its range). The VM has
  no shared buffer, so §7.4's "invalid type" branch for one is vacuous. `is_potentially_valid_key_range` already
  lists these kinds.
- **Out.** `idb_key_to_js`: a date key gives a new Date, a binary key a new ArrayBuffer (§7.3), each conversion a new
  object; the cursor's `key` and `primaryKey` stay the snapshot made once per position.
- **Entry points.** All explicit keys pass `js_to_idb_key` (`git grep -n 'js_to_idb_key(' --
  crates/script/elidex-js/src/vm/host/indexeddb` → `cursor.rs` ×3, `factory.rs` ×2, `key_range.rs` ×6,
  `object_store.rs` ×1, `value.rs` ×1, verified 2026-12-25), so KEY changes one function for `cmp`, the key range
  constructors, `put` / `add` keys, `get`, `delete`, `continue`, `continuePrimaryKey`. Keys read from a value pass
  `convert` in `key_path.rs`, completed in S2b on the record: `KeyPathEval::Unsupported`, `holds_date` and the
  `Option` in `CheckedPutKey` are deleted there.

### §4.7 Tests and the measurements

Tests are per child in §5. The measurements are *not run*; no number is predicted here.
- **Bound.** Every measured number is at most 1.05 times its merge-base, on the same machine: `put`, `get`,
  `getAll`, property access, `structuredClone`. Past it is a stop, not a note: the PR does not merge, and the numbers
  go to the project's PM.
- **S2a-1, `structuredClone`.** Four shapes: a small object (five properties), a large Array (100,000 Numbers), deep
  nesting (1,000 levels of one-property objects), an object with many strings (300 properties whose values are
  strings of 20 to 40 code units). This is the riskiest number of the program: one pass becomes two (value → record
  → value), and where `clone_value` passes a string's pool handle through, the serializer copies its code units and
  the deserializer interns them again.
- **The layout is chosen for it** (§4.1): the dense run for the Array shape, the string table for property names and
  strings.
- **The one remedy if a shape is still over.** The serializer returns, beside the record, the pool handle of each
  string-table entry in table order (`Vec<StringId>`, not part of the record, never encoded). A deserialize in the
  same VM — `structuredClone`, `window.postMessage`, the clone for storage — takes that list and interns nothing.
  Pool handles are permanent, so the list cannot dangle. It is the same serializer and the same deserializer with
  one optional argument; no second path. If a shape is over with it, the bound's stop applies.
- **A prototype before this plan is frozen**, on the large Array and on the object with many strings (the shape most
  likely to be over), built and run by the driver. To be a fair
  number it contains: the real `Value` and `Node::Array` with the dense run, and `Builder::finish` (NEW) with its
  validation; the serializer's own-key snapshot and one ownership check and one Get per element, as step 28.4
  requires (no direct read of the element store); the memo insert and the rooting of the source; the deserializer's
  allocation, `array_set_length` and one write per element with the result rooted; a release build, the same GC
  setting as a native call, and `clone_value` measured in the same run on the same Array. It reports the ratio for
  an Array of Numbers, for the same Array with every tenth element a hole, and for the many-strings object with and
  without the remedy above.
- **S2a-2, property access.** At its merge-base and head: a loop reading `location.href`, `navigator.userAgent` and
  calling `performance.now()`, and `Object.keys` / `for-in` over `navigator` and over a plain object as the control.
- **S2b, storage.** A bench `idb_put_get` (NEW) beside the existing benches of `elidex-js`, in a store without and
  with one index: (1) 10,000 `put` then 10,000 `get` of a small object (`{a: [1, "x", null, true]}`); (2) the same
  with the many-strings object above; (3) `getAll` over 1,000 records of each value. (2) and (3) are where the new
  form could lose: strings are UTF-16 in the record, and every read decodes and then deserializes.

### §4.8 Collisions

**Native-error program.** S2a-1 lands before E2 (agreed with VM P4). `clone_error` is gone after S2a-1, and what it
did lives in two places: the serializer's Error branch (the `name` Get, the `message` conversion, the accompanying
data) and the deserializer's Error branch (the prototype, the attributes). The deserializer picks the prototype by
calling `error_intrinsic_prototype(name)`, as `clone_error` does today; E2 changes that function's body, so it needs
almost no edit in the two new files. An E2 edit that was aimed at `clone_error` goes to whichever of the two
branches holds the step.
**DOMException's kind** is `PlatformObject(DOMException)`, agreed with VM P4, who owns `#11-vm-error-iserror`. A
DOMException has [[ErrorData]] (Web IDL, internally create a new object implementing the interface, step 5) and is a
platform object, so step 18 of HTML §2.7.4 leaves it to the platform-object steps, while the operations that ask
only for [[ErrorData]] must still see it. S2a-2 therefore adds `ObjectKind::has_error_data()` (NEW) = `Error |
PlatformObject(DOMException)`, an exhaustive `match`, used by step 8 of Object.prototype.toString
(`vm/natives_symbol.rs`) and later by Error.isError; `classify` does not use it.
**P0 and every lane that edits `vm/`**: it touches the files counted in §4.2, one call per literal, so it lands in a
slot agreed with the other lanes, when few open PRs touch `vm/`, and a branch that is open then rewrites its own new
literals when it merges main. Its form is agreed with VM P4 first: the receiver `do_new` makes and
`promote_to_error` are also the native-construct work's.

## §5. The PRs

### §5.1 S1 — the crate

- **Scope.** `crates/core/elidex-serialized-value/` (NEW): `lib.rs`, `value.rs` (types of §4.1, `Builder` with
  `reserve` / `fill` / `finish` and the string table, validation shared with the decoder), `bytes.rs` (`encode`,
  `decode`). Workspace `Cargo.toml` member and dependency lines. No dependency of its own.
  `docs/architecture/core.md` gains the crate.
- **Lines.** 760 production (types and builder 280, validation 110, encode 140, decode 230), tests 400.
- **Deletes.** Nothing.
- **No consumer in S1.** S1 merges directly before S2a-1, once S2a-1's PR exists.
- **Acceptance.** (1) One test per row of §4.1's table builds the record and round-trips it through bytes; with a
  cycle, a shared node, two views on one buffer, a hole at the start, middle and end, an Array with a named
  property, an unpaired surrogate as a value and as a property name, `-0`, NaN, a 2,000-deep chain, one string used
  as a value and as a property name in many objects (one table entry). (2) The canonical-only list of §4.4, one
  rejected input each. (3) The mutation test of §4.4. (4) `cargo tree -p elidex-serialized-value` shows no workspace
  crate (*not run*).
- **Red today**: none (new code).

### §5.2 KEY — Date and binary keys

- **Scope.** `crates/dom/elidex-indexeddb/src/key.rs` (`Binary`, UTF-16 strings, bytes of §4.6);
  `vm/host/indexeddb/value.rs` (`js_to_idb_key`, `idb_key_to_js`); the sites that build or read `IdbKey::String`
  (`git grep -n 'IdbKey::String' -- crates | grep -v tests | wc -l` → 31 sites, verified 2026-12-25).
- **Lines.** 200 added, 30 deleted (the surrogate refusal, the Date-as-number arm, the module note in `value.rs`).
- **Acceptance, with today's result** (rows of the 15-key measurement at main): for Date, ArrayBuffer, Uint8Array,
  Uint16Array, DataView, an empty buffer, `[Date]`, `[ArrayBuffer]` — `cmp`, `only`, `bound`, out-of-line `put`,
  `get`, `delete`, index `getKey` each throw `DataError` today and pass after KEY; `getAllKeys` and `openCursor`
  return the key as a Date or an ArrayBuffer. A key string with an unpaired surrogate: `DataError` today, a key
  after. An invalid Date and a detached buffer: `DataError` before and after. Backend: the key table test of the
  U+0000 PR extended with binary keys holding 0x00 and 0xFF, alone and in arrays: bytes read back and sort as
  `Ord` does. In-line and indexed `put` rows stay `DataCloneError` (the value is refused) until S2b.

### §5.3 S2a-1 — one serializer, and `clone_value` deleted

- **Entry conditions.** S1 merged; the prototype of §4.7 measured and within the bound.
- **Scope.** `vm/host/serialized_value/` (NEW directory): `serialize.rs`, `deserialize.rs`, `classify.rs`
  (`CloneKind`, `classify` and `data_clone_error`, moved unchanged), `interfaces.rs` (the steps table; entries Blob
  and CryptoKey, which `clone_blob` and `clone_crypto_key` implement today). The four callers move:
  `native_structured_clone` (`vm/host/structured_clone_binding.rs`) and `window.postMessage`
  (`vm/host/pending_tasks.rs`) to deserialize(serialize(v)); `clone_for_storage` (`vm/host/indexeddb/value.rs`) the
  same; `check_pending_transfer` to a serialize whose record is discarded, with the transfer buffers entered in the
  memo first. `vm/host/structured_clone.rs` is deleted.
- **Requirements.** The deserializer's Error branch picks the prototype with `error_intrinsic_prototype(name)`
  (§4.8). The serializer checks a view's buffer for detachment before it looks the buffer up in the memo, as
  `clone_array_buffer` does. A buffer backed by Wasm memory is read with `array_buffer_bytes`, as today.
- **Lines, by part** (read off `structured_clone.rs`, 876 lines at the base). Added: serializer 450 (the walk and
  frames 300, the Error branch 60, buffers and views 60, the transfer mode 30); deserializer 330; steps of Blob 30
  and CryptoKey 100; callers and `check_pending_transfer` 60 — 970. Moved: `classify` and its helper, 285. Deleted:
  `clone_value` 13, `remember` 12, `clone_recursive` 84, `alloc_memoized_wrapper` 14, the `clone_*` helpers 357, the
  module header and imports 66, the old `check_pending_transfer` 35, call-site lines 10 — 590, and the 285 moved.
  The CryptoKey figure is the least certain: `CryptoKeyData` (algorithm, usages, material) was not read past its
  five fields.
- **Deletes.** `clone_value`, `clone_recursive`, `remember`, `alloc_memoized_wrapper`, `clone_properties`,
  `clone_enumerable_properties`, `clone_collection`, `clone_regexp`, `clone_error`, `clone_array_buffer`,
  `clone_blob`, `clone_crypto_key`, `clone_typed_array`, `clone_data_view`.
- **Acceptance.**
  1. *Results fixed before the switch.* The PR's first commit adds a table test of `structuredClone` over the 40
     values of the measurement and the cases of `tests_structured_clone.rs`, with the expected value of each row
     written out and passing on `clone_value`: rows that are right are green, rows that are wrong today are named
     and marked red with the reason. The switch comes in a later commit; the PR body lists every row whose result
     changes. Expected to change: 2,000 levels (`RangeError` today), and the order of getter calls where it differs.
  2. *Order, as a `structuredClone` test.* An object whose getters log, nested in a Map inside an Array, logs each
     getter once in the order of HTML §2.7.4 step 28; a getter that deletes a later property; a getter that empties
     a Map being walked; a getter that drops the last reference to a later value and forces a collection. The same
     table runs through `put`.
  3. *Transfer.* `check_pending_transfer` keeps today's order and exception types: an invalid or duplicate
     transferable (`DataCloneError`), then the serialize with its getters and errors, then a detached buffer
     (`DataCloneError`), then the VM-defined refusal. One test per position shows which error wins when two apply.
     It moves no closer to §2.7.8 here; the VM still supports no transferable.
  4. A collection forced after each allocation of the deserializer (by whatever means `tests_indexeddb_gc.rs` forces
     one today; *not read*).
  5. The four `structuredClone` shapes of §4.7 within the bound.
  6. The IndexedDB suite, `tests_structured_clone.rs`, `tests_error_data.rs` and the `postMessage` tests pass with
     no expectation edited other than the rows listed under 1.
- **Red today**: `structuredClone` of 2,000 levels throws `RangeError` (measured).

### §5.4 S2a-2 — the kind, the census, the four serializable interfaces

- **Entry conditions.** S2a-1 merged.
- **Scope.** `vm/object_kind.rs`: `ObjectKind::PlatformObject`, `PlatformInterface` with the twenty (`name`,
  `serialization`, `ALL`), `has_error_data` and its use in `vm/natives_symbol.rs` (§4.8). The creation sites of the
  twenty; `promote_to_platform` in `vm/inner.rs` and its calls in the constructors of class b.
  `vm/ops_property.rs`: `has_plain_own_properties`. `classify.rs`: one arm. `interfaces.rs`: four entries — Geometry
  §7 (X, Y, Width, Height) for DOMRect and DOMRectReadOnly; HTML §8.11.1 (Data by sub-serialization, Width, Height,
  ColorSpace, PixelFormat) for ImageData; Web IDL §4.4 (Name, Message, and [[Stack]] when the VM has one) for
  DOMException.
- **Lines.** 305 added (the enum and kind 90, sites and promotion 60, predicates 25, the four entries 130); 20
  deleted.
- **Acceptance.** (1) `platform_object_census` passes, with its recipe and `NoInstance` counts in the PR; before the
  kind change the same test fails naming the members of classes a, b and c (the red is recorded). (2) The read of
  the `Ordinary` literals under `vm/host/` (§4.2) is in the PR with what it found. (3) The kind audit of §4.2:
  every site that grep returns has its answer recorded. (4) `structuredClone` and `put` / `get` of DOMException,
  DOMRect, DOMRectReadOnly and ImageData give an instance of the same interface with equal attributes; an
  ImageData's `data` shares identity with a second reference to the same array in the graph. The table test of
  S2a-1 gains these rows and the sixteen, each listed in the PR body as changed. (5) Each of the twenty gives the
  same `JSON.stringify` text, the same `Object.keys` and the same `for-in` order as before. (6) The property-access
  measurement of §4.7. (7) After `delete DOMException.prototype[Symbol.toStringTag]`,
  `Object.prototype.toString.call(new DOMException())` is `[object Error]` (today `[object Object]`, read, not run);
  `DOMException.prototype` itself stays `Ordinary`.
- **Red today**: `structuredClone(new DOMException())`, `structuredClone(new DOMRect())`, `put` of either give a
  plain object (measured); `structuredClone(navigator)` and the other fifteen give a plain object (read, not run).

### §5.5 S2b — IndexedDB on the record

- **Scope.** `elidex-indexeddb`: `key_path.rs` on the record (§4.3), `put_key.rs` (`inject_key`, `InjectedKey`,
  `PutRecord` holds a `SerializedValue`), `ops.rs`, `index.rs`, `cursor.rs`, `retrieve.rs`, `request_op.rs` (value
  types), `backend.rs` (the BLOB column in `create_object_store`, `BackendError::NotReadable`), `util.rs`. VM:
  `vm/host/indexeddb/{value,object_store,cursor,request,record}.rs`. `Cargo.toml` of `elidex-indexeddb`: the new
  crate comes in; `serde_json` and `serde` go. `serde_json` is used only in `index.rs`, `key_path.rs`, `put_key.rs`,
  `util.rs` and a test helper of `ops.rs`, all code this PR deletes or rewrites, and `serde` is used nowhere
  (`git grep -n serde origin/main -- crates/dom/elidex-indexeddb/src`, verified 2026-12-25).
- **Lines.** 560 added, 575 deleted.
- **Deletes.** `reject_non_json_storable`, `reject_unstorable`, `clone_for_storage`, `clone_to_json`, `json_to_js`,
  `JsCloneValue`; `KeyPathValue`, `JsonReader`, `storage_can_inject`, `KeyPathEval::Unsupported`, `holds_date`;
  `inject_key_into_value`, `set_path`, `parse_stored_value`, `idb_key_to_json`; `stringify_data_graph` and the
  `DataGraph` mode of `vm/natives_json/stringify.rs`, whose only caller is `clone_to_json`.
- **Acceptance, with today's result** (rows of the 40-value measurement). Stored and read back equal, in a store
  without and with an index: `undefined`, `{a: undefined}`, NaN, Infinity, BigInt, `Object(1n)`, Date, RegExp,
  Error, ArrayBuffer, Uint8Array, DataView, Blob, a cycle, an Array with a property (each `DataCloneError` today);
  Map, Set, `{m: Map}` (refused by the first prerequisite PR); a hole (today `null`), a trailing hole, a shared
  reference (today two copies), `new String`, `new Number`, `new Boolean(false)` (today primitives), `-0` (today
  `0`). In an indexed store: an unpaired surrogate as a value and as a property name, 200 levels (each
  `UnknownError` today). Keys: in-line and index key paths yielding Date, a buffer, a view, Infinity. Injection: a
  generated key into an Array's named property; through one and through two missing hops under a plain object;
  and the `d.x.y` case of §4.3 with `d` a Date — the index on `d.x.y` has the key, the index on `d.x` has no entry,
  the value read back has a bare Date, and the stored bytes pass `decode`. `could_inject` false cases stay
  `DataError`. A stored value whose bytes are corrupted in the test fails its `get` with `NotReadableError` and is
  not skipped by `getAll` or a cursor. `key_path.rs`'s four table tests are rewritten on records with the same
  rows. The storage measurement of §4.7.

### §5.6 P0 — constructors for ordinary objects

- **Entry conditions.** S2b merged; the form agreed with VM P4; a slot agreed with the other lanes (§4.8).
- **Scope.** `vm/ordinary.rs` (NEW): `OrdinaryToken` and the five constructors of §4.2. `vm/object_kind.rs`:
  `Ordinary(OrdinaryToken)`. Every literal under `vm/` (the counts are in §4.2) becomes a constructor call; the
  sites that name the variant without building it match `Ordinary(_)`; the literals S2a-2 wrote for the twenty
  become `alloc_platform_object` calls. No behaviour changes.
- **Lines.** 280 added (the module 110, one call per site), 1,000 deleted (each literal is five to six lines).
- **How.** A rewrite by a script kept in the PR's notes, which holds the choice per site as data; when main moves,
  the script is run again on the new main instead of repairing by hand. The PR opens and closes within a day; which
  constructor a site gets is decided per site and is the content of the review. A new literal that arrives with main
  does not compile, so none is missed.
- **Acceptance.** (1) `git grep -n 'ObjectKind::Ordinary' -- crates/script/elidex-js/src/vm` shows construction in
  `vm/ordinary.rs` only. (2) A compile-fail check: a literal written outside that module does not build (a
  `compile_fail` doctest on `OrdinaryToken`). (3) The `elidex-js` suite is unchanged, with no expectation edited.
  (4) The PR lists, per constructor, the count of sites, and by file the calls of `alloc_dictionary_object` and of
  `alloc_ordinary_object` under `vm/host/`, each read once for an interface instance under the wrong word (§4.2).
- **Red today**: (2) — the literal compiles anywhere.

## §6. Checks

**Layering.** `vm/host/` keeps marshalling only: `JsValue` ↔ record. The record's shape, its bytes, key extraction
and injection are in engine-independent crates.

| Work | Home |
|---|---|
| record, validation, bytes | `elidex-serialized-value` (core; no dependency) |
| key path, key conversion from a record, injection, index keys | `elidex-indexeddb` |
| `JsValue` → record, record → `JsValue`, interface steps | `vm/host/serialized_value/` |
| "what is this object" | `ObjectKind` |

**ECS-native.** The record is no entity's state: it is a value in transit or at rest, and IndexedDB's store is a
storage resource of the origin (the shared-state exception of the side-store rule), so nothing here is a component.
The twenty interfaces keep their state in per-VM tables keyed by `ObjectId` (the identity-handle exception); the
kind adds no state. No registry, observer or inheritance is introduced: recognition is a discriminant, steps are a
static table. No existing engine's structure or behaviour is a reason anywhere in this plan; where the
specification is silent (Error accompanying data, the bytes layout, the canonical-only rule) the choice is stated as
VM-defined with its reason.

**Lens** (one line per principle): Ideal over pragmatic → the flat record and the explicit work stack, not a depth
limit; One issue, one way → no reader trait, no second serializer, `classify` shared; Security by structure → the
decoder's bounds, `Secret`; Core / compat → JSON form deleted, no reader for it; Plugin-first → open carrier, static
steps table; ScriptSession boundary → unaffected (no DOM write); Concurrency → the record is `Send`, which the
worker child needs. All rows choose the same design.

## §7. Deferred, with receivers

### §7.1 One serializer; two JSON paths remain

From S2a-1 the VM has one serializer and one deserializer, and `structuredClone`, `window.postMessage` and
IndexedDB use them. Two paths still write JSON in their place. Each is a child of
`#11-vm-structured-clone-layering-seam`; the umbrella mints the ids, and this plan names what each deletes:

| Child | Moves | Deletes |
|---|---|---|
| history on the record | `history.state` bytes = `encode` / `decode` | the JSON bodies of `structured_serialize_for_storage` and `structured_deserialize`; closes `#11-history-state-structured-serialize-fidelity` |
| worker messages on the record | `serialize_message`, `dispatch_worker_message`, the service-worker senders and receiver; the message type of `elidex-api-workers` carries a `SerializedValue` | `stringify_for_structured_shortcut` and the `RejectDate` mode (last caller); closes `#11-worker-structured-serialize` |

Until they land, a platform object in `history.state` or a worker message is still written as `{}`.

### §7.2 Slots

| Slot | Why deferred | Trigger | Re-eval |
|---|---|---|---|
| `#11-structured-clone-ordinary-platform-objects` | closed by S2a-2 | S2a-2 | 2027-01-31 |
| `#11-domrect-serializable`, `#11-imagedata-serializable`, `#11-domexception-serializable` | closed by S2a-2, with the kind | S2a-2 | 2027-01-31 |
| `#11-vm-ordinary-object-construction-states-its-kind` (Owner CI/tools) | P0: wide, meets every lane that edits `vm/`, and its form is shared with the native-construct work; until it lands a new class-d interface that omits the kind is caught by nothing (§4.2) | S2b landed | 2027-02-28 |
| `#11-file-filelist-serializable`, `#11-wasm-module-serializable` | unchanged; S2a-1 gives them the carrier | S2a-1 landed | per live ledger |
| `#11-structured-clone-error-record-fidelity` | unchanged: `Node::Error` carries what `clone_error` copied | E2 | per live ledger |
| `#11-untrusted-parsers-without-fuzz-check` | no harness in the repository | S1 landed: add the decoder to its list | per live ledger |
| `#11-idb-origin-backend-not-installed` | must land after S2b and KEY; receives: the on-disk format starts at version 1 bytes in a BLOB column and freezes then, `Secret` sealing, Blob bytes out of line or not | its own plan | per live ledger |
| `#11-navigator-interface-object-branding` (one program for the whole VM) | S2a-2 gives the thirteen the kind and keeps their properties; an interface object with accessors on its prototype is a WebIDL-shape fix per interface, and it is what lets the census see class d | S2a-2 landed | per live ledger |
| resizable buffers and length-tracking views in the record | the VM has neither (§4.1) | the PR that adds them to the VM | with that PR |
| shared buffers and transfer in the record | not in the VM | `#11-messageport-transfer` | per live ledger |

## §8. What is open

- **Before the plan is frozen:** the prototype of §4.7.
- **Not verified, each owed by the child named.** The `CryptoKeyData` conversion and so S2a-1's size; whether the
  string pool can intern from UTF-16 without a second copy, which decides how much the string table alone buys
  (S2a-1); which of the twenty have an interface object, and so the split between the classes of §4.2 (S2a-2's
  census); the kind-`match` sites not read here (S2a-2); whether `ObjectKind` derives `Clone`, which decides whether
  `OrdinaryToken` may (P0); how `tests_indexeddb_gc.rs` forces a collection; every line estimate.
