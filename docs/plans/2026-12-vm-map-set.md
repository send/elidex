# Map and Set · slice 7a

Base 731201145. T3, #11-vm-map-set-collections. Derivation from docs/plans/2026-07-vm-p4-slice-plan.md §5 row 7a and design invariants I-7 through I-9. No runtime measurements yet. Recheck every probe on its immediate parent and label existing passes as controls.

## Representation and strong tracing (b)

Introduce a branded collection variant in vm/object_kind.rs. A property table cannot hold arbitrary object keys independently of expando properties or track insertion positions across deletion and reinsertion. Use one shared ordered store for the two brands. A hash index maps a canonical typed key to a sequence number. A BTreeMap ordered by that number owns the live entries. Set carries only an element, Map a key and value. Mutations update both indexes together. Delete and clear release references immediately. Never reset the sequence on clear. Check increment before mutating and route exhaustion through the VM resource limit. Test index consistency, churn with bounded live storage, and the exhaustion path with a test seed.

Canonicalize -0 to +0 before storing and looking up. Collapse NaN payloads in the hash key only. Keep stored Map values unchanged. Keep number, BigInt, string, symbol and object domains separate. vm/value.rs PartialEq rejects NaN equality. vm/pools.rs interns BigInts by value. Use the WTF-16 interned identity from vm/pools.rs, never the lossy UTF-8 display string. Object keys use the existing ObjectId, kept live by the mark arm. Test distinct lone surrogates and distinct objects with equal properties. See ECMA-262 §§24.5.1, 24.1.3.11 and 24.2.4.1.

Add the exhaustive strong mark arm in vm/gc/trace.rs with the variant. Test internally with the collection as sole root for a Map object key, a distinct Map object value and a Set object element. Arm force_gc_before_next_alloc, allocate, assert consumption, verify each object by its own sentinel. Delete and clear controls check release. Test at the Rust level before exposing constructors. Land b and a.1 together so every production variant has a constructor. Keep the Rust reachability tests independent of the JS method tests.

## Basic methods and traversal (a)

1. Depends on b. Install both globals, new-only constructors, prototypes, size accessors, brands, species, tags, and non-enumerable methods. Map set/get, Set add, both has/delete/clear. Check return identity, misses versus stored undefined, prototype and wrong receivers, duplicate NaN, distinct objects, equal BigInts, and zero sign on retrieval of a stored value. Empty, undefined and null construction skip adder access. Until c, explicitly reject unsupported iterable construction. Do not silently discard input.
2. Depends on 1. Live traversal for keys, values, entries and forEach. A collection iterator needs a traced owner, a projection and a sequence position independent of array length. Follow vm/globals_fundamentals.rs and vm/gc/trace.rs iterator conventions. Seek the next live sequence, advance before allocating a pair or running a callback, drop owner permanently on exhaustion. Root owner and arguments across calls. Never hold a Rust store borrow across page code. Test both brands for overwrite in place, deletion before visit, delete/reinsert, clear plus append, append after done, callback thisArg and argument order, exceptions and reentrancy. Check Object.is on iterated zero, alias identity of Map iterator and entries, Set keys and values and iterator, fresh pairs, and GC with only the iterator rooted.

## Constructor drains (c)

Depends on a.1 and Pb → Pa. Fetch the adder once before GetIterator. Map uses §24.1.1.2 AddEntriesFromIterable with observable 0 then 1 reads. Set uses its own §24.2.2.1 loop. Reuse Pa completion-aware close, preserving an original throw under §7.4.11 steps 5–6. Exercise both real adders on successful input, custom adders and getters, invalid Map entry and throwing Set adder with a throwing return method. Assert close count and winning error. Check iterator-step failures separately. Route 9c Object.fromEntries and 7b drain dependencies to c. Use custom iterables to avoid a dependency on a.2.

## Landing order and remaining operations

Each row is a PR. All rows inherit T3. The first two can land before Pa. In both PR descriptions state that iterable arguments such as `new Map([[k,v]])` and `new Set([v])` throw until c follows. Check the temporary rejection explicitly and replace that test in c. No forwarding constructor may silently return an empty collection on nonempty input.

| PR | Depends on | Delivery and distinguishing checks |
|---|---|---|
| b + a.1 | Existing native construct mode and mark traversal | Storage, strong tracing, globals, empty construction and basic methods. Run the b and a.1 tests separately. |
| a.2 | a.1 | Live iterators and forEach. Run the mutation, tracing and cost checks below. |
| c | a.1, Pb → Pa. Schedule after a.2 | Map entry and Set value drains, close precedence, successful construction from the other collection's iterator. |
| d | a.1 | ECMA-262 §§24.1.3.7–8 getOrInsert and getOrInsertComputed. Stored undefined counts as present. Validate callback even on hit, pass canonical zero on miss, propagate throws. Recheck after callback and update its insertion in place without adding a second key. |
| e | a.1, Pa and shared GroupBy | §24.1.2.1 Map.groupBy. Coordinate with 9c Object.groupBy. Whichever lands first owns the shared GroupBy with a key mode. Use collection keys, the intrinsic Map and fresh group arrays. Check distinct objects, order of first occurrence, callback index, abrupt close and a replaced public set method. |
| f | a.2 | §§24.2.1.2, 24.2.4.5, .9, .15–16. GetSetRecord and difference, intersection, symmetricDifference, union. Read size, has, keys in order, test invalid size and non-callables. Exercise both size branches with observable has and keys, equal sizes, mutated receivers and repeated keys. Check resulting order and fresh intrinsic Set identity. |
| g | f, Pa | §§24.2.4.10–12 isDisjointFrom, isSubsetOf, isSupersetOf. Check size shortcuts after record creation, live has calls and early termination of keys. When closing on a normal early result a throwing return wins. |

The basic constructor uses NativeContext construct mode and new target (vm/interpreter.rs). Resolve the prototype from the actual new target with the corresponding intrinsic fallback. Check a non-object prototype, throwing prototype access and alternate new target with the VM construct entry if script subclass support is unavailable. Keep the intrinsic prototype roots independent of replaced globals. Assert the brand check fails on the unbranded prototype itself. Verify method lengths and descriptors, species receiver identity, constructor links and tags for both brands.

Use §24.1.5.1 CreateMapIterator and §24.2.6.1 CreateSetIterator with distinct iterator prototypes inheriting the VM iterator prototype, self-returning iterator method, branded next and proper tags. Array iterators track an integer offset into an array-like object. Collection traversal instead needs a stable position across clear and deletion, a projection and a retained collection brand. Share one variant across both iterator types and reject cross-brand next calls. Test an iterator surviving collection when the original variable is cleared. Check the placement of forced GC before pair allocation and during callback reentry as for b.

### Cost check for a.2

In a release build measure both brands with 50,000 and 100,000 distinct integer keys. Record the median of five warmed runs for insertion, full live traversal and deletion separately, plus a clear and refill while a cursor remains open. Use the same machine and build, excluding setup and output. Require exactly n visits and the expected checksum, zero live entries in both indexes after deletion, and visibility of the refill until exhaustion. Report elapsed time and doubling ratios for each phase. Investigate ratios approaching four before landing. A cursor seeks the next sequence by BTreeMap range, O(log n) per visit. Repeated scans from the beginning or retained deleted entries fail acceptance. Compare allocation footprint and lookup time with the pre-change VM on an unrelated ordinary-object control to catch ObjectKind size or allocator regressions.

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
| ECMA-262 §7.4.11 | 5–6 | throw versus normal | Pa consumed by c, e, g | precedence | return getter and call |
