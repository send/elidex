# C2 — a held collection, TreeWalker and 2D context keep working in the next turn

Umbrella: `docs/plans/2026-12-vm-unbind-held-object-state.md` (U), child C2 (U§5). Slot `#11-unbind-clears-held-object-state`, Owner VM P4.
Base: this branch at `6ffad1094`, which contains the two PRs C2 stands on: PR-0a (`9b09d1a4b`, branch `vm-teardown-guard`; gives `release_document_state`) and C1 (`67bee34c2`, branch `vm-world-binding`; gives the refusal of a second World at bind). Every code claim was read there.

**Status: accepted (PM 3607), in work.** Order PR-0a (#1363) → C1 (#1369) → C2, and C2 lands before the ownership stage O (user, 2026-12-26, PM 3657); C3 and C4 stay after O. So C2 rests on C1's refusal alone, and §1.6 lists in one place what that
does not cover and what O looks at again.

Marks: **[read]** the code was read; **[grep]** a search decided it; **[predicted]** nothing was built or run. No cargo command was run for this plan. Paths without a crate are under `crates/script/elidex-js/src/vm/`.

## §0. Scope

`Vm::unbind` runs after every script batch and empties the rows behind objects that the page still holds. C2 moves three of these drops to the end of the document:

| Drop in `Vm::unbind` (`lifecycle.rs`) | Object | Today in the next turn **[read]** |
|---|---|---|
| `live_collection_states.clear()` | every `NodeList` / `HTMLCollection` | `length` 0, no items, no error |
| `tree_walker_states.clear()`, `tree_walker_instances.clear()` | `TreeWalker` | every member throws `TypeError` "detached" |
| `wrapper_store.retain(…)` without the two 2D kinds | `CanvasRenderingContext2D`, `OffscreenCanvasRenderingContext2D` | every member throws `TypeError` "Illegal invocation"; `getContext('2d')` returns a new object |

**Out**: Range, NodeIterator, Selection, observers (C4); `DataTransfer`, touch (C3); `Attr` across turns (PM 1863); identity of getter wrappers (`#11-cross-batch-wrapper-identity`); any unbound outcome; the receiver check (`#11-vm-host-receiver-brand-check-unification`).

### Lens

| Principle | Which way it decides |
|---|---|
| Specification first | A static collection has fixed members, a live one is a view of the tree, a walker has its *current*, a canvas has its *rendering context*. None of them has a turn in its text. Decides **that** the rows are kept |
| ECS-native first | The tree changes between turns and only its version is read; the collection does not subscribe to anything. Against an "invalidate at bind" step |
| Side-store → component | The kept values are per-VM handles (`ObjectId`) or sit behind one, so exception (a) holds: they stay per-VM until B1. No component |
| One issue, one way | One release place (`release_document_state`), two functions that read collection rows, `with_collection` and `options_list` (§1.3). Against a gate written at each read |
| Security by structure | C1's refusal, not a comment, keeps entity bits from meaning something in another World |
| Layering mandate | How much memory a collection holds is known in `elidex-dom-api`; the VM only charges it (table below) |
| Concurrency by phases | The end of a bracket is the one point in a turn where nothing runs, so a collection may start there (§1.4) |

No row favours clearing at each turn.

**Who does what**

| Responsibility | Layer |
|---|---|
| matching, refresh, version check of a collection | `elidex-dom-api`, unchanged |
| how many bytes a collection owns: `LiveCollection::retained_bytes` (NEW) | `elidex-dom-api` |
| how many bytes a string owns: `DomString::heap_bytes` (NEW), its storage is private | `elidex-plugin` |
| walker steps | `elidex-dom-api`, unchanged |
| bitmap and drawing state | `Canvas2dContext` component, `elidex-web-canvas`, unchanged |
| when a row ends, the bound and released checks, the charge, when a collection starts | the VM |

## §1. Mechanism

### 1.1 Where the rows are released

`release_document_state` gets, in its unconditional part, the three `clear()` calls. "Unconditional" matters: the engine's `Drop` can reach the release on an unbound VM **[read]**. The matching lines leave `Vm::unbind`, and its retain gains the two 2D kinds. Nothing is added at bind.

**Rows and registrations of the same objects go together.** The last `wrapper_store.retain` of the release, which drops `StyleSheet` and `RootRuleList`, also drops the two 2D kinds and the eight collection kinds: `OptionsCollection`, `FormControlsCollection`, `MapAreas`, `TableRows`, `TableBodies`,
`TableSectionRows`, `TableRowCells`, `DatalistOptions`. Without that, `select.options` read after the release, but before the bracket's `unbind`, would return the registered object whose row is gone. With it, a held object throws, and a read through a wrapper made after the release builds a new object with a row. The release drops the registrations of the node wrappers too, so a held `select` or `document` itself fails its receiver check ("Illegal invocation") until a new wrapper is made. This is U§1 "Released": the row lookup is the check, and a missing row throws.

### 1.2 Question 1 — every `WrapperKind`

The enum has 34 kinds: 3 primaries (`Node`, `CharacterDataNode`, `ClosedWorker`), 31 secondaries (counted 2026-12-25 with `awk` over the enum body in `wrapper_intern.rs`).

The rule is U§4's: **keep a secondary when an algorithm reads its registration to decide what a held object contains or does**. If the registration is only used to hand out the same object again, dropping it costs identity, not function.
Readers were found with `/usr/bin/grep -rn 'get_wrapper(\|remove_wrapper_keyed\|wrapper_store' .` in the `vm` directory, tests left out **[grep]**; every hit is named below or is GC, `intern_wrapper`, or the primary accessors.

| Kind | Now | C2 | Reason |
|---|---|---|---|
| `Canvas2dContext` | dropped | **kept** | `require_2d_context` compares the registration with the receiver |
| `OffscreenCanvas2dContext` | dropped | **kept** | same check, second caller |
| `StyleSheet` | kept | kept | already until the document ends; also dropped at bind when the session's CSSOM identity changes (`HostData::bind`) |
| `RootRuleList` | kept | kept | as `StyleSheet` |
| `CssStyleRule` | kept (rule-id subkey) | kept | `discard_unobserved` reads it to decide if a detached rule is still observed |
| `RuleStyle` | kept (rule-id subkey) | kept | same reader |
| `ChildRuleList` | kept (rule-id subkey) | kept | same reader |
| `MediaList` | kept (rule-id subkey) | kept | same reader |
| `ServiceWorkerRegistration` | kept | kept | read in `gc/collect.rs` and `host/service_worker/deliver.rs` |
| `ServiceWorker` | kept | kept | as above |
| `Attr` | dropped | dropped | **the rule says keep**: the freeze in `host/element_attrs.rs` and `host/attr_proto.rs` reads it, and so does `setNamedItem` in `host/named_node_map.rs` ("oldAttr is attr"). Not kept by PM 1863; receiver `#11-dom-api-attr-entity-model-unification`, one ignored test (T14) |
| `SvgAnimatedString` | dropped | dropped | the object carries owner and source; only identity |
| `ClassList`, `Dataset`, `RelList`, `LinkRelList`, `LinkSizes`, `OutputHtmlFor` | dropped | dropped | one reason for the six: the object carries the element and attribute; only `intern_wrapper` reads the registration |
| `InlineStyle` | dropped | dropped | the object carries the element |
| `ValidityState` | dropped | dropped | the object carries the element; flags are computed at each read |
| `OptionsCollection`, `FormControlsCollection` | dropped | dropped | the content is the collection row, which C2 keeps; only identity |
| `MapAreas`, `TableRows`, `TableBodies`, `TableSectionRows`, `TableRowCells`, `DatalistOptions` | dropped | dropped | as the line above, for the six |
| `FileList` | dropped | dropped | `gc/trace.rs` marks the list through the input, and the getter hands it out again; a list held by the page is marked by itself and its data (`file_list_data`) is not cleared at unbind |
| `DataTransferItem` | dropped | dropped | the object carries parent and index; the parent's row is C3's |
| `Client` | dropped | dropped | exists only in a service worker's VM, which never unbinds (§1.5) |

So six kinds are already kept by the CSSOM work and two by the service worker work; C2 adds two. A held object of a "dropped, only identity" kind works in the next turn today; what is lost is `el.x === held`, which is `#11-cross-batch-wrapper-identity` (B1).

### 1.3 Question 2 — readers, gates, and rows whose entity or holder is gone

Three states of a read: **bound** (row there), **unbound** (outcome of today, fixed by C2 as "no panic, no state change"; the outcome itself belongs to L3's program), **released** (bound again after the document end: a missing row throws `TypeError`, PM 1894, U§1). The last two are **[VM-defined]**.
Today unbound and "row missing" are the same thing for collections, so the readers do not tell them apart. After C2 they must.

**Collections.** `git grep -n 'live_collection_states' -- crates/script/elidex-js/src` **[grep]** gives eight reads, two inserts, the GC prune, the clear, and one test; the rest are comments and the field itself. After C2 two functions read rows: `options_list` for the three option readers (root and filter only, below), and `with_collection` for all the others:

```rust
/// Unbound: `fallback`. Bound without a row (the document was released): TypeError. VM-defined.
pub(super) fn with_collection<R>(vm: &mut VmInner, id: ObjectId, fallback: R,
    f: impl FnOnce(&EcsDom, &StringPool, &mut LiveCollection) -> R) -> Result<R, VmError>
```

The string pool is passed for the named lookups, `collection_named_item` and the named read in `try_indexed_get`: they compare the key in place, without a copy per read. The accessor `dom_and_collection_states_if_bound` (`native_context.rs`), whose only caller this is, is deleted.

| Reader | Gate today **[read]** | After C2 |
|---|---|---|
| `with_collection` (`host/dom_collection.rs`): `length`, `item`, `@@iterator`, `forEach`; `prefix` in `host/legacy_own.rs` (own keys, `in`, supported names) | bound | unchanged when unbound |
| `collection_named_item` | bound | through `with_collection` |
| `try_indexed_get`, three reads; caller `try_host_property` in `ops_element.rs` | bound, in the caller | through `with_collection`; returns a `Result`. **A `NodeList` with a key that is not an index returns "nothing" before `with_collection`, as today**: a `NodeList` has no names, and otherwise a released list would throw for any property. The caller's raw-pointer borrow stays only for `NamedNodeMap` |
| `require_options_collection_receiver` (`host/html_options_collection.rs`): `add`, `remove`, `length =`, `selectedIndex` | **none** | through the options function below, after the object-kind check. An unbound non-options collection stays inert, as today, instead of "Illegal invocation" |
| `has_indexed_setter` (`host/legacy_own.rs`) | **none** | see below |
| `set_option` (`host/legacy_own.rs`) | **none** | see below |

**The last two.** `options[i] = x` and `Object.defineProperty(options, i, …)` ask `has_indexed_setter`, then `set_option`, then `invoke_dom_api`, which asserts that the VM is bound. Today the missing row answers "no setter" while unbound. **With the row kept and no gate, this path panics while unbound** **[read]**.
All three option readers ask one function, which says which case it is (an enum, not an `Option`) **[VM-defined]**:

| State | Receiver check of `add`, `remove`, `length =`, `selectedIndex` | `descriptor` (writable) | `try_set_index`, *[[Set]]* | `try_define`, *[[DefineOwnProperty]]* |
|---|---|---|---|---|
| not an `HtmlCollection` object (`NodeList`, `NamedNodeMap` and others) | "Illegal invocation", before the question | no | goes on to `supports_key`; a released `NodeList` throws there, through `with_collection` | refused |
| unbound | inert | no | as today | refused, as today |
| released: bound, `HtmlCollection`, no row | throws | throws | throws | throws |
| row with a `Snapshot` filter (the object an unbound `select.options` read gives) | inert | no | as today | refused, as today |
| row with any other filter but `Options` | "Illegal invocation" | no | read-only, as today | refused, as today |
| row with the `Options` filter: the select | goes on | yes | sets the option | sets the option |

*Released throws* is this VM's choice **[VM-defined]**, not a step of Web IDL. The filter went with the row, so the VM can no longer tell an options list from any other. For a `getElementsByTagName` list Web IDL §3.9.3 step 1.2 would return false (no setter), and for an accessor descriptor step 1.1 would. One outcome for every released object is U§1's rule, and in strict code a false is a `TypeError` too. "Unbound" has to stay apart from it: there the outcome of today is kept.
The option writes are `[CEReactions]` (HTML §4.13.7); the element queue around `set_option` stays as it is.

**TreeWalker** (`host/tree_walker_proto.rs`). A missing row throws `walker_detached_error` today, unbound or not, so both states already have one outcome. C2 puts one check in front **[VM-defined]** — bound, and row present, else that error — for `root`, `whatToShow`, `filter`, `currentNode` (get), and in `run_walker_step`
**before** `state.active = true`. The spec's order around the filter call is DOM §6 *filter a node*: step 1 throws `InvalidStateError` if the active flag is set, step 5 sets it, step 6 calls the filter and unsets it on a throw, step 7 unsets it. Our check comes before step 1. Without it the seven step methods would set the flag and then panic at
`ctx.host().dom()`, and `root` / `currentNode` could panic in `create_element_wrapper` **[read]**. The `currentNode` setter has the check already; it moves into the shared function.
`#11-traversal-filter-active-flag-in-host` (Owner L3) moves the flag into `elidex-dom-api`. No order between the two: whichever lands second places this check before the write, wherever the write then is.

**2D contexts.** One gate, `require_2d_context` (`host/canvas/mod.rs`): registration equals receiver, bound, component present. All members of both interfaces go through it **[read]**. No new gate. The comment above the check is rewritten: the registration lives across the turns of one document, and
another World cannot be bound to this VM (C1), so equal bits mean the same canvas.
L3's PR-1b (`#11-vm-host-receiver-brand-check-unification`) changes the same lines; there is no order between the two. If C2 lands first, PR-1b drops its own retain row and replaces the check as it planned. If PR-1b lands first, C2 adds the retain to the `Vm::unbind` PR-1b left, keeps PR-1b's check, and T8 and T9 take PR-1b's unbound outcome.

**Entity gone.** Removing a node from the tree does not destroy its entity, so a held row points at a live entity in every ordinary case. If it is gone:

- *live collection*: the root's version reads 0, the refresh walks a missing node, the result is empty.
- *static list*: `item` hands out the cached wrapper if the node was ever wrapped. If not, `prototype_kind_for` has a `debug_assert!` and a release build gives a plain `Node`. Destroyers outside tests were listed with `git grep -n 'destroy_entity\|despawn_subtree' -- crates` **[grep]**:
  undo paths and private temporaries of `elidex-dom-api` and the parsers, the failed insert in table fixup, and the `::before` / `::after` text nodes. A selector returns only entities with a `TagType`, which the last group does not have. So no page reaches the assert, and C2 adds no gate for it.
- *TreeWalker*: `root` came from script and *current* was returned to script (or set by it), so both have a cached wrapper, which is strong. *Current* can be a generated text node, because generated boxes are still in the DOM tree; a restyle destroys it. Then `currentNode` returns the old wrapper and the steps return `null`.
  No panic, but the walker is stuck. The cause is `#11-render-constructs-in-dom-tree` (generated text is its slice BX-3), not C2; today the same page gets an exception.
- *2D*: the component check fails, `TypeError` as today.

### 1.4 Question 3 — GC and memory

- **Collections**: `gc/prune.rs` removes a row when its key object is unmarked. The value holds no `ObjectId`. **TreeWalker**: both tables are pruned by the wrapper's mark. The filter is marked only through a marked walker (`gc/trace.rs`), so walker and filter that refer to each other are collected together.
- **2D: GC does not end these rows.** `mark_agent` says `WeakViaOwnerEntity`: marked while the canvas has a primary wrapper, and primaries are strong until the document ends. So a context lives until the document is released, also when nothing reaches its canvas any more. The number is bounded by the number of canvases that got a context.
  Accepted by U (§2 I-hold × I-gc). The entity, the bitmap and the canvas wrapper are kept today already. **Worse than main**: for a canvas that nothing reaches any more, the context object and whatever a script hung on it stay until the document is released; on main the next `unbind` let them go. Receiver: `#11-wrapper-identity-component-migration`.
- Kept alive longer than today, each only while its holder is: the walker's filter, a list's entity vector.

**What bounded the collection and walker tables.** Between turns, `unbind` did. After C2 only GC does, and GC today has two gaps **[read]**:

1. *It does not see the size.* It starts on `gc_bytes_since_last`, which adds a fixed estimate per object (`OBJECT_ALLOC_ESTIMATE`, `inner.rs`; `E` below) and nothing for the entity vectors.
2. *It does not start in a native.* The only automatic start is in `alloc_object`, while `gc_enabled` is true; the call of a native sets it to false (`interpreter_call.rs`). A timer callback that only calls `document.querySelectorAll('*')` allocates in natives only, so it never starts a collection, however many turns run.

C2 closes both. Either alone is not enough.

**(1) The charge** **[VM-defined]**, as `Array` and `Map` do it (`array_length.rs`, `collections.rs`). `LiveCollection::retained_bytes` counts the capacity of the snapshot and the heap strings its filter owns (`ByTagName`, `ByClassNames`, `ByName`, `DirectChildrenByTagName`); `getElementsByClassName` makes a fresh copy per call. The two allocation sites add it once,
and `with_collection` adds the growth after `f`. A static list is charged at allocation. A live list has no snapshot then: all of its vector arrives as growth. One place is enough because of §1.3.

**(2) A check at the end of a bracket.** The test in `alloc_object` becomes a function that both places call:

```rust
/// Collect if the bytes since the last collection, plus `upcoming`, reach the threshold.
pub(crate) fn collect_if_over_threshold(&mut self, upcoming: usize)   // NEW, `inner.rs`; tests `gc_enabled` itself
```

`alloc_object` passes `E`, `Vm::unbind` passes 0. The test-only `force_gc_before_next_alloc` stays in `alloc_object`. In a turn below the threshold the check is one comparison. What was checked in code:

- *Nothing runs there.* `Vm::unbind` is called by `HostDriver::unbind`, by the guard of `with_bound`, and by `teardown_document` from the engine's `Drop` (`engine.rs`); the rest are tests and benches. A native gets `&mut VmInner`, and `unbind` is a method of `Vm`; `with_bound` needs `&mut ElidexJsEngine`, which is borrowed while script runs. `HostData::bind` asserts that
  it is not bound, so brackets do not nest. A `debug_assert!(execution_context_stack_is_empty())` at the check holds this. Worker VMs never unbind; they have no DOM collections.
- *Place in `unbind`: first the `wrapper_store.retain`, then the check, then everything else; the host is still bound.* The retain moves up from behind the table clears. It looks at keys only, and nothing between the two places reads the store **[read]**, so the move changes nothing else. It has to come first because a getter collection (`table.rows`, `select.options`) is marked while it is registered and its owner has a wrapper: with the check first, the collection would keep these rows and set the counter to 0, and the retain would then let them go uncounted.
- *Why bound.* Four steps of a collection ask the host: the live CSS rule ids; the detached CSS rules (`gc/cssom.rs`, and their removal at the end of `gc/collect.rs`); whether an observer still has targets; the match of a `MediaQueryList` with the current document. Unbound, each of them keeps too much (`gc/keepalive.rs`, `host/media_query.rs` `keepalive_worthy`): safe, but what it should end stays. So the check is made only if `is_bound()`; the `Drop` path on an unbound VM does not collect.
- *What `unbind` still lets go after the check*: the Selection object and its range, the cached `Storage` and `crypto` objects, a `MutationObserver` that is alive only by undelivered records or a transient registration, and the IndexedDB rows. A list or walker that script hung on one of these survives a collection at this bracket end and is then unreachable but not counted, until the next collection. That is the general rule of the counter, on main too: it counts what was made since the last collection, not what survived it. It does not add up over turns: only the turn that collects leaves such rows, and the next collection takes them. So the other clears stay where they are.
- *No Rust code keeps an unrooted handle over an `unbind`.* `crates/shell` names no `ObjectId` or `JsValue`, and `EvalResult` carries none **[grep]**. In the engine, the field `dispatches` of `ElidexJsEngine` holds `ObjectId`s, which are rooted through the field `dispatched_events` of `VmInner` and used inside one bracket. The fields of `VmInner` and `HostData` are held by the test `gc/tests_root_coverage.rs`.
- *Panic.* `Vm::unbind` asks `std::thread::panicking()` first; the check is in the other branch, so the guard's `unbind` during unwinding does not collect. A panic caught inside the bracket has restored the stack, the frames and `gc_enabled` (`with_call_mode`).

**The bound** **[principle: a table no longer cleared needs another bound]**. Let `T` be `gc_threshold` (`live objects × 128`, at least 32,768). After a bracket end, the unreachable rows *made since the last collection* are fewer than `T / (E + charge)`. T12.

**Inside one long bracket** (PM 3599) the claim is: *never more unreachable rows than main has in the same loop, plus those carried in, and together never more than `T / E`*. On main and in C2 only GC ends a row inside a bracket, at the same places, and the charge can only make it earlier. `T` follows the same formula; C2's differs only by the few objects it keeps longer (a walker's filter, a 2D context). The carried rows are those made since the last collection, in turns whose end stayed below `T`. They have added their bytes, and `unbind` does not reset the counter without collecting, so each carried row also brings the first collection of the loop nearer. After that collection they are gone and the numbers are main's. T15. Where no collection can start, in a loop that allocates in natives only, main and C2 both keep every row until the bracket ends. Then C2 collects.
That case, and every other collection inside a native, stays with `#11-vm-native-call-blocks-gc` (Owner VM P4, Re-eval 2027-01-31). C2 takes only the end of the bracket and does not widen that slot.

### 1.5 Questions 4 and 5 — changes between turns; resize; workers

**Live collections.** `refresh_if_stale` compares the cached version with `EcsDom::inclusive_descendants_version(root)`. The counter is in the `EcsDom`, not in the bracket, and every tree, text and attribute edit goes through `rev_version`, bound or not; `invalidate_world_projections` restamps every node **[read]**. No step at bind is needed.

| Host change between turns | Seen because |
|---|---|
| parser and frame inserts, `<output>` reset | tree edits |
| input typing, form reset of values | control state, not an attribute; no filter reads it |
| attribute writes by the form code and the shell | `EcsDom::set_attribute` / `remove_attribute`, the only production code that borrows `Attributes` mutably; both advance the version (`git grep -n '&mut Attributes' -- crates`) **[grep]** |
| animation frames | computed style only; no filter reads it |

`selectedOptions` looks at the `selected` attribute; HTML §4.10.7 asks for the options whose *selectedness* (§4.10.10) is true. A defect against the spec, in one turn as across turns: `#11-select-value-split-sot`.

**2D.** Wrapper row and `Canvas2dContext` component are two facts: "this object is the context of that canvas in this VM", and the bitmap with its state. The component was never touched by `unbind`. `getContext('2d')` finds the registration and returns the same object.
**Resize.** For a `<canvas>`, the *attribute change steps* of HTML §4.12.5 act on `width` / `height`, and with context mode *2d* step 2 *sets the bitmap dimensions*, whose step 1 resets the rendering context to its default state (§4.12.5.1). For an `OffscreenCanvas`, §4.12.5.3 says the same in its own sentence for setting `width` or `height`. Neither makes a new context **[spec]**.
In the code both end in `reset_canvas_bitmap`, which resets the component in place, so a held context stays valid and shows an empty bitmap **[read]**. The `OffscreenCanvas` setters call it directly. A `<canvas>` gets there through `CanvasReconciler`, a consumer of the mutation dispatcher, and that is installed only inside a bracket. A resize by script works in every turn.
A `width` or `height` written by the host between turns does not reach the bitmap, today as after C2; its receiver is C4, which keeps the dispatcher installed.

**Transfer.** A context mode other than *none* refuses it. `transferControlToOffscreen()` step 1 (§4.12.5) throws `InvalidStateError`; the code refuses too. So a `<canvas>` with a kept registration is never transferred. Sending an `OffscreenCanvas` to a worker is not implemented (`#11-offscreen-canvas-worker-transfer`); its *transfer steps* step 1 (§4.12.5.3) also throw `InvalidStateError`. That work
must refuse, and has no registration to clean up.

**Workers.** `worker_thread.rs` and `sw_thread.rs` call `bind_worker` once and never `unbind`. Nothing was dropped there, and C2 changes nothing.

### 1.6 What C2 does not cover while it rests on C1 alone, and what O looks at again

C1 answers one question: does this VM belong to this World? No page can cause any of the following; each needs Rust code in this workspace (C1 §1.4, §1.5).

| # | Not covered | What the kept rows add | O |
|---|---|---|---|
| 1 | `HostData` moved between VMs (`install_host_data` + `host_data()`) | TreeWalker rows and 2D registrations are in `HostData`. Outside a bracket they were empty; now they travel, and `filter_object_id` and the registered `ObjectId`s name objects of the other heap. Collection rows stay behind (they are in `VmInner`) | closes the entry; re-check that no method hands out `&mut HostData`. Until O's second PR lands, no code may move a `HostData` from one `Vm` to another, because the World check is in `VmInner` while these rows are in `HostData` |
| 2 | objects moved between VMs (two `get_object_mut`, `alloc_object` with chosen bits) | a collection object put into another VM finds that VM's row of the same id, or none (throws) | closes the entries |
| 3 | two VMs on one World | each has its own rows; entity bits are right for both, the bitmap is shared as today | one owner makes the case impossible; nothing to change in C2 |
| 4 | another session on the same World | no kept row refers to the session | nothing |
| 5 | a World replaced inside a bracket through `&mut EcsDom` | reads in the rest of that bracket use old entities, as today; the next bind refuses | stays with C1's check |
| 6 | a dispatcher of one World installed in another | no kept row is updated by the dispatcher; only the bitmap behind a `<canvas>` context is, on a resize (§1.5) | nothing here; C4's concern |
| 7 | code inside `elidex-js` that does 1 or 2 by hand; an `Entity` passed to a public call | as 1 and 2 | outside for good (PM 1931) |

**Receiver**: `docs/plans/2026-12-vm-world-engine-ownership.md` (branch `vm-ownership-stage-plan`, `c060db23f`), rows 1 and 2 of its work. That plan said that O comes before C2: line 5 (place in the umbrella), line 161 ("C2 and C3 wait for both C1 and O"), line 256 (the edge O → C2 starts at O2), line 271 (the order table). The user decided C2 first (PM 3657), so those four lines change for C2, and O's plan takes a task: re-read rows 1 and 2 with kept rows, and run T1–T13 and T15 unchanged.

## §2. Coupled invariants

Axes: **H** rows survive a turn; **W** one World per VM (C1); **U** unbound outcomes; **R** released; **G** row ends with its object; **V** live view is current.

- **H × W** — a kept entity handle keeps its meaning only because a second World is refused. C2 must not land without C1. T10.
- **H × U** — the row's absence was the unbound check in five readers (options receiver, `has_indexed_setter`, `set_option`, walker getters, walker steps). Each gets the bound gate in the commit that keeps the row. T8, T9.
- **H × R** — the release drops what `unbind` no longer drops, also on the unbound `Drop` path. T11.
- **H × G, collections and walkers** — nothing but GC ends a row inside a document, so GC must see its size and must get a chance to start. The registrations that `unbind` drops go before the check, or their rows leave uncounted (§1.4). T12, T13, T15.
- **H × G, 2D kinds** — GC does not end these; the release does. Bounded by the number of canvases (§1.4). T11.
- **V × G** — a live view fills its cache at a read, not at allocation, so the read has to charge it. The live arm of T12.
- **H × V** — a live cache now outlives a turn; the version in the World decides, not the turn. T3.
- **U × R** — the bound test comes first, then the row: unbound keeps its default, released throws. T8, T11.
- **U × G** — an unbound read changes nothing: no active flag (DOM §6 *filter a node* step 5), no cache fill, no charge, and no row lost. T9.
- **R × G** — a released wrapper may stay on the heap; a later GC finds no row for it and nothing to prune. T11 runs one.
- **G × W** — the bracket-end collection runs inside the bracket, so it meets the one World of this VM. No new case.
- **W × R** — a release does not free the VM for another World (C1). T10 runs without a release; C1's T2 covers the other half.
- **Independent** (no shared state): W × U (a refused bind leaves the VM unbound), W × V, V × U, V × R.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.2.6 Mixin ParentNode | `querySelectorAll` | "return the static result": members fixed | row of a static list, `with_collection` | ✓ | yes |
| WHATWG DOM §4.2.10 Old-style collections: NodeList and HTMLCollection | *live* | "must operate on the actual underlying data, not a snapshot" | `refresh_if_stale` across turns | ✓ | yes |
| WHATWG DOM §4.2.10.1 Interface NodeList | `length`, `item`, indices, iteration | static and live | `with_collection`, `try_indexed_get` | ✓ | yes |
| WHATWG DOM §4.2.10.2 Interface HTMLCollection | `length`, `item`, `namedItem`, names | live | same, `collection_named_item`, `prefix` | ✓ | yes |
| WHATWG HTML §2.6.4.3 The HTMLOptionsCollection interface | `add`, `remove`, `length` set, `selectedIndex`, indexed setter | receiver from an earlier turn | `require_options_collection_receiver`, `set_option` | ✓ | yes |
| WHATWG HTML §2.6.4.2 The HTMLFormControlsCollection interface | `length`, `item`, `namedItem` | held `form.elements` | `with_collection`, `collection_named_item` | ✓ | yes |
| WHATWG HTML §4.13.7 Custom element reactions | `[CEReactions]` on `add`, `remove`, `length` set, indexed setter | receiver from an earlier turn | the element queue around `set_option` and the options methods (unchanged) | ✓ | yes |
| Web IDL §3.9.2 [[Set]] | step 1.1 | array index, interface with an indexed setter | `try_set_index` | ✓ | yes |
| Web IDL §3.9.3 [[DefineOwnProperty]] | steps 1.1 to 1.4 | not a data descriptor; no setter; setter called | `try_define` | ✓ | yes |
| Web IDL §3.9.6 [[OwnPropertyKeys]] | steps 2 and 3 | indices, visible names | `keys` through `prefix` | ✓ | yes |
| WHATWG DOM §6 Traversal | *filter a node* steps 1, 5, 6, 7 | the bound check comes before step 1 | `run_walker_step` | ✓ | yes |
| WHATWG DOM §6.2 Interface TreeWalker | `root`, `whatToShow`, `filter`, `currentNode`, seven steps | *current* kept; filter kept | the shared walker check, `run_walker_step` | ✓ | yes |
| WHATWG HTML §4.12.5 The canvas element | `getContext` step 2, row "2d", column *2d* | "Return this's rendering context" | registration kept; `native_get_context` | ✓ | yes |
| WHATWG HTML §4.12.5.1 The 2D rendering context | *set bitmap dimensions* step 1, from the attribute change steps of §4.12.5 (step 2, context mode *2d*) | resize by script in a later turn resets, same object | `reset_canvas_bitmap` (unchanged) | ✓ | yes |
| WHATWG HTML §4.12.5.1.3 The canvas state | drawing state | set in turn 1, used in turn 2 | component (unchanged) | ✓ | yes |
| WHATWG HTML §4.12.5.1.11 Drawing rectangles to the bitmap | `fillRect` | held receiver | `require_2d_context` | ✓ | yes |
| WHATWG HTML §4.12.5.1.16 Pixel manipulation | `getImageData` | held receiver; reads what turn 1 drew | `require_2d_context` | ✓ | yes |
| WHATWG HTML §4.12.5.3 The OffscreenCanvas interface | `getContext` step 2, row "2d", column *2d*; the sentence on setting `width` / `height` | same object; reset by a resize | registration kept; `reset_canvas_bitmap` (unchanged) | ✓ | yes |
| WHATWG HTML §4.12.5.3.1 The offscreen 2D rendering context | the interface, `canvas` | held receiver | `require_2d_context`, second caller | ✓ | yes |
| WHATWG DOM §4.9 Interface Element | *set an attribute* step 4 (oldAttr is attr: return it) and step 6 (oldAttr is another attribute: replace it); *remove* step 3 and *replace* step 5 (the old attribute's element becomes null); `setAttribute()` steps 5, 7, 8 (none of that name: create and append) | `Attr` held across turns — **not met**, PM 1863 | none; T14 ignored | ✓ | yes |

**Breadth**: K=3, M=20, the size at which the preflight recommends a split. **Split decision**: one PR. It is already one slice of the umbrella, with one release place, and every row of the map ends at the same three tables. Commit 1 without commit 3 would leave the tables without a bound; commit 2 alone could go separately, but it is about 25 lines. The unbound, released and second-World outcomes, the charge and the check at the bracket end are **[VM-defined]**: no spec has a bind or a GC.

### §3.1 User-input touch audit

- The members in the table take page input. None gets a new argument path; the change is which receivers have a row.
- Newly reachable: script in a later turn now runs the real algorithm where it got a default or an exception. The largest is `options[i] = x`, `add` and `length =` on a held `select.options`, which edit the tree. They run bound, inside the same element-queue bracket as in the first turn **[read]**.
- A page decides how many lists it holds. Each holds 8 bytes per node, as a JS array of them would; the charge and the bracket-end check of §1.4 make the unreachable ones go.

## §4. Tests

### Red first

Run at `a522f87f1` with the tests of `c03810511`: every row is red as the last column says. "Shell" tests go through `build_test_content_state`, `eval_script` and `pump_turn_within` in the new file `held_objects.rs` (NEW) under the event loop's `tests` directory; each turn is then a real bracket.

| # | Where | What | Today |
|---|---|---|---|
| T1 | shell | `ctx` taken in the first script; `fillStyle` set there; drawn on in a `setTimeout` callback run by the pump, and in a click listener. `getImageData` shows the first script's colour, `canvas.getContext('2d') === ctx`, and the drawing reaches the frame: the canvas's `ImageData` component, which `re_render` fills through `sync_dirty_canvases`, has the new pixels (the dirty mark itself is gone when the pump returns) | exception in the callback |
| T2 | shell | `querySelectorAll` list held; next turn has the same length and nodes, also after one member was removed from the tree | length 0 |
| T3 | shell | live `getElementsByClassName`, `childNodes`, `form.elements`, `select.options`, `table.rows`, `document.forms` held; the tree is changed **between** turns through the `EcsDom` (insert, class edit), then read | length 0 |
| T4 | shell | `list.namedItem`, `for…of`, `Object.keys` (the indices only) and `Object.getOwnPropertyNames` (indices, then visible names, Web IDL §3.9.6; the names are not enumerable, §3.4.9) on a held `HTMLCollection` and a held `form.elements` | null / empty |
| T5 | shell | `select.options` held; next turn `opts[0] = option`, `Object.defineProperty(opts, 1, {value: option})`, `opts.length = 1`, `opts.add(o)` change the select | throws or does nothing |
| T6 | shell | TreeWalker with a filter function, moved in turn 1, goes on from its *current* in turn 2; `filter` is the same object; a step called from inside the filter in turn 2 throws `InvalidStateError` (*filter a node* step 1), and the next step outside works (step 7) | `TypeError` |
| T7 | `tests_offscreen_canvas.rs`, `tests_canvas.rs` | T1's identity and drawing for `OffscreenCanvas`. And for `OffscreenCanvas` and `<canvas>` each: script sets `width` in turn 2; `getContext('2d')` is the same object, the bitmap is empty, `fillStyle` is the default, the held context still draws. The pixels of an `OffscreenCanvas` are read from its bitmap component, since its context has no `getImageData` here | the identity is false; a member call is a `TypeError` |
| T10 | `tests_canvas.rs` | with a 2D context registered, binding a second World panics "belongs to another World" (`should_panic`; form of C1's T7) | after C1: green for the wrong reason, the registration is gone. The test asserts the registration first, with another message, so it is red |
| T9, second half | `tests_unbind_kept_rows.rs` | after unbound calls and a new bind, the walker steps on from where it was, and a live collection never read before the unbound `length` has the right length | walker `TypeError`; length 0 |
| T11 (a), (b) | same | held collections after a release (below) | (a) the list, the walker, the 2D contexts and the option writes still work, since the release does not clear them; (b) length 0, no exception |
| T13, second half | same | a held 2D context after a GC between turns, checked through `fillRect` and `getImageData` | `TypeError` |

### Guards — green before and after; red if a gate is forgotten

New files, so that no test file crosses 1,000 lines: T8, T9, T11, T13 and T14 in `tests/tests_unbind_kept_rows.rs` (NEW), T12 and T15 in `tests/tests_unbind_gc.rs` (NEW), both under `vm/`.

- **T8** — while unbound, called from Rust: every collection member, `opts[0] = x`, `Object.defineProperty(opts, 0, …)`, `opts.add`, `opts.length = 0`, `opts.selectedIndex` in both directions. Same outcomes as before C2. The option writes must be in this list by name: without the gate they panic.
- **T9** — while unbound, each TreeWalker member throws; the walker then steps on after a bind, so no active flag stayed set. A call to a 2D member throws and draws nothing. (Commit 3) For a live collection, the unbound read leaves its `retained_bytes` and `gc_bytes_since_last` as they were. `t9_bound_read_after_an_unbound_length_is_right` turns green in commit 1, by the rule of §1.3: `unbind` keeps the row, and an unbound read answers the default before it reaches the row, so the row's cached version and snapshot are as they were and the next bound read refreshes against the root (this list was never read before, so it has no cached version and walks the tree).
- **T11** — three parts. (a) `release_document_state` inside a bracket: a held object of each kind throws, `Object.defineProperty(opts, 0, {value: o})` and `opts[0] = o` among them, with the `TypeError` of a released object and not "Cannot define"; a held `NodeList` still answers `list.foo` with `undefined`; `select.options` read through a new wrapper of the same `<select>`, which the host makes, is a new object and works. Script cannot do this inside the bracket (§1.1).
  (b) The same readers after `teardown_document` and a rebind to the same World; then a GC, which finds wrappers without rows and does not panic. (c) `release_document_state` on an unbound VM, the path of the engine's `Drop`: the three tables are empty and the ten kinds of §1.1 have no registration. It is called directly, since nothing can be read after a `Drop`.
- **T12** — *between turns*. One function per arm, called once per bracket through `Vm::call`, whose only allocations are inside natives; as many turns as make ten times the limit **in rows**, so for the walker arm a fifth of the limit in turns. After every `unbind` the table has at most `gc_threshold / (E + charge) + 1` rows. Threshold and `E` (`object_alloc_estimate()`) are read from the VM, not written down. By row count, not by time.
  **Every arm is red without the check at the bracket end.** Besides:

  | Arm | The turn | Charge in the limit | Also red without |
  |---|---|---|---|
  | static | `document.querySelectorAll('*')`, 1,000 nodes | 8 × nodes | the charge at allocation |
  | live | `document.getElementsByTagName('*').length`, 1,000 nodes | 8 × nodes | the growth charge in `with_collection` |
  | class names | `document.getElementsByClassName(s)`, `s` one name of 8,000 characters, no match | 8,000 | the filter strings in `retained_bytes` |
  | walker | 50 × `document.createTreeWalker(document)` | 0: the row has a fixed size, `E` stands for it | — |

  The walker arm reads `tree_walker_states` and `tree_walker_instances`. A fifth arm runs the static turn from `setInterval` through `ElidexJsEngine`, whose rows a test in the crate can read; it goes on until the turns are more than twice `T / (E + charge)`, with `T` read again after each.
  One **shell** test does the same through the pump. The shell cannot read the tables, so it checks the effect: 100 turns over 5,000 nodes, 4 MB of charge, which is more than `T` for any page below 31,000 live objects **[predicted for this page]**; a list, a walker and a 2D context held from the first turn still work at the end.
- **T13** — walker and filter that refer to each other: gone after a GC, both tables empty. A held context survives a GC between turns.
- **T15** — *inside one bracket*, three arms. Each starts with a GC and reads `T` then. The list is `document.querySelectorAll('x-none')`, which matches nothing, so its charge is 0 and `E` is all there is; `n = T / 2E`. All are green on main too. The loops of (a) and (b) make a list and a `({})` each time; the second is allocated in bytecode and can start a collection.

  | Arm | Script | Limit | Red when |
  |---|---|---|---|
  | (a) carried rows | native-only turns up to 0.9 `T / E` lists, no collection yet; then one bracket with `n - 1` rounds | rows `≤ T / E + 1`, read while bound | carried rows are not in the counter, for example if `unbind` resets it without collecting. `n - 1` is the last round before a loop that starts from 0 would collect, so nothing would collect and 0.9 + 0.5 = 1.4 `T / E` rows remain. Right, the loop collects after about 0.05 `T / E` rounds |
  | (b) against main | nothing carried; one bracket with `3n` rounds | rows `≤ T / 2E + 1`, `T` read again at the end: main's number for this loop | the collection in the loop comes later than on main, or the charge or the shared function loses bytes |
  | (c) getter rows | turn 0 makes and wraps 100 tables and 100 selects. Turn 1 reads `rows` / `options` of each, then makes lists until the counter is over `T` | after the `unbind` of turn 1 the table has as many rows as before turn 1 | the check runs before the retain: the 200 rows survive with the counter at 0 |

- **T14** — `#[ignore = "#11-dom-api-attr-entity-model-unification"]`, the four `Attr` arms of U§5 C2: same object from `getAttributeNode` in the next turn; `setAttributeNode(a)` returns `a` and records nothing (*set an attribute* step 4, before any write); after `removeAttribute` + `setAttribute` the held `a.value` is the old one (*remove* step 3; `setAttribute()` then finds none and creates another, steps 5, 7, 8); after `setAttributeNode` with another attribute of that name (step 6, *replace* step 5) the held one is not changed by later writes.

`requestAnimationFrame` cannot be tested: the engine does not have it (`git grep -n -w -i requestAnimationFrame -- crates` = 0, control `setTimeout` hits) **[grep]**. The timer and the click listener of T1 are later brackets, which is what the defect needs; the frame callback goes to `M4-13:#raf-tick` (PM 3596).

### Existing tests

| Test | |
|---|---|
| `assigned_slot_rejects_canvas_context_on_same_entity` (`tests_shadow_dom/assigned_slot.rs`) | **flips**: both `rejectExpired()` terms become "still a valid receiver", and `getContext('2d') === context` is added. The rest, a context is not a slottable, stays |
| `options_collection_methods_no_op_when_state_cleared` (`tests_html_select_proto.rs`) | **changes**. It imitates `unbind` by clearing the table while bound, and expects silence. Bound without a row is now "released" and throws. Becomes a real unbind, same expectations |
| `collection_methods_after_unbind_return_safe_defaults`, `indexed_access_after_unbind_does_not_panic` (`tests_dom_collection.rs`) | stay |
| `tree_walker_current_node_setter_throws_when_detached` (`tests_traversal.rs`) | stays |
| `options_collection_unbound_fallback_uses_options_prototype` (`tests_html_select_proto.rs`) | stays |
| `attr_wrapper_cache_cleared_on_unbind`, `t2a_token_list_wrapper_caches_cleared_on_unbind` (`tests_named_node_map.rs`) | stay: they fix kinds that still drop |
| `typed_endpoints_are_synchronous_and_redraw_on_tree_changes` (shell, `typed.rs`) | stays; its comment "Vm::unbind clears collection state between eval_script calls" is false afterwards and goes |

The names were found by searching the test directories for `unbind` in test names, `live_collection_states`, `tree_walker_` and `count_wrapper_kind` **[grep]**. A pin that has none of these words would show up only in the test run. So would a unit test that keeps a raw `ObjectId` in Rust over an `unbind`: the new check can collect it; the test then roots it, and the check stays.

## §5. Question 7 — cost at each turn

Nothing new walks a growing table. `Vm::unbind` already walks the whole `wrapper_store` with `retain`, and that store already grows with every node the page has touched, since primaries are kept. C2 adds one entry per canvas with a context and removes three `clear()` calls; the retain only moves. The collection and walker tables are not visited at unbind at all;
GC walks them, as it does today **[read]**. So no measurement of `unbind`.

Three things can cost:

1. *The charge*: more collections for a page that makes many large lists. Measured below.
2. *The check at the bracket end*: one comparison per turn. The collection it starts is one that would start at the next bytecode allocation anyway, except in the native-only turns it is for. Not measured on its own; it is in the numbers of commit 3.
3. *A held live list*: it was empty after a turn, now a read walks the tree once per turn if the tree changed. That is the price of a right answer, and the same as reading it in the first turn. A cheaper refresh is `#11-live-collection-full-rescan-per-mutation` (Owner DOM, Re-eval 2026-12-31).

Measure the first after commit 3, with the existing bench `crates/script/elidex-js/benches/dom_collection.rs` (three groups: no change expected) plus one new group, `querySelectorAll('*').length` in a loop over its 1,000-node tree.

| Bench | Limit, commit 3 against commit 2 | Also reported |
|---|---|---|
| new group | 1.10 | commit 3 against main: one long script is bounded only by GC on main too, so this shows what the charge changes there |
| the three existing groups | 1.02 | the same |

Over a limit: stop and ask the PM (PM 3596).

## §6. Size, commits, sweep, landing

Changed lines, estimated **[predicted]**:

| File | Lines now | Changed |
|---|---|---|
| `lifecycle.rs` | 648 | 85, mostly comments |
| `inner.rs` | 309 | 20 |
| `host/dom_collection.rs` | 718 | 90 |
| `host/legacy_own.rs` | 300 | 45 |
| `host/html_options_collection.rs` | 172 | 45 |
| `host/tree_walker_proto.rs` | 452 | 50 |
| `ops_element.rs`, `native_context.rs` | 837, 275 | 45 |
| `host/canvas/mod.rs`, `host/offscreen_canvas/mod.rs`, `wrapper_intern.rs` | 826, 421, 359 | 25 |
| `crates/dom/elidex-dom-api/src/live_collection/mod.rs` | 601 | 30 with its unit test |
| `crates/core/elidex-plugin/src/dom_string.rs` | 417 | 15 with its unit test |
| tests | | 650 new, 40 changed |
| two plans, bench | | 60 |

About 450 changed lines of code and comments, and 690 in tests.

Over 1,000 lines: `vm/mod.rs` (2,840) and `object_kind.rs` (1,681), field and variant comments only, no split; `tests_dom_collection.rs` (1,163) is not touched. `tests_named_node_map.rs` (931) and `tests_html_select_proto.rs` (953) are close, so T14 and the options guards go to the new files of §4; the second gets only its changed pin.

**Commits**, each green, tests with the code they need:

1. *Collections and TreeWalker*: `with_collection`, the walker check, the release with the eight collection kinds, T2–T6, T8, T9 without its counter part, T11, T13 without the context, the changed pin. Gates and kept rows in one commit (H × U).
2. *2D contexts*: retain and release, T1, T7, T10, the 2D parts of T9, T11 and T13, the flipped pin, T14 with the `Attr` comment on the retain.
3. *Bound*: `retained_bytes`, the charge, the retain moved to the head of `unbind`, the check behind it, T12, T15, the counter part of T9, the bench group. It must be in the same PR as commit 1.

**Comments that become false** (searched again on C1's head): `lifecycle.rs` — the C2 line in the list at the head of `Vm::unbind`, the paragraph "D-8 PR-A2 — Range / TreeWalker / NodeIterator state clearing on unbind" (TreeWalker leaves it), the paragraph above `live_collection_states.clear()`, the list of dropped kinds above the retain (it moves with the retain, and "dropped below" in it stays true), "the `wrapper_store.retain` below now keeps" at the service worker maps (the retain is above them, today already), the taxonomy (collections, walkers and 2D contexts join class 2, and its "String/Scope-keyed" goes; the words "Wrapper-lifetime taxonomy" stay, CLAUDE.md searches for them); `wrapper_intern.rs` module doc ("cleared on `Vm::unbind`"); `host/html_options_collection.rs` (receiver doc, branch 2);
`host/tree_walker_proto.rs` (`whatToShow` getter, `currentNode` setter; and "Active-flag check (§6.3 step 2)", a wrong citation: §6.3 is Interface NodeFilter, the check is step 1 of *filter a node* in §6; the same number is on the `active` field in `host_data/mod.rs`); `host/canvas/mod.rs` (`require_2d_context`: "Unbind clears context registrations", "C2 … removes this clear") and the comment in the offscreen `canvas` getter; `ops_element.rs` (the "Post-unbind indexed access" paragraph); `host_data/mod.rs` (walker fields); `vm/mod.rs` (`live_collection_states`); `typed.rs`;
`HostDriver` in `crates/script/elidex-script-session/src/engine.rs` (a per-call unbind would tear down "live-collection" state). The phrase "must be cleared on unbind" stays at its C3 and IDB sites: CLAUDE.md searches for it (U§7 L-3).

**Landing list** (file + symbol):

- `#11-unbind-clears-held-object-state`: **stays open**, C2 done; left are C3 and C4. C4's part gets one more line: `width` / `height` of a `<canvas>` written by the host between brackets does not reach `CanvasReconciler`.
- `#11-canvas-context-identity-across-batches-and-documents`: IMP 2 done — `Vm::unbind` retain and `require_2d_context`. IMP 1 stays with its Owner; to be measured again, since `require_2d_context` no longer compares documents **[read]**. Re-eval-date 2027-01-31 (PM 3607).
- `#11-dom-api-attr-entity-model-unification`: add T14 as its acceptance test.
- `#11-vm-host-receiver-brand-check-unification`: the 2D retain leaves its PR-1b (PM 1872; if PR-1b landed first, see §1.3); add the options writes in `legacy_own.rs` to its list of unbound outcomes. Re-eval-date 2027-01-31 (PM 3607).
- `#11-traversal-filter-active-flag-in-host`: the bound check of the walker comes before the flag write; keep it there when the write moves.
- `#11-cross-batch-wrapper-identity`: re-evaluate; what is left of it is identity only, in the kinds of §1.2 marked so.
- `M4-13:#raf-tick`: add T1 with a `requestAnimationFrame` callback to its acceptance (PM 3596).
- `#11-offscreen-canvas-worker-transfer`: add "a canvas whose context mode is not *none* refuses the transfer with `InvalidStateError` (HTML §4.12.5.3 transfer steps, step 1)". Owner CI/tools, Re-eval-date 2027-03-31, Trigger: S2b of the structured clone work has landed (PM 3607).
- `#11-wrapper-identity-component-migration`: add the case "unreachable canvas": its 2D context, with what a script hung on it, stays until the document is released (§1.4).
- `#11-vm-native-call-blocks-gc`: add that the end of a bracket collects since C2; a loop inside one bracket that allocates only in natives is still its own.
- `#11-live-collection-full-rescan-per-mutation`: add the held live list that is read once per turn while the tree changes (§5).
- `#11-render-constructs-in-dom-tree`: add the counterexample for BX-3: a TreeWalker held across turns whose *current* is a `::before` text node is stuck after a restyle (§1.3).
- `docs/plans/2026-12-vm-world-engine-ownership.md` (branch `vm-ownership-stage-plan`): lines 5, 161, 256 and 271 no longer put O before C2 (C3 and C4 as they are), and its tasks gain "re-read rows 1 and 2 of C2's plan §1.6". Done on that branch with this change of order.
- `docs/plans/2026-07-per-batch-unbind-document-lifetime-plan.md`: the two table rows "strict per-bracket pair" and "same-DOM-safe to keep clearing" get a note that U replaces them (U§7 L-2).
- Carved: nothing.

## §7. Open

- **O-0: decided** — C2 before O (user, 2026-12-26, PM 3657). §1.6 shows that what O adds for C2 is rows 1 and 2, which no page can cause, while the defect is met by any page that keeps a canvas context.
- **Accepted (PM 3607)** — the one thing worse than main, §1.4; it is also named in the PR body: the context of an unreachable canvas, with what a script hung on it, stays until the document is released.

**Settled by PM 3599**: the rows are bounded between turns, and inside one long loop they do not get worse than main (§1.4, T12, T15).

**Settled by PM 3596**: the charge is in C2's own PR, with the limits of §5 (no slot for it: the bound would be gone from the day C2 lands); the `requestAnimationFrame` form of T1 goes to `M4-13:#raf-tick`; the two readers in `host/legacy_own.rs` get their gate in the commit that keeps the row.

## §8. Verified and not verified

- **Read at `6ffad1094`**: `Vm::unbind`, its callers, `release_document_state`, `WrapperKind` and its readers, every reader in §1.3, the GC prune, trace, trigger and keepalive, `LiveCollection`, the version counter, both canvas crates, the worker entries, the tests named in §4.
- **Spec**: section numbers, steps and quotes looked up with `.claude/tools/webref`.
- **Not verified**: nothing was compiled or run. Predicted are: the red states in §4, that the list of pins is complete, the size, the effect of the charge, the row numbers of T12 and T15, that no unit test keeps an unrooted id over an `unbind`, and that `with_collection` can lend dom, string pool and row together (they are three separate fields, and `collection_named_item` does it today).
- **Umbrella against main**: line numbers have moved; the retain has grown by the CSSOM kinds; two readers and one pin were missing. The umbrella is corrected in the same PR as this plan; Rev 2.7 adds the two new functions to its layer table.
