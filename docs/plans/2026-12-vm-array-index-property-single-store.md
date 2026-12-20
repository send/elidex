# Array index properties in the JS VM

Plan for `#11-vm-array-index-property-single-store`. Paths below are relative to
`crates/script/elidex-js/src/vm` unless prefixed with the repository root.
The migration table uses #1118 at f3b4dff5. Check each site against its
landing revision before editing. VM P4 owns the invariant and CS implements it.

## 1. Invariants at the switch

- An Array owns each present index exactly once. A dense slot holds default
  writable, enumerable, configurable data. Empty is a hole and undefined is present.
  Ordered u32 descriptors hold accessors, non-default data and distant default
  data. A hole may have a descriptor or an inherited value.
- Logical u32 length and its writable bit are independent of physical capacity.
  Length is always own, non-enumerable and non-configurable. Every present index
  is below length. Named storage contains neither indices nor length.
- Maintain the count of occupied **dense** slots on every transition. Verify it
  against a scan in tests. Count descriptors separately. Trace live dense values,
  descriptor data and both accessor handles. Never trace deleted values.
- Append adjacent default data with amortized growth. Use sparse storage for gaps
  and beyond the dense limit. Check for descriptor overlap on growth. Move back
  to dense storage when eligible. Clear the previous owner in the same non-calling
  commit. No dual writes. Check uniqueness, ordering and ownership after each move.

## 2. Operation contracts

ECMA-262 references use the algorithms in the repository webref snapshot.

- Classify once after observable ToPropertyKey. Numeric −0 means index 0.
  Parse WTF-16 names with parse_array_index_u32. Preserve "-0", "01", "1.0",
  "4294967295" and symbols as distinct keys. Keep typed-array canonical numeric
  rules separate. Use borrowed UTF-16 lookup in pools.rs for ordinary prototypes.
  A missing interned name rules out only that ordinary slot. Continue exotic and
  indexed lookup. Avoid interning numeric indices until a string is observable.
- Copy the current own descriptor without Get (§10.1.5.1). Has never calls getters.
  Get traverses prototypes with the original receiver (§10.1.8.1). Respect inherited
  setters, read-only data and distinct receivers in Set (§10.1.9.2). Preserve false
  versus throw. Keep indices and inherited length out of named inline caches.
- Define (§§10.4.2.1, 10.1.6.3) checks the length lock before adding beyond the
  end, validates partial fields, SameValue, extensibility and kind changes, commits
  the property, then raises length. CreateDataProperty sets all three flags.
  Delete succeeds for absence, rejects non-configurable entries and otherwise
  removes the sole owner without changing length. Convert delete keys once.
- ArraySetLength (§10.4.2.4) with no value validates only attributes. Otherwise
  perform ToUint32 and ToNumber independently, throw RangeError on mismatch and
  reload state after both calls. Ordinary Set checks the lock before coercion.
  Growth creates holes without allocating the gap. Reject overflow before narrowing.
  On shrink defer a requested lock and delete present indices in descending order.
  On a blocker keep higher deletions, restore length to blocker + 1 and apply the
  pending lock before failure. On success apply it at the requested length.
- Snapshot own indices in ascending order, then length, remaining strings and
  symbols in creation order (§10.1.11.1). Recheck descriptors after callbacks.
  Keys skips Get. Values, entries and assign read once. Assign uses throwing Set
  and spread creates data. Preserve host dispatch, source mutation and early throws.
- preventExtensions permits existing writable updates. Seal clears configurable.
  Freeze also clears data writability including length. Preserve accessor setters.
  Test integrity from those same descriptors, including symbols and expandos.
- Root popped operands, receivers, keys, descriptors, intermediates and constructor
  inputs across reentry and allocation. Reacquire by handle after callbacks.
  No live slice crosses a call or GC. Store reservations cannot trigger collection.
  Reserve all destinations including named storage before promotion, demotion,
  seal or freeze. Inject failures and require unchanged owners, flags, extensibility
  and accounting. Charge actual capacity growth, restore provisional charges on
  failure and never subtract releases from cumulative allocations. Shrink retains
  its specified partial effects. Bulk integrity changes merge descriptors once.

## 3. Delivery order and acceptance

PM reviews the diffs in stages 1–3. Each behavior change needs a failing case
on its parent and the same case passing on its head. Run the JS suite and
trip-wires. Only stage 4 needs another plan review, limited to the switch.

### 1. Split the GC tracer after #1126

One mechanical PR in gc/trace.rs and its private helper modules. Extract engine
side-table traversal into gc/trace/host.rs. Keep the exhaustive ObjectKind match, mark order, work
list, weak-key activation and fixed point in place. Preserve split borrows and
feature guards. Run GC, wrapper, suspended frame and weak collection tests with
engine enabled and compile and test the engine-free path. Exit with identical
root coverage and no changes to Array semantics or sweep order.

### 2. Centralize access using the current representation

Move reads, builders, writes and range operations behind array_index.rs and
array_length.rs. Keep current descriptor precedence and storage until stage 4.
Migrate the table below, leaving only the reviewed stage 3 consumers outstanding.
Use scripts/trip-wires.sh and a checked site list to reject new direct bindings
of elements, length_writable, element_integrity and indexed_descriptors outside
the store. Include aliases and multiline patterns. Check fixtures for an added
access, a replacement at constant line count and removal of a listed exception.
Make fields private where possible. Restrict raw access to store internals,
tracing and verified initialization. Ratchet outstanding consumers down to zero.

### 3. Separate PRs for observable behavior

| PR and files | Required behavior and exit test |
| --- | --- |
| for-in in dispatch_iter.rs and gc/trace.rs | Snapshot each prototype separately. Recheck descriptors before recording shadows. Hide inherited 0 under non-enumerable own 0. Delete a pending index and force GC between steps. Never yield it twice or retain a dead cursor. |
| Serialization in host/structured_clone.rs and host/indexeddb/value.rs | HTML StructuredSerializeInternal visits enumerable own keys, checks current presence and Gets once. Preserve holes, cycles, identity and length. A getter deleting a later key suppresses its copy. Keep partial output rooted and check the IndexedDB controls below. |
| Object.fromEntries in natives_object/iteration.rs and natives_collections/construct.rs | Use AddEntriesFromIterable (§24.1.1.2) even for arrays. Test an overridden outer iterator, inherited pair at a hole, pair Gets before key coercion, mutation and throwing getters. Close on consumer failure and preserve the throw (§7.4.11). |
| Prototype visibility in host/named_property_exotic.rs, host/storage.rs, ops_element.rs and array_index.rs | Web IDL #dfn-named-property-visibility step 5.1 checks own indices and length at every applicable prototype. In an isolated bound VM, store "0" → "x" on localStorage, install an Array prototype with own 0 equal to 7 and require lookup 7 and no exposed storage key. Conversely, give a holey array document.body.children as prototype and require index 0 to return the first child. |

At the end of stages 2–3 the external access list must be empty. Keep the CI
ceiling at zero. Run the layout comparison in §5 alongside these stages.

### 4. Atomic switch

One PR replaces the representation, tracing, Define, Delete, length and
integrity together. Update object_kind.rs, globals_fundamentals.rs, shape_ops.rs,
array_index.rs, array_length.rs, gc/trace.rs and natives_object/integrity.rs.
Initialize %Array.prototype% as an empty Array inheriting Object.prototype.
Include constructors that change an existing object's kind. Route Array
index keys at the named define, upsert and reconfigure entry points. Keep
individual callers out of the site list, since fixed-name registrations do not
access Array storage. Retire ElementIntegrity shortcuts, indexed_descriptors
and remove_index_descriptor. Delete the old internal paths in this PR.
Require §1 invariants, §2 failure injection, §4 regression cases and §5 timings
on the selected layout. Warm caches across ordinary → Array and data → accessor
→ hole → inherited. Repeat with shaped and dictionary expandos.

## 4. Migration and regression matrix

| Sites | Route and checks |
| --- | --- |
| coerce.rs, natives_array.rs, natives_symbol.rs, natives_function.rs, natives_object/iteration.rs | Use logical length. Read once for apply and re-read at each iterator step. Preserve mutation during key conversion. Keep generic indices as u64 until dispatch. |
| natives_json/parse.rs and stringify.rs, including replacer arrays | Use logical length and ordered Get including inherited and hidden indices. Reviver uses Delete or CreateDataProperty. A length-2 replacer with a hole then "x" selects x. Bound output as below. |
| host/indexeddb/value.rs, both key and storage paths | For keys snapshot length, check HasOwnProperty before Get and reject inherited holes (IndexedDB §7.4). Recheck after earlier getters. For storage inspect the cloned indices without rerunning source getters. Preserve [2] when 2 replaces NaN. |
| dispatch_objects.rs, dispatch_iter.rs, natives_object/prototype.rs and descriptor.rs | Route in, enumeration, propertyIsEnumerable and getOwnPropertyNames through the same presence and key operations. Sort 2 before 10. Preserve non-enumerable shadows without calling getters. |
| dispatch_objects.rs literal and append, dispatch_iter.rs spread, inner.rs, host/observer_common.rs and host/structured_clone.rs | Use rooted builders and charged capacity. Preserve holes and explicit undefined. Check empty and multi-element results under forced GC. |
| dispatch_ic.rs internal forwarding | Verify the private argument list is constructed by ../compiler/expr_member.rs and expr_class.rs and cannot be replaced by user code. Otherwise use the ordinary iterator path. |
| dispatch.rs DeleteElem, ops_element.rs, array_mutation.rs and array_length.rs | One Delete entry updates dense count. In take_end move only existing values inside the range, then Delete the tail before the final length Set. Shifting [1,2] with locked length leaves length 2, first value 2, index 1 absent and dense count 1 after rejection. |
| array_like.rs and natives_array.rs | Use charged builders for reserve, extend and copy. Holes advance logical length only. Slicing [,1,,] gives length 3 with only index 1 present. Keep Set, Has/Get and Delete in §23.1.3 order. |
| host/abort_statics.rs, host/websocket.rs, host/indexeddb/database.rs | Retain iterator override tests for signals, protocols and store names. Keep store-name conversion separate from array-key validation. |

### Output bounds

Never reserve from untrusted logical length. In natives_json/stringify.rs
check every append against ops.rs STRING_LEN_LIMIT (2^24 UTF-16 units),
including separators, quoting, escapes and indentation. Use checked arithmetic
and fallible reservation before writing. Test the boundary and one unit over.
JSON.stringify(Array(4294967295)) must fail within the output budget. A throwing
getter at 0 must win over any later output overflow. Use DENSE_ARRAY_LEN_LIMIT
only for physical dense allocation. Enforce argument limits at argument builders.

### Eight consumer checks and existing tests

For each of the five failures shared by 3265bada and f3b4dff5, start with [1],
define own 0 with its original value and all flags true, then assign 2.
Use a fresh array per probe. Also exercise deletion and recreation while legal.

- getOwnPropertyNames must yield 0 and length once each. isFrozen must be true
  after preventing extensions and locking index 0 and length. isSealed must be
  true with extensions prevented and index 0 non-configurable even if writable.
- For structured clone start with a function instead of 1. Copy 2 without
  DataCloneError. Making 0 non-enumerable must suppress it in for-in.
- Preserve the two IndexedDB paths in the table. For Object.fromEntries start
  with the pair ["x",1]. Replacing it by 2 throws TypeError and replacing it
  again by ["x",2] yields x equal to 2. Keep the stage 3 iterator checks.

In tests/tests_array_length.rs change 134217728 from RangeError to success with
zero backing growth. Keep invalid and overflowing lengths rejected.
In gc_charges_capacity_only_once_across_refill require zero charge for Resize(64).
Populate 64 real slots, truncate and refill within retained capacity to test
the single charge for physical growth. Replace the
index 3 physical-slot and four-slot charge assumptions with logical length 4,
own value, actual capacity charge and survival of the popped RHS. Replace named
counter assertions with ownership and reachability. Keep the blocked shrink
case with deleted higher entries and pending read-only lock. In tests/tests_collections.rs,
tests/tests_event_object.rs and natives_collections/iteration.rs inspect logical
length, own entries and liveness through the API. Remove direct destructuring.

## 5. Layout and performance gates

Before stage 4 send PM one table comparing an ordered tree and a sorted vector
on identical release builds and inputs. Compare size per object, random sparse
insert/delete, dense read/overwrite/append, GC, pool growth and peak freeze
memory at two sizes. Record capacity versus present entries for distant indices.
Use the results to select a fallibly reservable layout before the switch review.

A dense overwrite needs only a present default slot. For whole-array moves
require occupied dense count equal to logical length. Total presence including
descriptors is insufficient. A setter at 0 throwing 7 must interrupt fill.
For creation or holes check Array.prototype and Object.prototype on every attempt,
including identity, expected kind, absence of indexed names and virtual indices,
and termination at null. Check extensibility and length writability before append.
Fall back for dictionaries, unknown hosts, proxies or
changed links. Avoid decimal conversion and linear scans. Recheck after script.
Limit range closures to overwrites. Keep push's element Sets and final length
Set. Compare optimized and forced scalar behavior with a prototype setter,
changed prototype, deleted and refilled hole, locked length and reentrant getter.

Alternate five release runs per revision against 39573594. Use fresh VMs,
exclude setup, check equal results and require zero new interned strings in
the timed region. Report raw times and each median ratio. Each must be ≤1.2.

| Series | Work per run |
| --- | --- |
| Append | 100,000 assignments to a[a.length] from empty |
| Push cold | 100,000 pushes from empty without pre-interning |
| Push warm | Same pushes with names 0 through 99999 pre-interned |
| Shift | 100,000 push/shift pairs starting at length 1,000 |
