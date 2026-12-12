# Linear text copying in Node.normalize()

One performance change for `#11-normalize-text-merge-quadratic-copy` (PM 1736, 1801, 1802). Base `ccb1b11b`. Preserve the synchronous per-sibling mutation sequence. The existing Range consumer and observer delivery code stay in place.

## §1. Evidence and budget

In `crates/dom/elidex-dom-api/src/node_methods/core.rs`, `Normalize::normalize_entity` clones the growing survivor, counts its UTF-16 units, pushes another payload and calls `EcsDom::set_text_data`, which counts again. For isolated units, the DomString method `push` also reconstructs the prefix. With N one-unit siblings, even the first clone alone copies 1 + … + (N − 1) units. Removing only that clone leaves repeated scans.

Measured on 2026-12-12 at the base with rustc 1.99.1, debug tests. The temporary normalize_merge_probe reused the thread-local allocator in `crates/dom/elidex-dom-api/tests/text_content_allocations.rs`. Run `cargo test -j 2 -p elidex-dom-api --all-features --test text_content_allocations normalize_merge_probe -- --nocapture --test-threads=1` after adding the fixture below. Count requested bytes immediately around Normalize.invoke, excluding setup, output and validation. The fixture has one div, N direct Text children, an ordinary SessionCore, no dispatcher and no observer. Check that only the first entity remains and compare every unit after measurement.

| First payload / remaining siblings | N=128 | 256 | 512 | 1024 | 2048 | last doubling |
|---|---:|---:|---:|---:|---:|---:|
| x / x | 35192 | 119608 | 435896 | 1658296 | 6462392 | 3.90× |
| D800 / x | 51824 | 185648 | 699056 | 2708912 | 10660784 | 3.94× |
| x / empty | 10669 | 21421 | 42925 | 85933 | 171949 | 2.00× |

Promote the fixture to a permanent regression in that test binary. Before implementation demonstrate failure for both nonempty series. Also test alternating D83D and DE00 nodes, including every intermediate isolated high half. Require each series independently to satisfy `bytes(2N) * 2 <= bytes(N) * 5` for N=512 and 1024, allowing 2.5× for doubling near a 2× trend. Keep the empty control and report actual bytes. No timing assertion. Add a counted input iterator test in the string layer and a structural check of all loops below. Allocation alone cannot detect repeated length scans.

The bound is O(U + N) work and temporary storage for constructing and publishing payloads of U units and N nodes. Structural sibling index walks, live-range registry walks, and synchronous consumers such as textarea and option reconciliation have their own costs. No claim about end-to-end elapsed time or the strict parser.

## §2. Preserve each visible prefix

[DOM §4.4 normalize](https://dom.spec.whatwg.org/#dom-node-normalize) visits exclusive Text in tree order. The current steps are 1–10, with a replacement for each nonempty follower before its removal. Verify with `.claude/tools/webref body dom dom-node-normalize`. Update the obsolete step numbers in the touched loop. An eager final write would expose future data to `FormControlReconciler` on TextChange and Remove. Repeatedly converting an increasingly long vector into owned strings merely moves the quadratic cost. Canonical scalar and unpaired storage can alternate at every cut.

### Collect once, publish in order

1. Keep the existing direct-child traversal and recursion. In node_methods/core.rs identify a maximal consecutive run of NodeKind::Text siblings via get_next_sibling. Save the first outside sibling. CDATASection, Comment and elements end a run. Never cross a shadow or template boundary. Keep ordinary element and fragment recursion. Preserve the existing missing-component fallback to empty. Remove leading empties in order. Retain the first nonempty Text. Avoid preparing payloads for singleton survivors and all-empty runs. Use lookahead for another nonempty Text, without revisiting any growing prefix.
2. With short shared component borrows collect the survivor and nonempty followers' units once in order into one vector. Record cumulative ends from vector length and the ordered entities including empty removals. An empty follower advances no cut. No component borrow spans a write or dispatch. This is local scratch for one run. MutationDispatcher::dispatch forbids nested mutation primitives. The installed consumers may update derived state but cannot edit the input run. Keep the original payloads of detached followers.
3. For each nonempty follower read its current index immediately before the write. Supply exactly the prefix through this follower to set_text_data. Preserve its version change and TextChange, then fire_normalize_merge with the previous cumulative UTF-16 length, parent and live index, then remove_child and retain the existing version update. Empty nodes use the current removal path only. Do not cache initial indices across removals. Keep L3's range/live.rs migration and remove adjustment unchanged. After the run resume at the saved outside sibling.
4. Use an ordinary final DomString for the last nonempty append, created once from the complete units. Even when empty removals follow, no scratch allocation should stay attached to the surviving node. When there is just one append skip intermediate views. The final length scan and final conversion are each bounded by U.

### A bounded string view for intermediate writes

In `crates/core/elidex-plugin/src/dom_string.rs` add one generic constructor `DomString::prefixes` (NEW) for an owned vector of units and strictly increasing positive intermediate cut positions. Validate all bounds and ordering before publication. Return exact values for those cuts followed by the complete ordinary value. Keep node identity and traversal in dom-api. Do not add an ECS component, world cache, VM dependency or alternate getter. Use the existing set_text_data chokepoint unchanged.

- Use a private shared immutable backing for intermediate prefixes only. A private Storage variant can hold an Arc to the backing and a cut index. Store the units only once for intermediate views. Keep cuts and byte ends in the backing to avoid enlarging every DOM string. No lifetime extension via unsafe code. Preserve Send + Sync. Verify the size against the current String / Vec payload enum on the test target.
- Keep exact units and build the UTF-8 representation of the maximal well-formed leading span once. Walk char::decode_utf16 and the sorted cuts together, accumulating char.len_utf16() and UTF-8 byte ends. A cut exactly at a scalar boundary gets a valid byte end. A cut inside a pair gets none, while the following cut after its low half can be scalar. At the first actual decoding error all later cuts are non-scalar. Include the end before the error if requested. Do not decode individual prefixes from the beginning. For example, the cuts after A, D83D, DE00 and B in that order produce UTF-8 ends 1, absent, 5 and 6. The final ordinary value may use a single additional full pass.
- Expose a private borrowed view of either scalar str or unpaired units limited to the cut. Use it for as_scalar, to_scalar, units, lowercase, whitespace operations, comparison and hashing. Prefix len uses the recorded unit end in constant time. Replace derived representation equality with value equality using canonical visible views. Keep scalar hashing identical to str and the existing unpaired hash discriminator. Debug must never print unpublished suffixes. Cloning an intermediate view can share immutable data. Editing a view by push or replace must detach using only visible units. Retain the normal scalar fast path for ordinary values. No suffix can surface even in a retained snapshot after later appends.
- Test every cut against DomString::from_units on the independent slice, including ASCII, multibyte scalar, repeated pair boundaries, high-high-low, an initial low half, a permanent error after valid text and empty input. Check equality both ways, hash, length, scalar borrowing, tokens, Debug, clone and mutation isolation, invalid cuts and ordinary final storage. Count input visits in the linear scanner, including alternating pair halves. Keep a single forward iterator without prefix rescans. Review the existing consumers of the private Storage enum exhaustively.

### Observer boundary under PM 1802

[DOM §4.10 replace data](https://dom.spec.whatwg.org/#concept-cd-replace) step 4 queues characterData with the pre-append data. [DOM §4.2.3 remove](https://dom.spec.whatwg.org/#concept-node-remove) step 16 queues childList when unsuppressed. At this base Normalize.invoke ignores its session. TextChange and NormalizeMerge reach ECS consumers, but neither creates script observer records. Pin this known gap under `#11-normalize-mutation-records` in a named VM test observing childList, subtree, characterData and characterDataOldValue. Set up before observing. For A, B, C expect an empty takeRecords today. Document the replacement oracle in that test: characterData(A), removal of B, characterData(AB), removal of C, with both characterData targets the survivor and both childList old values null. Verify the observer is active with a subsequent independent data edit and its exact old value ABC. Keep this gap distinct from the internal event trace.

The future capture point is just before each set_text_data, while the survivor still holds exactly the previous prefix and the follower remains attached. A future observer-aware producer must query interested registrations including ancestors, subtree and transient observers per [DOM §4.3.2](https://dom.spec.whatwg.org/#queue-a-mutation-record) before requesting an old value. No interested observer means no record or snapshot. Only observers requesting old data need a snapshot. Share one pre-write snapshot among them and mask it for the others. The first ordinary payload can be copied once. Subsequent intermediate views can be cloned in constant time, or materialized only for actual recipients. Capture removal siblings before detach. The existing VM drain after the handler cannot by itself prevent eager snapshot costs. Leave the interest plumbing and delivery to that slot. This change creates no MutationRecord and never clones a prefix for an unobserved hypothetical record.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| DOM §4.4 Interface Node | normalize 1 | empty before, between or after | Normalize::normalize_entity | yes | yes |
| DOM §4.4 Interface Node | normalize 2–3 | first survivor or non-Text boundary | sibling walk | yes | yes |
| DOM §4.4 Interface Node | normalize 4–5 | scalar and isolated cuts | set_text_data | yes | yes |
| DOM §4.4 Interface Node | normalize 6–7 | follower start and end | fire_normalize_merge | yes | yes |
| DOM §4.4 Interface Node | normalize 8–9 | parent equality | LiveRangeBridge | yes | yes |
| DOM §4.4 Interface Node | normalize 10 | detach after migration | remove_child | yes | yes |
| DOM §4.10 Interface CharacterData | replace data 4–7 | append and known missing observer notification | TextChange | no | yes |
| DOM §4.2.3 Mutation algorithms | remove 3, 7, 16 | live adjustment, detach, known notification gap | remove_child | no | yes |
| DOM §4.3.2 Queuing a mutation record | interested observers | existing silence and positive control | VM takeRecords | no | yes |

### §3.1 User-input touch audit

Script controls tree shape, lengths, isolated units and observers through Node.prototype.normalize. No new native, opcode, script-visible API or observer behavior. One algorithm and one cost defect. The event sequence is a preservation constraint. No edits to the independent Range or observer algorithms.

## §4. Acceptance

- In `crates/dom/elidex-dom-api/src/node_methods/tests/normalize_text.rs` test leading, interleaved and trailing empty Text, all-empty, singletons, recursive boundaries, Comment and CDATASection. Verify the first nonempty entity, surviving order and detached data. Keep the current empty-removal behavior. Leave `#11-normalize-empty-text-boundary-migration` for separate reconciliation with the current spec.
- Use LiveRangeRegistry::new_pair and install a test dispatcher that holds the registry and bridge. Record endpoints after each bridge call in a shared test trace, releasing the registry lock before the next event. At TextChange and NormalizeMerge inspect the survivor's prefix and the still-attached follower. After migration and before each removal verify both endpoints, including parent equality. With A, D83D, DE00, B at index zero onward, successive old lengths are 1, 2, 3 and each follower has current index 1. After each Remove, verify later parent offsets decrement once, migrated endpoints stay on the survivor, and the removed entity no longer has a parent. Include an outside sibling to test the untouched boundary. Empty removals produce no merge event.
- In `crates/script/elidex-js/src/vm/tests/tests_normalize.rs` cover retained wrappers, exact partial ranges, the observer gap and positive control. Exercise a clean textarea and an option label through the normal dispatcher. Keep the existing adjacent_text_joins_surrogate_halves_before_and_after_normalize control.
- Run the allocation test before and after the change with one test thread. Run plugin string tests, DOM normalize and Range tests, VM integration and form controls, then the standard local checks and independent implementation gate. Report the new ratios and event trace. No changes to strict parser append costs or form-control selection offsets.
