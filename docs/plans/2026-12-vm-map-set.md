# Map and Set · slice 7a

Base 731201145. T3, #11-vm-map-set-collections. Derivation from docs/plans/2026-07-vm-p4-slice-plan.md §5 row 7a and design invariants I-7 through I-9. No runtime measurements yet. Recheck every probe on its immediate parent and label existing passes as controls.

## Representation and strong tracing (b)

Introduce a branded collection variant in vm/object_kind.rs. A property table cannot hold arbitrary object keys independently of expando properties or track insertion positions across deletion and reinsertion. Use one shared ordered store for the two brands. A hash index maps a canonical typed key to a sequence number. A BTreeMap ordered by that number owns the live entries. Set carries only an element, Map a key and value. Mutations update both indexes together. Delete and clear release references immediately. Never reset the sequence on clear. Check increment before mutating and route exhaustion through the VM resource limit. Test index consistency, churn with bounded live storage, and the exhaustion path with a test seed.

Limit live entries to the dense array byte budget divided by the estimated size of both records per entry. Reject new keys above that limit with a catchable RangeError. Replacing an existing key remains possible at capacity. Test both direct insertion and growth during forEach.

Canonicalize -0 to +0 before storing and looking up. Collapse NaN payloads in the hash key only. Keep stored Map values unchanged. Keep number, BigInt, string, symbol and object domains separate. vm/value.rs PartialEq rejects NaN equality. vm/pools.rs interns BigInts by value. Use the WTF-16 interned identity from vm/pools.rs, never the lossy UTF-8 display string. Object keys use the existing ObjectId, kept live by the mark arm. Test distinct lone surrogates and distinct objects with equal properties. See ECMA-262 §§24.5.1, 24.1.3.11 and 24.2.4.1.

Add the exhaustive strong mark arm in vm/gc/trace.rs with the variant. Test internally with the collection as sole root for a Map object key, a distinct Map object value and a Set object element. Arm force_gc_before_next_alloc, allocate, assert consumption, verify each object by its own sentinel. Delete and clear controls check release. Test at the Rust level before exposing constructors. Land b and a.1 together so every production variant has a constructor. Keep the Rust reachability tests independent of the JS method tests.

## Basic methods and traversal (a)

1. Depends on b. Register both new-only constructors internally, prototypes, size accessors, brands, species, tags, and non-enumerable methods. Map set/get, Set add, both has/delete/clear. Check return identity, misses versus stored undefined, prototype and wrong receivers, duplicate NaN, distinct objects, equal BigInts, and zero sign on retrieval of a stored value. Empty, undefined and null construction skip adder access. Keep both bindings out of the public global until c. Exercise the intrinsic constructors through a test-only registration path.
2. Depends on 1. Live traversal for keys, values, entries and forEach. A collection iterator needs a traced owner, a projection and a sequence position independent of array length. Follow vm/globals_fundamentals.rs and vm/gc/trace.rs iterator conventions. Seek the next live sequence, advance before allocating a pair or running a callback, drop owner permanently on exhaustion. Root owner and arguments across calls. Never hold a Rust store borrow across page code. Test both brands for overwrite in place, deletion before visit, delete/reinsert, clear plus append, append after done, callback thisArg and argument order, exceptions and reentrancy. Check Object.is on iterated zero, alias identity of Map iterator and entries, Set keys and values and iterator, fresh pairs, and GC with only the iterator rooted.

## Constructor drains (c)

Depends on a.2 and the shared iterator drain (cf001538 after #1072). Use GetV with the original receiver and the appropriate primitive prototype even for numbers, booleans, symbols and BigInts (§§7.4.4, 7.3.10, 7.3.3). Test Number.prototype[Symbol.iterator] with new Set(1). Capture next once (§§7.4.2–3) via the captured-method path in ops.rs and root the iterator, input and step result. Replace next after the first call and require one getter hit and continued calls to the first method.

Fetch the adder once before GetIterator. Map uses §24.1.1.2 AddEntriesFromIterable with observable 0 then 1 reads. Set uses its own §24.2.2.1 loop. All c closes receive a throw. Preserve that exact exception while obtaining and calling return, discarding secondary JS exceptions (§7.4.11 steps 5–6). Do not close on next, done or value failure. Assert sentinel identity and the order and counts of getter, next, adder and return accesses. The Pa completion-aware close PR takes over these throw-only sites when it lands. When Pa lands, migrate these sites and rerun the close matrix under Pa. This replaces the earlier scheduling dependency. Exercise both real adders on successful input, custom adders and getters, invalid Map entry and throwing Set adder with a throwing return method. Assert close count and winning error. Check iterator-step failures separately. Route 9c Object.fromEntries and 7b drain dependencies to c. Use custom iterables to avoid a dependency on a.2.

## Landing order and remaining operations

Stack b + a.1, a.2 and c on successive branches. Hold all three until complete, then land in order with one code gate per PR. Only c publishes Map and Set, together, after basic methods, traversal and the iterable constructors all work. Before c, run the same feature-detecting page with local polyfills in ordinary builds and with intrinsic registration in the test harness. Require fallback on the first two public builds and native success after c, including new Map([[1,2]]).get(1), new Set([1]).has(1), forEach and for-of. Expose d through g separately after c.

| PR | Depends on | Delivery and distinguishing checks |
|---|---|---|
| Iterator prototype | DOM generic array A (dom-array-generic-read) | Separate prerequisite for a.2. Create and trace the shared iterator prototype and reparent Array and String iterators. |
| b + a.1 | Existing native construct mode and mark traversal | Storage, strong tracing, engine structured clone, internal registration, empty construction and basic methods. Run the b and a.1 tests separately. |
| a.2 | a.1, iterator prototype | Live iterators and forEach. Run the mutation, tracing and cost checks below. |
| c | a.2, captured-next drain | Publish both bindings with Map entry and Set value drains, close precedence, successful construction from the other collection's iterator. |
| d | c | ECMA-262 §§24.1.3.7–8 getOrInsert and getOrInsertComputed. Stored undefined counts as present. Validate callback even on hit, pass canonical zero on miss, propagate throws. Recheck after callback and update its insertion in place without adding a second key. |
| e | c, Pa and shared GroupBy | §24.1.2.1 Map.groupBy. Coordinate with 9c Object.groupBy. Whichever lands first owns the shared GroupBy with a key mode. Use collection keys, the intrinsic Map and fresh group arrays. Check distinct objects, order of first occurrence, callback index, abrupt close and a replaced public set method. |
| f | c | §§24.2.1.2, 24.2.4.5, .9, .15–16. GetSetRecord and difference, intersection, symmetricDifference, union. Read size, has, keys in order, test invalid size and non-callables. Exercise both size branches with observable has and keys, equal sizes, mutated receivers and repeated keys. Check resulting order and fresh intrinsic Set identity. |
| g | f, Pa | §§24.2.4.10–12 isDisjointFrom, isSubsetOf, isSupersetOf. Check size shortcuts after record creation, live has calls and early termination of keys. When closing on a normal early result a throwing return wins. |

The basic constructor uses NativeContext construct mode and new target (vm/interpreter.rs). Resolve the prototype from the actual new target with the corresponding intrinsic fallback. Check a non-object prototype, throwing prototype access and alternate new target with the VM construct entry if script subclass support is unavailable. Keep the intrinsic prototype roots independent of replaced globals. Assert the brand check fails on the unbranded prototype itself. Verify method lengths and descriptors, species receiver identity, constructor links and tags for both brands.

Use §24.1.5.1 CreateMapIterator and §24.2.6.1 CreateSetIterator with distinct iterator prototypes inheriting the VM iterator prototype, self-returning iterator method, branded next and proper tags. Array iterators track an integer offset into an array-like object. Collection traversal instead needs a stable position across clear and deletion, a projection and a retained collection brand. Share one variant across both iterator types and reject cross-brand next calls. Test an iterator surviving collection when the original variable is cleared. Check the placement of forced GC before pair allocation and during callback reentry as for b.

### Cross-cutting acceptance by PR

- Generator inheritance. Each generator instance uses its function’s current prototype with %GeneratorPrototype% as fallback. The default chain reaches the shared iterator method through g.prototype and %GeneratorPrototype% (ECMA-262 §§15.5.4 and 27.8.1).

- Iterator prototype. Create %Iterator.prototype% in globals_fundamentals.rs, initialize its VmInner field in init.rs and mark it in gc/collect.rs. Move the self-returning @@iterator to this parent (§27.1.3.3.18). Verify Array and String iterator prototypes inherit it and lack their own method. In a.2 add Map and Set to that check (§§24.1.5.2, 24.2.6.2). All four have distinct specialized prototypes and the same parent distinct from Object.prototype. Call the aliases and check their outputs as well as identity.
- b + a.1. In host/structured_clone.rs classify both brands explicitly. Snapshot live entries shallowly in sequence order, root the snapshot, memoize a fresh empty destination of that brand before recursion and fill its slots directly. Skip expandos and public adders. Verify cycles, shared object keys and a throwing child. Add the case where a nested getter mutates the original collection while the snapshot stays unchanged when #11-structured-clone-accessor-get closes. In a.2 reject collection iterators as unclonable. Run engine tests for both changes (HTML §§2.7.4 steps 16–17 and 27–28, 2.7.7 steps 18–19). JSON should see only enumerable expandos.
- b + a.1. Separate tags for undefined, null, Boolean and every other key type. Exclude internal Empty. Mix two NaN payloads, 1 and 1n, equal dynamically built strings and distinct same-description symbols. Use std::collections::HashMap with randomized RandomState for page input.
- a.2. Native calls normally suppress GC. Invoke helpers directly from Rust with GC enabled and assert the forced flag is consumed immediately at pair creation and in callback reentry. Clear the collection, collect and inspect rooted argument sentinels. Retain only an iterator and check unvisited objects, including owner survival after the last yield. After next reports done, require owner collection and permanent exhaustion even after ID reuse.
- d. Prove the method exists by a successful call before checking invalid callbacks on an existing key. f. Log the size getter before expecting a size error. With receiver [1], have keys() add 2 and yield 3 to get [1,2,3]. Instead add 2 in the first next() and yield 3 to get [1,3]. Yield 2 in that latter case to require [1], checking live membership separately from copy timing (§24.2.4.15 steps 4–7). g. Check absent and null return and reject a primitive return result on normal close (§7.4.11 step 7).
- At each parent recheck the four oversized files. Keep the single ObjectKind enum in object_kind.rs and VmInner declaration in mod.rs, with new state and operations in separate modules. Keep gc/trace.rs exhaustive, factoring collection traversal into its own helper. Isolate the related prototype roots in gc/collect.rs without splitting the collection cycle. Reconcile the shared iterator changes with the landed DOM parent before editing.

### Cost check for a.2

In a release build measure both brands with 50,000 and 100,000 distinct integer keys. Record the median of five warmed runs for insertion, full live traversal and deletion separately, plus a clear and refill while a cursor remains open. Use the same machine and build, excluding setup and output. Require exactly n visits and the expected checksum, zero live entries in both indexes after deletion, and visibility of the refill until exhaustion. Report elapsed time and doubling ratios for each phase. Investigate ratios approaching four before landing. A cursor seeks the next sequence by BTreeMap range, O(log n) per visit. Repeated scans from the beginning or retained deleted entries fail acceptance. Record hash capacity after growth, after deleting until len == 16 and after clear. Release the empty index and test a shrink threshold when capacity exceeds four times live size above a floor of 256. Measure GC pauses for a large numeric Map with short-lived JS allocations. Compare allocation footprint and lookup time with the pre-change VM on an unrelated ordinary-object control to catch ObjectKind size or allocator regressions.

### Ownership and evidence

WeakMap and WeakSet belong to slice 7b. WeakRef is absent at this base and intentionally unslotted with FinalizationRegistry pending a separate GC observability design.

Read ECMA-262 [Map](https://tc39.es/ecma262/#sec-map-objects), [Set](https://tc39.es/ecma262/#sec-set-objects), [key canonicalization](https://tc39.es/ecma262/#sec-canonicalizekeyedcollectionkey) and [IteratorClose](https://tc39.es/ecma262/#sec-iteratorclose) through webref. Recheck the named algorithms at each implementation parent. Use VM unit tests in both default and engine builds. Include gc/trace.rs, object_kind.rs, the native registration and iterator paths in the review scope. Keep collection state inside the VM object and release borrows before callbacks. No host-side mirror or new crate dependency.

## §5. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §24.1.1.1 | 1–7 | call, empty, iterable | a.1, c | all | new target, set getter |
| ECMA-262 §24.1.1.2 | 1–2 | entry, abrupt close | c | all | iterator, entry getters, adder |
| ECMA-262 §24.1.2.1 | 1–4 | grouping, result | e | all | callback and inputs |
| ECMA-262 §24.1.2 | properties | prototype, species | a.1 | .2–3 | species receiver |
| ECMA-262 §24.1.3 | methods | basic, traversal, insertion callbacks | a.1, a.2, d | .1–15 | receiver, keys, values, callbacks |
| ECMA-262 §24.1.4 | internal slots | strong records | b | all | object references |
| ECMA-262 §24.1.5 | iterator | projection, next, done | a.2 | all | receiver and mutations |
| ECMA-262 §24.2.1 | abstract operations | set data and set record | b, f | all | size, has, keys |
| ECMA-262 §24.2.2.1 | 1–8 | call, empty, iterable | a.1, c | all | new target, add getter, iterator |
| ECMA-262 §24.2.3 | properties | prototype, species | a.1 | all | species receiver |
| ECMA-262 §24.2.4 | methods | basic, traversal, operations, predicates | a.1, a.2, f, g | .1–19 | receiver, values, callbacks, set-like operand |
| ECMA-262 §24.2.5 | internal slots | strong elements | b | all | object references |
| ECMA-262 §24.2.6 | iterator | projection, next, done | a.2 | all | receiver and mutations |
| ECMA-262 §24.5.1 | 1–2 | negative zero, other | b | all | keys and elements |
| ECMA-262 §7.4.11 | 5–7 | throw versus normal | c throw-only, Pa for e and g | precedence | return getter and call |
| HTML §2.7.4 | 16–17, 27–28 | snapshot, recursive serialization | b, a.2 | collections | nested getters |
| HTML §2.7.7 | 18–19 | memoized reconstruction | b | collections | cloned graph |
| ECMA-262 §27.1.3.3.18 | 1 | inherited self-return | iterator prototype | all | iterator receiver |
