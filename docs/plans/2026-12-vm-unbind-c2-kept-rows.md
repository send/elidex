# C2 — a held collection, TreeWalker and 2D context keep working in the next turn

Umbrella: `docs/plans/2026-12-vm-unbind-held-object-state.md` (U), child C2 (U§5). Slot `#11-unbind-clears-held-object-state`, Owner VM P4. Base: `f2e59927b`.
Plans it stands on: PR-0a (`2bb786c2f`, branch `vm-teardown-guard`; gives `release_document_state` (NEW, PR-0a)) and C1 Rev 9 (`6a4e60faa`, branch `vm-unbind-c1-plan`; gives the refusal of a second World at bind).

**Status: draft for review. No code starts yet.** Order PR-0a → C1 → C2 is settled. Whether C2 may land before the ownership stage O is with the user (PM 3590). This plan is written for "before O": it rests on C1's refusal alone, and §1.6 lists in one place what that
does not cover and what O looks at again. If the answer is "after O", only §1.6 and the second-World test change.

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
| One issue, one way | One release place (`release_document_state`), one reader of collection rows (§1.3). Against a gate written at each read |
| Security by structure | C1's refusal, not a comment, keeps entity bits from meaning something in another World |
| Layering mandate | How much memory a collection holds is known in `elidex-dom-api`; the VM only charges it |

No row favours clearing at each turn.

## §1. Mechanism

### 1.1 Where the rows are released

`release_document_state` (PR-0a) gets, in its unconditional part, the three `clear()` calls, and its last `wrapper_store.retain` (the one that drops `StyleSheet` / `RootRuleList`) also drops the two 2D kinds. "Unconditional" matters: the engine's `Drop` reaches the release on an unbound VM **[read]**.
The matching lines leave `Vm::unbind`; its retain gains the two 2D kinds. Nothing is added at bind.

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
| `Attr` | dropped | dropped | **the rule says keep**: the freeze in `host/element_attrs.rs` and `host/attr_proto.rs` reads it. Not kept by PM 1863; receiver `#11-dom-api-attr-entity-model-unification`, one ignored test (T14) |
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

Three states of a read: **bound** (row there), **unbound** (outcome of today, fixed by C2 as "no panic, no state change"; the outcome itself belongs to L3's program), **released** (bound again after the document end: a missing row throws `TypeError`, PM 1894, U§1).
Today unbound and "row missing" are the same thing for collections, so the readers do not tell them apart. After C2 they must.

**Collections.** `git grep -n 'live_collection_states' -- crates/script/elidex-js/src` **[grep]** gives eight reads, two inserts, the GC prune, the clear, and one test; the rest are comments and the field itself. All reads go through `with_collection` after C2:

```rust
/// Unbound: `fallback`. Bound without a row (the document was released): TypeError. VM-defined.
pub(super) fn with_collection<R>(vm: &mut VmInner, id: ObjectId, fallback: R,
    f: impl FnOnce(&EcsDom, &StringPool, &mut LiveCollection) -> R) -> Result<R, VmError>
```

The string pool is passed so that a named lookup compares in place; `collection.length` reaches `try_indexed_get` first, so this path must not allocate. The accessor `dom_and_collection_states_if_bound` (`native_context.rs`), whose only caller this is, is deleted.

| Reader | Gate today **[read]** | After C2 |
|---|---|---|
| `with_collection` (`host/dom_collection.rs`): `length`, `item`, `@@iterator`, `forEach`; `prefix` in `host/legacy_own.rs` (own keys, `in`, supported names) | bound | unchanged when unbound |
| `collection_named_item` | bound | through `with_collection` |
| `try_indexed_get`, three reads; caller `try_host_property` in `ops_element.rs` | bound, in the caller | through `with_collection`; returns a `Result`. The caller's raw-pointer borrow stays only for `NamedNodeMap` |
| `require_options_collection_receiver` (`host/html_options_collection.rs`): `add`, `remove`, `length =`, `selectedIndex` | **none** | through `with_collection`, after the object-kind check, fallback "inert". An unbound non-options collection stays inert, as today, instead of "Illegal invocation" |
| `has_indexed_setter` (`host/legacy_own.rs`) | **none** | see below |
| `set_option` (`host/legacy_own.rs`) | **none** | see below |

**The last two are not in the umbrella.** `options[i] = x` and `Object.defineProperty(options, i, …)` ask `has_indexed_setter`, then `set_option`, then `invoke_dom_api`, which asserts that the VM is bound. Today the missing row answers "no setter" while unbound. **With the row kept and no gate, this path panics while unbound** **[read]**.
Both reads become one function that returns the select behind an options collection, or nothing. It checks for `ObjectKind::HtmlCollection` first: `NamedNodeMap` and others reach it too and never have a row.

**TreeWalker** (`host/tree_walker_proto.rs`). A missing row throws `walker_detached_error` today, unbound or not, so both states already have one outcome. C2 puts one check in front — bound, and row present, else that error — for `root`, `whatToShow`, `filter`, `currentNode` (get), and in `run_walker_step`
**before** `state.active = true`. Without it the seven step methods would set the flag and then panic at `ctx.host().dom()`, and `root` / `currentNode` could panic in `create_element_wrapper` **[read]**. The `currentNode` setter has the check already; it moves into the shared function.

**2D contexts.** One gate, `require_2d_context` (`host/canvas/mod.rs`): registration equals receiver, bound, component present. All members of both interfaces go through it **[read]**. No new gate. The comment above the check is rewritten: the registration lives across the turns of one document, and
another World cannot be bound to this VM (C1), so equal bits mean the same canvas.

**Entity gone.** Removing a node from the tree does not destroy its entity, so a held row points at a live entity in every ordinary case. If it is gone:

- *live collection*: the root's version reads 0, the refresh walks a missing node, the result is empty.
- *static list*: `item` hands out the cached wrapper if the node was ever wrapped. If not, `prototype_kind_for` has a `debug_assert!` and a release build gives a plain `Node`. Destroyers outside tests were listed with `git grep -n 'destroy_entity\|despawn_subtree' -- crates` **[grep]**:
  undo paths and private temporaries of `elidex-dom-api` and the parsers, the failed insert in table fixup, and the `::before` / `::after` text nodes. A selector returns only entities with a `TagType`, which the last group does not have. So no page reaches the assert, and C2 adds no gate for it.
- *TreeWalker*: `root` came from script and *current* was returned to script (or set by it), so both have a cached wrapper, which is strong. *Current* can be a generated text node, because generated boxes are still in the DOM tree; a restyle destroys it. Then `currentNode` returns the old wrapper and the steps return `null`.
  No panic, but the walker is stuck. The cause is `#11-render-constructs-in-dom-tree` (BX-4), not C2; today the same page gets an exception.
- *2D*: the component check fails, `TypeError` as today.

### 1.4 Question 3 — GC and memory

- **Collections**: `gc/prune.rs` removes a row when its key object is unmarked. The value holds no `ObjectId`. **TreeWalker**: both tables are pruned by the wrapper's mark. The filter is marked only through a marked walker (`gc/trace.rs`), so walker and filter that refer to each other are collected together.
- **2D**: `mark_agent` says `WeakViaOwnerEntity`: marked while the canvas has a primary wrapper. Primaries are strong until the document ends, so a context lives as long as its canvas's wrapper, with whatever the page stored on it. That is right while the canvas is reachable. For an unreachable canvas it adds one object to a leak that exists
  (`HostData::remove_wrapper` has one production caller, the worker path; noted under `#11-wrapper-identity-component-migration`). The entity, the bitmap and the canvas wrapper are kept today already.
- Kept alive longer than today: the walker's filter, a list's entity vector, the context object. Each only while its holder is.

**What bounded the collection table.** Between turns, `unbind` did. After C2 only GC does. GC starts on `gc_bytes_since_last`, which counts objects at a fixed estimate and **not the entity vectors**. A page that calls `querySelectorAll('*')` per frame on 5,000 nodes makes 40 KB per frame that the trigger does not see.
With the threshold formula in `gc/collect.rs` (`live * 128`, at least 32 KB) thousands of such lists fit before a collection **[predicted: over 100 MB]**. One long script has this today; C2 would extend it to every page.

So C2 charges the vectors, as `Array` and `Map` do (`array_length.rs`, `collections.rs`): `LiveCollection::retained_bytes` (NEW) in `elidex-dom-api` gives the snapshot's capacity in bytes; the two allocation sites add it once, and `with_collection` adds the growth after `f`. It is one place because of §1.3. Decided by the rule that a table no longer
cleared needs another bound **[principle]**. The cost is more collections for such pages; limits in §5.

### 1.5 Questions 4 and 5 — changes between turns; resize; workers

**Live collections.** `refresh_if_stale` compares the cached version with `EcsDom::inclusive_descendants_version(root)`. The counter is in the `EcsDom`, not in the bracket, and every tree, text and attribute edit goes through `rev_version`, bound or not; `invalidate_world_projections` restamps every node **[read]**. No step at bind is needed.

| Host change between turns | Seen because |
|---|---|
| parser and frame inserts, `<output>` reset | tree edits |
| input typing, form reset of values | control state, not an attribute; no filter reads it |
| `selected` written by `init_form_controls`, `src` written by the frame loader | written without a version. The first runs in the four pipeline builders before the first script; no filter reads `src`. Receiver of the general case: `#11-ecs-component-write-capability` |
| animation frames | computed style only; no filter reads it |

`selectedOptions` looks at the `selected` attribute instead of selectedness; that is `#11-select-value-split-sot`, in one turn as across turns.

**2D.** Wrapper row and `Canvas2dContext` component are two facts: "this object is the context of that canvas in this VM", and the bitmap with its state. The component was never touched by `unbind`. `getContext('2d')` finds the registration and returns the same object.
Resizing resets the component in place (`reset_canvas_bitmap`), so a held context stays valid and shows an empty bitmap: "set bitmap dimensions" resets the context, it does not make a new one **[spec]**. A `<canvas>` with a context refuses `transferControlToOffscreen`, one without cannot have a kept row. Sending an `OffscreenCanvas` to a worker is not
implemented (`#11-offscreen-canvas-worker-transfer`); that work has to drop or refuse the registration in the sending VM.

**Workers.** `worker_thread.rs` and `sw_thread.rs` call `bind_worker` once and never `unbind`. Nothing was dropped there, and C2 changes nothing.

### 1.6 What C2 does not cover while it rests on C1 alone, and what O looks at again

C1 answers one question: does this VM belong to this World? No page can cause any of the following; each needs Rust code in this workspace (C1 §1.4, §1.5).

| # | Not covered | What the kept rows add | O |
|---|---|---|---|
| 1 | `HostData` moved between VMs (`install_host_data` + `host_data()`) | TreeWalker rows and 2D registrations are in `HostData`. Outside a bracket they were empty; now they travel, and `filter_object_id` and the registered `ObjectId`s name objects of the other heap. Collection rows stay behind (they are in `VmInner`) | closes the entry; re-check that no method hands out `&mut HostData` |
| 2 | objects moved between VMs (two `get_object_mut`, `alloc_object` with chosen bits) | a collection object put into another VM finds that VM's row of the same id, or none (throws) | closes the entries |
| 3 | two VMs on one World | each has its own rows; entity bits are right for both, the bitmap is shared as today | one owner makes the case impossible; nothing to change in C2 |
| 4 | another session on the same World | no kept row refers to the session | nothing |
| 5 | a World replaced inside a bracket through `&mut EcsDom` | reads in the rest of that bracket use old entities, as today; the next bind refuses | stays with C1's check |
| 6 | a dispatcher of one World installed in another | no kept row is updated by the dispatcher | nothing here; C4's concern |
| 7 | code inside `elidex-js` that does 1 or 2 by hand; an `Entity` passed to a public call | as 1 and 2 | outside for good (PM 1931) |

O's plan re-reads rows 1 and 2 and runs T1–T10 unchanged.

## §2. Coupled invariants

Axes: **H** rows survive a turn; **W** one World per VM (C1); **U** unbound outcomes; **R** released; **G** row ends with its object; **V** live view is current.

- **H × W** — a kept entity handle keeps its meaning only because a second World is refused. C2 must not land without C1. T10.
- **H × U** — the row's absence was the unbound check in five readers (options receiver, `has_indexed_setter`, `set_option`, walker getters, walker steps). Each gets the bound gate in the commit that keeps the row. T8, T9.
- **H × R** — the release drops what `unbind` no longer drops, also on the unbound `Drop` path. T11.
- **H × G** — nothing but GC ends a row inside a document, so GC must see its size. T12, T13.
- **H × V** — a live cache now outlives a turn; the version in the World decides, not the turn. T3.
- **U × R** — the bound test comes first, then the row: unbound keeps its default, released throws. T8, T11.
- **U × G** — an unbound read changes nothing: no active flag, no cache fill, no charge. T9.
- **R × G** — a released wrapper may stay on the heap; it is pruned as "no row". T11.
- **W × R** — a release does not free the VM for another World (C1). T10 runs without a release; C1's T2 covers the other half.
- **Independent** (no shared state): W × U (a refused bind leaves the VM unbound), W × G, W × V, V × U, V × R, V × G.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.2.6 Mixin ParentNode | `querySelectorAll` | "return the static result": members fixed | row of a static list, `with_collection` | ✓ | yes |
| WHATWG DOM §4.2.10 Old-style collections: NodeList and HTMLCollection | *live* | "must operate on the actual underlying data, not a snapshot" | `refresh_if_stale` across turns | ✓ | yes |
| WHATWG DOM §4.2.10.1 Interface NodeList | `length`, `item`, indices, iteration | static and live | `with_collection`, `try_indexed_get` | ✓ | yes |
| WHATWG DOM §4.2.10.2 Interface HTMLCollection | `length`, `item`, `namedItem`, names | live | same, `collection_named_item`, `prefix` | ✓ | yes |
| WHATWG HTML §2.6.4.3 The HTMLOptionsCollection interface | `add`, `remove`, `length` set, `selectedIndex`, indexed setter | receiver from an earlier turn | `require_options_collection_receiver`, `set_option` | ✓ | yes |
| WHATWG DOM §6.2 Interface TreeWalker | `root`, `whatToShow`, `filter`, `currentNode`, seven steps | *current* kept; filter kept | the shared walker check, `run_walker_step` | ✓ | yes |
| WHATWG HTML §4.12.5 The canvas element | `getContext` step 2, row "2d", column *2d* | "Return this's rendering context" | registration kept; `native_get_context` | ✓ | yes |
| WHATWG HTML §4.12.5.1 The 2D rendering context | *set bitmap dimensions* step 1 | resize in a later turn resets, same object | `reset_canvas_bitmap` (unchanged) | ✓ | yes |
| WHATWG HTML §4.12.5.1.3 The canvas state | drawing state | set in turn 1, used in turn 2 | component (unchanged) | ✓ | yes |
| WHATWG HTML §4.12.5.1.11 Drawing rectangles to the bitmap | `fillRect` | held receiver | `require_2d_context` | ✓ | yes |
| WHATWG HTML §4.12.5.3 The OffscreenCanvas interface | `getContext` step 2, row "2d", column *2d* | same object | registration kept | ✓ | yes |
| WHATWG DOM §4.9 Interface Element | *set an attribute* steps 4 and 6; *remove* step 3; *replace* step 5 | `Attr` held across turns — **not met**, PM 1863 | none; T14 ignored | ✓ | yes |

**Breadth**: K=2, M=12. **Split decision**: one PR. It is one slice of the umbrella, three commits, one release place. The unbound, released and second-World outcomes are **[VM-defined]**: no spec has a bind.

### §3.1 User-input touch audit

- The members in the table take page input. None gets a new argument path; the change is which receivers have a row.
- Newly reachable: script in a later turn now runs the real algorithm where it got a default or an exception. The largest is `options[i] = x`, `add` and `length =` on a held `select.options`, which edit the tree. They run bound, inside the same element-queue bracket as in the first turn **[read]**.
- A page decides how many lists it holds. Each holds 8 bytes per node, as a JS array of them would; the charge of §1.4 makes the unreachable ones go.

## §4. Tests

### Red first

State today is from reading, not from a run **[predicted]**. "Shell" tests go through `build_test_content_state`, `eval_script` and `pump_turn_within` in the new file `held_objects.rs` (NEW) under the event loop's `tests` directory; each turn is then a real bracket.

| # | Where | What | Today |
|---|---|---|---|
| T1 | shell | `ctx` taken in the first script; `fillStyle` set there; drawn on in a `setTimeout` callback run by the pump, and in a click listener. `getImageData` shows the first script's colour, `canvas.getContext('2d') === ctx`, and the canvas is marked dirty for the frame | exception in the callback |
| T2 | shell | `querySelectorAll` list held; next turn has the same length and nodes, also after one member was removed from the tree | length 0 |
| T3 | shell | live `getElementsByClassName`, `childNodes`, `form.elements`, `select.options`, `table.rows`, `document.forms` held; the tree is changed **between** turns through the `EcsDom` (insert, class edit), then read | length 0 |
| T4 | shell | `list.namedItem`, `for…of`, `Object.keys` on a held `HTMLCollection` | null / empty |
| T5 | shell | `select.options` held; next turn `opts[0] = option`, `opts.length = 1`, `opts.add(o)` change the select | throws or does nothing |
| T6 | shell | TreeWalker with a filter function, moved in turn 1, goes on from its *current* in turn 2; `filter` is the same object | `TypeError` |
| T7 | `tests_offscreen_canvas.rs` | T1's identity and drawing for `OffscreenCanvas`; and for `<canvas>` a resize between turns: same object, empty bitmap, still draws | `TypeError` |
| T10 | `tests_canvas.rs` | with a 2D context registered, binding a second World panics "belongs to another World" (`should_panic`; form of C1's T7) | after C1: green for the wrong reason, the registration is gone. The test asserts the registration first, with another message, so it is red |

### Guards — green before and after; red if a gate is forgotten

- **T8** — while unbound, called from Rust: every collection member, `opts[0] = x`, `Object.defineProperty(opts, 0, …)`, `opts.add`, `opts.length = 0`, `opts.selectedIndex` in both directions. Same outcomes as before C2. The three option writes must be in this list by name: without the gate they panic.
- **T9** — while unbound, each TreeWalker member throws; after a bind the walker steps on from where it was, so no active flag stayed set. A call to a 2D member throws and draws nothing.
- **T11** — after `teardown_document` and a rebind to the same World: every reader throws, none panics; and the engine's `Drop` on an unbound VM leaves the three tables and both registrations empty.
- **T12** — 2,000 turns, each making one `querySelectorAll('*')` list over 1,000 nodes and dropping it: the table stays under a fixed number of rows, and so does the sum of `retained_bytes`. Checked by row count, not by time. Red if the charge is left out.
- **T13** — walker and filter that refer to each other: gone after a GC, both tables empty. A held context survives a GC between turns.
- **T14** — `#[ignore = "#11-dom-api-attr-entity-model-unification"]`, the four `Attr` arms of U§5 C2: same object from `getAttributeNode` in the next turn; `setAttributeNode(a)` returns `a` and records nothing (step 4); after `removeAttribute` + `setAttribute` the held `a.value` is the old one; after a replace the held one is not changed by later writes.

`requestAnimationFrame` cannot be tested: the engine does not have it (`git grep -n -w -i requestAnimationFrame -- crates` = 0, control `setTimeout` hits) **[grep]**. The timer and the click listener of T1 are later brackets, which is what the defect needs; the frame callback goes to `M4-13:#raf-tick` (PM 3596).

### Existing tests

| Test | |
|---|---|
| `assigned_slot_rejects_canvas_context_on_same_entity` (`tests_shadow_dom/assigned_slot.rs`) | **flips**: both `rejectExpired()` terms become "still a valid receiver", and `getContext('2d') === context` is added. The rest, a context is not a slottable, stays |
| `options_collection_methods_no_op_when_state_cleared` (`tests_html_select_proto.rs`) | **changes; not in the umbrella**. It imitates `unbind` by clearing the table while bound, and expects silence. Bound without a row is now "released" and throws. Becomes a real unbind, same expectations |
| `live_collection_post_unbind_silent` (`tests_dom_collection/cross_layer.rs`) | goes with C1 |
| `collection_methods_after_unbind_return_safe_defaults`, `indexed_access_after_unbind_does_not_panic` (`tests_dom_collection.rs`) | stay |
| `tree_walker_current_node_setter_throws_when_detached` (`tests_traversal.rs`) | stays |
| `options_collection_unbound_fallback_uses_options_prototype` (`tests_html_select_proto.rs`) | stays |
| `attr_wrapper_cache_cleared_on_unbind`, `t2a_token_list_wrapper_caches_cleared_on_unbind` (`tests_named_node_map.rs`) | stay: they fix kinds that still drop |
| `typed_endpoints_are_synchronous_and_redraw_on_tree_changes` (shell, `typed.rs`) | stays; its comment "Vm::unbind clears collection state between eval_script calls" is false afterwards and goes |

The names were found by searching the test directories for `unbind` in test names, `live_collection_states`, `tree_walker_` and `count_wrapper_kind` **[grep]**. A pin that has none of these words would show up only in the test run.

## §5. Question 7 — cost at each turn

Nothing new walks a growing table. `Vm::unbind` already walks the whole `wrapper_store` with `retain`, and that store already grows with every node the page has touched, since primaries are kept. C2 adds one entry per canvas with a context and removes three `clear()` calls. The collection and walker tables are not visited at unbind at all;
GC walks them, as it does today **[read]**. So no measurement of `unbind`.

What can cost is the charge of §1.4: more collections for a page that makes many large lists. Measure that one thing, after commit 3, with the existing bench `crates/script/elidex-js/benches/dom_collection.rs` (three groups: no change expected) plus one new group, `querySelectorAll('*').length` in a loop over its 1,000-node tree.

| Bench | Limit, commit 3 against commit 2 | Also reported |
|---|---|---|
| new group | 1.10 | commit 3 against main: one long script is bounded only by GC on main too, so this shows what the charge changes there |
| the three existing groups | 1.02 | the same |

Over a limit: stop and ask the PM (PM 3596).

## §6. Size, commits, sweep, landing

Changed lines, estimated **[predicted]**:

| File | Lines now | Changed |
|---|---|---|
| `lifecycle.rs` | 661 | 70, mostly comments |
| `host/dom_collection.rs` | 718 | 90 |
| `host/legacy_own.rs` | 300 | 35 |
| `host/html_options_collection.rs` | 172 | 45 |
| `host/tree_walker_proto.rs` | 452 | 50 |
| `ops_element.rs`, `native_context.rs` | 837, 275 | 45 |
| `host/canvas/mod.rs`, `host/offscreen_canvas/mod.rs`, `wrapper_intern.rs` | 826, 421, 359 | 25 |
| `crates/dom/elidex-dom-api/src/live_collection/mod.rs` | 601 | 12 |
| tests | | 450 new, 40 changed |
| two plans, bench | | 60 |

About 370 changed lines of code and comments, and 490 in tests.

Over 1,000 lines: `vm/mod.rs` (2,840) and `object_kind.rs` (1,681), field and variant comments only, no split; `tests_dom_collection.rs` (1,163) is not touched, new VM tests go to the files named in §4.

**Commits**, each green, tests with the code they need:

1. *Collections and TreeWalker*: `with_collection`, the walker check, the release, T2–T6, T8, T9, T11, T13, the changed pin. Gates and kept rows in one commit (H × U).
2. *2D contexts*: retain and release, T1, T7, T10, the flipped pin, T14 with the `Attr` comment on the retain.
3. *Charge*: `retained_bytes`, T12, the bench group. It must be in the same PR as commit 1.

**Comments that become false**: `lifecycle.rs` — the paragraph above `live_collection_states.clear()`, the list of dropped kinds above the retain, the taxonomy (collections, walkers and 2D contexts join class 2, and its "String/Scope-keyed" goes); `wrapper_intern.rs` module doc ("cleared on `Vm::unbind`"); `host/html_options_collection.rs` (receiver doc, branch 2);
`host/tree_walker_proto.rs` (`whatToShow` getter, `currentNode` setter); `host/canvas/mod.rs` (`require_2d_context`) and the comment in the offscreen `canvas` getter; `ops_element.rs` (the "Post-unbind indexed access" paragraph); `host_data/mod.rs` (walker fields); `vm/mod.rs` (`live_collection_states`); `typed.rs`;
`HostDriver` in `crates/script/elidex-script-session/src/engine.rs` (a per-call unbind would tear down "live-collection" state). The phrase "must be cleared on unbind" stays at its C3 and IDB sites: CLAUDE.md searches for it (U§7 L-3).

**Landing list** (file + symbol):

- `#11-unbind-clears-held-object-state`: **stays open**, C2 done; left are C3 and C4.
- `#11-canvas-context-identity-across-batches-and-documents`: IMP 2 done — `Vm::unbind` retain and `require_2d_context`. IMP 1 stays with its Owner; to be measured again, since `require_2d_context` no longer compares documents **[read]**.
- `#11-dom-api-attr-entity-model-unification`: add T14 as its acceptance test.
- `#11-vm-host-receiver-brand-check-unification`: the 2D retain leaves its PR-1b (PM 1872); add the options writes in `legacy_own.rs` to its list of unbound outcomes.
- `#11-cross-batch-wrapper-identity`: re-evaluate; what is left of it is identity only, in the kinds of §1.2 marked so.
- `M4-13:#raf-tick`: add T1 with a `requestAnimationFrame` callback to its acceptance (PM 3596).
- `#11-offscreen-canvas-worker-transfer`: add "the sending VM's 2D registration".
- `docs/plans/2026-07-per-batch-unbind-document-lifetime-plan.md`: the two table rows "strict per-bracket pair" and "same-DOM-safe to keep clearing" get a note that U replaces them (U§7 L-2).
- Carved: nothing.

## §7. Open

- **O-0 (user, PM 3590)** — C2 before or after O. Recommendation: before. §1.6 shows that what O adds for C2 is rows 1 and 2, which no page can cause, while the defect is met by any page that keeps a canvas context.

**Settled by PM 3596**: the charge is in C2's own PR, with the limits of §5 (no slot for it: the bound would be gone from the day C2 lands); the `requestAnimationFrame` form of T1 goes to `M4-13:#raf-tick`; the two readers in `host/legacy_own.rs` get their gate in the commit that keeps the row.

## §8. Verified and not verified

- **Read at `f2e59927b`**: `Vm::unbind`, `teardown_document`, `WrapperKind` and its readers, every reader in §1.3, the GC prune, trace and trigger, `LiveCollection`, the version counter, both canvas crates, the worker entries, the tests named in §4.
- **Spec**: section numbers, steps and quotes looked up with `.claude/tools/webref`.
- **Not verified**: nothing was compiled or run. Predicted are: the red states in §4, that the list of pins is complete, the size, the 100 MB figure, the effect of the charge, and that `with_collection` can lend dom, string pool and row together (they are three separate fields, and `collection_named_item` does it today).
- **Umbrella against main**: line numbers have moved; the retain has grown by the CSSOM kinds; two readers and one pin were missing. The umbrella is corrected in the same PR as this plan.
