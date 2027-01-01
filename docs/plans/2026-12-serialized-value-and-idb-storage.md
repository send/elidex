# The serialized value: one record type, one serializer, and IndexedDB storage on it

**Rev 8** (2026-12-27: S2a-2's parts of §4.2, §4.8 and §5.5, read again at `5fb8f3bbd`, where S2b is merged). Other
code facts were read at `bebc18dd8` (main), and those of S2a-1's section again at `2911e0bc2`;
#1315, #1317, #1330 (KEY) and #1331 (C0) landed between the two, and S1a is open as #1334 (§1). Program
plan with per-PR sections; each PR gets its own `/elidex-plan-review` pass on its section before it starts. Slots:
`#11-vm-structured-clone-layering-seam` (umbrella, Owner VM P4; its children C0, S1a, S1b, S2a-1 and S2a-2 are written by
the CI/tools lane), `#11-idb-structured-clone-storage`, `#11-idb-binary-key`,
`#11-structured-clone-ordinary-platform-objects`, `#11-vm-ordinary-object-construction-states-its-kind` (§7). Paths
that start with `vm/` are relative to `crates/script/elidex-js/src/`. Nothing in this memo was built or run except the
prototype of §4.7 and what has a PR; a fact that needs a run is marked *not run*.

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

This program adds the record as a Rust type in a new small crate with no dependency on the VM. The type is generic
over how it names a string: inside one VM it holds the VM's string handles, everywhere else a table of the strings
themselves. The program writes the VM's one serializer and one deserializer against it, and makes IndexedDB store the
record's versioned bytes. Key extraction, index keys and key injection then run on the record, in the backend, with no
JSON and no VM, and the conversion of a value to a key becomes one algorithm for the VM and the record. Date and
binary keys follow from the same change: once a value can hold a Date or a buffer, a key path can yield one.

Two more defects are closed on the way because the serializer is where they live. Twenty interfaces are built as
plain objects (`ObjectKind::Ordinary`), so the clone copies them as plain objects where HTML §2.7.4 step 21 throws
`DataCloneError`; and nothing stops the twenty-first from doing the same.

## §1. Scope, order, settled input

**The children, their names, and the edges between them.** This table is the one place they are stated; the rest of
the memo refers to it. Production lines are estimates read off the code (§5), S1a's as built; tests and benches are
extra; "moved" is code that changes file and not content. State: KEY landed as #1330 (`3b932e888`), C0 as #1331
(`2512b51fa`); S1a is #1334, open.

| Name | Content | Adds | Deletes | Needs | Closes |
|---|---|---|---|---|---|
| S1a | crate `elidex-serialized-value` (NEW): record type, builder, validation, the two conversions | 1,216 | 0 | — | — |
| S1b | its bytes: `encode`, `decode` | 450 | 0 | S1a | — |
| KEY | `IdbKey` gains binary, string keys become UTF-16; the one §7.4 algorithm and its VM source; explicit Date / binary keys at every entry point | 480 | 300 | — | `#11-idb-binary-key`; in-line and index keys of these types stay with S2b's slot |
| C0 | `classify` to its own file, unchanged | 285 moved | 285 moved | — | — |
| S2a-1 | the VM's serializer and deserializer; every caller of `clone_value` moved to them; `clone_value` deleted | 1,105; 205 moved | 590; 205 moved | S1a, S1b, C0 | `#11-structured-clone-error-record-fidelity` |
| S2b | IndexedDB stores the bytes; key path, index keys and injection on the record; JSON path deleted | 690 | 610 | S2a-1, KEY | `#11-idb-structured-clone-storage` |
| S2a-2 | the platform-object kind, the census, and the steps of DOMException, DOMRect, DOMRectReadOnly, ImageData | 440 | 60 | S2b | `#11-structured-clone-ordinary-platform-objects`, `#11-domrect-serializable`, `#11-imagedata-serializable`, `#11-domexception-serializable` |
| P0 | mechanical: every ordinary object under `vm/` is made by a constructor that states what it is | 280 | 1,000 | S2a-2 | `#11-vm-ordinary-object-construction-states-its-kind` |

**Order: S1a → S1b, KEY and C0 → S2a-1 → S2b → S2a-2 → P0.** "S1" in this memo is the two together. S2a-1's branch is
stacked on S1b's, and that on S1a's. Each is reviewed on its own and its CI may finish early, but both merge only when two sets of numbers from S2a-1's branch are within their lines: its
table (§5.1), taken before the commit that deletes `clone_value`, and S2a-1's storage bench, taken after it (§5.3).
S2a-1 merges directly after. KEY and C0 may land at any point before the PR that needs them. S2a-1 lands before E2 of
the native-error program (§4.8). P0 lands last, in a slot agreed with the other lanes and in a form agreed with VM P4.

**S2a in two PRs, with the move first.** As one PR, S2a adds about 1,425 production lines and re-adds 285 moved
lines. The plan cuts it so that main never has a second serializer and no PR has more than
1,300 newly written production lines; moves without a change of content, in commits of their own, and tests are counted
apart. C0 moves `classify` and changes nothing. S2a-1 writes the serializer and
the deserializer, moves all four callers and deletes `clone_value` while IndexedDB still stores JSON. S2a-2 adds
the kind, the census and the four serializable interfaces. One rule fixes what goes where: an interface's kind
changes in the same PR as its steps.

**Why the other cuts (from the edge matrix, §2.3).**
- *S2b apart from S2a-1.* The cut is at the crate boundary: the VM, then `elidex-indexeddb` and the call sites.
  After S2a-1 `clone_for_storage` is deserialize(serialize(value)), IndexedDB §5.11 steps 3 and 4 as written, so
  the IndexedDB suite runs both directions before the storage form changes (§4.3).
- *S2b before S2a-2.* For a value that IndexedDB stores, the steps of an interface include its storage. With the
  kind first, the JSON storage form would refuse the four serializable interfaces until S2b, where today it stores
  DOMException and DOMRect as plain objects. With S2b first they stay plain objects through S2b, in
  `structuredClone` and in storage alike, and S2a-2 changes both in one PR. The cost, accepted: between the two an
  ImageData goes from refused to stored as the plain object `structuredClone` gives, in databases that live only in memory.
- *KEY before S2b.* If values were stored first, a record whose index key path yields a Date or a buffer would be
  stored with no index entry: today that `put` is refused loudly, and it would become silently wrong until the keys
  exist. With KEY first there is no such state: explicit keys work after KEY, in-line and index keys work when S2b
  lands the record source, and no temporary refusal is written.
- *P0 last.* It rewrites the creation of every ordinary object under `vm/` (§4.2), which meets every lane that
  edits `vm/` and the native-construct work. Nothing depends on it: from S2a-2 the census catches what exists.

**Who writes what.** Moving `structuredClone` and `window.postMessage` onto the record was a child of VM P4's
umbrella; it is now part of S2a-1 and the CI/tools lane writes it. The umbrella keeps three children (§7.1).

**Settled input** (not reopened here): the type lives in a new crate under `crates/core/`; record and bytes are
separate; the VM side is the only serializer and deserializer; the type carries every `CloneKind` from S1; one way to
carry platform objects with no dependency on an API crate; no reading path for old JSON values. Two small PRs came
first and have landed: `reject_non_json_storable` refuses every kind JSON cannot hold (#1315, `585b55a99`), and string
keys mark U+0000, with unreadable keys reported as errors (#1317, `e2e2d48d3`).

**The four conditions set on this plan, and where each is answered.**
1. *Record and bytes are separate*: §4.1 and §4.4. A worker message can carry the record itself, in the string-table
   form; transfer and shared memory later add record variants that the bytes never encode, so the bytes version does
   not move.
2. *The type carries every `CloneKind`*: the table in §4.1, one row per variant.
3. *One way to carry platform objects*: §4.2, the open form (interface identifier plus named fields).
4. *A receiver for the period with two serializers*: there is no such period (S2a-1). What remains are three
   paths that write JSON or a string, with their children (§7.1).

## §2. Coupled invariants

### §2.1 Axes

- **A. Graph fidelity.** The record reproduces identity (cycles, shared references, two views on one buffer), holes,
  own properties of Arrays, property order, UTF-16 strings, `-0`, NaN.
- **B. Bytes.** Versioned; the decoder reads untrusted input without panic and with allocation bounded by the input.
- **C. Keys.** Extraction, index keys and injection give what IndexedDB §7.1 / §7.2 give on the deserialized clone;
  §7.4 is one algorithm whatever it reads; key bytes sort in the order of §2.4.
- **D. Script re-entry and timing.** Getters run once, in the order of HTML §2.7.4; the transaction is inactive
  while they run; every error is thrown at the step the specification names.
- **E. GC and handles.** No record holds an `ObjectId`. A record in the handle form holds string handles of its VM; it
  is made and used up inside one call of the serializer's module, is never kept across a task, and cannot leave the
  VM (by type, §4.1). What is kept or sent is the string-table form, which holds no handle. Sources stay rooted while
  serializing, targets while deserializing.
- **F. Platform objects.** Recognized by construction; carried in one open form; secrets marked.
- **G. Coexistence.** From S2a-1 there is one serializer and one deserializer. Three paths stand in for them until
  their children land (history, worker messages, window-to-window `postMessage`); no JSON reader remains for
  IndexedDB after S2b.

### §2.2 Intersections (each pair, one line; "—" = no shared mechanism)
| Pair | Where the two meet |
|---|---|
| A × B | one validation runs where a string-table record is made, by the decoder or by the conversion (§4.1). The decoder accepts only canonical input (§4.4): encode(decode(b)) = b. Canonical does not mean "the serializer could have produced it": a record that injection edited is canonical too |
| A × C | the key path reads a record node's own properties: §4.3 lists what each node kind owns; injection writes through the record's one "define own property" |
| A × D | property order in the record is the order of the Get calls; a property deleted by an earlier getter is skipped (step 28.4.1 HasOwnProperty). An Array's leading primitives are read without the per-element check, as no script runs between them (§4.5) |
| A × E | the serializer's memo maps `ObjectId` to `NodeId`; a source collected mid-walk could have its id reused and alias another node, so memoized sources stay on the stack scope |
| A × F | a platform node is a node like any other: it takes part in identity (two references to one Blob give one node) |
| A × G | every caller reads a kind through the one `classify`; the three paths of §7.1 do not read it at all, which is why they differ (F × G) |
| B × C | key bytes (`key_data`) and value bytes are separate columns with separate codecs; the value codec has no order requirement |
| B × D | decoding happens in the backend when the request runs, never during a getter; the failures and their errors are the table of §4.3 |
| B × E | the decoder returns only the string-table form, so bytes never reach the form that a release build does not validate; the encoder takes only that form, so a handle never reaches the bytes |
| B × F | an unknown interface identifier decodes (the codec does not know interfaces) and fails at deserialize (HTML §2.7.7 step 23.2); a `Field::Secret` (NEW) field has its own tag so storage can find it without knowing interfaces |
| B × G | the bytes carry a version; the column changes from TEXT to BLOB and no code reads the old form (§4.4) |
| C × D | in-line key errors stay synchronous: the record exists before the request does, so §4.5 step 11 runs on it in the native call. §7.4 runs getters only through the VM source; the record source runs none |
| C × E | key extraction and injection run on the record and allocate nothing in the VM; the VM source of §7.4 keeps every object it read rooted until the conversion returns |
| C × F | a Blob's `size` / `type` are read from the platform node's fields by name (§4.3) |
| C × G | `KeyPathValue` and both its readers are deleted in S2b; one definition of "own property of a clone" remains |
| D × E | a getter can drop the last reference to a later source: the key snapshot and Map / Set snapshots are rooted before the first Get |
| D × F | serialization steps run in step 28.3, after the memory entry; none of the interfaces in scope runs script |
| D × G | `structuredClone` and `window.postMessage` keep the order of effects `clone_value` has: the order test is written against `clone_value` first and passes unchanged on the serializer (§5.3) |
| E × F | interface state lives where it does today (§6); deserialization allocates the object, roots it, then fills the state |
| E × G | the three paths of §7.1 will keep or send a record: their children take the string-table form, and no other form compiles there |
| F × G | the paths of §7.1 do not go through `classify`; a platform object there is still written as `{}` or as a string until their children land |

### §2.3 Edge matrix (what decided the PR cuts)

Today's result per value and per key is in Appendix A.

| Edge | Today | Decided by | PR |
|---|---|---|---|
| value holds Date / Map / buffer / Blob / `undefined` / NaN / BigInt / cycle | `put` throws `DataCloneError` (VM-defined) | A, B | S2b |
| hole, shared reference, wrapper object, `-0` | stored changed, no error | A | S2b |
| unpaired surrogate in a value of an indexed store | request fails `UnknownError` | A, B, C | S2b |
| 200 levels of nesting in an indexed store | request fails `UnknownError` | A, B | S2b |
| `put` of 2,000 levels | `RangeError` | D, G | refused through S2a-1, with the error by depth in §5.3; stored from S2b |
| explicit Date / binary key (`cmp`, key range, `put` key, `get`, `delete`) | `DataError` | C | KEY |
| a key array that holds the same Array twice (`[a, a]`) | accepted | C | KEY: `DataError` (§7.4 step 2) |
| in-line or index key path yields Date / binary | value refused | A × C | S2b (needs KEY) |
| unpaired surrogate in a key string | `DataError` (VM-defined) | C | KEY |
| generated key injected into an Array or a wrapper | refused (`storage_can_inject`) | A × C | S2b |
| generated key injected into a node that keeps no properties (a Date), or under `message` / `name` of an Error | refused | A × C | S2b (§4.3 overlay) |
| DOMException, DOMRect in `structuredClone` and `put` | a plain object in both | F | S2a-2, both in one PR |
| ImageData in `put` | refused (its `data` is a typed array) | A, F | S2b: the plain object `structuredClone` gives; S2a-2: an ImageData |
| any other platform object built as `Ordinary` | cloned as a plain object | F | S2a-2 (the kind and the census); P0 (creation that cannot omit it) |
| `structuredClone` of 2,000 levels | `RangeError` | D, G | S2a-1 |
| a string handle in the bytes, a worker message, history or `PutRecord` | no record exists | B × E | S1: does not compile (§4.1) |
| a stored value that cannot be read back | no such state is defined (a JSON parse error is `Internal`) | B × D | S2b (§4.3) |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 2, 27 | memory hit / insert | serializer memo (`ObjectId` → `NodeId`) | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 5, 6 | primitive; Symbol throws | `Value` variants | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 8–13 | Boolean / Number / BigInt / String / Date / RegExp | `classify` arms → leaf nodes | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 14.1, 14.2 | shared buffer (not in the VM: vacuous); detached throws; copy (14.2.3: §4.9) | `Node::ArrayBuffer` | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 15 | out of bounds throws; DataView / typed array ([[ArrayLength]] of 15.5.2 is not held: kind and byte length give it) | `Node::View`, buffer serialized first | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 16, 17, 28.1, 28.2 | Map / Set, snapshot then entries | work-stack frames | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 18 | Error and not a platform object; 18.1 and 18.4 run script before step 27 | `Node::Error`; no [[Stack]] (18.5, §4.9); accompanying data VM-defined (18.7, §4.1) | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 19, 25, 28.4 | Array / plain object, own enumerable keys; an Array's leading primitives in one run (§4.5) | `Node::Array` / `Node::Object` | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 20, 28.3 | serializable platform object | `Node::Platform`, steps table | ✓ in scope: Blob, CryptoKey (S2a-1), DOMException, DOMRect ×2, ImageData (S2a-2) | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 21 | any other platform object throws | `ObjectKind::PlatformObject` (NEW) and the dedicated kinds | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 22, 23, 24 | callable / other internal slots / exotic throw; %Object.prototype% is step 25's | `classify` → `Unclonable` | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 26, 29 | same-agent-cluster restriction | none: no kind in the VM sets it | ✓ (vacuous) | no |
| WHATWG HTML §2.7.6 StructuredSerializeForStorage ( value ) | 1 | forStorage = true | `serialize_for_storage` (NEW), string-table form | ✓ | yes |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 2, 24 | memory | node table = slots of the stack scope | ✓ | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 7–21 | one branch per [[Type]] | deserializer pass 1 | ✓ | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 15 | buffer allocation failure → `DataCloneError` | none: no producer (§4.9) | ✓ (vacuous) | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 22 | Error: prototype by name; `message` with the attributes of 22.10–22.11; accompanying data (22.13) | pass 1 | ✓ seven names | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 23, 25.4 | interface not exposed throws (exposure: §4.9); deserialization steps | steps table lookup by identifier | ✓ | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 25.1–25.3 | Map / Set / properties | deserializer pass 2 | ✓ | no |
| INDEXEDDB 3 §2.4 Keys | compare two keys, 3 and 6 | type order; number / date / string / binary / array | `IdbKey` `Ord` and `serialize` | ✓ five types | yes |
| INDEXEDDB 3 §5.11 Clone a value | 2–5 | inactive around the clone | `serialize_value_guarded` | ✓ | yes |
| INDEXEDDB 3 §6.1 Object store storage operation | 1.1.3, 4, 5 | inject; store; index keys | `resolve_key`, `store_record`, `update_indexes_for_put` | ✓ | yes |
| INDEXEDDB 3 §6.2 Object store retrieval operations | 3, 4 | read error → `NotReadableError`; a deserialize failure is VM-defined (§4.3) | `BackendError::NotReadable` (NEW), `outcome_of` | ✓ | no |
| INDEXEDDB 3 §7.1 Extract a key from a value | evaluate 1, 2, 4 | list path; empty path; String length / Array length / Blob size, type / File name, lastModified / own property | `evaluate`, `evaluate_string` on the record | ✓ seven branches | yes |
| INDEXEDDB 3 §7.2 Inject a key into a value | check 4–5; inject 4–7 | missing hop creates `{}`; last hop CreateDataProperty | `could_inject`, `inject_key` (NEW) | ✓ | yes |
| INDEXEDDB 3 §7.3 Convert a key to a value | 3 | number / string / date / binary / array | `idb_key_to_js` | ✓ five types | no |
| INDEXEDDB 3 §7.4 Convert a value to a key | 2, 3 | seen; Number / Date / String / buffer source (shared, detached) / Array (hole, getter) / otherwise | `convert_value_to_key` (NEW) over `KeySource` (NEW) | ✓ six branches | yes |
| INDEXEDDB 3 §7.4 Convert a value to a key | multiEntry 1, 2 | Array: entries that are no key or repeat are skipped; otherwise the plain conversion | `convert_value_to_multi_entry_key` (NEW), clone sources only | ✓ | yes |
| FILEAPI §3 The Blob Interface and Binary Data | serialization steps 1–3 | 1 is vacuous (§4.9); 2 bytes; 3 type | steps table entry "Blob" | ✓ | yes |
| Web Cryptography API §13.5 Serialization and deserialization steps | 1–5 | type, extractable, algorithm, usages, handle | steps table entry "CryptoKey" | ✓ | yes |
| Geometry Interfaces L1 §7 Structured serialization | DOMRect steps 1–4 | x, y, width, height | steps table entries (S2a-2) | ✓ DOMRect, DOMRectReadOnly; the other five interfaces of §7 are not in the VM | yes |
| Web IDL §4.4 DOMException | serialization steps 1–4 | name, message; [[Stack]] when the VM has one; no other accompanying data | steps table entry "DOMException" (S2a-2) | ✓ | yes |
| WHATWG HTML §8.11.1 The ImageData interface | serialization steps 1–5 | data by sub-serialization; width, height; colorSpace and pixelFormat are not state of the VM yet (§5.5) | steps table entry "ImageData" (S2a-2) | ✓ | yes |
| WHATWG HTML §2.7.8 StructuredSerializeWithTransfer ( value, transferList ) | 2–5 | invalid or duplicate transferable; serialize; detached; then the VM-defined refusal of every transfer | `check_pending_transfer` on the serializer | ✓ | yes |
| WHATWG HTML §2.7.9 StructuredDeserializeWithTransfer ( serializeWithTransferResult, targetRealm ) | 1–7 | step 6 is the deserializer; 2, 3 and 5 have no input, as every transfer is refused | the deserializer, with an empty memory | ✓ | no |
| WHATWG HTML §2.7.11 Structured cloning API | 1–3 | serialize, deserialize at the call, return | `native_structured_clone` | ✓ | yes |
| WHATWG HTML §9.3.3 Posting messages | 7 | serialize at the call; the exception is rethrown | `native_window_post_message` | ✓ | yes |
| WHATWG HTML §9.3.3 Posting messages | 8.4 | deserialize in the posted task; a failure fires `messageerror` | done at the call instead (§4.9) | departs, VM-defined | no |

**Breadth**: K=6 specs, M=38 rows (the count preflight prints for this table).
**Split decision**: split is the default at this breadth, and the plan is split (§1): per child the breadth is S1
K=1 (HTML, the record's shape), KEY K=1 (IndexedDB §2.4, §7.3, §7.4), S2a-1 K=3 (HTML, File API, Web Cryptography),
S2b K=2 (IndexedDB §5.11 to §7.2 and the record source of §7.4, HTML §2.7.6), S2a-2 K=3 (HTML, Geometry, Web IDL);
C0 and P0 touch no specification step. Preflight has no label for IndexedDB or File API and skips those rows; each was read with `webref heading` /
`body` on 2026-12-25 (`IndexedDB-3`, `FileAPI`).

### §3.1 User-input touch audit

- Serializer: every value a page passes to `put`, `add`, `cursor.update`. Getters, `toString` of an Error's message
  and Map / Set contents are page-controlled.
- Decoder: bytes read from storage. Not page-controlled while the database is in memory; untrusted once
  `#11-idb-origin-backend-not-installed` writes them to disk, and written to that standard now (§4.4).
- Key conversion: every key argument, and array getters inside it (the VM source of §4.3).
- `structuredClone(value, options)` and `window.postMessage(message, ...)`: the value, its getters, and the transfer
  list. Both reach the serializer from S2a-1; `check_pending_transfer` keeps its order of checks (§5.3).
- Not changed: the three paths of §7.1 (`history.state`, worker messages, window-to-window `postMessage`).

## §4. Design decisions

Each: the recommendation, the rejected alternative, and the rank that decided (specification, then principle).
### §4.1 The record: a flat node table, generic over its strings and BigInts

```rust
pub struct SerializedValue<S: StringForm = StrId> {                // all fields private
    root: Value<S>, strings: S::Table, nodes: Vec<Node<S>>, props: Vec<(S, Value<S>)>, values: Vec<Value<S>>,
}
pub struct NodeId(u32);
pub struct Num(f64);                                               // made by `Num::new` only: every NaN is one bit pattern
pub struct Run<T> { start: u32, len: u32, of: PhantomData<T> }     // of `props` (T = Prop) or `values` (T = Elem)
pub struct StrId(u32);                                             // an index of the string table
pub enum Value<S: StringForm> { Undefined, Null, Boolean(bool), Number(Num), BigInt(S::BigInt), String(S), Node(NodeId) }
pub enum Node<S: StringForm> {
    Object { run: Run<Prop> },
    Array { length: u32, run: Run<Elem>, rest: Vec<(u32, Value<S>)>, named: Vec<(S, Value<S>)> },
    Boolean(bool), Number(Num), BigInt(S::BigInt), String(S),      // the four wrapper objects
    Date(Num),
    RegExp { source: S, flags: S },
    ArrayBuffer { bytes: Vec<u8> },
    View { kind: ViewKind, buffer: NodeId, byte_offset: u64, byte_length: u64 },
    Map { entries: Vec<(Value<S>, Value<S>)> },
    Set { entries: Vec<Value<S>> },
    Error { name: ErrorName, message: Option<S>, extra: Vec<(S, u8, Value<S>)> },
    Platform { interface: S, fields: Vec<(S, Field<S>)> },
}
pub enum Field<S: StringForm> { Value(Value<S>), Bytes(Arc<[u8]>), Secret(Box<[u8]>) }

pub trait StringForm { type BigInt: PartialEq + Debug; type Table; }
impl StringForm for StrId { type BigInt = Box<BigInt>; type Table = Strings; }   // the string-table form
/// Two handles are equal if and only if their texts are. The default fills a reserved slot, which no reader sees.
/// Two handles of a BigInt may stand for one number.
pub trait StringHandle: Copy + Eq + Hash + Default { type BigInt: Copy + PartialEq + Debug; }  // the VM's: `StringId`, `BigIntId`
impl<H: StringHandle> StringForm for H { type BigInt = H::BigInt; type Table = PhantomData<*const ()>; }  // the handle form: no table, not Send
```

**One type, two forms.** The *string-table form*, `SerializedValue` with its default parameter, is self-contained: each
distinct string is held once in `strings` and named by `StrId`. The *handle form*, `SerializedValue<StringId>`, names a
string by the VM's pool handle, so no string is copied, hashed or interned. A BigInt is the same: the VM's pool handle
(`BigIntId`) in the handle form, the number itself in the string-table form, by the associated type `BigInt`. Both pools
keep every entry for the life of the VM (§4.5), and a BigInt never changes, so script cannot tell a shared entry from a
copy. The crate does not know the VM; the handle is a type parameter. The serializer writes the handle form and the deserializer reads it, whatever the caller.

**The handle form cannot leave the VM**, by type:
- `encode` is a method of `SerializedValue<StrId>` only and `decode` returns only that. `PutRecord` (S2b), the worker
  message type, `WindowMessage` and history's bytes (§7.1) name `SerializedValue` with its default parameter and are
  generic over nothing, so a handle-form record there is a type error. Their crates do not depend on `elidex-js` and
  cannot name `StringId`.
- The handle form is not `Send` and not `Sync`. `StringId` is a `u32` and would be both; the marker that stands where
  the table would be takes them away for every handle type, with no act of the VM's. The string-table form is `Send`.
  This is said of the record, not of its parts: a lone `Node`, `Value` or `Field` of a handle type is as `Send` as the
  handle, and no consumer outside the VM takes one.
- A BigInt's handle is held by the same two rules: `encode` does not compile on a record that has one, and a
  `Value<StrId>` cannot be made from one (a `compile_fail` doctest beside one that compiles, S1a).
- In the VM the handle form is a private alias of the module `vm/host/serialized_value/`. The module gives out a
  cloned `JsValue`, or from S2b a string-table record; no function returns the handle form.

These declarations compile in S1a, and S1's acceptance 5 (§5.1) is the proof of the four points; the part of it that
calls `encode` comes with S1b.

**One pair of conversions**, both in the crate and both consuming the record. `into_table(self, text, bigint)` (NEW)
asks the VM once for the code units of each distinct handle and for the number at each place that names a BigInt, and
gives the string-table form, or an error when the validation refuses it. It numbers the strings by first use in the
order in which `encode` walks: the root, then the nodes by id, each in the field order of §4.4's table. `decode` does
not ask for that order, as injection adds a string at the end.
`StringHandle`'s contract is what makes one question per handle enough (`StringId` keeps it: the pool interns); the
other way, `into_handles(self, enter, enter_bigint)` (NEW) enters each table string once and each BigInt in the VM's
pools and gives the handle form, or the first error of the two. The pool can be full: `intern_wtf16` (`wtf16.rs`) then answers with the empty string's
handle, which would make two names equal, so the VM's `enter` returns "full" when a string that is not empty comes
back as that handle. What a page sees of either error is in §4.9. S2b's `put` calls `into_table` after the
serializer, when no more script runs, and its reads call `into_handles` before the deserializer. **Rejected: a serializer and a
deserializer generic over the form**: the write side would copy strings between getters, and both would be compiled
twice. Rank: design principle (One issue, one way).

**Where the checks run.** There is one validation, a function of the record in either form. It compares names by `S`
and reads their text through a closure, from the table or from the pool. `decode` and `into_table` always run it, and
they are the only makers of a string-table record: `StrId` is no `StringHandle`, so there is no `Builder` for it. The
handle form is made by `Builder<H: StringHandle>`, which checks only that ids and runs fit `u32` and that every
reserved node was filled, or by `into_handles`, from a record that was validated. Where a handle-form record goes
straight to the deserializer, a `debug_assert!` runs the same function in debug builds and a release build runs
nothing: the record comes from one walk over live objects, whose key snapshots cannot repeat a name.

*The validation, each rule once.* A rule is a variant of `Invalid`; what is only about bytes is the decoder's (§4.4).
So `into_table` accepts nothing that `decode` would refuse. It takes time linear in the record. The runs come first;
then one walk, a work list from the root, checks every node id and every use of a string and finds the nodes that were
not reached; then the other rules, node by node; the last two rows of the table at the end. For `RepeatedName`, up to
eight names are compared in pairs, and more go into a fresh set sized to that run (clearing one shared set would cost
its largest capacity each time).

| Rule | A record is refused when | Forms |
|---|---|---|
| `NodeRange` | a node id in a value or a view's `buffer` is not below the node count | both |
| `Unreachable` | a node is not reached from the root | both |
| `RunRange` | a run is not inside its `Vec` | both |
| `RunLength` | an Array's run is longer than its `length` | both |
| `RestOrder` | `rest` is not ascending, reaches `length`, or starts where the run ends (that element belongs to the run) | both |
| `RepeatedName` | a name comes twice in an Object's run, `named`, `extra` or `fields` | both |
| `ArrayName` | `named` holds an array index or `length` | both |
| `ExtraName` | `extra` holds `name` or `message` | both |
| `Attributes` | an attribute byte has a bit beyond the three | both |
| `ViewBuffer` | a view's `buffer` is not an `ArrayBuffer` node with a lower id | both |
| `ViewBounds` | `byte_offset + byte_length`, a checked sum, is past the buffer's bytes | both |
| `ViewAlign` | typed arrays only: `byte_offset` or `byte_length` is no multiple of the element size | both |
| `DateValue` | a Date is neither NaN nor a result of TimeClip (ECMA-262 §21.4.1.31): integral, at most 8.64e15 either way, not `-0` | both |
| `StringRange` | a `StrId` is not below the string count | table |
| `UnusedString` | nothing names a string of the table | table |
| `RepeatedString` | two strings of the table are equal | table |

A Date of the page passes: every value the VM puts in `ObjectKind::Date` is a `time_clip` result, NaN from a failed
parse, or a copy of another Date's (`native_date_constructor` and `store` in `vm/natives_date/mod.rs`, `parse` in
`vm/natives_date/parse.rs`; the clone copies too).

**The API of S1.** Everything is (NEW); `S` is either form, `H` a handle.

```rust
impl<H: StringHandle> Builder<H> {
    pub fn new() -> Self;
    pub fn reserve(&mut self) -> Result<Reserved, BuildError>;                  // `Reserved::id()`; not Copy, so filled once
    pub fn open_props(&mut self, slots: usize) -> Result<OpenRun<Prop>, BuildError>;
    pub fn open_elements(&mut self, leading: impl Iterator<Item = Value<H>>) -> Result<OpenRun<Elem>, BuildError>;
    pub fn grow(&mut self, run: &mut OpenRun<Elem>, more: usize) -> Result<(), BuildError>;  // moves a run that is not last
    pub fn push_prop(&mut self, run: &mut OpenRun<Prop>, name: H, value: Value<H>) -> Result<(), BuildError>;
    pub fn push_element(&mut self, run: &mut OpenRun<Elem>, value: Value<H>) -> Result<(), BuildError>;
    pub fn fill(&mut self, node: Reserved, with: Node<H>);
    pub fn finish(self, root: Value<H>) -> Result<SerializedValue<H>, BuildError>;
}
impl<T> OpenRun<T> { pub fn len(&self) -> usize; pub fn close(self) -> Run<T>; }   // a push past the slots is `TooLarge`
pub enum BuildError { TooLarge, Unfilled }                                        // `Builder` is also `Default`

impl<H: StringHandle> SerializedValue<H> {
    pub fn check<'a>(&self, text: impl Fn(H) -> &'a [u16]) -> Result<(), Invalid>;  // the VM's `debug_assert!`
    pub fn into_table<'a>(self, text: impl Fn(H) -> &'a [u16], bigint: impl Fn(H::BigInt) -> BigInt)
        -> Result<SerializedValue, Invalid>;
    pub fn take_bytes(&mut self, id: NodeId) -> Option<Vec<u8>>;                 // moves an ArrayBuffer's bytes out
}
impl SerializedValue<StrId> {
    pub fn into_handles<H: StringHandle, E>(self, enter: impl FnMut(&[u16]) -> Result<H, E>,
        enter_bigint: impl FnMut(&BigInt) -> Result<H::BigInt, E>) -> Result<SerializedValue<H>, E>;
    pub fn encode(&self) -> Vec<u8>;
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError>;
    pub fn text(&self, id: StrId) -> Option<&[u16]>;
}
impl<S: StringForm> SerializedValue<S> {                                         // reading: no call panics, a wrong id or kind is None
    pub fn root(&self) -> &Value<S>;
    pub fn node_ids(&self) -> impl Iterator<Item = NodeId>;
    pub fn node(&self, id: NodeId) -> Option<&Node<S>>;
    pub fn properties(&self, id: NodeId) -> Option<&[(S, Value<S>)]>;            // an Object's run
    pub fn elements(&self, id: NodeId) -> Option<&[Value<S>]>;                   // an Array's run
}
impl Num { pub fn new(n: f64) -> Self; pub fn get(self) -> f64; }
impl BigInt { pub fn new(negative: bool, magnitude: Vec<u8>) -> Self; pub fn is_negative(&self) -> bool; pub fn magnitude(&self) -> &[u8]; }
impl NodeId { pub fn index(self) -> usize; }
pub enum DecodeError { Truncated, TrailingBytes, UnknownVersion, UnknownTag, NotMinimal, TooLarge, NotNormal, Invalid(Invalid) }
```

The fields of `Run`, `OpenRun`, `Reserved` and the ids are private, so a node with a run is made only from a run the
builder closed. A frame of the serializer keeps the entries of a Map, a Set, an Error or a platform object in its own
`Vec` and fills the node at the end. `finish` counts: reserved less filled must be zero, in a release build too, with
no walk. *Derives*: the ids and `Num` are `Clone, Copy, PartialEq, Eq, Hash, Debug`, `Num` by its bits, so `-0`
differs from `0`; the closed enums the same; `Value` and `BigInt` `PartialEq, Debug`; `Node` and the record `Debug` only (an equality by
fields would compare places in the shared `Vec`s and left-over slots, not content; tests compare through the reading
functions, in S1b by the bytes); the errors
`Clone, Copy, PartialEq, Eq, Debug`. `Field`'s `Debug` is written by hand and prints `Secret(..)` with no contents. `Field` is `PartialEq`; `Prop` and `Elem` are empty enums that derive what `Run` needs, and `Run` is
`Debug` only: not `Copy` or `Clone`, so that one closed run fills one node.
The record is not `Clone`: it can hold key material.

*Its small types.* `Strings` is one `Vec<u16>` of UTF-16 code units and where each string ends; it is not `elidex_plugin::DomString`, which would be a
dependency and has two storage forms where the bytes need one. `BigInt` is a sign and little-endian magnitude bytes,
so the crate has no dependency; the string-table form boxes it, which keeps a `Value` at 16 bytes. Two closed enums have
their one home here. `ErrorName` is the seven names of HTML §2.7.4 step 18.2. `ElementKind` is the 11 typed-array
kinds the VM has, with `bytes_per_element` (ECMA-262 §23.2, Table 71), and `ViewKind` is `DataView` or an
`ElementKind`; Float16Array is in the specification's table and not in the VM, so not in the enum (`#11-vm-float16array-global`). S2a-1 replaces the
VM's own two enums (`vm/globals_errors.rs`, `vm/value.rs`) by these and re-exports them there. The inherent items
of the VM's `ElementKind` (`COUNT`, `KINDS`, `index`, `from_index`, `is_bigint`, `name`) name no type of the VM, so S2a-1
moves them with it.

| `CloneKind` | Record | Notes |
|---|---|---|
| `Ordinary` | `Node::Object` (NEW) | properties in Get order |
| `Array` | `Node::Array` (NEW) | the run in `values` is the present elements from index 0; `rest` holds the present indices after the first hole, ascending; a hole is an absent index; `named` holds the other own enumerable string keys |
| `Collection` | `Node::Map` (NEW) / `Node::Set` (NEW) | keys and values are `Value`, so an object key keeps its identity |
| `RegExp` | `Node::RegExp` (NEW) | the matcher is rebuilt from source and flags on deserialize |
| `Error` | `Node::Error` (NEW) | `name` and `message` are steps 18.1–18.4; `extra` is the accompanying data (below) |
| `NumberWrapper`, `StringWrapper`, `BooleanWrapper`, `BigIntWrapper` | `Node::Number` (NEW) and its three siblings | a node, not a `Value`: the wrapper has identity and deserializes to an object |
| `Date` | `Node::Date` (NEW) | |
| `ArrayBuffer` | `Node::ArrayBuffer` (NEW) | bytes copied at step 14.2.4 |
| `TypedArray`, `DataView` | `Node::View` (NEW) | `buffer` is the id of the buffer's node: two views on one buffer hold the same id |
| `Blob`, `CryptoKey` | `Node::Platform` (NEW) | §4.2 |
| `Unclonable` | none | throws before a node exists |

- *What an Error node carries.* `name`: one of the seven names (steps 18.1–18.2). An own `name` is not carried beside
  it: the specification says what becomes of the name, so it is not data "not yet specified". `message`: the string of
  steps 18.3–18.4, or none; deserialization defines it writable, non-enumerable and configurable (§2.7.7 steps
  22.10–22.11), so the record keeps no attributes for it. No field for [[Stack]] (step 18.5, §4.9). `extra`, in this
  order: the own data properties `cause` and `errors`, enumerable or not, each with its three attribute bits; then
  every other own enumerable string-keyed property, read as step 28.4 reads a plain object (ownership checked again,
  then Get, so nothing is stale and a getter's value is what it returns then). Not carried: an accessor under these
  two names, a hidden property of another name, a Symbol key. This set is VM-defined. Step 18.7 asks for "any
  interesting accompanying data which are not yet specified" and names none. `cause` and `errors` are what the error
  constructors define beside the message. The enumerable properties are what the page attached itself, chosen by the
  rule step 28.4 has for a plain object, so a subclass or re-prototyped error loses nothing that a plain object would
  keep, except an enumerable accessor named `cause` or `errors`. An accompanying value is serialized like any value,
  and its failure is the failure of the clone: dropping a `cause` without a word would be the silent choice.
- *No [[RegExpMatcher]].* HTML §2.7.4 step 13 and §2.7.7 step 12 carry it. It follows from the source and the flags
  alone, so a page cannot tell a rebuilt one, and the record neither knows the VM nor can hold a matcher on a disk. The
  deserializer compiles it again: S1's table has the line for that (§5.1), §4.9 what happens when it fails.
- *Cycles and shared references*: a `Value::Node(id)` may point at any node, including an enclosing one. The
  serializer reserves the id at step 27, before the children are walked.
- *Unpaired surrogates*: strings and property names are UTF-16 code units in both forms, never UTF-8.
- *Three choices made for speed*, all in the measured form (§4.7): string handles inside the VM (the BigInt handles
  came after the first measurement of S1's table, §5.1); the properties of all objects in one `Vec` and the dense runs
  of all Arrays in another, so a small object allocates nothing of its own; no validation of the handle form in a
  release build. A run is reserved from the key snapshot. Where a getter deletes a later property the run ends up
  shorter than its reservation; the slots left over are outside every run, no reader sees them, and `into_table` and
  `encode` walk runs only, so neither a slot nor its string reaches the string-table form. None of the three changes
  what the record can express.
- *One normal form for numbers.* `Num::new`, in both forms, and `BigInt::new`, in the string-table form (NEW), are the
  only ways to make these values, and they normalize: every NaN becomes one bit pattern (VM-defined; ECMA-262
  §25.1.3.17 step 3 leaves the encoding of a NaN to the implementation), the sign of zero is kept, a BigInt loses zero
  bytes at its most significant end, and a BigInt zero has no bytes and no sign. The VM does not give normal input: a
  Float64Array element is its eight bytes as they are (`read_element_raw`, `vm/host/typed_array.rs`), and
  `to_bytes_le` of the VM's BigInt type gives one zero byte for zero. Every path goes through the two, the direct read
  of §4.5 included.
- *Depth*: no node contains another node, so decoding, key extraction, deserializing and dropping a record are loops
  over `nodes`. Two hundred or two million levels of nesting use no native stack outside the serializer (§4.5).
- *No [[ArrayLength]] in a view.* HTML §2.7.4 step 15.5.2 has it; here it follows from the kind and `byte_length`, and
  a DataView has none (step 15.4). It does not follow for a length-tracking view only.
- *Resizable buffers, length-tracking views, shared buffers*: the VM has none of them (`git grep -niE
  'resizable|maxByteLength|length_tracking' -- crates/script/elidex-js/src/vm` hits only the "Deferred" notes of
  `vm/host/array_buffer.rs`, verified 2026-12-25), so the record has no field for them: no field without a writer. The
  PR that adds the feature adds its record node or field (HTML §2.7.4 steps 14 and 15; the version: §4.4):
  `#11-resizable-array-buffers` for the first two, `#11-wasm-threads` for shared buffers.

**Rejected: a tree** (`Box` children, a side list for back references). It needs ids for sharing anyway, drops
recursively, and makes every reader recursive: that is the JSON form's depth failure again. Rank: design principle
(Security by structure: the reader of untrusted bytes has no recursion to bound).
**Rejected: JSON with marker objects** — settled input.

### §4.2 Platform objects: the open form, and recognition by kind

**Carrier: open.** `Node::Platform { interface, fields }` is HTML's `{ [[Type]]: typeString }` plus whatever the
interface's serialization steps set. The crate knows no interface; the bytes version does not change when an
interface is added. The VM holds one static table, interface identifier → (serialization steps, deserialization
steps), for built-ins; this is the static-dispatch half of the plugin model, and a dynamic half is not added before
something needs it. A sub-serialization of an object is a `Field::Value(Value::Node(id))`. An interface's
deserialization steps must accept every field set its serialization steps ever wrote; a missing mandatory field is a `DataCloneError`.
**Rejected: a closed enum of interfaces in the crate.** Every serializable interface would edit the core crate and
its bytes, and the core layer would enumerate API-layer types. Rank: design principle (Plugin-first, layering).

*The fields S2a-1 writes*, in this order:

| Interface | Field | Type | Content |
|---|---|---|---|
| Blob | `bytes` | `Bytes` | the byte sequence |
| | `type` | String | |
| CryptoKey | `type` | String | [[type]]: `secret`, `public` or `private` |
| | `extractable` | Boolean | |
| | `name` | String | the algorithm's name; it decides the next rows |
| · HMAC | `hash`, `length` | String, Number | |
| · AES-CTR, AES-CBC, AES-GCM, AES-KW | `length` | Number | |
| · HKDF, PBKDF2 | — | | |
| · ECDSA, ECDH | `namedCurve` | String | |
| · RSASSA-PKCS1-v1_5, RSA-PSS, RSA-OAEP | `modulusLength`, `publicExponent`, `hash` | Number, `Bytes`, String | |
| | `usages` | String | [[usages]] in the order of `normalize_usages`, one space between two; empty for no usage, as an ECDH public key has |
| · material `Raw` | `raw` | `Secret` | |
| · material `Ec` | `publicPoint`; `privateScalar` if there is one | `Secret` | |
| · material `Rsa` | `spki`; `pkcs8` if there is one | `Secret` | |

Names are the specification's words, never the number of an enum of ours, so a reordered enum cannot change a stored
key. All of [[handle]] is `Secret`, public parts included: storage seals what is marked without knowing interfaces
(§4.4), so [[handle]] has one rule, and in the VM no method gives script the public half held in a private key that
is not extractable. `publicExponent` is `Bytes`, being part of [[algorithm]], which script reads.

*The fields S2a-2 writes*, in this order; the form is permanent, as above:

| Interface | Field | Type | Refused at deserialization, besides a missing, extra or reordered field |
|---|---|---|---|
| DOMRect, DOMRectReadOnly | `x`, `y`, `width`, `height` | Number | nothing: the attributes are `unrestricted double` |
| ImageData | `data` | Node | a node whose id is not less than its own; not a `Uint8ClampedArray`; a length that is not 4 × `width` × `height`, the product checked (an overflow is refused) |
| | `width`, `height` | Number | not a positive integer of `u32` (the rule of `image_data_dim_value`) |
| DOMException | `name`, `message` | String | nothing: any string is a name |

*The fields of File* (File API §4; written since `#11-file-filelist-serializable`'s File part), in this order; the form is
permanent, as above:

| Interface | Field | Type | Refused at deserialization, besides a missing, extra or reordered field |
|---|---|---|---|
| File | `bytes`, `type` | as a Blob's | as for a Blob |
| | `name` | String | nothing |
| | `lastModified` | Number | not a value that the conversion to `long long` gives (Web IDL §3.2.4.9): an integer from −2^63 to below 2^63, and no negative zero |

A field added later (ImageData's `colorSpace` and `pixelFormat`, DOMException's `stack`) comes after these, and a record
without it stays readable.

*What the CryptoKey steps refuse.* The operations of `elidex-api-crypto` rely on a material that fits its algorithm
(`as_bytes` of `KeyMaterial`, the AES ciphers), so the deserialization steps accept only this, and anything else, an
unknown word, a missing or extra field or `usages` in another order included, is a `DataCloneError`, never a panic:

| Algorithm | `type` | Material |
|---|---|---|
| HMAC | secret | `raw` of ⌈`length` / 8⌉ bytes (`div_ceil`, as `length` + 7 may not fit) |
| AES | secret | `length` 128, 192 or 256; `raw` of `length` / 8 bytes |
| HKDF, PBKDF2 | secret | `raw` |
| ECDSA, ECDH | public, or private exactly when `privateScalar` is there | `publicPoint` of 1 + 2 × `coordinate_len` bytes, `privateScalar` of `coordinate_len` |
| RSA | public, or private exactly when `pkcs8` is there | `spki`, `pkcs8` |

What the bytes of a point, a scalar or a DER structure say is checked by the operation that uses the key, as today.

**Recognition: a new kind, not a mark.** The serializer asks one question of an object, "what is this", and the VM
already has one answer, `ObjectKind`, read by a `classify` that is an exhaustive `match` with no wildcard. The hole
is that twenty interfaces answer `Ordinary`. Two designs were compared:

| | New kind: `ObjectKind::PlatformObject(PlatformSlots)` (NEW) | Mark: a field on `Object`, or a side table of marked ids |
|---|---|---|
| answers to "what is this" | one (`kind`) | two: the mark, and the hundred dedicated kinds that are platform objects with no mark |
| impossible states | none | `kind: Array` with a mark; a marked `Ordinary` that fast paths still treat as plain |
| a new interface with no decision | does not compile: `platform_body` (NEW), which `classify` reads, is exhaustive | compiles; the default is "plain" |
| cost | the sites that look at the kind are audited (below) | every object grows, or one more table to clear at unbind |

**Chosen: the new kind.** It is one variant for the class, which is the direction of the rule against a kind per
interface: a later interface without a state shape of its own takes a value and no `ObjectKind` variant. State stays
where it is (the per-VM side tables, or own properties).

*Which interface.* The identity is `elidex_plugin::PlatformInterface` (NEW), one fieldless enum that this plan, the
interface-object installer (`2026-12-vm-interface-object-installer.md` §5.1, §5.7) and the receiver brand check
share. One macro makes the enum, `name()`, `parent()` and `ALL` from one list, so a variant cannot be missing from one
of them. It holds nothing else. Nothing of it is on main, so S2a-2 brings it, with the twenty and the one parent that
is not among them, `EventTarget` (of `Performance`); the later plans extend it.

*What the object holds.* `elidex-plugin` is an optional dependency of the VM and the language core does not name it,
so an object holds the interface as an opaque number, `HostBrand(NonZeroU16)` (NEW, `vm/object_kind.rs`): the position
in `PlatformInterface::ALL` plus one. The brand check gives `ObjectKind::HostObject` the same type, so there is one form
of "the interface of this object". `vm/host/host_brand.rs` (NEW) has the two conversions, `brand_of` and
`interface_of`, both made from `ALL` with no table. The number holds within one build only: it is never stored and
never leaves the process. A record names an interface by its identifier, a string.

*The two slots.* `PlatformSlots { brand: HostBrand, error_data: bool }` (NEW) has private fields and one constructor.
`error_data` is [[ErrorData]], which Web IDL appends to a DOMException when the object is made ("internally create a
new object implementing the interface", step 5). **Written at creation, not asked of the host**: the language asks for
[[ErrorData]] in `Object.prototype.toString` and `Error.isError`, and a slot written once is what the specification
has. A function the core calls into the host would be a second edge between the two crates, for a fact that never
changes. Rank: specification. One private function of `vm/host/platform_object.rs` makes the slots from a
`GenericInterface`, and in it `error_data` is `interface == DOMException`; no caller passes it. The variant and
`PlatformSlots` exist with the feature `engine` only, as nothing makes such an object without it. `HostBrand` is not
gated, because `HostObject`, which will hold one, is not.

*What the VM answers per interface.* One `match` without a wildcard, `const fn platform_body(PlatformInterface) ->
PlatformBody` (NEW, `vm/host/platform_object.rs`):

| Answer | Meaning | Of S2a-2's variants |
|---|---|---|
| `Generic(None)` | instances are of kind `PlatformObject`; not serializable | the sixteen |
| `Generic(Some(steps))` | the same, with the steps of the interface | the four |
| `OwnKind(Option<steps>)` | instances are of another `ObjectKind`, and `classify` answers by that kind; the steps are for the deserializer | `EventTarget` (`None`); later `Blob` (`Some`), `Node` and any other with a state shape |

So a variant that another plan adds does not compile until this `match` has its line. The deserializer reads the same
answer: it finds the interface of a record's identifier by `name()` in `ALL` and takes the steps from `platform_body`,
of either answer. So the steps lose their own name string, and an interface cannot serialize without deserializing.
Blob and CryptoKey have no variant yet and stay in the list `INTERFACES`, which is asked whenever `platform_body` gave
no steps. The PR that gives one of them a variant moves its steps to `OwnKind(Some)` and takes it off the list, so a
stored record stays readable.

*`PlatformObject` of an interface with its own kind cannot be made.* `GenericInterface(PlatformInterface)` (NEW) has a
private field, and its one constructor, a `const fn`, panics for `OwnKind`. The macro `generic_interface!(DOMRect)`
(NEW) calls it in a `const` block, so the wrong interface is a compile error at the site, and the two functions that
make the kind (`alloc_platform_object` and `promote_to_platform`, NEW, both in that file) take a `GenericInterface`.
`classify` gets one arm: `Generic(Some(steps))` → the steps, anything else → `Unclonable(name)`, so an answer that
should not occur throws and copies nothing. **Rejected:** a second enum of the interfaces with this kind (two lists and a conversion
that must be tested); leaving the case to `classify` alone (the wrong kind would be found when a page clones it).
`PlatformSlots`' constructor is visible in `vm/`, since the core cannot name a host file; that these two functions
are its only callers is read in the review.

*An interface whose state holds an object.* The steps table (`interfaces.rs`) has fields only today, and its functions
take the VM. ImageData's [[Data]] is a sub-serialization (HTML §8.11.1 serialization step 1). So `serialize` takes the
serializer and may ask it for the value of a leaf object, and `deserialize` takes the objects made so far. The
serializer writes that object **before** it reserves the node of the platform object, as it does for a view and its
buffer, so an object is complete when it is created and the second pass gets no arm. The order cannot be seen: the steps run no
script, and a typed array reaches nothing but its buffer. `deserialize` accepts a node only if its id is less than the
platform object's own, and otherwise fails as for any field it did not write, so a stored record in another order is a
`DataCloneError` and no index out of range. An interface whose state can reach itself needs the second pass; it adds
that arm then (none of HTML, Web IDL and Geometry's in the VM does).

**How forgetting fails: the census from S2a-2, the construction from P0.** The rule is that a forgotten mark fails to
compile or fails a test. S2a-2 writes the kind in one allocation function per interface (TextMetrics has two creation
sites today and gets one function): `alloc_platform_object(interface, proto)` in the allocation, or
`promote_to_platform(id, interface)`, the same rule as `promote_to_error`, where the receiver was made by `do_new`.
`promote_to_platform` promotes only a receiver whose kind is `Ordinary`, which is the answer
`#11-vm-native-ctor-receiver-promotion-admission` asks of a PR that touches a promote site. It returns whether it did,
and a constructor writes the state of the interface only if it did. The one receiver known to be refused is an element
under upgrade whose class has such an interface as superclass (`construct_synchronous` in
`vm/host/custom_elements/upgrade.rs` hands the element over). The element then stays an element and nothing else:
`Error.isError` of it is false and DOMRect's getters and setters throw alike, where main gives it the state of a
second interface. [VM-defined] until R-NAT: by the specification the constructor makes a new object. It is handed to
R-NAT of the native-construct program in one line: that PR deletes every `promote_to_*` function and creates the
receiver with its kind (its item list, and wire #5 of `.claude/tools/native-ctor-guard-trip-wire.sh`), and this
function and its calls join that list, as does the deserializer's call of `promote_to_array` (S2a-1, §4.5): R-NAT
gives it a way to hand a fresh Array its element vector.

*The census* (test `platform_object_census` (NEW), S2a-2). Walk the own properties of the global object in one realm
per variant of `GlobalScopeKind`, chosen by an exhaustive `match` (the service worker scope included); every function
with an object `prototype` is an interface object or an ECMAScript constructor. For each name the test needs a recipe
that yields an instance, or an entry `NoInstance(reason)`; a name with neither fails the test and is printed. The walk
also takes the values: every object that a global property holds or its getter returns (`location`, `navigator`,
`performance`), and one level further, what that object's own properties hold and what the accessors on its prototype
chain return (`navigator.plugins`). A function with an object `prototype` met on this walk (those of the `WebAssembly`
namespace are) joins the constructors and needs a recipe or an entry like them; its `prototype` is not taken as a
value. A value of kind `Ordinary` fails unless it is in the test's list of namespace objects (`Math`, `JSON`,
`Reflect`, ...). For each instance: its kind is not `Ordinary` unless the constructor is `Object` itself or a
script-defined class, and `structuredClone(instance)` either throws `DataCloneError` or returns an object of the same
kind. `PlatformInterface::ALL` is walked the same way with an exhaustive recipe function, so a variant with no recipe
does not build, and here the expectation is `platform_body`'s: `Generic(Some)` must return an object of the same
interface, `Generic(None)` must throw, and an `OwnKind` instance has a kind that is not `PlatformObject` and is cloned
exactly if there are steps. `Error.isError(instance)` is true for DOMException and for no other variant. A recipe may
be `NoInstance(reason)` for an `OwnKind` only (`EventTarget` has no instance of its own in the VM); for a `Generic`
variant the test fails. The names of ECMA-262 that the walk skips are one list, which the installer's test of
interface objects reads too (its plan, §5.7). Nothing is skipped silently: the test prints the count of recipes and of
`NoInstance` entries, and S2a-2's acceptance records both.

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
visibility, with no trip-wire and no list. The module offers the constructors, each named for what the object is (an
instance of an interface is made by `alloc_platform_object`, which S2a-2 brought):

| Constructor (all NEW, on `VmInner`) | For |
|---|---|
| `alloc_ordinary_object(proto)` | an ECMAScript ordinary object: object literals, the receiver `do_new` makes, `Object.create`, JSON.parse results |
| `alloc_prototype_object(parent)` | an intrinsic or interface prototype object; `parent` is optional, as the prototype of a worker's scope is made before its parent (installer plan, §5.2) |
| `alloc_namespace_object()` | a namespace (`Math`, `JSON`, `WebAssembly`); `create_object_with_methods` calls it |
| `alloc_dictionary_object()` | the result WebIDL defines as a dictionary, a record or `object` (a `toJSON` result, an iterator result) |

Measured at 5fb8f3bbd: 164 literals in 116 files under `vm/` outside tests, 143 of them in 100 files under
`vm/host/`, 7 more in 4 test files, and about 30 calls of `create_object_with_methods` (`git grep -n 'kind:
ObjectKind::Ordinary' origin/main -- crates/script/elidex-js/src/vm`, verified 2026-12-27). After P0 a class-d
interface that says nothing does not compile. What is left then is not a forgotten mark but a wrong word: a site
that calls an interface instance a dictionary or an ordinary object. It is written at the site, in one of two
function names; P0's review reads every call of `alloc_dictionary_object` and of `alloc_ordinary_object` under
`vm/host/` and lists them. The class itself disappears when its members get interface objects (§7.2), after which
the census sees them.

**Rejected: a census against the IDL** (a generated list of interface names, searched for as words in `vm/host/`).
A text search misses exactly the object whose code does not name its interface, and it is tooling to keep; the
construction fails at compile and needs no list. Rank: design principle (Security by structure; One issue, one way).

**What `PlatformObject` must do where code looks at the kind** (read at `bebc18dd8`; S2a-2 re-runs the two greps):

| Site | Today for `Ordinary` | For `PlatformObject` |
|---|---|---|
| `has_plain_own_properties` (`vm/ops_property.rs`): `Ordinary \| Error` | gates five fast paths: the own-key snapshot behind `for-in`, `Object.keys` and the serializer (`vm/array_index.rs`, three sites), `define_exotic` (`vm/exotic_define.rs`), `define_own_property_or_throw` (`vm/shape_ops.rs`) | add the kind: these objects have exactly the properties in their storage with the ordinary internal methods. Left out, results are equal and the slow path runs |
| `has_virtual_names` and `legacy_own::supports` (positive lists) | false | false, no edit |
| inline caches (`vm/dispatch_ic.rs`) | keyed on shape; the kind is tested only for `Array` and `has_virtual_names` | unchanged: a read of `location.href`, `navigator.userAgent` or `performance.now` stays on the cache |
| `vm/gc/trace.rs` (exhaustive `match`) | no edges | same arm; the compiler asks. Side-table state is traced as today |
| `has_error_data` (`vm/error.rs`): `Error`, or an entry of `dom_exception_states`; read by step 8 of Object.prototype.toString and by Error.isError | false | the `error_data` slot; the look into the table goes, as an object has the slot from its creation (above) |
| `promote_to_error` (`vm/inner.rs`) | promotes only an `Ordinary` receiver | not promoted, which is right: the kind is the object's identity. `promote_to_platform` follows the same rule |
| `plain_array_chain` (`vm/ops_element.rs`) | tests `Object.prototype` itself | not involved |
| `vm/natives_json/stringify.rs` | tests Array, Date and the four wrappers; every other kind takes the object path | same path; a test pins that each of the twenty stringifies as today |
| `classify` | `Ordinary` arm | the new arm. (`reject_non_json_storable` is gone: S2b deleted it) |

The other `match`es on a kind outside `vm/host/` use positive arms for callables, wrappers and iterators and a
wildcard that means "not one of these" (`git grep -nE 'match +(&|&mut )?.*\.kind' origin/main --
crates/script/elidex-js/src/vm | grep -v tests | grep -v /host/`, verified 2026-12-25: 21 files; the same
tree names `ObjectKind::Ordinary` outside an allocation on 4 lines). Of those, `ops_element.rs`, `gc/trace.rs` and
the files in the table were read; the rest were not, and S2a-2's acceptance is the audit by variant name: each
site is read and its answer for the new kind is recorded in the PR. `vm/object_kind.rs` is over 1,000 lines and is
not split first: it is one enum with its methods, one cohesive unit. Because three of the twenty are on hot
paths, S2a-2 measures property access (§4.7).

**The twenty** (source: read of main, three confirmed by a run): sixteen not serializable — Clients, Navigator,
PluginArray, MimeTypeArray, WorkerNavigator, WorkerLocation, Location, History, Performance, ResizeObserverEntry,
ResizeObserverSize, IntersectionObserverEntry, MutationRecord, TextMetrics, CountQueuingStrategy,
ByteLengthQueuingStrategy — throw `DataCloneError` from S2a-2. Four serializable — DOMException, DOMRect,
DOMRectReadOnly, ImageData — get the kind and their steps in S2a-2 together, so each goes from a plain-object clone
to a clone of its own interface with no exception in between. DOMRect and DOMRectReadOnly share one state shape;
its `mutable` flag is deleted and derived from the kind, so there is one answer to "which of the two". The list is
evidence, not the mechanism: finding a twenty-first is what the census is for.

**Same mechanism as `#11-vm-host-receiver-brand-check-unification`?** The same slot: `HostBrand` and
`vm/host/host_brand.rs`, brought by whichever of the two lands first. That program adds the slot to `HostObject` and
owns the receiver checks; S2a-2 changes no receiver check, with one exception inside its own state: DOMRect's setters
ask the kind instead of the `mutable` flag that goes.

### §4.3 Keys on the record

**The key path has one reader, the record.** After S2b `evaluate`, `extract_key` and `could_inject` of `key_path.rs`
take `&SerializedValue` (the string-table form) and a `Value`. `KeyPathValue`, `JsonReader` and `JsCloneValue` are
deleted, with `storage_can_inject` and `stored_as_object`, which described JSON only.
**Rejected: keep that trait with a record reader and a VM reader** (the VM reader for the synchronous checks at
`put`). Two readers are two definitions of "own property of a deserialized clone" that must agree on every node
kind; the specification extracts from the clone, which is the record. Rank: specification (§4.5 step 11.1 reads
the clone), then One issue, one way.

**§7.4 has one algorithm and two sources.** "Convert a value to a key" is applied to two things that really
differ: a key argument, a live value whose Array elements can be getters, and a value a key path found in a
clone, a record. Today the first is `js_to_idb_key` in the VM and the second `convert` in `key_path.rs`, and they
disagree (the first has no `seen` set). One function in `elidex-indexeddb` replaces both. It owns every branch of
step 3, the NaN and detached checks, `seen` and the depth limit; a source only answers questions:

```rust
pub trait KeySource {                         // (NEW) crates/dom/elidex-indexeddb/src/key_convert.rs
    type Value: Copy;
    type Id: Eq + Hash;                       // what tells one Array from another, for `seen`
    type Error;                               // VmError for the VM, Infallible for the record
    fn kind(&mut self, v: Self::Value) -> KeyInput<Self::Id>;
    fn has_own_index(&mut self, array: Self::Value, index: u32) -> Result<bool, Self::Error>;
    fn get_index(&mut self, array: Self::Value, index: u32) -> Result<Self::Value, Self::Error>;
}
pub enum KeyInput<Id> {                       // (NEW) step 3's branches, each with what the branch needs
    Number(f64), Date(f64), String(Vec<u16>),
    Binary(Option<Vec<u8>>),                  // None: detached
    Array { id: Id, length: u32 },            // an Array's `length` is an own data property: no script
    Other,
}
pub fn convert_value_to_key<S: KeySource>(s: &mut S, v: S::Value) -> Result<Converted, S::Error>;
// The list form of a key path and the multiEntry form call an inner function that takes `seen` and the depth.
pub enum Converted { Key(IdbKey), InvalidValue, InvalidType }   // (NEW)
```

- *Order of effects.* For an Array the function checks `seen` (step 2) and the depth, enters the Array in `seen`,
  then per index below the length read once: `has_own_index`, `get_index`, and the conversion of that entry to its
  end before the next index. That is the order `js_to_idb_key` has today (ownership, Get, recursion), so a getter
  runs at the same point; a getter that shortens the Array makes a later index a hole, "invalid value".
- *Exceptions.* Both source calls return `Result` and the function passes an `Err` through unchanged, so a
  getter's exception leaves `put` as the value it threw. The multiEntry form ignores an abrupt Get (its step
  1.5.2); only a clone is read with it (`JsonReader` until S2b, then the record), and a clone has no getters. The
  record's form iterates the entries that the Array has, so a sparse Array costs its entries and not its length.
- *Lists.* A list key path converts its results as one Array does its entries: one `seen` for all, and one level of
  depth, so one Array found at two paths is "invalid value". Index keys follow only with S2b: JSON holds two nodes
  for one Array found twice (§5.4).
- *Roots.* The VM source holds one stack scope and pushes the input and every object `get_index` returns, so an Array in `seen`
  cannot be collected and have its id reused before the conversion returns.
- *KEY and S2b.* KEY writes the function and the VM source, removes the branches of `js_to_idb_key`, and deletes
  `convert` from `key_path.rs`: the two readers that live until S2b become sources through one adapter; `JsonReader`, which has no identity today, takes the
  address of the JSON node as `Id`.
  `KeyPathEval::Unsupported` and `holds_date` lose their only producer and go in KEY. S2b writes the record
  source (`Id` = `NodeId`) and deletes the two readers. A list key path's results and the derived `length`,
  `size`, `type`, `name`, `lastModified` are made keys by `extract_key` itself, as today.

**The write path serializes once and deserializes nothing.** `native_os_put`: steps 6–8 as today; step 10 =
`serialize_for_storage` (the serializer, then `into_table`) under `serialize_value_guarded`'s inactive bracket; the active
re-check; step 11 on the record (`check_put_key_post` reads the record); then the record moves into
`PutRecord`. `native_cursor_update` the same with IndexedDB §4.9 step 9. The clone as a `JsValue` is never built:
IndexedDB §5.11's clone is only read by §7.1 and §7.2, which touch own properties of a StructuredDeserialize result,
and the record defines those:

| Node | Own properties the key path can reach |
|---|---|
| `Object` | its run of properties |
| `Array` | `length` (the special case of §7.1 step 4), then `named`; elements only through key conversion |
| `String` wrapper | `length` |
| `RegExp` | `lastIndex`, value 0 (a deserialized RegExp starts there) |
| `Error` | `message` when present, and `extra` |
| `Platform` "Blob" | `size`, `type` through §7.1's Blob branches: `size` is the length of the bytes field, `type` its field. "File" has the same two and adds `name`, `lastModified` |
| every other node | none |

The interface identifier `"Blob"` and its field names have one home, constants of `elidex-indexeddb`'s key path
from S2b (the one reader outside the VM); the VM's Blob steps use them. S2a-1 keeps them private to the steps.

**Injection of a generated key** (`inject_key` (NEW), replacing `inject_key_into_value` and `set_path`). The key is
known only when the backend runs the request, with no VM, and it is a Number. The rule is the specification's
order: §6.1 step 1.1.3 injects into the clone, step 4 stores what serializing that clone gives, and step 5.1
extracts the index keys from the clone, not from what was stored. So `inject_key` must leave the record that
serializing the injected clone would give, and hand the index-key extraction whatever that serialization drops.
`inject_key` walks the path as §7.2 does and stops at the last node that exists; what is left is the *tail*: zero
or more names of missing hops, then the last name. It returns `InjectedKey { holder: NodeId, tail: Vec<Box<[u16]>>, key:
f64 }` (NEW, a type of `elidex-indexeddb`) and has changed nothing. The write goes through one operation of the
record, `SerializedValue::inject_number(&mut self, holder: NodeId, tail: &[&[u16]], n: f64) -> Result<Injected,
InjectError>` (NEW, added to the crate by S2b), with `enum Injected { Kept, Dropped }` and `enum InjectError { TooLarge,
Occupied }` (NEW). It is this narrow, and
not a general "define a property", because only the crate can name a string or make a node, and because replacing a
property that holds a node would leave that node unreached, which the validation refuses at every later read. Its
precondition, which the generator gives (a key is generated only where §7.1 found nothing): the property `tail[0]` of
`holder` is absent or `undefined`. A holder that has it with another value gives
`Occupied`, a defect of the caller; a count past `u32` gives `TooLarge`. Either fails the request with `UnknownError`,
and the record is dropped with it. It replaces an `undefined` in place, so `{id: undefined}`
with key path `id` keeps `id` where it was, or appends (in an Error's `extra` a new `cause` or `errors` goes to its
fixed place). A missing hop is one new `Node::Object`, the property of the one before. A name that the string table
has is reused. A run that grows moves to the end of `props`, which leaves the slots it had: `encode` writes runs
inside their node, so the bytes do not show them. No string loses its last user, as a present `message` is a String and so a key, for which nothing is
generated.

| Holder | What the stored record gets | Index keys also get the `InjectedKey` |
|---|---|---|
| `Object`; `Array` (in `named`) | the write | no |
| `Error`, first name `message` | the message becomes the Number as a String (step 18.4); a hop object gives `"[object Object]"`, VM-defined, as the backend runs no script | yes |
| `Error`, first name `name` | the node's name becomes `Error` (steps 18.1–18.2: a Number is none of the seven); an own `name` is never kept | yes |
| `Error`, any other name | the write, in `extra`, at the place the serializer gives that name (`cause`, `errors`, then the rest) and with all three attribute bits set, as CreateDataProperty leaves it | no |
| a Date, a wrapper, a Map, a buffer, any node that keeps no properties | nothing, not even the hop objects: step 4's serialization drops them with the property that held them | yes |

Where the extraction has the `InjectedKey`, the special branches of §7.1 (the Blob's `size` and `type`, `length`)
still come first, so an index on a Blob's `size.x` has no entry; otherwise reading the name `tail[0]` on `holder` enters the tail; each further
identifier must equal the next name; the end of the tail yields the Number, and a path that stops inside the tail
yields an object that is no key (`invalid`, so no index entry). The encoder never sees an `InjectedKey`.

Example, key path `d.x.y`, `d` a Date, a generated key 7: the stored value's `d` is the Date and nothing else; an
index on `d.x.y` gets 7; an index on `d.x` gets no entry; the bytes decode under the canonical rule.

**Index keys** (`extract_index_keys`, `update_indexes_for_put`, `populate_index`) read the record.
**Cursor update** stores the record at the effective key (`put_at_cursor`), no injection.
**Who owns the record.** `SerializedValue` has no `Clone` and gets none (§4.1: it can hold key material), so it moves.
`RequestOperation::execute` takes `self`, and `ops::put` / `add` / `put_at_cursor` take the `PutRecord` by value:
injection changes it in place. `PutRecord`, `RequestOperation`, `RequestResult` and `Record` lose the derived `Clone`
and `PartialEq`. The VM takes the value out of a result, or out of the cursor's current entry, once; the conversion of a list of
results is by value and can fail.
**Reads.** The backend decodes and returns `SerializedValue` in `RequestResult::Value` / `Values` / `Records` and in
the cursor's current entry; `outcome_of` and `create_record` deserialize it (`into_handles`, then the deserializer)
before the result is staged, so a failure becomes the request's error and never a value. For a cursor this moves work:
today `commit_iteration` makes the values at delivery, after the delivery has looked for an error. `outcome_of` makes
the key, the primary key and the value and stages them in `DeferredOutcome::CursorIteration`, traced there and
optional: none for an exhausted cursor and for an open that has not run (`outcome_of` roots each part while it makes
the next, and `continuePrimaryKey` reads the value by primary key once it knows where it stops); `commit_iteration`
only writes them, so the cursor's attributes keep their old values until delivery. `json_to_js` and its fallback to
`undefined` are deleted. A record can decode and still not deserialize: an interface the realm does not know, a
missing mandatory field, a RegExp source that does not compile.

"Decode fails" is every failure to read the value column (§6.2 step 3: "an error occurs while reading the value from
the underlying storage"): an error SQLite reports for that column, a column that is not a BLOB, and bytes `decode`
refuses. SQLite reads the column while it steps, so an error of a step of a statement that selects the value column is
a failure to read the value, whatever its code; a failure to prepare the statement stays `UnknownError`. An index entry
whose record is gone, which only a damaged file has, is one too: no read of a value skips it (VM-defined). After a stop that failed, the cursor
has no value, so `continue` throws `InvalidStateError` (§4.9 `continue`, its [[got value flag]] check), as today.

| Read | Decode fails | Deserialize fails |
|---|---|---|
| `get` on a store | `NotReadableError` (IndexedDB §6.2 step 3) | `NotReadableError`, VM-defined: step 4 cannot fail in the specification. A full string pool (§4.1) is this column in every row |
| `get` on an index; `getAll`, `getAllRecords` | `NotReadableError`, VM-defined (those steps name no read error); the request fails as a whole, no value is skipped | the same |
| `getKey`, `getAllKeys`, `count`, a key cursor; a record that `advance(n)` or `continuePrimaryKey` only passes over | the value is not read (`advance_one` reads it today, whatever the cursor; S2b stops that) | — |
| the record at which a cursor with a value stops (`openCursor`, `continue`, `continuePrimaryKey`, `advance`) | `NotReadableError` on the request of that step, VM-defined | the same |
| `createIndex` over existing records (`populate_index`) | the operation fails with `NotReadableError`, VM-defined (`Internal` today) | not run: index keys read the record |

### §4.4 Bytes

- **Layout, version 1.** `encode` takes the string-table form and `decode` returns it; no other form compiles (§4.1).
  In order: the version byte; the string table (count, then per string a count of code units and the units, UTF-16LE);
  the node count; the root `Value`; the nodes by id. *int* is an unsigned LEB128, *num* 8 little-endian bytes, *str* a
  `StrId` as *int*, *list* an *int* count and then the items. Runs are written inside their node; the shared `Vec`s
  are a layout in memory only. A count is read as `u64`: more items than the bytes left can hold is `Truncated`; a node
  count, a string count or the total of a shared `Vec` past `u32` is `TooLarge`. The builder and `into_table` have no other
  limit on a count, and neither has the decoder.

  | Item | Tag, then the fields in order |
  |---|---|
  | `Value` | 0 Undefined; 1 Null; 2 false; 3 true; 4 Number: num; 5 / 6 BigInt, positive / negative: list of bytes; 7 String: str; 8 Node: int |
  | `Field` | a `Value`'s tags; 9 Bytes, 10 Secret: list of bytes |
  | `Object` | 0; list of (str, `Value`) |
  | `Array` | 1; length: int; run: list of `Value`; rest: list of (int, `Value`); named: list of (str, `Value`) |
  | wrappers | 2 false; 3 true; 4 Number: num; 5 / 6 BigInt: list of bytes; 7 String: str |
  | `Date`, `RegExp` | 8: num; 9: source str, flags str |
  | `ArrayBuffer` | 10; list of bytes |
  | `View` | 11; kind byte (0 DataView, then 1 to 11 in the order of `ElementKind`); buffer, byte_offset, byte_length: int |
  | `Map`, `Set` | 12: list of (`Value`, `Value`); 13: list of `Value` |
  | `Error` | 14; name byte (0 to 6, the order of step 18.2); message: byte 0, or byte 1 and str; extra: list of (str, attribute byte: 1 writable, 2 enumerable, 4 configurable, `Value`) |
  | `Platform` | 15; interface str; fields: list of (str, `Field`) |

- **Canonical only.** The decoder refuses what the encoder never writes. What is about the bytes alone is its own
  list: input that ends early, or a count that the bytes left cannot hold (`Truncated`); bytes after the last node
  (`TrailingBytes`); an unknown version, or an unknown tag, kind, name or option byte; an *int* that is not minimal,
  or that is minimal and too large for its field (`NotMinimal`, `TooLarge`); a NaN other than the one pattern, a
  BigInt whose most significant byte is zero or whose zero is negative (`NotNormal`: the constructors would repair
  these without a word). Then it runs the validation of §4.1. The encoder has nothing to normalize. So decode(b) =
  Ok(r) implies encode(r) = b, which is the oracle for the tests below. Two things the codec leaves alone. A RegExp
  source that does not compile: the codec has no matcher, and it is a deserialize failure (§4.3). Map keys or Set
  entries that are equal: the codec does not compare values, and the deserializer inserts entries in order, so a later
  equal key replaces the earlier value as `Map.prototype.set` would; the serializer never writes one.
- **Untrusted input.** Every count is checked against the bytes that remain, by the least size of one item, before
  anything is allocated, so memory is bounded by the input: at most 3 × M + 4 × `size_of::<&[u16]>()` bytes per input
  byte, plus a constant. M is the largest of `size_of` over the least encoded size, taken over `Node` (1 byte), `usize`
  (where a string of the table ends, 1), `Value` (1), a `Value` or a `Node` with its boxed `BigInt` (2), `(StrId, Value)` (2), `(u32, Value)` (2), `(Value, Value)`
  (2), `(StrId, u8, Value)` (3), `(StrId, Field)` (2); 3 covers a shared `Vec` that grows with old and new alive; the
  second term is the validation's sets of names and strings. The test (§5.1) computes it from `size_of` (*not run*).
  The `length` of an Array allocates nothing. The decoder has no recursion, no indexing without a bound check, no
  `unwrap` on input-derived data.
- **Fuzzing.** The repository has no fuzz harness. S1 ships a deterministic mutation test with no new dependency: a
  seeded generator of records, their encodings, and byte mutations of those; each mutated input must decode to `Err`
  or to a record that re-encodes to the same bytes, without panic. `decode(&[u8])` in a crate with no dependency is
  the shape a fuzz target wants; adding the target is a line for `#11-untrusted-parsers-without-fuzz-check`, to whose
  list S1's landing appends this decoder.
- **Versioning.** Until `#11-idb-origin-backend-not-installed` writes to disk nothing outlives a process, so version 1
  may still change without a bump: a field or node added before that ([[ArrayLength]] for a length-tracking view,
  [[Stack]], a resizable buffer) leaves the version at 1. It freezes when that slot lands, whose plan carries the
  line; what is added after raises the version.
- **The column.** `create_object_store` creates new store tables with `value BLOB NOT NULL`. No migration is
  added: nothing opens a database file today, which is also why there is no reading path for JSON values. One line
  for the plan of `#11-idb-origin-backend-not-installed`: the on-disk format starts with this one, version 1 bytes
  in a BLOB column, and no earlier form was ever written to a file.
- **Blob bytes.** File API §3 serializes the byte sequence, so the bytes are in the value, inline. The risk is size:
  a large Blob is read and written whole with its record. Moving Blob bytes out of line is a decision for the plan
  of `#11-idb-origin-backend-not-installed` (quota is decided there); the format admits it as a new field tag.
- **CryptoKey material.** Web Cryptography §13.5 serializes [[handle]] with the other four slots and requires that
  the key is not deserialized as another type; a non-extractable key must stay unreadable by script, and it does
  (`[[extractable]]` round-trips). What the specification does not cover is the bytes at rest. The handle is carried
  as `Field::Secret`, all of it (§4.2), so the storage layer can find secret fields without knowing interfaces.
  Requirement recorded
  for `#11-idb-origin-backend-not-installed`: before values reach a disk, `Secret` fields are sealed (the mechanism
  is that plan's). Nothing is written to disk today.

### §4.5 GC, getters, the transaction, error timing

- **Serializer: an explicit work stack.** Frames for properties, Map entries, Set entries and Error extras; each
  holds the source id, the node id, the key snapshot and a position; an Array's also holds its `length`, read at step
  19.1 before any getter runs. Get calls happen in exactly the order of
  steps 28.1 to 28.4, each once, which is the order `clone_value` has today: no difference was found in
  `clone_enumerable_properties`, `clone_collection` or `clone_error`, and S2a-1 must not introduce one (§5.3). An
  Error frame reads `name` (18.1) and converts `message` (18.4) before its memory entry, then walks `cause`,
  `errors`, and only then takes the snapshot of the enumerable keys, as `clone_error` does. Native recursion remains only inside an interface's serialization steps, which are
  bounded by the interface (ImageData → typed array → buffer), with `stack_guard::ensure_stack` kept there.
- **Serializer: an Array's leading primitives in one run.** While the elements from index 0 are primitives that have a
  record form, they are read straight from the element store, with no own-property check and no Get per element. That
  gives what step 28.4 gives. The store's vector holds only default own data properties (`plain` in
  `vm/array_store.rs`), so each such slot is an own enumerable property and its Get is the slot; reading a primitive
  runs no script, so nothing changes between two of them; and the key snapshot, taken where the run stops, equals the
  one taken before it. An Array that is all primitives, with no other property, needs no snapshot. At the first
  object, Symbol, hole or element with other attributes (an accessor, a hidden one) the snapshot is taken and the
  ordinary walk goes on from that index, with the check and the Get at each key. The direct read is not taken up
  again, as a getter may have changed the Array; elements the walk reads still join the record's run while no index is
  missing.
- **Serializer: the ordinary walk, as measured.** Four things in it are for speed, and none changes a result. (a) An
  element is first asked for with `dense_index`, which reads the live store at that moment: a value there is a default
  own data property, so it answers the check and the Get of that key together; where it has none, the full check and
  Get follow. (b) A name is first looked for at its position in the snapshot (`shaped_at`, `vm/array_index.rs`); the position is a
  hint, the key stored there is compared, and a miss falls back to the full lookup. (c) The source of node 0 is held
  in a field and not in the memo map; every object is compared with that field before the map is asked, so a cycle to
  the root or a second reference to it is found, and a graph of one object never allocates the map. (d) The run for
  the properties and the slots of the new object are sized before they are filled.
- **Serializer: a view against the copied bytes.** After the buffer's node exists, the view's `byte_offset +
  byte_length` is compared with the number of bytes copied; past their end it is a `DataCloneError` (VM-defined). The
  specification has no such view: growing a memory detaches its fixed-length buffer (WebAssembly JS Interface §5.3,
  refresh the Memory buffer, step 5.1), and §2.7.4 step 15.1 refuses a view of a detached buffer. The serializer keeps that number beside the memo, by the buffer's node, as the
  builder cannot be asked for it. The two can differ because the copy is made once: Wasm code that a getter calls can
  lengthen its memory after the copy, and a view made then is longer than the copy.
- **Serializer: the transfer mode** (`check_pending_transfer`). Before the walk, one node is reserved for each buffer of
  the list and its source entered in the memo. The first buffer of the list is node 0, so its source is in the field of
  (c) above and not in the map: the test for a duplicate asks both, or `[b, b]` would pass. These nodes are never filled,
  `finish` is never called, and the record is dropped with the refusal. Nothing was copied of them, so a view of one is
  not compared with a copy.
- **Rejected: recursion with the guard** as in `clone_recursive`: it keeps a `RangeError` at a depth the
  specification does not have. Rank: specification.
- **Roots while serializing.** One stack scope for the whole operation. Every memoized source is pushed (a getter
  can drop the last reference; a reused `ObjectId` would alias in the memo); key snapshots and Map / Set snapshots
  are pushed before the first Get. An Error's script runs before its memory entry, so its source is pushed before step
  18.1 and its message value before the conversion of step 18.4. The one exception needs no root: an Array's leading
  primitives (above).
- **A handle-form record's strings need no root while it lives.** `StringPool` (`vm/pools.rs`) keeps every entry for the
  life of the VM: its interner (`Wtf16Interner`, `wtf16.rs`) has no operation that removes one, and the collector
  does not mark a `StringId` (`vm/gc/roots.rs` and `vm/gc/prune.rs` call them pool-permanent). So a handle cannot dangle
  or be reused, whatever a getter or a collection does. If the pool ever becomes collected, a record is one more
  root, for the length of one call of the module (invariant E).
  The same holds of a BigInt's handle: `BigIntPool` keeps every entry, and the collector does not mark a `BigIntId`
  (`mark_value` in `vm/gc/mod.rs`).
- **Deserializer: two passes, no script.** It consumes a handle-form record. Pass 1 allocates one object per node in
  id order (a view after its buffer: the serializer writes the buffer first and the validation checks it) and pushes
  it on the stack scope; the scope's slots are the memory map of step 24. Pass 2 fills properties, entries and
  interface state. Deserialization runs no page code (fresh objects, CreateDataProperty, no setters), so the pass
  order is not observable; allocation can trigger a collection when the caller is a task (`outcome_of` runs outside a
  native call), which is why every node is rooted. An Array's elements are built as one vector and handed over
  (`promote_to_array`); a plain object's properties are added with `define_shaped_property`, with no search for an
  existing one, since names cannot repeat (§4.1).
- **An Array with holes.** The vector goes on past the first hole only while at least half of its slots are filled and
  the index is below `DENSE_ARRAY_LEN_LIMIT` (`vm/ops.rs`), the limit of the VM's own element store; the first element
  that would break either, and all later ones, go to the Array's index table, and `array_set_length` then sets a
  length that is past the last element. The reason: it bounds the allocation to two slots per element the record
  carries, whatever `length` or a far index says. The half is a tuning value; script cannot see which of the two holds
  an element. The store limits the bytes of its vector and its table together, so near that limit a long vector can
  leave no room for the table. Where the store refuses an element, the Array is built again from an empty one, element
  after element, as script builds one: a source that the old clone could copy has a clone.
- **The transaction.** `serialize_value_guarded` keeps its shape: inactive before the serializer, restored after only if
  still inactive, also when the clone throws (§4.9), then the caller's `require_active`. §5.11 brackets
  deserialization too; it runs no script, so the bracket's end is not observable.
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
- **In.** The one algorithm of §4.3. `js_to_idb_key` becomes the call with the VM source and the mapping of both
  invalid results to `DataError`. `is_potentially_valid_key_range` already lists the kinds.
- **Out.** `idb_key_to_js`: a date key gives a new Date, a binary key a new ArrayBuffer (§7.3), each conversion a new
  object; the cursor's `key` and `primaryKey` stay the snapshot made once per position.
- **Entry points.** All explicit keys pass `js_to_idb_key` (`git grep -n 'js_to_idb_key(' --
  crates/script/elidex-js/src/vm/host/indexeddb` → `cursor.rs` ×3, `factory.rs` ×2, `key_range.rs` ×6,
  `object_store.rs` ×1, `value.rs` ×1, verified 2026-12-25), so KEY changes one function for `cmp`, the key range
  constructors, `put` / `add` keys, `get`, `delete`, `continue`, `continuePrimaryKey`. A key read from a value is
  storable when S2b stores the value that holds it; the `Option` in `CheckedPutKey` is deleted there.

### §4.7 Tests and the measurements

Tests are per child in §5. The prototype is measured; everything else here is *not run*, and no number is predicted.
- **The lines for a clone** (`structuredClone`, same-window `postMessage`), against `clone_value` in the same build. A
  shape that takes 10 µs or more today: at most 1.05 times today's time; where the spread between runs is larger than
  the distance to the line, instructions decide, at most 1.02 times. A shape under 10 µs: at most 0.10 µs more. The
  number is the median of 21 rounds that rotate the order of the forms, in a release build, each result rooted,
  collection outside the timed part. "Not slower than today" means these lines.
- **The bound for the rest** (`put`, `get`, `getAll`, property access): at most 1.05 times the reference, the median of
  rounds that run the two builds in turn on one machine in one state. The reference is always a build, never a number
  kept from an earlier run: the PR's merge-base, except for storage (below).
- **Past a line is a stop, not a note**: the PR does not merge, and the numbers go to the program owner.
- **Measured: the prototype.** Throw-away code, not in the repository: a serializer and a deserializer for Arrays and
  plain objects in the form of §4.1 and §4.5, beside `clone_value` in one test binary. It is the form S1 and S2a-1
  build.

  | Shape | `clone_value` | The new form | Ratio, time | Ratio, instructions | Line |
  |---|---|---|---|---|---|
  | Array of 100,000 Numbers | 1,892 µs | 200.8 µs | 0.106 | 0.120 | 1.05 |
  | the same, every tenth element a hole | 5,721 µs | 1,239 µs | 0.217 | 0.269 | 1.05 |
  | object with 300 strings of 20 to 40 code units | 19.94 µs | 16.41 µs | 0.823 | 0.730 | 1.05 |
  | 1,000 nested objects | 144.9 µs | 116.8 µs | 0.806 | 0.839 | 1.05 |
  | object with five properties | 532 ns | 338 ns | 0.636 (−0.194 µs) | 0.599 | +0.10 µs |
  | 10,000 `postMessage` of it, send to delivery, per message | 1,242 ns | 1,036 ns | 0.834 | 0.814 | 1.05 |

  Conditions: the prototype's third run, 2026-12-25; the engine code of `bebc18dd8`; rustc 1.99.1, `cargo test
  --release -p elidex-js --all-features --lib`; arm64; the medians and lines above. Instructions: `/usr/bin/time -l`,
  one process per shape and form, a run with no clones subtracted, median of 3. A second run of the same binary under
  more load gave longer times and the same verdicts. Results, getter order and errors equalled `clone_value`'s on
  these shapes and on 19 cases with getters that change the Array, holes over an indexed prototype, accessors, far
  indices, cycles and refusals.
- **How to read it.** The gain is not from having two passes. Without the direct reads and writes of §4.5 the same
  record is slower than today (1.206 on the Array, +0.155 µs on the small object): they took out work that
  `clone_value` also does. The Array's 0.106 is for primitives only.
- **What the prototype did not measure**: an Array that holds objects; an object whose shape the VM has not made
  before; Map, Set, Date, Error, Blob, BigInt, ArrayBuffer, typed arrays; and the cost of the other variants in the
  two enums. These, and RegExp, are rows of S1's table (§5.1), measured before `clone_value` is deleted. The wrapper
  objects were not measured either and have no row (§8).
- **S2a-2, property access.** At its merge-base and head: a loop reading `location.href`, `navigator.userAgent` and
  calling `performance.now()`, and `Object.keys` / `for-in` over `navigator` and over a plain object as the control.
- **Storage, S2a-1 and S2b.** A bench `idb_put_get` (NEW) beside the existing benches of `elidex-js`. S2a-1's
  first commit adds it, and the build of that commit is the reference of both PRs, its sha in each PR's text: S2a-1 puts
  a serialize and a deserialize under every `put`, and S2b changes the stored form. In a store without and
  with one index: (1) 10,000 `put` then 10,000 `get` of a small object (`{a: [1, "x", null, true]}`); (2) the same
  with the object of 300 strings above; (3) `getAll` over 1,000 records of each value. (2) and (3) are where the new
  form could lose: storage uses the string-table form, so both conversions run and copy each string, and every read
  decodes and then deserializes.

### §4.8 Collisions

**Native-error program.** S2a-1 lands before E2 (agreed with VM P4). `clone_error` is gone after S2a-1, and what it
did lives in two places: the serializer's Error branch (the `name` Get, the `message` conversion, the accompanying
data) and the deserializer's Error branch (the prototype, the attributes). The deserializer picks the prototype by
calling `error_intrinsic_prototype(name)`, as `clone_error` does today; E2 changes that function's body, so it needs
almost no edit in the two new files.
**The clone's `name`.** While the native errors shared one prototype, the deserializer defined a hidden own
`name` on the clone, as the constructors did. E2 (`#11-vm-native-error-prototypes`) gave each native error its
prototype and deleted both, so the clone's `name` is its prototype's. From S2b the key path reads the record.
An E2 edit that was aimed at `clone_error` goes to whichever of the two branches holds the step. The twelve acceptance cells that program handed to whoever moves the clone are taken over
by S2a-1 and S2b (§5.3, §5.4).
**DOMException's kind** is `PlatformObject` with the `error_data` slot (§4.2), agreed with VM P4. A DOMException has
[[ErrorData]] and is a platform object, so step 18 of HTML §2.7.4 leaves it to the platform-object steps, while the
operations that ask only for [[ErrorData]] must still see it. `VmInner::has_error_data` (on main, #1351) is the one
answer; S2a-2 changes where it reads (§4.2) and no caller. `classify` does not use it.
**Native-construct program.** Two more promote sites for R-NAT: `promote_to_platform` (S2a-2) and the deserializer's
call of `promote_to_array` (S2a-1), on the one hand-over line of §4.2.
**#1329** (open) turns a StorageEvent into an `Event` kind. It deletes the `StorageEvent` arm of `classify`, which C0
moved to `vm/host/serialized_value/classify.rs`, and rewrites `dispatch_post_message` and the imports of
`vm/host/pending_tasks.rs`, where S2a-1 changes `native_window_post_message` and the import of `clone_value`. The two
meet in lines, not in meaning: whichever lands second merges the other.
**P0 and every lane that edits `vm/`**: it touches the files counted in §4.2, one call per literal, so it lands in a
slot agreed with the other lanes, after #1312 has landed and when few open PRs touch `vm/`; a branch that is open then
rewrites its own new literals when it merges main. Its form is agreed with VM P4 first: the receiver `do_new` makes
and `promote_to_error` are also the native-construct work's.

### §4.9 VM-defined, or not covered

None is a change this program makes unless the row says so.

| Point | What the VM does | Status |
|---|---|---|
| allocation failure (HTML §2.7.4 step 14.2.3, §2.7.7 step 15) | a failed allocation of a buffer is not modelled as an exception, so neither the `RangeError` nor the `DataCloneError` has a producer. An Array's element store does throw a `RangeError`, today and after; the VM does the same for the builder's `TooLarge`, on every path | not covered; VM-defined |
| `into_table` refuses a record in `put`, `add` or `cursor.update` (a defect of the serializer, never the page's doing) | the call throws an `UnknownError` DOMException, IndexedDB's name for what is "not covered by any other error"; no request is made, nothing is stored, the process goes on | VM-defined, of no step |
| a reserved node was never filled (the builder's `Unfilled`, a defect of the serializer) | `structuredClone`, `postMessage` and `put` throw the same `UnknownError` DOMException, in a release build too | VM-defined, of no step |
| a value without end (a getter that returns a new object each time) | the clone grows with it, where the native stack ended it with a `RangeError` before S2a-1. HTML §2.7.4 has no limit. The VM has no memory limit; `#11-vm-memory-limit` receives it | changed by S2a-1 |
| a RegExp that does not compile on deserialize (`compile_regexp`, `vm/regexp_compile.rs`: too little native stack at that point; its limit on nesting only for a source that this VM never compiled, a stored one) | `structuredClone` and `postMessage` throw its `RangeError`; before S2a-1 the matcher was copied, with no such failure. A read of IndexedDB fails the request like any deserialize failure (§4.3) | changed by S2a-1; VM-defined |
| [[Stack]] (HTML §2.7.4 steps 18.5 and 18.6, §2.7.7 step 22.12) | the VM has no [[Stack]], so the record has no field for it; a `stack` the page set is carried in `extra` like any other property | VM-defined; `#11-vm-error-stack-slot` |
| the string pool is full when a stored value is read (`into_handles`, §4.1) | the request fails with `NotReadableError` | VM-defined |
| exposure (§2.7.7 step 23.2) | an interface is exposed when the steps table has it; exposure by secure context (CryptoKey is `[SecureContext]`) is not modelled | not covered |
| CryptoKey's [[type]] (secret, public, private) | a field of the record, never the node's interface identifier, which is `"CryptoKey"` | as specified |
| transfer (§2.7.8 step 2) | the transferables are checked before the serialize runs, then every transfer is refused | VM-defined; `#11-messageport-transfer` |
| the transaction after a clone that throws | IndexedDB §5.11 returns at step 3 and never reaches step 5; the VM sets the transaction active again | VM-defined |
| key depth | an array key nested deeper than 64 is "invalid value"; §7.4 has no limit | VM-defined |
| where a message is deserialized | the same-window `postMessage` deserializes at the call, where HTML §9.3.3 step 8.4 does it in the posted task and fires `messageerror` on a failure; here the call throws it. (`structuredClone` deserializes at the call as §2.7.11 step 2 says) | VM-defined; `#11-history-state-structured-serialize-fidelity` |
| a Blob's snapshot state (File API §3, serialization step 1) | a Blob's bytes are always in memory and never change, so there is no underlying storage whose state could be recorded | vacuous |
| QuotaExceededError | its own interface in Web IDL §2.8.3; the VM builds it as a DOMException and S2a-2 clones it as one | `#11-quotaexceedederror-interface` |
| %Object.prototype% | exempt from step 24 and serialized by step 25; the VM's is an `Ordinary`, so it is | as specified |
| a `-0` key | read back from the store as `0`: the bytes hold one zero, as §2.4 compares the two as equal, where §7.3 gives a Number equal to the key's value, sign included | defect, older than this program; `#11-idb-negative-zero-key-reads-back-as-zero` |
| a hole in a multiEntry Array (§7.4 multiEntry step 1.5.1 is a plain Get) | skipped: the user agent defines the clone's realm (§4.5 step 9), here one whose `Array.prototype` has no elements | VM-defined |
| list and empty key paths (§7.1 evaluate steps 1, 2) | read on the record like any other; a store with a key generator has neither, so injection sees one non-empty string | as specified |
| HTML §2.7.4 steps 14.1, 14.2.5, 20.1, 20.4; §2.7.7 steps 4, 13, 14, 16 | nothing in the VM is shared, resizable, detachable as a platform object, or restricted to an agent cluster | vacuous |

## §5. The PRs

### §5.1 S1a and S1b — the crate

- **Scope.** `crates/core/elidex-serialized-value/` (NEW): `lib.rs`, `value.rs` (the types, the closed enums, the two
  string traits, the reading functions), `build.rs` (`Builder`), `check.rs` (the one validation), `convert.rs`
  (`into_table`, `into_handles`), `bytes.rs` (`encode`, `decode`). Workspace `Cargo.toml` member and dependency lines.
  No dependency of its own; `static_assertions`, already in the workspace, as a dev-dependency.
  `docs/architecture/core.md` and the crate list of `README.md` gain the crate. The new member adds rows to the
  `feature-profiles` job, whose comment in `ci.yml` asks such a PR to re-derive the job's timeout from its own runs.
  One edit in `docs/plans/2026-07-vm-p4-slot-ledger.md`, in the row of `#11-vm-structured-clone-layering-seam`: only
  the claim that both proposed homes measured shut is replaced, by "the record type that does not know the VM is in
  `elidex-serialized-value`; what reads and builds VM values is in `vm/host/serialized_value/`" with a pointer to this
  file. If another PR edits that file first, S1 merges it.
- **Lines** (production). S1a as built (#1334): `lib.rs` 65, `value.rs` 348, `build.rs` 224, `check.rs` 368,
  `convert.rs` 211 — 1,216; tests 1,067. S1b, an estimate: 450. S1b is `bytes.rs` with
  `DecodeError`; S1a is everything else in the scope above, and nothing in it names bytes, `encode` or `decode`. Both
  land before S2a-1, whose acceptance 6 goes through the bytes.
- **Which PR meets which acceptance.** S1a: (1) without the bytes; (2) through `check` and `into_table`, the three
  rules of the table form on a string-table record that a test inside the crate makes; (4); (5) without the pair that
  calls `encode`, which would fail to compile for want of the method; (6); (8). S1b: the bytes half of (1) and of (2),
  (3), the `encode` pair of (5), (7), and the line for the fuzz slot (§7.2).
- **No consumer in S1**, which is why it waits for S2a-1's numbers and merges directly before it (§1).
- **S1's table: what the record must carry without being slower than today.** S1 has no serializer, so the numbers are
  taken on S2a-1's branch at step (ii) of §5.3, against `clone_value` in the same build. S1 merges when every row is
  within its line and S2a-1's storage bench is too (§5.3). "By size" is §4.7's rule: 10 µs or more today, 1.05 times
  (instructions 1.02); under 10 µs, +0.10 µs.

  | Shape | Line |
  |---|---|
  | the six rows of §4.7 again, now with every variant in the enums | as there |
  | an Array of 10,000 objects of two properties | by size |
  | an Array of 100,000 whose first element is an object and the rest Numbers (no direct read) | by size |
  | an object of five properties whose clone needs a shape the VM has not made: new names for each clone, one source object of its own per form and round (`shape_add_transition` returns a child that exists, so a shared source would make only the first form pay), and a hidden property defined first in the source, so that the clone cannot reuse the source's shape | by size |
  | a Map with 1,000 string keys, and a Set of 1,000 strings | by size |
  | a Date | by size |
  | a TypeError with a message and a `cause` | by size |
  | an object with five BigInt values (both pass the pool handle through; a record that copied the numbers took 271 ns more, past the line, on 2026-12-25) | by size |
  | a RegExp with a source of about 10 code units, and one with a source of about 1,000 (two rows) | the time of `new RegExp(source, flags)` in the same build, plus 0.10 µs: the matcher is compiled again (§4.1), where `clone_regexp` copies it |
  | an ArrayBuffer of 1 MB | by size |
  | a Uint8Array of 16 bytes (two nodes: view and buffer) | by size |
  | a Blob of 1 KB | by size |
  | a Blob of 1 MB | its new time is within 0.10 µs of the 1 KB row's: the record and the clone share the bytes (`Arc`), where `clone_blob` copies them; a Blob's bytes never change, so script cannot tell |
- **Acceptance.** (1) One test per row of §4.1's table builds the record with a handle type of the test's own,
  converts it, and round-trips it through bytes and back to handles; with a cycle, a shared node, two views on one
  buffer, a hole at the start, middle and end, an Array with a named property, an unpaired surrogate as a value and as
  a property name, `-0`, NaN, a NaN with other bits and a BigInt given with leading zero bytes, zero and negative zero
  included (each comes out in the normal form of §4.1), a 2,000-deep chain, one string used as a value and as a
  property name in many objects (one table entry), a reserved slot left unfilled (its string is in no table). (2) One
  refused input per rule of §4.1's validation table, asserting the variant: as bytes through `decode` (all but
  `RunRange`, which bytes cannot express), and, for the rules of both forms, through `check` and `into_table` on a
  record that a test inside the crate makes. Among them: a `NodeId` and a `StrId` one past the end; a view on a node
  that is no buffer, on a higher id, out of bounds, with a sum that overflows, misaligned, with a length that is no
  multiple (and a DataView with the same odd numbers, accepted); a Date of 1.5, of 1e300 and of `-0`. One refused
  input per item of the decoder's own list in §4.4: each prefix of a valid encoding, a count of 2^32 − 1 in a ten-byte
  input, a minimal *int* of 2^32 where the field is `u32`. `finish` with a reserved node left is `Unfilled`; an error
  from `enter` or `enter_bigint` leaves `into_handles`; a wrong id or kind gives `None` in every reading function; the `Debug` text of a
  `Secret` holds none of its bytes. (3) The mutation test of §4.4. (4) `cargo tree -p elidex-serialized-value` shows
  no workspace crate (*not run*). (5) The handle form cannot leave: `assert_not_impl_any!(SerializedValue<TestHandle>:
  Send, Sync)` and `assert_impl_all!(SerializedValue: Send)`; `compile_fail` doctests that call `encode` on a
  handle-form record, pass one to a function that takes `SerializedValue`, make a `Builder<StrId>`, and put a BigInt's handle
  in a `Value<StrId>`, each beside a doctest that differs only in the form and compiles. (6) A `Value` is at most 16 bytes, by a constant assertion. (7)
  The bound of §4.4: `tests/decode_allocations.rs` (NEW), a test binary of its own with a counting global allocator
  takes the peak of live bytes during `decode` (unlike `crates/dom/elidex-dom-api/tests/text_content_allocations.rs`, it
  subtracts in `dealloc`, keeps the maximum and leaves `realloc` at the trait's default, so that old and new both count)
  over inputs of many one-byte nodes, empty strings, names, and the mutated inputs of (3), and compares it with the
  formula. (8) `python3 .claude/tools/plan-memo-umbrella-check.py
  docs/plans/2026-07-vm-p4-es-language-completeness.md` exits 0 and `docs/plans/test_vm_p4_family_layout.py` passes.
- **Red today**: none (new code).

### §5.2 KEY — Date and binary keys, one §7.4

Landed as #1330. The section is the plan it was built from.

- **Scope.** `crates/dom/elidex-indexeddb/src/key.rs` (`Binary`, UTF-16 strings, bytes of §4.6); `key_convert.rs`
  (NEW: `KeySource`, `convert_value_to_key`, the multiEntry form); `key_path.rs` (`convert` and its helpers
  deleted; the two `KeyPathValue` readers are read through one private adapter that implements `KeySource`, and both go
  in S2b); `put_key.rs` (`holds_date` deleted); `backend.rs` (`next_auto_key` gives the Number, so injection needs no JSON
  form of a key) and `util.rs` (`idb_key_to_json` deleted); `vm/host/text_encoding.rs` (its buffer read is shared); the tests of
  `cursor_checks.rs` (`Unsupported`) and `vm/tests/tests_indexeddb_key_path.rs` (the binary, surrogate and
  multiEntry rows change);
  `vm/host/indexeddb/value.rs` (the VM source, `js_to_idb_key`, `idb_key_to_js`); the sites that build or read
  `IdbKey::String` (`git grep -n 'IdbKey::String' -- crates | grep -v tests | wc -l` → 31 sites, verified
  2026-12-25).
- **Lines.** About 480 added and 300 deleted (as written; the estimate was 360 and 200).
- **Acceptance, with today's result** (Appendix A, keys). The first row of that table passes every explicit
  operation and reads back as a Date or an ArrayBuffer. A key string with an unpaired surrogate is a key. An
  invalid Date and a detached buffer stay `DataError`. `[a, a]`, one Array twice in a key array, is accepted today
  and is `DataError` after (step 2); `[[1], [1]]`, two equal Arrays, stays a key. `extract_key` with the
  list path `['a', 'a']` over `{a: [1]}` gives a key today and "invalid" after: a row of the crate's own table, as
  `createIndex` and `createObjectStore` refuse a list of paths (`#11-idb-compound-index-keypath`). A key array whose getters log
  gives the same log before and after, also when a getter shortens the array; a getter that throws leaves `put`
  with the value it threw, and a 65-deep array is `DataError` before any element of the innermost is read.
  Backend: the key table test of the U+0000 PR extended with binary keys holding 0x00 and 0xFF, alone and in
  arrays: bytes read back and sort as `Ord` does; the tables of `key_path.rs` pass unchanged on the one algorithm.
  In-line and indexed `put` rows stay `DataCloneError` (the value is refused) until S2b.

### §5.3 C0 and S2a-1 — one serializer, and `clone_value` deleted

- **C0** (landed, #1331). `vm/host/serialized_value/classify.rs` (NEW directory and file) takes `CloneKind`, `classify` and
  `data_clone_error` from `vm/host/structured_clone.rs`, unchanged: 285 lines moved, no behaviour, no test edited.
- **Carried from KEY's review.** S2a-1 moves `buffer_source_to_vec`, its error type and `is_buffer_source` from
  `vm/host/text_encoding.rs` to `vm/host/array_buffer.rs`, whose reads they wrap.
- **Entry conditions of S2a-1.** The branch stacked on S1. To merge: S1 merged.
- **Commit order of S2a-1.** First the table and order tests of acceptance 1 and 2 on `clone_value`, and the storage
  bench: this commit is the reference build (§4.7). Then the moves, with no change of behaviour, in commits of their
  own: `ElementKind` with its functions (130 lines), and the buffer-source family above (75). Then: (i) the path value →
  record → value, complete, beside `clone_value` and
  called by tests only; (ii) measure S1's table (§5.1) with both in one release test binary, and write the numbers
  with command, head and conditions in the PR. `window.postMessage` still calls `clone_value` here
  (`vm/host/pending_tasks.rs`), so for its row that one call goes through a selector that exists only under
  `cfg(test)` and picks the path per batch; (iii) switch the callers, delete `clone_value` and the selector, and run
  the storage bench, this build and the reference build in turn. If a line is passed at (ii), the work stops before
  (iii); if the bench is past its bound after (iii), it stops there. Either way neither PR merges, the breakdown goes to
  the program owner, and no second mechanism is added to get under the line. Every commit compiles without a warning:
  until (iii), everything this PR adds to `serialized_value/mod.rs` (the modules, the alias, the functions that callers
  will use and their `use` lines) is under `#[cfg(test)]`, which the unit tests and the release test binary of (ii) both
  have, and (iii) takes the attribute off. No `allow(dead_code)` is written.
- **Scope.** `vm/host/serialized_value/`: `mod.rs` (the private alias of the handle form, `impl StringHandle for
  StringId`, the functions callers use: §4.1; `StringId` gains `Default`), `serialize.rs`, `deserialize.rs`,
  `interfaces.rs` (the steps table; entries Blob and CryptoKey, which `clone_blob` and `clone_crypto_key` implement
  today). `crates/api/elidex-api-crypto/src/serialized.rs` (NEW): `CryptoKeyData` to record fields and back, generic
  over `S` with a closure that enters or reads a string (that crate knows no pool), with the check that algorithm,
  type and material agree (an HMAC algorithm with EC material is refused); that crate gains the dependency on the core
  crate, and the host keeps the side-table read and the allocation. The fields and what is refused: §4.2.
  `elidex-serialized-value` is a dependency of `elidex-js` that is not optional: `vm/value.rs` names `ElementKind` in a
  build without the `engine` feature too. The VM's `ErrorName` and `ElementKind` become
  re-exports of the crate's. The four callers move:
  `native_structured_clone` (`vm/host/structured_clone_binding.rs`) and `window.postMessage`
  (`vm/host/pending_tasks.rs`) to deserialize(serialize(v)); `clone_for_storage` (`vm/host/indexeddb/value.rs`) the
  same; `check_pending_transfer` to a serialize whose record is discarded, with the transfer buffers entered in the
  memo first (§4.5). `vm/host/structured_clone.rs` is deleted.
- **What names the deleted file or a function of it**, all under `vm/`, and changes with it. Code: `host/mod.rs`,
  `host/indexeddb/value.rs`, `host/pending_tasks.rs`, `host/structured_clone_binding.rs`. Comments only:
  `host/structured_serialize.rs`, `host/byte_io.rs`, `host/serialized_value/classify.rs`, `mod.rs` (at `body_data`),
  `tests/tests_structured_clone.rs`, `tests/tests_typed_array_extras.rs`, `tests/tests_indexeddb_events.rs`. The
  deferral markers in the file's header (`#11-file-filelist-serializable`, `#11-imagedata-serializable`,
  `#11-messageport-transfer`, `#11-offscreen-canvas-worker-transfer`) go to the header of `serialized_value/mod.rs`.
  (`git grep -nE 'structured_clone(\.rs|::|;|`)|clone_value|clone_(regexp|typed_array|data_view|crypto_key|error)'
  origin/main -- crates docs/architecture docs/design .claude .github`, less the names that only contain one of these;
  verified 2026-12-25: no hit outside `crates`. Plans under `docs/plans/` name it as a record and stay.)
- **Requirements.** The deserializer's Error branch picks the prototype with `error_intrinsic_prototype(name)`
  (§4.8). The serializer checks a view's buffer for detachment before it looks the buffer up in the memo, as
  `clone_array_buffer` does. A buffer backed by Wasm memory is read with `array_buffer_bytes`, as today. No walk
  over a value may recurse without the stack guard: the serializer has none to guard, and
  `reject_non_json_storable`, which recurses over the clone until S2b deletes it, gets
  `stack_guard::ensure_stack`.
- **`put` by depth, until S2b** (`MAX_JSON_DEPTH`, `vm/natives_json/mod.rs`, is 600 in a debug build and 1,000 in a
  release build). The three bands are today's; only the function that ends the second one changes, and with it the depth
  at which that happens. The table holds for a value of kinds that JSON can store, whose key passes the check; for the
  others see "Changed results". S2b removes the table: every depth is stored.

  | Nesting | Result | Ended today by | Ended after S2a-1 by |
  |---|---|---|---|
  | up to `MAX_JSON_DEPTH` | stored (an indexed store: §2.3) | — | — |
  | above it, while the native stack lasts | `DataCloneError`, to which `clone_to_json` maps every error of `stringify_data_graph` | the cap | the cap |
  | above that | `RangeError` | `clone_recursive` | `reject_non_json_storable` |

- **Changed results of S2a-1.** All of them; the PR body repeats the list.

  | Value | Today | After | Why |
  |---|---|---|---|
  | finite nesting deeper than the native stack, in `structuredClone` and `postMessage` | `RangeError` | equal; with a value inside that cannot be cloned, `DataCloneError` | no recursion (§4.5) |
  | getters that return a new object without end | `RangeError` | the clone grows | §4.9; read, never run |
  | the depth at which the `DataCloneError` of `put` becomes a `RangeError` | `clone_recursive`'s | another | the table above |
  | until S2b, `put`, `add` or `cursor.update` of a value deeper than the native stack that JSON cannot store in its outer levels (200,000 Maps, one in the other) | `RangeError` of the clone | `DataCloneError` | the clone succeeds, and `reject_non_json_storable` meets the kind first |
  | the same calls on a value deeper than the native stack whose in-line key is missing, invalid or, in `cursor.update`, not the cursor's | `RangeError` of the clone | `DataError` | the key check follows the clone and precedes the JSON refusal |
  | attributes of a cloned error's `message` | the source's | writable, non-enumerable, configurable | §2.7.7 steps 22.10–22.11 |
  | an own String `name` that is none of the seven (`"CompileError"`) | copied | the clone's `name` is `"Error"` | §2.7.4 step 18.2 |
  | an own `name` that is one of the six beside `Error`, enumerable | own and enumerable | own and hidden until E2 (§4.8): `Object.keys(clone)` has it no more | §2.7.7 step 22 defines no `name` |
  | an own `name` that is one of the six, with other attributes (`Object.freeze(new TypeError())`) | the source's attributes | those the constructors give: writable, not enumerable, configurable | the same |
  | an own `name` `"Error"`, which `new Error()` has here | own | not own | the same |
  | a `name` that is inherited or an accessor and gives one of the six | the clone's `name` is `"Error"` | the resolved name | §2.7.4 steps 18.1–18.2 |
  | an Error whose `message` has a `toString` that writes the error's `name` | the name after the conversion | the name before it | §2.7.4 steps 18.1–18.6 read the name once, first |
  | a view longer than the bytes copied of its buffer (§4.5) | a view past the end of the clone's buffer | `DataCloneError` | VM-defined: the specification detaches the buffer when the memory grows, so it has no such view |
  | a RegExp that does not compile again (§4.9) | equal | `RangeError` | the matcher is not in the record |
  | until S2b, `put` or `add` with key path `name` (or a path that ends there), no key generator, of an Error whose clone is named `Error` | `DataCloneError` when the source has an own String `name` | `DataError`: the clone has no own `name` | order of `put`: step 11 precedes the JSON refusal |
  | the same, of an Error named one of the six by an inherited `name` or an accessor | `DataError` | `DataCloneError`: the key is found, the value refused | the same |

  In the last two rows a store with a key generator gives `DataCloneError` before and after. `cursor.update` compares the
  key it finds with the cursor's, generator or not, so it changes in the same two ways wherever the key it finds was or
  becomes the cursor's. From S2b no Error has an own `name` for the key path: without a generator, and in
  `cursor.update`, all of them are `DataError`.
- **Lines, by part** (read off `structured_clone.rs`, 876 lines at the base). Added: serializer 480 (the walk, the
  leading run and frames 330, the Error branch 60, buffers and views 60, the transfer mode 30); deserializer 340;
  steps of Blob 30 and CryptoKey 20 in the host; `serialized.rs` 170; callers, `check_pending_transfer` and the guard
  65 — 1,105. `serialized.rs` is the least certain figure: seven algorithm variants against three forms of material.
- **Deletes** (590 lines). Everything C0 left in `structured_clone.rs`: `clone_value`, `clone_recursive`,
  `remember`, `alloc_memoized_wrapper`, `alloc_wrapper`, the ten `clone_*` helpers, the old
  `check_pending_transfer`, the module header.
- **Acceptance.**
  1. *Results fixed before the switch.* The PR's first commit adds a table test of `structuredClone` over the values
     of Appendix A (40 measured and 3 added) and the cases of `tests_structured_clone.rs`, with the expected value of
     each row written out and passing on `clone_value`: rows that are right are green, rows that are wrong today are
     named and marked red with the reason. The switch comes in a later commit and changes exactly the rows of "Changed
     results" above, each of which has a row or a test, the value without end excepted: no test and no measurement runs
     one. A NaN is compared with `Number.isNaN`, as the record keeps one bit pattern (§4.1). The bands of `put` run on a
     thread of 8 MiB (`on_thread`, `vm/tests/tests_stack_guard.rs`), so the result does not depend on the test runner:
     `MAX_JSON_DEPTH` + 1 levels give `DataCloneError`, 200,000 levels `RangeError` (42 bytes of stack a level, less than
     any frame), and `structuredClone` of the latter is equal: script builds and compares it by a loop, a level at a time,
     as a comparison that recurses would end in a `RangeError` of its own. For the RegExp row the test builds a record with a deeply
     grouped source and deserializes it on a thread whose stack is too small to compile it.
  2. *Order, written first and unchanged by the switch.* An object whose getters log, nested in a Map inside an Array,
     logs each getter once in the order of HTML §2.7.4 step 28; an Error whose `name` getter and whose `message`'s
     `toString` log (steps 18.1 and 18.4, before the memory entry), with `cause`, `errors` and an enumerable getter; a
     getter that deletes a later property; a getter that empties a Map being walked; a getter that drops the last
     reference to a later value and forces a collection; the same with a getter on an Error's `name` and the last
     reference to that Error (T-CLONE-MSG-GC has it for the message). For the leading run of an Array (§4.5): an
     accessor, a hole,
     a hole over an indexed `Array.prototype`, a hidden element and an object among primitives; a getter of an element
     or of an object inside that shortens, lengthens, rewrites or punches a hole in the Array; a frozen Array; a far
     index; a Symbol after a getter. The same table runs through `put`.
  3. *Errors: `#11-structured-clone-error-record-fidelity` closes here*, once what is left of it has its receivers
     (§7.2): the hidden own `name`, and [[Stack]]. (a) What is copied: a table over an error
     with each property of §4.1's list present, hidden and enumerable, as data and as accessor, asserting exactly
     the carried set and the attributes of `message`. The walk of the other enumerable keys leaves out `name` and
     `message`: for `e.name = "MyError"`, and for `class MyError extends Error` with `name` on its prototype, the
     clone's `name` is `"Error"` and its prototype %Error.prototype%. A `stack` that the page set is a property like
     any other and is carried, as today; the PR that gives the VM [[Stack]] decides it again. (b) Nothing stale: a `name` getter that writes a later
     property of the containing object, and one that writes a later property of the error itself, both give the
     new value. The cells T-CLONE-SUB, T-CLONE-REPROTO, T-CLONE-FAKE, T-CLONE-OWN, T-CLONE-ACC, T-CLONE-CAUSE,
     T-CLONE-MEMO and T-CLONE-MSG-GC of `tests_error_data.rs`, and T-IDB-FAKE, T-IDB-SUB and T-IDB-MSG of
     `tests_indexeddb_value.rs`, pass unedited, but for two edits: T-CLONE-MSG's attribute assertion, and the `name`
     row of T-CLONE-ACC, which becomes `c.name === 'TypeError'` with one getter call and so holds after E2 too.
  4. *Transfer.* A getter that throws after a view of a transferred buffer still gives its own error.
     `check_pending_transfer` keeps today's order and exception types: an invalid or duplicate
     transferable (`DataCloneError`), then the serialize with its getters and errors, then a detached buffer
     (`DataCloneError`), then the VM-defined refusal. One test per position shows which error wins when two apply. The
     duplicates are `[b, b]` and `[a, b, b]`: the first is found through the field of node 0, the second in the memo.
  5. *A collection at each allocation of the deserializer.* A native call runs with collection off, so script cannot
     show this: the test calls the deserializer from Rust with `gc_enabled` true, as `outcome_of` will, over a record
     with every node kind. For each k from 1 to the number of objects it makes, `arm_gc_at_alloc_in`
     (`vm/tests/helpers.rs`) places a collection at the k-th, `armed_gc_fired` is asserted, and the value is compared.
  6. Every row of S1's table (§5.1) within its line at step (ii), and the storage bench within the bound after (iii).
     The table of 1, with the NaN that carries other bits, `0n` and `Object(0n)`, also runs with the record taken
     through `into_table`, `encode`, `decode` and `into_handles` before it is deserialized: the validation passes on
     everything the serializer wrote, and the second record encodes to the same bytes. The suite runs in a debug
     build, so the `debug_assert!` of §4.1 covers every other clone in it. `StringId`'s record is asserted not `Send`.
  7. *CryptoKey and Blob* (§4.2). Every algorithm and form of material, the public ECDH key with no usage among them,
     goes through fields and back equal; one refused
     field set per row of the refusal table, and per kind of defect in a field, is a `DataCloneError`; no byte of
     [[handle]] is in a field that is not `Secret`.
  8. The IndexedDB suite, `tests_structured_clone.rs`, `tests_error_data.rs` and the `postMessage` tests pass with
     no expectation edited other than the changed results and the edits of 3.
- **Red today**: `structuredClone` of 2,000 levels throws `RangeError` (measured).

### §5.4 S2b — IndexedDB on the record

- **Entry conditions.** S2a-1 and KEY merged.
- **Scope.** `elidex-indexeddb`: `key_path.rs` on the record (§4.3), `key_convert.rs` (the record source),
  `put_key.rs` (`inject_key`, `InjectedKey`, `PutRecord` holds a `SerializedValue`, the string-table form), `ops.rs`,
  `index.rs`, `cursor.rs`, `retrieve.rs`, `request_op.rs` (value types), `backend.rs` (the BLOB column in
  `create_object_store`, `BackendError::NotReadable`), `util.rs`. The core crate: `inject_number`. VM:
  `vm/host/indexeddb/{value,object_store,cursor,request,record,mod}.rs` and `vm/gc/trace/host.rs` (the values staged
  with a cursor iteration, §4.3); `vm/host/serialized_value/{mod,serialize,interfaces}.rs` (`serialize_for_storage` and
  its reverse, which take over the two pool conversions that `test_seam.rs` holds, so the seam calls them;
  `break_next_record`; the Blob names); `vm/natives_json/{stringify,mod}.rs`. `Cargo.toml` of `elidex-indexeddb`: the new crate comes in; `serde_json` and `serde`
  go. `serde_json` is used only in `index.rs`, `key_path.rs`, `put_key.rs`, `util.rs` and a test helper of `ops.rs`,
  all code this PR deletes or rewrites, and `serde` is used nowhere (`git grep -n serde origin/main --
  crates/dom/elidex-indexeddb/src`, verified 2026-12-25).
- **Lines.** 690 added (of them `inject_number` 90, the record source 40, the read failures and the staged
  cursor values 70); about 650 deleted, without tests.
- **Commits.** (1) `inject_number`; (2) a cursor's values staged with the request, and the key-only `advance`, still
  on JSON; (3) the switch and the deletions, which cannot be cut: between them there would be two stored forms.
- **Deletes.** `reject_non_json_storable`, `reject_unstorable`, `clone_for_storage`, `clone_to_json`, `json_to_js`,
  `JsCloneValue`; `KeyPathValue`, `JsonReader`, `storage_can_inject`, the `Option` in `CheckedPutKey`;
  `CloneSource` (one source is left that needs it: the record); `inject_key_into_value`, `set_path`,
  `parse_stored_value`; `stringify_data_graph` and the
  `DataGraph` mode of `vm/natives_json/stringify.rs`, whose only caller is `clone_to_json`, with `own_element`, which only that mode uses.
- **Acceptance, with today's result** (Appendix A, values). Every row marked S2b is stored and read back equal, in a
  store without and with an index; a Blob row reads `size` and `type` through a key path. Keys: in-line and index key
  paths yielding Date, a buffer, a view, Infinity; a multiEntry index over an Array with a hole, a non-key and a
  repeat; an index on `x` over `{x: [a, a]}` with one Array `a` twice (an entry today, none after). Injection:
  a generated key into an Array's named property; through one and through two missing hops under a plain object; `{id:
  undefined}` with key path `id`; an Error with key path `message` and one with key path `name`, each with an index on
  that path (the index has the Number, the value read back has the message `"7"`, or the name `Error` and no own
  `name`); and the `d.x.y` case of §4.3 with `d` a Date — the index on `d.x.y` has the key, the index on `d.x` has no
  entry, the value read back has a bare Date, and the stored bytes pass `decode`. `could_inject` false cases stay
  `DataError`. Read failures: each cell of §4.3's table, with bytes corrupted in the test and with a record that
  decodes and names an unknown interface; `getAll` and a cursor do not skip it; a corrupt value under a key cursor,
  and one that `advance` passes over, is no failure; a cursor failure while the transaction is committing aborts it;
  the attributes are the old ones until delivery. Errors: T-IDB-SUB and T-IDB-MSG flip from refused to stored, and the
  PR lists the rows for a subclass error, a Wasm error and a re-prototyped error. `put` of 2,000 levels is stored.
  `key_path.rs`'s four table tests are rewritten on records with the same rows. Tests that name a deleted function or
  a refusal change with it: the `js_clone_value_*` tests of `tests_indexeddb_key_path.rs`, `tests_indexeddb_gc.rs`,
  the two `add_value_with_*_throws_data_clone_error` tests of `tests_indexeddb_events.rs`, and the refusals in
  `tests_indexeddb_value.rs`. A record that fails the validation: `break_next_record` (NEW, `cfg(test)`, in
  `serialize.rs`, the pattern of `fail_next_reservation` in `vm/array_store.rs`) makes the serializer give the second
  property of the next plain object the name of the first; `put` throws `UnknownError`, the store's records, count and
  key generator are as before, and the next `put` succeeds. A full pool: `enter` made to report "full" the same way
  gives `NotReadableError` on `get`. The storage bench of §4.7; its reference build is 09c4c8bde, S2a-1's first
  commit, and the merge-base is measured beside it, as other work landed between them.
  *Rows for §4.3 that have no other.* An Error with key path `cause.x`: the hop is `cause`, at its fixed place, with
  the three attribute bits. An Error with key path `message.x` and an index on `message`: no index entry. A wrapper and a Map as
  holder: `Dropped`. One String wrapper under two paths. A generated key with a violated unique index: nothing is stored and the generator is
  where it was. `continue` after a stop that failed: `InvalidStateError`. An SQLite error on the value column and a
  text value in it: `NotReadableError`. A CryptoKey through `put` and `get`: refused today; after, `extractable: false`
  survives. An index on `t` over `{t: new String('ab')}`: an entry today, none after (§7.4 takes a String, not an object that wraps one).
  *Collection.* `openCursor` and `get` in one transaction, an object key and an object value, a collection at each allocation
  while the second request's result is made: red when the staged values are not traced.
  *Regressions only, green before and after, no proof of the change*: one and two missing hops under a plain object;
  the `could_inject` rows; a corrupt value under a key cursor and under `advance`; the attributes until delivery; the
  multiEntry Array, but for the hole that is read back.
  *Tests that change, beside those named above*: in `tests_indexeddb_failed_operations.rs` the two over `UNREADABLE`;
  `a_value_holding_a_date_or_binary_key_is_still_refused` (`tests_indexeddb_keys.rs`); in
  `tests_indexeddb_scheduling.rs` `x15_v_step_11_precedes_the_storage_guard` and two that compare `ops::get` with
  `None`; in `tests_indexeddb_key_path.rs` the `x20` and `x15_viii` rows, the two on a generated key the JSON form
  cannot take or read, and `a_key_on_an_array_property`. New VM tests go to a file of their own.
  *The fixture of the crate's tests.* A `cfg(test)` pool in `elidex-indexeddb` that is a `StringHandle`: a test builds a
  record with `Builder`, brings it to the string-table form, and compares two records by `encode`. The crate's tests
  hold JSON literals today; a small reader of literals (Object, Array, Number, String, `true`, `null`) over that pool
  keeps their rows as they are.

### §5.5 S2a-2 — the kind, the census, the four serializable interfaces

- **Entry conditions.** S2b merged (#1468).
- **Scope.** `elidex-plugin`: `PlatformInterface` with the twenty and `EventTarget`. `vm/object_kind.rs`: `HostBrand`,
  `PlatformSlots`, `ObjectKind::PlatformObject`. `vm/host/host_brand.rs`: the two conversions.
  `vm/host/platform_object.rs`: `platform_body`, `GenericInterface`, `alloc_platform_object`, `promote_to_platform`; one
  allocation function per interface calls the first, the constructors of class b the second.
  `vm/error.rs`: `has_error_data` reads the slot. `vm/ops_property.rs`: `has_plain_own_properties`. `classify.rs`: one
  arm. `interfaces.rs`, `serialize.rs`, `deserialize.rs`: the steps of an interface with an object in its state (§4.2),
  and four entries: Geometry §7 (X, Y, Width, Height) for DOMRect and DOMRectReadOnly, whose `mutable` flag goes
  (§4.2); HTML §8.11.1 for ImageData: Data by sub-serialization, Width and Height, which is the state the VM has.
  ColorSpace and PixelFormat join the record in the PR that gives ImageData that state, and the deserialization steps
  accept their absence. Web IDL §4.4 (Name, Message) for DOMException. The fields and what is refused are the table of
  §4.2. `read_image_data_object` (`putImageData`, `createImageData`) keeps its test of the prototype chain: the
  receiver and argument checks are the brand check's. Comments that the change makes false go with it: the header of
  `serialized_value/mod.rs` (its row of `#11-imagedata-serializable`), those on `ObjectKind::Ordinary` and `mutable` in
  `dom_exception.rs`, `dom_rect.rs` and `vm/mod.rs`, and the contract of `own_property` in `key_path.rs` of
  `elidex-indexeddb`.
- **Changed results: key paths over the four.** S2b stores them as ordinary objects, so a key path or an index on
  `width` finds an ImageData's own property. From here it finds nothing: an in-line `put` is a `DataError` and an
  index gets no entry. A generated key put into one of the four is not in the value read back. Both follow IndexedDB
  §7.1 and §7.2, which ask for own properties of the clone, and the attributes of the four are accessors of a
  prototype (Web IDL). The VM's ImageData still has them as own properties (`set_image_data_props`), a difference of
  the live object from Web IDL (§8) and not a reason to answer wrongly in storage. Rank: specification.
- **Lines.** 440 added (the enum 70, brand and slots 45, `platform_object.rs` 100, allocation functions and promotion
  60, predicates 25, the steps 140); 60 deleted.
- **Acceptance.** (1) `platform_object_census` passes, with its recipe and `NoInstance` counts in the PR; before the
  kind change the same test fails naming the members of classes a, b and c (the red is recorded). (2) The read of the
  `Ordinary` literals under `vm/host/` (§4.2) is in the PR with what it found, and a table of the twenty with where
  each keeps its state (§6). (3) The kind audit of §4.2: every site has its answer recorded. (4) `structuredClone` and
  `put` / `get` of DOMException, DOMRect, DOMRectReadOnly and ImageData give an instance of the same interface with
  equal attributes, in a store without and with an index; an ImageData's `data` shares identity with a second
  reference to the same array in the graph. The table test of S2a-1 gains these rows and the sixteen, each listed in
  the PR body as changed. (5) Each of the twenty gives the same `JSON.stringify` text, the same `Object.keys` and the
  same `for-in` order as before. (6) The property-access measurement of §4.7. (7) `Error.isError` and
  Object.prototype.toString without `@@toStringTag` answer for a DOMException as on main, and `dom_exception_states`
  has no reader outside `vm/host/dom_exception.rs`, the thrown text of `vm/error.rs` and the collector;
  `DOMException.prototype` itself stays `Ordinary`. (8) A `compile_fail` doctest, or where the macro is not reachable
  from one a line in the PR with the compiler's message, shows that `generic_interface!(EventTarget)` does not build.
  (9) Each refusal in the table of §4.2 is a `DataCloneError`, width and height 0 with empty data, 2^31 × 2^31 with
  empty data and 1.5 × 2 with 8 bytes included; `deserialize_node` of `test_seam.rs` takes several nodes for it. (10)
  The changed results above: an in-line `put` and an index with key path `width` over an ImageData, and a generated
  key into each of the four. (11) T-PROMO-UPGRADE of `tests_error_data.rs` gains rows for DOMException and DOMRect:
  the element's kind is unchanged, `Error.isError` is false, and getter and setter both throw.
- **Red today**: `structuredClone(new DOMException())`, `structuredClone(new DOMRect())`, `put` of either give a
  plain object (measured); `structuredClone(navigator)` and the other fifteen give a plain object (read, not run).

### §5.6 P0 — constructors for ordinary objects

- **Entry conditions.** S2a-2 merged; the form agreed with VM P4; a slot agreed with the other lanes (§4.8).
- **Scope.** `vm/ordinary.rs` (NEW): `OrdinaryToken` and the four constructors of §4.2. `vm/object_kind.rs`:
  `Ordinary(OrdinaryToken)`. Every literal under `vm/` (the counts are in §4.2) becomes a constructor call; the
  sites that name the variant without building it match `Ordinary(_)`. No behaviour changes.
- **Lines.** 280 added (the module 110, one call per site), 1,000 deleted (each literal is five to six lines).
- **How.** A rewrite by a script kept in the PR's notes, which holds the choice per site as data; when main moves,
  the script is run again on the new main instead of repairing by hand. The PR opens and closes within a day; which
  constructor a site gets is decided per site and is the content of the review. A new literal that arrives with main
  does not compile, so none is missed.
- **Acceptance.** (1) `git grep -n 'ObjectKind::Ordinary' -- crates/script/elidex-js/src/vm` shows construction in
  `vm/ordinary.rs` only. (2) The check is the visibility of the token's field: a `compile_fail` doctest on
  `OrdinaryToken` builds a literal outside the module. (3) The `elidex-js` suite is unchanged, with no expectation
  edited. (4) The PR lists, per constructor, the count of sites, and by file the calls of
  `alloc_dictionary_object` and of `alloc_ordinary_object` under `vm/host/`, each read once for an interface
  instance under the wrong word (§4.2).
- **Red today**: (2) — the literal compiles anywhere.

## §6. Checks

**Layering.** `vm/host/` keeps marshalling only: `JsValue` ↔ record. The record's shape, its bytes, key conversion,
key extraction and injection are in engine-independent crates.

| Work | Home | Existing API it builds on |
|---|---|---|
| record, validation, the two conversions, bytes, `inject_number` | `elidex-serialized-value` (core; no dependency) | a new crate; the VM's `ErrorName` and `ElementKind` move into it; `elidex_plugin::DomString` is not used (§4.1) |
| key path, §7.4, injection, index keys | `elidex-indexeddb` | `evaluate`, `extract_key`, `could_inject`, `check_put_key_post`, `IdbKey` |
| `CryptoKeyData` ↔ record fields | `elidex-api-crypto` | `CryptoKeyData`, `KeyAlgorithm`, `KeyMaterial` |
| `JsValue` → record, record → `JsValue`, the steps table, the VM source of §7.4 | `vm/host/serialized_value/`, `vm/host/indexeddb/value.rs` | `OwnSnapshot` / `OwnKey`, `classify`, `error_intrinsic_prototype`, `array_buffer_bytes`, `promote_to_array`, `define_shaped_property` |
| "what is this object" | `ObjectKind` | the enum and its exhaustive `match`es |

**ECS-native.** The record is no entity's state: it is a value in transit or at rest, and IndexedDB's store is a
resource of the origin, the shared cross-cutting state the side-store rule excepts for good. The twenty interfaces
keep their state where it is: some as own data properties, some in a per-VM table keyed by `ObjectId`. Such a
table refers to no entity, so the side-store rule does not apply to it and neither of its exceptions is claimed;
S2a-2 lists the place per interface (§5.5). The kind adds no state. No registry, observer or inheritance is
introduced: recognition is a discriminant, steps are a static table. No existing engine's structure or behaviour
is a reason anywhere in this plan; where the specification is silent the choice is stated as VM-defined with its
reason (§4.1, §4.4, §4.9).

**Lens** (one line per principle): Ideal over pragmatic → the flat record and the explicit work stack, not a depth
limit; One issue, one way → one record type, one serializer, one §7.4, one reader of the key path, `classify` shared;
Security by structure → the decoder's bounds, a handle form that cannot leave by type, `Secret`; Core / compat → JSON
form deleted, no reader for it; Plugin-first → open carrier, static steps table; ScriptSession boundary → unaffected
(no DOM write); Concurrency → the string-table form is `Send`, which the worker child needs, and the handle form is
not. All rows choose the same design.

## §7. Deferred, with receivers

### §7.1 One serializer; three paths remain

From S2a-1 the VM has one serializer and one deserializer, and `structuredClone`, the same-window `postMessage` and
IndexedDB use them. Three paths still write JSON or a string in their place. Each is a child of
`#11-vm-structured-clone-layering-seam` and a facet of `#11-history-state-structured-serialize-fidelity`, which
closes with the last of the three, not with history; `#11-worker-structured-serialize` is a closed alias of it.
The umbrella mints the ids and names the owners; this plan names what each child deletes:

| Child | Owner | Moves | Deletes |
|---|---|---|---|
| history on the record | assigned by the umbrella | `history.state` bytes = `encode` / `decode` | the JSON bodies of `structured_serialize_for_storage` and `structured_deserialize` |
| worker messages on the record | assigned by the umbrella | `serialize_message`, `dispatch_worker_message`, the service-worker senders and receiver; the message type of `elidex-api-workers` carries a `SerializedValue` | `stringify_for_structured_shortcut` and the `RejectDate` mode (last caller) |
| window-to-window `postMessage` on the record | assigned by the umbrella | `WindowMessage` carries a `SerializedValue`; the receiver deserializes in its realm | the ToString of the message in `vm/host/pending_tasks.rs` |

Until they land, a platform object in `history.state` or a worker message is written as `{}`, and a message to another
window arrives as a string. Each child sends or keeps the string-table form; the handle form does not compile there
(§4.1).

### §7.2 Slots

| Slot | Why deferred | Trigger | Re-eval |
|---|---|---|---|
| `#11-idb-binary-key` | closed by KEY | KEY | 2027-01-31 |
| `#11-idb-structured-clone-storage` | closed by S2b; from KEY's landing it also holds the in-line and index keys of type Date and binary | S2b | 2027-01-31 |
| `#11-structured-clone-error-record-fidelity` | closed by S2a-1, whose rewrite of the Error branch is its trigger (§4.1, §5.3). Its four points: `message`'s attributes are done; an accompanying value that cannot be cloned fails the clone by choice (§4.1); the own `name` goes to `#11-vm-native-error-prototypes`; [[Stack]] goes to `#11-vm-error-stack-slot` | S2a-1 | 2027-02-28 |
| `#11-vm-error-stack-slot` (Owner VM P4) | the VM has no [[Stack]] (HTML §2.7.4 steps 18.5 and 18.6, §2.7.7 step 22.12); the PR that gives it one adds the record's field and decides what a `stack` the page set becomes | an error object with a stack | 2027-03-31 |
| `#11-vm-native-error-prototypes` (Owner VM P4) | closed by E2, which deleted the hidden own `name` the deserializer defined (§4.8) | E2 | — |
| `#11-vm-memory-limit` (Owner VM P4) | the VM has no memory limit (§4.9) | its own plan | 2027-03-31 |
| `#11-structured-clone-ordinary-platform-objects`, `#11-domrect-serializable`, `#11-imagedata-serializable`, `#11-domexception-serializable` | closed by S2a-2, with the kind | S2a-2 | 2027-01-31 |
| `#11-vm-ordinary-object-construction-states-its-kind` (Owner CI/tools) | P0: wide, meets every lane that edits `vm/`, and its form is shared with the native-construct work; until it lands a new class-d interface that omits the kind is caught by nothing (§4.2) | S2a-2 landed | 2027-02-28 |
| `#11-vm-native-ctor-receiver-promotion-admission` | S2a-2 adds one promote site and answers the trigger; R-NAT deletes it with the others (§4.2) | R-NAT | per live ledger |
| `#11-file-filelist-serializable` (FileList; the File part is done), `#11-wasm-module-serializable` | unchanged; S2a-1 gives them the carrier | S2a-1 landed | per live ledger |
| `#11-untrusted-parsers-without-fuzz-check` | no harness in the repository | S1's landing appends `decode` to its list | per live ledger |
| `#11-idb-origin-backend-not-installed` | must land after S2b and KEY; receives: the on-disk format starts at version 1 bytes in a BLOB column and freezes then, `Secret` sealing, Blob bytes out of line or not | its own plan | per live ledger |
| `#11-navigator-interface-object-branding` (one program for the whole VM) | S2a-2 gives the thirteen the kind and keeps their properties; an interface object with accessors on its prototype is a WebIDL-shape fix per interface, and it is what lets the census see class d | S2a-2 landed | per live ledger |
| `#11-resizable-array-buffers` (Owner VM P4) | the VM has no resizable buffer and no length-tracking view; the PR that adds them adds their record nodes (§4.1) | that PR | 2027-03-31 |
| `#11-wasm-threads` | the VM has no shared buffer; the PR that adds one adds its record node (§4.1) | that PR | per live ledger |
| `#11-messageport-transfer` | transfer in the record | its own plan | per live ledger |
| `#11-history-state-structured-serialize-fidelity` | beside the three children of §7.1: a same-window message is deserialized at the call and not in its task, and `messageerror` is never fired there (§4.9) | the window-to-window child | per live ledger |
| `#11-quotaexceedederror-interface` | QuotaExceededError is cloned as a DOMException until it is its own interface (§4.9) | its own plan | per live ledger |

## §8. What is open

- **Not compiled:** `encode` and `decode` (S1b).
- **Not measured:** the rows of S1's table (§5.1, taken at step (ii) of §5.3), the storage bench, property access. The
  wrapper objects have no row: nothing in them grows with size, and they take the small object's path.
  The table is closed; it grows only when something measured is past its line.
- **A tuning value:** the half in the rule for holes (§4.5).
- **ImageData's attributes** are own data properties in the VM and accessors of the prototype in Web IDL. S2a-2 leaves the
  live object as it is; the difference has no slot yet and is reported at S2a-2's landing.
- **Not verified, each owed by the child named.** The size of `serialized.rs` (S2a-1); whether a
  cell of `tests_error_data.rs` other than T-CLONE-MSG asserts the attributes of `message` (S2a-1); which of the
  twenty have an interface object, and where each keeps its state (S2a-2's census); the kind-`match` sites not
  read here (S2a-2); the owners of the three children of §7.1; every line estimate. `ObjectKind` has no derive, so
  `OrdinaryToken` needs none.

## Appendix A. The measured values and keys

Measured on main before #1315 and #1317. "Equal" means the result is the value put in.

**Values (40).**

| Values | `structuredClone` today | `put` then `get` today | Changes in |
|---|---|---|---|
| Date, `undefined`, `{a: undefined}`, NaN, Infinity, `1e400`, a BigInt, `Object(1n)`, ArrayBuffer, Uint8Array, DataView, Blob, RegExp, Error, a cycle, an Array with a property (16) | equal | `DataCloneError` | S2b: equal |
| Map, Set, `{m: Map}` (3) | equal | read back as `{}`; `DataCloneError` since #1315 | S2b: equal |
| `-0` | equal | `0` | S2b: equal |
| a hole, a trailing hole (2) | equal | `null` in its place | S2b: equal |
| a shared reference | shared | two copies | S2b: shared |
| `new String`, `new Number`, `new Boolean(false)` (3) | a wrapper | the primitive | S2b: a wrapper |
| an unpaired surrogate as a value, as a property name; 200 levels (3) | equal | equal without an index; with one the request fails `UnknownError` | S2b: equal |
| 2,000 levels | `RangeError` | `RangeError` (by depth: §5.3) | S2a-1: `structuredClone` equal; S2b: `put` equal |
| DOMException, DOMRect (2) | a plain object | a plain object | S2a-2: the interface, in both |
| ImageData | a plain object | `DataCloneError` (its `data`) | S2b: the plain object; S2a-2: an ImageData |
| File | `DataCloneError` | `DataCloneError` | the File part of `#11-file-filelist-serializable`: equal, in both |
| a function | `DataCloneError` | `DataCloneError` | no |
| a `__proto__` key, a class instance, a getter, `0.1`, the control `{a: [1, "x", null, true]}` (5) | equal as plain data | equal | no |

**Values added after the measurement (3), today's result read from the code, not run.** A NaN is "equal" when
`Number.isNaN` holds of the result: its bits are not kept (§4.1).

| Values | `structuredClone` today | `put` then `get` today | Changes in |
|---|---|---|---|
| a NaN with other bits, read from a Float64Array over chosen bytes; `0n`; `Object(0n)` (3) | equal | `DataCloneError` | S2b: equal |

**Keys (15).** Explicit = `cmp`, `only`, `bound`, out-of-line `put`, `get`, `delete`, index `getKey`.

| Keys | Explicit today | In-line `put` / indexed `put` today | Changes in |
|---|---|---|---|
| Date, `[Date]`, ArrayBuffer, Uint8Array, Uint16Array, DataView, an empty buffer, `[ArrayBuffer]` (8) | `DataError` | `DataCloneError` / `DataCloneError` | KEY: explicit; `getAllKeys` and `openCursor` return a Date or an ArrayBuffer. S2b: in-line and indexed |
| an invalid Date | `DataError` | `DataError` / `DataCloneError` | S2b: the indexed `put` stores the value with no index entry; the rest stays |
| `'a\0b'`, `['a\0b']`, `['a\0', 1]` (3) | accepted; the key did not read back (`getAllKeys` empty, cursor null) | stored | #1317, not this program |
| an unpaired surrogate | `DataError` | `DataError` / request `UnknownError` | KEY: a key. S2b: indexed |
| Infinity | a key | `DataCloneError` (the value holds it) | S2b |
| the control `'ab'` | a key | stored | no |
