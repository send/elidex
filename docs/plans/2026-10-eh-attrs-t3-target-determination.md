# T3 `EH-attrs-at-creation-T3` — *determine the target of an event handler* follows the spec (per-PR plan-memo)

Nested PR **T3** of the standalone program `EH-attrs-at-creation` (umbrella
`docs/plans/2026-10-event-handler-attrs-at-creation.md`, "the umbrella"; owner: Layout lane, PM decision 25). It closes
slot `#11-event-handler-target-determination` (all four facets) and slot `#11-event-handler-attr-lookup-element-blind`
(PM decision 782). Its one unlanded prerequisite is **T3-pre**
(`docs/plans/2026-11-eh-attrs-t3-pre-subtree-created-event.md`, "the T3-pre memo"; PM decision 722), which provides the
creation event `MutationEvent::SubtreeCreated` (NEW: T3-pre). T3 is the prerequisite x3 of the umbrella's slice b.

**Rev 7 (2026-12-26).** Rev 6.5.1 was approved in November against `cee74989` / `fecfc646`. Two rulings
changed its premises and its proof, and main moved under it. Rev 7 is the one revision that brings the plan to main
`e01e9536a` (PM decisions 3561 and 3661; the rulings are
`handoff/architect/rulings/2026-12-25-t3-target-determination-ahead-of-prerequisites.md` r2 and
`handoff/architect/rulings/2026-12-26-t3-without-io-walk-scope.md` r2 in the PM's repository; "the 12-25 answer" and
"the 12-26 answer" are their second opinions, `handoff/architect/second-opinion/<same file name>@r1.answer.md`). Its
three questions were answered the same day by PM decision 3730, and the answers are in place (§10). What changed:

1. **K-0 is proven over sequences of operations, not by adding up single rows** (§1.2; PM 3561). A row's verdict
   composes over a sequence only if every row that writes one piece of state has the same verdict. Rev 6.5.1 had a
   "base" row (XW re-raw at insertion) beside a "spec" row (XW at a clone's creation) on one piece of state, the
   Window's handler entry, and their composition was equal to neither (the 12-25 answer's IMP 2).
2. **X-W ends in T3 for every Window-delegating pair** (D-T7). Rev 6.5.1 kept it for `body` × the 18
   WindowEventHandlers names until slice b's S-5. The 12-25 ruling left this to this revision; with it kept, IMP 2's
   sequence is worse than main and not the spec's. `is_x_w_pair` is not introduced. **PM decision 3730**: the PM's
   addition of `body` × the 18 to the pairs PM decision 129 (the user's) named; slice b owns no part of X-W any more.
3. **The Window's `onerror` compiled from a content attribute takes five parameters** (new D-T14). T3 makes that
   handler reachable (`<body onerror>`), and with one parameter it is equal to neither main nor the spec (the 12-25
   answer's IMP 3). In T3 by **PM decision 3730**.
4. **T3 does not wait for L3's io or tree-model program** (PM 3661; umbrella edge x12 removed). The chain is ig
   (landed, #1395 `771ff1039`) → T3-pre → T3. T3 calls the walker that is on main,
   `for_each_uncapped_shadow_inclusive(…, TemplateContentsWalk::Include, …)`; io later rewrites the type name and the
   visitor's arguments at T3's two calls with every other caller. R7, §8.2 and §9 are turned round: the units that
   land after T3 keep T3's cells green.
5. **A direct placement under a shadow root fires `Insert` on main** (#1082 `731201145`). OR-3, T-25 and CI-1 are
   re-derived; T-25 is a guard, not a detector of a missed creation.
6. **Every premise is re-measured at `e01e9536a`** (§0.2), and what landed PRs already did is dropped (§0.3).
7. **Ids.** Kept from rev 6.5.1, because other memos cite them: D-T1 to D-T13, OR-1 to OR-6, CI-1, FN-1, FN-2, the
   cell ids T-<n> and U-T<n>, R5 to R7, §4.5, and the item numbers of §8.1 and §8.3. Renamed: the premises are H-1 to
   H-23 (rev 6.5.1's H-T<n> are not carried) and the Window-delegating rows are WD-1 to WD-16 (rev 6.5.1's XW-<n> and
   EW-<n>). Not carried: rev 6.5.1's FN-3 to FN-6 and its seams S1 to S7, which the T3-a and T3-b memos cite. New: R8
   (rev 6.5.1's R8, the fragment path's cost, is in R5) and FN-7. A citation of a rev 6.5.1 id from another memo reads
   rev 6.5.1's text (below). D-T10's *Fallback* is R6.
8. History is removed, not layered. Rev 1 to rev 6.5.1 are in git: `git show
   e01e9536a:docs/plans/2026-10-eh-attrs-t3-target-determination.md` (rev 6.5.1, 2,161 lines; its changelog names the
   earlier revisions' shas). Decisions keep their ids (D-T1 to D-T13) and PM decision numbers.

**Rev 7.1 (2026-12-26)** closed the plan review of rev 7 (`handoff/layout/t3-plan-review-0730c6ab8.md`; one line per
finding in `handoff/layout/t3-plan-review-dispositions.md`), with PM decision 3739. In the design: the target function
takes `Option<ActiveDocument>` (D-T3: a worker has no Window), and the session crate decides the compile form (D-T14).
In the proof: foreign elements are a class of their own, and there are named exceptions to K-0 (§1.2). In the tests:
§5.2 is derived from a search.

**Rev 7.2 (2026-12-26)** closes the re-check of rev 7.1 (`handoff/layout/t3-plan-review-fa846f5b8.md`),
with PM decisions 3772 and 3778. Rev 7.1's exception E-2 was false (SVG and MathML elements have the
GlobalEventHandlers accessors since #1266) and is deleted; the accessors are now counted from the installers (§1.2).
The `svg` element × the 18 WindowEventHandlers names is not an exception but an **edge**: the DOM lane's
`SVGSVGElement` PR lands before T3. The FN part of the proof is rewritten; doing so raised Q-R5.

**Rev 7.3 (2026-12-26; this revision)** carries PM decision 3780 on Q-R5: **T3's bind pass also visits template
contents** (D-T15). It takes that part of slice b's S-1; E-1 is again the only named exception to K-0.

**Order (PM decisions 153, 722, 3661).** N1 → C0 → C1 → T3-a ∥ T3-b (all landed) → L3's ig (landed) → **T3-pre** →
**T3** → slice b. **The DOM lane's `SVGSVGElement` PR → T3's implementation PR** (PM decision 3778; §8.2, §9 item 2).
L3's tree-model program and io run in parallel with T3-pre and T3 and are not T3's predecessors.
PM decision 153 is the user's (2026-10-31): N1 → C0 → C1 → T3 → slice b.

**T3 is not split (PM 3561).** Everything that changes a target or a processing time ships in one PR with the
fragment creation path. PM decision 129 is the user's (2026-10-31); the option text the user saw: 「HEAD より悪い状態が
main に載らない。T3 は大きくなり、slice b の設計を少し先取りする。plan-review で確かめる」. That the outcomes of §1.2 which equal
neither main nor the spec (R-pipeline, E-1) do not break it is **the PM's reading** of that decision (PM 3730 (3), PM
3739 (1)), not the user's, and so is that D-T15 is inside its "slice b の設計を少し先取りする" (PM decision 3780): each is
reported to the user afterwards and can be reversed until T3 lands (§9 item 2). The
unification of the applied-name lookup (PM 782) ships inside T3, not earlier (PM 3561).

**Scope.**
- One function realises *determine the target of an event handler* (WHATWG HTML §8.1.8.1 Event handlers), steps 1–4,
  and every caller the spec gives it calls it: *synchronize event handlers* (content attributes, at every processing
  time) and the event handler IDL attribute getter and setter (both VM accessor pairs). Facets: (1) step 3, a node
  document that is not an active document → null; (2) step 4, the node document's relevant global object; (3) step
  1's `frameset`; (4) step 2's Window-reflecting body element event handler set. Step 1's class test is
  HTML-namespaced (D-T5).
- **Timing (D-T7; PM decisions 129, 153, 699, 705, 711, 3730).** A Window-delegating pair is delivered where the
  spec delivers it and nowhere else: at the element's creation (the first bind for the pre-bind tree, a clone, a
  fragment parse, DOMParser's build), at an attribute change and at an IDL write. It is never delivered at an
  insertion. Every element a clone or a fragment parse creates has every pair class processed at its creation.
- **The bind pass visits template contents** (D-T15; PM decision 3780), nested ones and the shadow trees in them included.
- **The one element-aware lookup** (PM decisions 782, 825; umbrella §4.1).
- **The Window's `onerror` parameter list** (D-T14; PM decision 3730).

**Not in scope.** The D-8 restriction (slice b's S-5) and processing at insertion for ordinary pairs (its S-1;
umbrella §1.4); the creation event, its fire points, its queue and every other consumer's migration (T3-pre); the
custom-element consumer's fragment cause (`#11-custom-element-upgrade-at-fragment-creation`, L3); `document.body`'s
class test (PM decision 133); the attribute namespace test (`#11-attribute-namespace-model`, PM decision 770); the
`HTMLFrameSetElement` interface (`#11-htmlframesetelement-interface`, compat, PM decision 130); CSP
(`#11-csp-inline-handler-enforcement`); multi-realm (B1).

## §0. Frame, premises, decisions

### §0.1 Coordinate frame

Every code `file:line` is an **`e01e9536a`** coordinate (origin/main, #1397, 2026-12-26), measured in the worktree
with `git grep -n` or `sed -n` at that head, and with `/usr/bin/grep` where a count decides something. T3's **base**
is main when T3's implementation branch is cut, after T3-pre lands; "main" below is `e01e9536a`, and §9 item 1
re-measures at the base. Spec text is `.claude/tools/webref` output of 2026-12-26 (§3's footnote). Paths are
abbreviated after first use: `session/…` = `crates/script/elidex-script-session/src/…`, `elidex-js/…` =
`crates/script/elidex-js/src/…`, `ecs/…` = `crates/core/elidex-ecs/src/…`.

Names that are T3-pre's and not on main: `MutationEvent::SubtreeCreated` (NEW: T3-pre) `{ root, cause }`,
`CreationCause` (NEW: T3-pre) with `CreationCause::Clone` (NEW: T3-pre) and `CreationCause::FragmentParse` (NEW:
T3-pre). `CloneScope` and `EcsDom::for_each_clone_created` are on main (RC-2a). L3's `WalkScope` (NEW: io) is not on
main and T3 does not use it.

### §0.2 Premises re-measured at `e01e9536a`

| ID | Premise | Command | Result |
|---|---|---|---|
| H-1 | One target function, two content-attribute callers | `git grep -n -w resolve_handler_target -- crates` | 10 lines: defined `session/event_handler_processing/mod.rs:317`; called at `mod.rs:145` (`process_handler_content_attributes`, every timing) and `session/event_handler_consumer.rs:463` (`handle_attribute_change`); the `use` (`:56`), one comment (`:564`), five test lines in `tests_applicability.rs` |
| H-2 | Main's target rule | `sed -n 312,330p session/event_handler_processing/mod.rs` | `scope == HandlerScope::Window && is_body_element(origin)` → `dom.window_entity().unwrap_or(origin)`, else `origin`. No step 3; no `frameset`; the reflecting six stay on the element; the Window is found by a scan of the World (`ecs/dom/global_root.rs:42`) |
| H-3 | The IDL path determines its target separately | `sed -n 334,365p` and `sed -n 418,487p elidex-js/vm/host/event_handler_attrs.rs` | normal pair (`native_event_handler_get` `:334`, `native_event_handler_set` `:351`): the receiver. Body pair (`native_body_weh_get` `:451`, `native_body_weh_set` `:469`), on `HTMLBodyElement.prototype` for `HandlerScope::Window` rows: `ctx.host().window_entity()` (`:460`, `:479`), no step 3; its receiver check `require_body_receiver` (`:430`) asks `is_html_body_element` (`elidex-js/vm/host/elements.rs:511`, T3-b) |
| H-4 | Steps 1–2 have one predicate, read by timings only | `sed -n 280,300p session/event_handler_processing/mod.rs` | `is_window_delegating_pair` (`:284`): `is_body_or_frameset` (`:296`, tag-only) ∧ (a `HandlerScope::Window` row ∨ the reflecting set). Not read by `resolve_handler_target`: the classifier and the target rule disagree on the reflecting six and on `frameset` |
| H-5 | The spec's callers | `webref body html event-handler-attributes` | the getter steps 1–2, the setter steps 1–2, *synchronize event handlers* steps 1–2: each determines the target and returns on null. Step 3's note: a `body` created in an active document but not connected still targets the Window |
| H-6 | `ActiveDocument` and its one constructor are on main | `git grep -n -E 'ActiveDocument \{' -- crates ':!*/tests/*' ':!*tests*.rs' ':!*test_*.rs'`; `git grep -n 'fn active_document' -- crates` | the type at `session/event_handler_processing/mod.rs:22` (two `pub` entities); one construction, `HostData::active_document` (`elidex-js/vm/host_data/engine_feature/bind.rs:459-463`: the bound document zipped with the cached Window, `None` when unbound); three `fn active_document`: that one, the `HostDriver` item (`session/engine.rs:605`) and its impl (`elidex-js/engine.rs:819`). Landed by the event-path PR (#1236 `f91403bd7`); event dispatch reads it for the Document's parent (`session/event_dispatch/mod.rs:169-171`) |
| H-7 | The consumer has no active document today | `sed -n 365,395p session/event_handler_consumer.rs`; `git grep -n -e 'new_pair' -e 'with_policy(' -- crates/script ':!*tests*'` | `EventHandlerAttributeConsumer { policy, removed }`; production construction `new_pair(policy)` at `elidex-js/vm/vm_api.rs:348` (it returns the `HandlerRemovals` half, #1362); `with_policy` is used by the session's test harness (`mod.rs:391`, `:399`) and one inline test (`event_handler_consumer.rs:566`). The document and the Window are resolved before the dispatcher is built (`vm_api.rs:266-285`), so `active_document()` is `Some` there |
| H-8 | Node document: C0b's one reader; insertion and `adoptNode` re-home | `git grep -n 'pub fn node_document' -- crates/core/elidex-ecs`; rev 6.5.1 H-T7, H-T8 | `EcsDom::node_document` (stored, never derived from position); N1's compile gate reads the same function (`session/scripting.rs:74`). Not re-read line by line in rev 7 (§10 *Not verified*) |
| H-9 | One Window per `Vm`, one World per `Vm` | `sed -n 464,478p elidex-js/vm/host_data/engine_feature/bind.rs`; `sed -n 266,285p elidex-js/vm/vm_api.rs` | the Window entity is created at the first bind and reused at every later bind; a `Vm` is refused at a bind to another `EcsDom` World (the world binding, `ecs/dom/world_binding.rs`). Rev 6.5.1's "unbind caveat" (a re-bind to another World would keep the old Window) is closed by structure on main |
| H-10 | The initial document is parsed whole, bound, and only then are its scripts run | `git grep -n -e 'fn run_initial_scripts' -e 'fn prepare_script_runtime' -- crates/shell` | `crates/shell/elidex-shell/src/pipeline.rs:132`, `:335` (read by the 12-25 ruling; not re-read here). So no script of the initial document runs before the bind pass |
| H-11 | `load` is dispatched at the Window | `sed -n 84,98p crates/shell/elidex-shell/src/pipeline/lifecycle.rs` | `DispatchEvent::new("load", window_target)`, not bubbling, with the legacy target override (#1318). A `<body onload>` on the body element never runs |
| H-12 | The Window is on an element's event path | `sed -n 162,190p session/event_dispatch/mod.rs` | the bound Document's parent is the Window, except for `load` (#1236). A Window's handler is a non-capture listener, so it runs for an event dispatched at an element only if the event bubbles. T3's cells that dispatch at an element use non-bubbling events (§6) |
| H-13 | Deactivation removes the entry | `sed -n 234,240p session/event_listener.rs`; `git grep -n 'deactivate_handler' -- crates ':!*tests*'` | `deactivate_handler` removes the listener entry (#1362 `bde7d7b7f`); both writers use it: `clear_inline_handler` (`mod.rs:350-358`, attribute removal) and the IDL setter with a non-object (`event_handler_attrs.rs:676-682`). A later activation appends a new entry |
| H-14 | A raw handler is compiled with one parameter | `sed -n 541,570p` and `sed -n 711,740p elidex-js/vm/host/event_handler_attrs.rs` | `ensure_event_handler_current(entity, id)` calls `lazy_compile_handler(name, body)`, which compiles `function name(event) { … }` for every target. The call side already passes five arguments to a Window `onerror` (`elidex-js/vm/host/event_handler_call.rs:36-58`) |
| H-15 | A direct placement under a shadow root fires `Insert` | `sed -n 613,642p ecs/dom/tree/mutation.rs` | `fire_after_insert` returns only when `node` itself is a shadow root (`:633`); the parent is not tested (#1082). Session cell `u9_shadow_direct_element_is_processed_at_its_insertion_only` (`session/event_handler_processing/tests_insertion_and_write.rs:207`) pins it |
| H-16 | The `Insert` arm's walk is the capped light tree | `sed -n 487,499p session/event_handler_consumer.rs`; `sed -n 485,493p ecs/dom/tree/walkers.rs` | `handle_insert`: `node` plus `traverse_descendants(node)` (`children_iter_rev`: light children, no shadow tree, no template contents) |
| H-17 | The walker on main reaches what T3 needs | `sed -n 76,112p ecs/dom/tree/walkers.rs` | `for_each_uncapped_shadow_inclusive<F: FnMut(Entity)>(&self, root, template_contents: TemplateContentsWalk, visit)`, `pub`: a node, then (with `Include`) its template contents fragment, then its shadow root, then its light children; uncapped, a `visited` set. It walks only what is reachable from `root`. Seven production calls pass a `TemplateContentsWalk` today (`git grep -n 'TemplateContentsWalk::' -- crates ':!*tests*' ':!*/tests/*'` minus the walker's own line: lines `ecs/dom/iframe_connection.rs:87`, `ecs/dom/tree/adoption.rs:151`, `elidex-custom-elements` `consumer.rs:209`, `elidex-form` `clone.rs:67`, `mod.rs:193`, `elidex-shell` `animation.rs:48`, `content/iframe/lifecycle.rs:587`); the bind pass passes `Exclude` (`mod.rs:193`) |
| H-18 | The clone path: one production entry, one event, internal `Insert`s | `sed -n 296,320p crates/dom/elidex-dom-api/src/node_methods/clone.rs`; `/usr/bin/grep -n 'append_child' ecs/dom/tree_clone.rs crates/dom/elidex-dom-api/src/node_methods/clone.rs` | `clone_node_with_shadow_honor` fires the clone event once, after the whole copy exists (`clone.rs:311`). The cloner appends each copy as it goes: light children (`tree_clone.rs:365`), a shadow root's children (`clone.rs:308`), template contents' children (`clone.rs:449`); with H-15 each fires `Insert`. `EcsDom::for_each_clone_created` (`walkers.rs:137`) visits the copy in creation order, light children before shadow children, and does not enter template contents |
| H-19 | Fragment parses return through one function | `git grep -n -e 'parse_fragment_progressive' -- crates ':!*tests*'` | `parse_fragment_progressive_checked` (`crates/dom/elidex-html-parser/src/lib.rs:313`), called at six sites, all in `session/mutation/html_fragment.rs` (`:100`, `:182`, `:217`, `:227`, `:245`, `:256`). `parse_fragment_progressive` (`lib.rs:303`) only wraps it and has no production caller. DOMParser reaches it through `apply_set_inner_html` (`crates/dom/elidex-form/src/inert_document.rs:141`) inside its own `DispatcherTake` window (`:117`, closed `:214`) |
| H-20 | Both parsers attach template contents before returning | `git grep -n 'attach_template_contents(' -- crates ':!*tests*'` | strict `crates/dom/elidex-html-parser-strict/src/tree_builder/shadow.rs:125`, tolerant `crates/dom/elidex-html-parser/src/convert.rs:327` (call sites read; the surrounding control flow is not, §10 *Not verified*) |
| H-21 | Script-reachable operations | `git grep -n -e adoptNode -e parseFromString -e setHTMLUnsafe -e outerHTML -- elidex-js ':!*/tests/*'`; the same with `importNode`, `createElementNS`, `insertAdjacentHTML` | present: `createElement`, `setAttribute` / `removeAttribute`, the IDL accessors, `innerHTML` (Element, ShadowRoot, template), `outerHTML`, `setHTMLUnsafe`, `DOMParser.parseFromString`, `cloneNode`, `adoptNode`, insertion and removal. 0 lines in `elidex-js` outside tests for `importNode`, `createElementNS` and `insertAdjacentHTML` (control: `adoptNode` → 4 lines); no `document.write`; `Range.createContextualFragment` is a stub |
| H-22 | The lookup's base | `git grep -n -w event_handler_attr_lookup -- crates \| wc -l`; `git grep -n -w is_event_handler_content_attribute_of -- crates \| wc -l` | 6 and 11 lines, as at `fecfc646`: the name-only lookup `mod.rs:305` with calls at `mod.rs:112`, `:235`, `:287` and `event_handler_consumer.rs:440`; the predicate `mod.rs:230` with calls at `mod.rs:110`, `:274` and `event_handler_consumer.rs:448` |
| H-23 | ig as landed gives T3-pre what it asked | `sed -n 1,78p ecs/dom/dispatcher_take.rs`; `git grep -n -e take_mutation_dispatcher -e 'DispatcherSlot::Taken' -- crates` | `EcsDom::take_mutation_dispatcher` is gone (0 lines; control: `DispatcherSlot::Taken` → 12 lines); only `DispatcherTake::open` writes `Taken` (`dispatcher_take.rs:29`); `close(self)` does its work in `close_in_place(&mut self)` (`:50`), which `TeardownWindow` also calls (`ecs/dom/tree/teardown.rs:85`); the private `restore` writes the slot directly (`:63-70`); `set_mutation_dispatcher` debug-asserts on `Taken` (`ecs/dom/mod.rs:273`); `begin_detached_fragment` returns `(DispatcherTake, Entity, Entity)` (`teardown.rs:422-425`). T3 reaches these only through T3-pre |

### §0.3 What landed since rev 6.5.1, and what it removes from T3

- **#1236 (event path).** `ActiveDocument` and `HostData::active_document()` exist (H-6). T3 adds neither; rev
  6.5.1's "NEW unless the event-path PR-B landed it" is settled. The Window is on element event paths (H-12), which
  replaces rev 6.5.1's H-T27 ("the Window is on no element's path").
- **#1362 (deactivate).** Removal of the attribute and an IDL write of null remove the listener entry (H-13). The
  12-25 answer's IMP 3, first half (the old slot reused after a deactivation) is closed on main; T3 pins it on the
  new target (cell T-31) and writes no code for it. The consumer's constructor is `new_pair` (H-7), and
  `handle_attribute_change` takes the consumer, not the policy.
- **#1082 (shadow-root placements).** H-15. OR-3, T-25 and CI-1 are re-derived (§2.1, §6).
- **#1318 (`load`'s target).** `load` at the Window carries the legacy target override (H-11). Its landing put a
  condition on facet (4) in the ledger: `<body onload>` runs once, with `event.target === document` and `this ===
  window`. T-E1 tests all three.
- **#1329, #1342 (Event attributes; handler return values).** They touch neither target determination nor
  processing time. #1342's five-argument call of a Window `onerror` is what D-T14's parameter list meets (H-14).
- **The world binding (VM lane).** H-9: rev 6.5.1's unbind caveat, its slot text and its risk R3 are dropped.
- **Not landed, not relied on:** the DOM lane's branch `dom-body-handlers` (`e6782cff5`); the 12-25 ruling keeps it
  out of main in its present form.

**Claims in the rulings and answers, checked against the code.**
- 12-26 ruling r1 condition 1 (a), "the parent half of `fire_after_insert`'s guard": wrong, as its own r2 says
  (H-15).
- 12-26 answer IMP 1, "the fire point is `_checked`'s success path": right (H-19). The T3-pre memo's §4.3 names the
  wrapper in the text the answer read; L3's plan at `6a1ac75c9` names `_checked`.
- 12-26 ruling, "the walker on main walks the needed set": right (H-17).
- 12-25 answer IMP 3, "the old slot is reused after a deactivation": **no longer true on main** (H-13, #1362
  landed after the answer's head `17bd40ac2`).
- 12-25 answer IMP 3, "`window.onerror` has one parameter": right (H-14).
- 12-25 answer's row "a head script before `<body>`": right, and it is the one page-level difference T3 exposes
  (§1.2 *R-pipeline*).
- L3's note that T3-pre's requirements (a) to (f) on ig are met: right (H-23).

### §0.4 Decisions

Pair classes (HTML-namespace elements unless stated): **WD** = Window-delegating = `body` or `frameset` × the 18
WindowEventHandlers names, and × the 6 Window-reflecting names (2 × 24 = 48 pairs); where main's behaviour differs
inside WD, **XW** = `body` × the 18 (main targets the Window) and **EW** = the other 30 (main targets the element).
**FN** = a foreign-namespace `body` / `frameset` with one of those names. **OR** = every other pair.

- **D-T1 — one function, every spec caller.** `determine_event_handler_target(dom, target, name, active:
  Option<ActiveDocument>) -> Option<Entity>` (NEW), `pub`, in `session/event_handler_processing/mod.rs`. `None` is the
  spec's null. Callers: `process_handler_content_attributes` (every timing), `handle_attribute_change`, and the VM
  getter and setter of both pairs. `resolve_handler_target` and `is_body_element` are deleted. The body pair keeps its
  receiver check and no longer chooses a target. The VmObject backend (`native_vm_event_handler_get` / `_set`) does
  not call it: its receivers are never `body` / `frameset` elements (stated in its docstring).
- **D-T2 — steps 1–2 are `is_window_delegating_pair`.** The function calls slice a's classifier and returns
  `Some(target)` when it is false, so classifier and target rule agree by construction. The classifier reads the
  name's scope from the umbrella §4.1's `event_handler_content_attribute_row` (NEW), after the class test (PM
  decision 782).
- **D-T3 — steps 3–4 over `ActiveDocument` (PM decisions 132, 441, 455).** Step 3: the target's node document
  (D-T4) equals `active.document`, else `None`. Step 4: `active.window`. The type and its one constructor are on
  main (H-6); T3 uses them. `Vm::bind` passes `active_document()` to the consumer it builds, and the VM accessors
  read it per call through one host helper. **The parameter is an `Option`, read only after steps 1–2**, which need
  no active document: with `None` a Window-delegating pair gives null and every other pair still gives its target.
  `HostData::active_document()` is `None` in two states. *Unbound*: the accessors return before the call, as on main;
  this is the host's only early return. *A bound worker or service worker VM*: it is bound to an internal document
  and has no Window, and its global (a `NodeKind::Worker` entity) comes through the same accessors, so
  `self.onmessage = f` must still reach step 1 (the two worker guards of §6.1, T-37). *Rejected:* a required
  `ActiveDocument` with `None` as a no-op in the host (a worker's handlers would store nothing).
  `EcsDom::window_entity` loses its only production reader (H-2) and is deleted, with the one `elidex-ecs` test
  line that reads it (`ecs/dom/world_binding.rs:205`) rewritten to read the entity's `NodeKind`. PM decision 132:
  the pair is browsing-context state, not a per-element fact; its ECS home is
  `#11-browsing-context-state-ecs-components`, decided with B1. `document_has_browsing_context`
  (`elidex-js/vm/host/document_accessors.rs:52`) keeps its body; one rustdoc sentence is corrected (PM 776; §5.3).
- **D-T4 — one node-document derivation: `EcsDom::node_document`.** The reader N1's compile gate uses. Unresolvable
  (`None`) is treated as `active.document`, the direction that gate takes; for a `body` / `frameset` it is
  test-built or dangling only.
- **D-T5 — step 1's class test is HTML-namespaced; `document.body` is not touched (PM decision 133).**
  `is_body_or_frameset` gains `EcsDom::is_html_namespace`. T3 needs it itself: under a tag-only test an SVG
  `body`'s `onfocus` would move from the element to the Window (cell T-9b).
- **D-T6 — order inside the IDL setter.** Receiver check → determine → `None`: return → slice a's
  `marshal_before_handler_write` → activate. The getter: receiver check → determine → `None`: null → read.
  In `handle_attribute_change` the target is determined before `process_before_handler_write` (PM decision 756).
- **D-T7 — delivery by class and time (PM decisions 129, 153, 699, 705, 711, 3730; rev 7).**

  | class | Bind | Creation (clone, fragment parse, DOMParser's build) | Insertion | HandlerWrite | attribute change, IDL setter |
  |---|---|---|---|---|---|
  | WD | delivered | delivered | **not delivered** | not processed | T3's target |
  | OR | once (K-1) | delivered, and marked | once, if unmarked (K-1) | D-8 | the element |

  Every delivery goes to `determine_event_handler_target`'s result (`None` → nothing). **Rev 7: the Insertion cell is
  "not delivered" for all 48 WD pairs (PM decision 3730).** Rev 6.5.1 kept the re-raw at every insertion for XW until
  slice b's S-5 and named that population `is_x_w_pair`; neither exists in rev 7. Grounds: *[spec]* DOM §4.2.3
  *insert* runs no step that sets a handler, so the write is not the spec's; *K-0* (PM decision 129's premise): with
  the write kept, the sequence SQ-2 of §1.2 is equal to neither main nor the spec; *one issue, one way*: one delivery
  rule for the class the target rule already treats as one. *Rejected:* keeping X-W for XW (SQ-2); (α) WD under the
  ordinary once rule (it delivers a DOMParser `body`'s attribute to the page Window at its first insertion, cell
  T-15b); (β) a timing-dependent target.
- **D-T8, D-T11 — (T3-a's and T3-b's, landed: #639, #642; ids kept).** Which names are an element's event handler
  content attributes, and `body`'s interface. T3 rewrites T3-a's `-> bool` predicate and the name-only lookup into
  the umbrella §4.1's one lookup at the three reader sites, which do not move (PM decision 782). The lookup returns
  a row exactly where the predicate was true.
- **D-T9 — `frameset`'s interface is compat (PM decision 130).** T3 changes only target determination for it, which is
  core because the algorithm itself names the element: step 1 asks for "a body element or a frameset element". What
  the missing interface leaves is exception E-1 of §1.2.
- **D-T10 — the clone path (PM decisions 153, 359).** DOM §4.4 *clone a single node* step 2.6 appends each
  attribute to the copy, which runs the attribute change steps at the copy's creation with the copy's node
  document. T3 consumes the clone's creation event in one consumer arm (§4.5).
  *Canonical writer (PM 377).* The cloner appends each copy as it goes, so every clone element **except the clone
  root** receives a clone-internal `Insert` before the clone's creation event (H-18; with H-15 a shadow root's
  direct children are included, which rev 6.5.1 excluded). The canonical writer of a clone's handler state is the
  creation arm. For OR the internal `Insert` writes the same raw value and mark, and Creation writes them again
  (the entry is reused, `mod.rs:341-345`); for WD the internal `Insert` writes nothing (D-T7). No script runs
  between the two. Creation bypasses the marked shortcut.
  *Order (PM 359).* Two elements of one clone collide only on a WD name with an active node document; the walk
  visits light children (DOM §4.4 *clone a node* step 5) before shadow children (step 6.7), as the spec creates
  them (cell T-16b).
- **D-T12 — the fragment path, whole (PM decisions 699, 705, 711).** HTML §13.2.6.1 *create an element for a
  token* step 25 appends each token attribute at the element's creation, with the document of its step 6: the **node
  document of the parse's target** (§13.4 *HTML fragment parsing algorithm* step 2), the element the markup goes into
  or, for `template.innerHTML`, the template's contents, whose document is I. T3 processes **every element reachable
  from the roots a fragment parse returned**, shadow trees and template contents included (PM 711 (3)), at its
  creation, every pair class, in the same consumer arm. DOMParser's build is processed when its window closes (the
  queue is T3-pre's). The walk does not share `handle_insert`'s collector (PM decision 713). *Rejected (PM
  decision 705):* a direct call from `mutation/html_fragment.rs` (it would route the policy and `ActiveDocument`
  into the policy-free mutation layer); WD only at Creation and the rest at placement (two processing points);
  per-entry-point scope.
- **D-T13 — creation in a document without a browsing context (PM decision 713, on the inert document).** The arm runs
  the same processing: for an element target the raw handler is set and the element is marked; for a WD pair step 3 is
  null. Compilation is deferred by N1's compile gate (*get the current value of the event handler* step 3.2), so the
  getter reads null there and the same raw value compiles once the node document is the bound one. T3 adds no code for
  the deferral, pins both halves (T-26, T-28), and corrects `inert_document.rs`'s rustdoc.
- **D-T14 — the Window's `onerror` from a content attribute has five parameters (rev 7; PM decision 3730).** HTML
  §8.1.8.1 *get the current value of the event handler* step 3.9: "If name is onerror and eventTarget is a Window
  object", the function is `function onerror(event, source, lineno, colno, error)`; otherwise `function name(event)`.
  On main no content attribute reaches the Window's `onerror` (it is not a WindowEventHandlers name), so the
  one-parameter form (H-14) is unobservable there; T3 delivers `<body onerror>` to the Window and makes it observable.
  **The session crate decides the branch**, where step 3's other arms are decided: `reconcile_event_handler`
  (`session/event_handler_reconcile.rs:80`) returns `HandlerReconcile::Compile { source, parameters }`, `parameters:
  HandlerParameters` (NEW) being `Event` or `WindowError`, from the entry's event type (`error`) and the entity's
  `NodeKind` (`Window`). The host builds the function text from it (`handler_script`) and decides nothing; the text is
  the spec's sourceText, so `toString()` shows the same list. This closes facet 2's signature half of
  `#11-event-handler-attribute-edge-cases` (§8.3 item 4). *Rejected:* leaving it to that slot (rev 6.5.1's R4): the
  outcome at T3 would be equal to neither main (`window.onerror` is null) nor the spec (a five-parameter function);
  comparing with `HostData::window_entity()` in the host (a second place that decides a step of the algorithm).
- **D-T15 — the bind pass visits template contents (PM decision 3780; the answer to Q-R5).** `process_bound_document`
  passes `TemplateContentsWalk::Include` (`mod.rs:193`). *[spec]* HTML §13.2.6.1 *create an element for a token* step 25
  appends the attributes of an element in template contents at its creation, like any other's; the bind is the
  creation-equivalent point of the pre-bind parse (umbrella K-6). *Why main excludes them:* the C1 plan's H-C15 records
  it, "`Exclude` stays for slice a's K-5 / K-6" (`docs/plans/2026-10-eh-attrs-c1-template-owner-document.md` §0.2 and §4.6
  item 3): before C1 the contents' node document was the active document, so a raw value there would have compiled and
  run. Since C1 it is the inert template document (its INV-C, §4.6 item 1), and that reason is gone. *Checked in the code
  at `e01e9536a`:*
  - *Null and silent while in the contents.* The getter (`read_event_handler`) and a dispatch (`resolve_callable`) both
    go through `ensure_event_handler_current` (`event_handler_attrs.rs`), whose gate
    `scripting_disabled_for_platform_object` (`session/scripting.rs`) is true where the node document is not the bound one;
    `reconcile_event_handler` then returns `Suppressed` and keeps the source.
  - *What makes it run afterwards* is the node document, not the insertion's `Insert`: the insertion adopts
    (`adopt_walk`, `ecs/dom/tree/adoption.rs`, which stamps the element and, with a host, its shadow tree), the gate is
    false, and the same raw source compiles at the next read or dispatch.
  - *No WD pair is delivered from there.* No HTML `body` or `frameset` is in template contents at the bind: the strict
    parser returns an error at either start tag "in body" (`modes/in_body.rs`; "in template" goes there), and the
    tolerant one (html5ever 0.40.1, `rules.rs`) follows HTML §13.2.6.4.7, whose tests a `template` on the stack always
    fails (§4.5 *Visit order*); no script has run (H-10). Step 3 is null in I as well.
  - *The walk's order is not observable.* Including the contents changes no relative order among the other nodes, and
    every pair in the contents is written to its own element, whose order is its own listener list's.
  - *A second bind does nothing:* `process_bound_document` returns at the document's mark before it walks.
  - *Cost:* once per document, one visit and one attribute scan per node in template contents. Beyond visits, an element
    there with a handler attribute gets its `EventListeners` entry (with a copy of the source) and its mark, as one in
    the light tree does; main made them at its first insertion, so a template that is never used now pays for them.

## §1. Shape and verdict

| Axis | Own invariant |
|---|---|
| A1 class (step 1) | `body` / `frameset`, HTML namespace (D-T5) |
| A2 names (step 2) | WindowEventHandlers members ∪ the reflecting six (D-T2) |
| A3 activeness (step 3) | `node_document` == `active.document`, else null (D-T3, D-T4) |
| A4 global (step 4) | `active.window` (D-T3) |
| A5 callers | *synchronize event handlers* at every time; getter; setter, both pairs (D-T1, D-T6) |
| A6 time of a WD delivery | bind, creation, attribute change, IDL write; never insertion (D-T7) |
| A7 creation by clone or fragment parse | every created element, every class, through one event (D-T10, D-T12, §4.5) |
| A8 compile form | the Window's `onerror` takes five parameters (D-T14) |

Coupled from outside: A9 N1's compile gate (same node-document reader); A10 C0's insertion adoption and A11 C1's
inert template document (landed); A12 T3-a's applicability and T3-b's `body` interface (landed); A13 T3-pre's
event and queue (x14); A14 the walker on main (`elidex-ecs`, L3's; no edge, §8.2); A15 RC-2a's clone walk
(landed).

### §1.1 Outcome changes at T3 (each toward the spec)

- A WindowEventHandlers name on a `body` whose node document is not active (a DOMParser document, an inert
  template document): main → the page Window; T3 → null at every caller.
- EW in the active document: main → the element; T3 → the Window. An initial `<body onload>` runs (H-11).
- No WD pair is written at an insertion: a `window.on<T>` write survives a later insertion or move of the element,
  and an attribute set while the element was outside the active document is not delivered when it moves in.
- A clone's and a fragment-parsed element's handler content attributes are processed at creation: an ordinary
  clone reads its function before any insertion; a `body` / `frameset` cloned or fragment-parsed in the active
  document writes the Window at creation; declarative shadow content and template contents of a fragment parse,
  and DOMParser's elements, carry their raw handlers from creation; template contents of the initial document, from
  the bind.
- A foreign-namespace `body` or `frameset` is not step 1's class: it is an ordinary element (FN rows). A page makes
  the `frameset` (§1.2 *FN*); a foreign `body` is made by the test harness only.
- `<body onerror>` compiles with the Window's five parameters.

### §1.2 Is T3 no worse than main? K-0 over sequences (PM decision 129's premise; PM 3561)

**Criterion (K-0).** For every sequence of operations and every observable, T3's outcome equals main's, or equals
the spec's. An outcome equal to neither is "worse". It holds with one named exception, E-1, at the end of this
section; the steps below that lean on it say so.

**Why rows did not prove it.** A table of single operations, each marked "equal to main" or "equal to the spec",
proves K-0 for a sequence only if every row that writes one piece of state carries the same mark. Two rows with
different marks on one piece of state compose into a third outcome. So the proof below is by state, not by row:
for each piece of state it shows that **every** T3 transition on it is the spec's, or that every one is main's.

**State.** (s1) For each event target and event type, the handler entry: absent, a raw source, or a callback, and
**its position** in the target's listener list (set at the first activation, kept until a deactivation, H-13).
(s2) Per element, the mark `HandlerAttrsProcessed`. (s3) Per document, the bind mark.

**Observables.** (o1) Which target runs the handler (a dispatch at the Window, at the element). (o2) The order of
the handler among the target's listeners. (o3) The IDL getter's value, on the element and on the Window. (o4) The
parameter list of a Window `onerror` compiled from a content attribute.

**Operations (H-21), on an element of class WD, FN or OR whose node document is A (the bound, active document), P (a
DOMParser document) or I (an inert template document).** bind (once, before any script, H-10); `setAttribute` /
`removeAttribute`; IDL set (a function, null) and get; `window.on<T> = …` and `window.addEventListener`; insertion
(it adopts, so it can change the kind); removal; `adoptNode`; creation by `cloneNode`; creation by a fragment parse
(with its placement in the same call); creation by DOMParser's build; dispatch.

**Transitions on the Window's entry and on a WD pair (s1 for WD).**

| Operation | Spec | T3 | Main |
|---|---|---|---|
| creation in A (clone; fragment parse; bind for the pre-bind tree) | synchronize: set raw, activate (position kept if already active) | the same (D-T7, D-T10, D-T12) | clone: nothing. Fragment: at the placement's `Insert`, XW → Window, EW → the element. Bind: XW → Window, EW → the element |
| creation in P or I | null target: nothing | nothing | nothing at creation |
| `setAttribute` in A | set raw, activate | the same | XW → Window; EW → the element |
| `setAttribute` in P or I | nothing | nothing | XW → the page Window; EW → the element |
| `removeAttribute` in A | deactivate: the entry and its position go | the same (H-13) | XW: the same on the Window; EW: on the element |
| `removeAttribute` in P or I | nothing | nothing | as in A |
| IDL set / get in A | the Window's entry, for a `body` and for a `frameset` (HTML §16.3.2: `HTMLFrameSetElement` includes `WindowEventHandlers`) | the same, **except `frameset` × the 18: no accessor (E-1)** | XW: the Window; EW: the element; `frameset` × the 18: no accessor |
| IDL set / get in P or I | return / null | return / null, except the same pairs (an ordinary property, as on main) | as in A |
| insertion, removal, `adoptNode` | nothing | **nothing** (D-T7, rev 7) | every insertion re-raws: XW onto the Window, EW onto the element |
| compile of a raw Window `onerror` | five parameters | five (D-T14) | not reachable from a content attribute |

Every T3 cell equals the Spec cell, except the IDL accessors of `frameset` × the 18 (E-1). So by induction over the
sequence, **from equal states T3 and the spec reach equal states after every operation, for every WD pair** and every
sequence without such an IDL access, and (o1) to (o4) are functions of the state. The start state is equal too: before
the bind nothing has run a script (H-10), and the bind pass writes what creation-time processing would have written
(umbrella K-6).

**Transitions on an FN pair: every T3 transition is the ordinary one.** At T3 a foreign `body` or `frameset` is an
ordinary element (D-T5), so its pairs follow the OR paragraph below. Its handlers are written by the content attribute
and by the IDL accessors alike (`SVGElement.prototype` and `MathMLElement.prototype` have the GlobalEventHandlers
names; the table below). **Pages make one:** in SVG or MathML content the HTML parser breaks out at a `body` start tag
but not at `frameset` (HTML §13.2.6.5; `BREAKOUT_TAGS` in the strict parser's `tree_builder/modes/foreign.rs:166`), so
`<svg><frameset onfocus=H>` is a foreign `frameset`, in the initial document and in every fragment parse. Its target is
the element on main, at T3 and in the spec (FN-1); the page Window is main's target only for a foreign `body` × the 18
(FN-2, harness only). Main takes the Window-delegating path: it never counts the pair as ordinary and re-raws it at
every insertion, over an IDL write too, so T3 differs from main in when the entry first appears (SQ-19) **and in what a
later insertion leaves** (SQ-24). In both T3 is the spec's, because the element was processed at its creation or at the
bind, in template contents too (D-T15, SQ-26).

**Transitions on an OR pair (the element's own entry and mark).** An element's silently written handler attributes are
processed at its creation (a clone, a fragment parse, DOMParser's build) or at the bind, before any script (the whole
pre-bind tree: light, shadow and template contents): delivered and marked (D-T7, D-T15). An element with none
(`createElement`, or created without one) is marked at its first `setAttribute` of an ordinary handler name, which is
then its only one (D-8). So every element that a production path makes with an ordinary handler attribute is marked before a
script can reach it, and every later T3 transition is the spec's: an insertion finds the mark and writes nothing, the write-side
entry returns at the mark, an attribute change and an IDL write act directly. (An element with silently written
attributes that nothing processed is test-built or created while unbound, `#11-unbound-attribute-writes-bypass-consumers`;
there T3 keeps main's once rule and D-8, unchanged.) The state of an OR pair is on its own element, so elements do not
interact. Hence each element's whole history is the spec's.

**An element in template contents that the bind marked (D-T15), at every step that reads the mark.** The mark has two
readers outside tests, `process_handler_content_attributes` and `process_before_handler_write`; `EventListeners` is read
per entity, never by a query over the World.
- *Insertion* (alone, inside its fragment, or with a host): the arm returns at the mark. Right: the raw value is there
  already, and an IDL or attribute write made in the contents stays.
- *Handler write, IDL or attribute change*, in the contents or after: the write-side entry returns at the mark and the
  write acts on the entry the bind made, so it replaces the value in the attribute's position; a removal deactivates it.
  Main's D-8 case (two names: the write is lost at the insertion) does not arise.
- *Clone* (of the element, its template, or `content`): neither the mark nor `EventListeners` is copied
  (`ecs/dom/tree_clone.rs`, the clone-policy table), so the copy starts unmarked and its Creation processes its
  attributes, as the spec's *append an attribute* does; an IDL value of the source is not copied, as in the spec.
- *Adopt:* no reader of the mark. `document.adoptNode(tpl.content)` makes the raw values compile with no insertion (INV-C
  (c)), the spec's outcome; on main they read null (T-47).
- *A later bind:* returns at the document's mark.

**Event targets that are not elements keep main's behaviour.** For a Document, the Window, and a worker's or a
service worker's global, step 1 returns the target without reading the active document (D-T3), as main's receiver
does; a VM object's accessors do not call the function (D-T1).

**Sequences checked (28).** Each was traced by hand on the code of H-1 to H-19 for main, on §4.2 for T3 and on the
spec text of §3; none was run. `L` is a listener added with `addEventListener`, `F` a function assigned to
`window.on<T>`, `H` the content attribute's handler; an order is the order of calls at a dispatch at the Window.

| # | Sequence | Main | T3 | Spec | T3 is |
|---|---|---|---|---|---|
| SQ-1 | (12-25 IMP 1) `h = createElement('html')`; `h.innerHTML = '<body onfocus=H>'`; read the new body's `onfocus`; dispatch `focus` at the Window | getter: a function (the element's own entry); `H` does not run | getter: a function (the Window's); `H` runs | as T3 | spec |
| SQ-2 | (12-25 IMP 2) DOMParser `<body onafterprint=H>`; `adoptNode` into A; clone it; add `L`; `window.onafterprint = F`; insert the clone; dispatch | `L`, `H` | `F`, `L` | `F`, `L` | spec. With rev 6.5.1's X-W kept for XW: `H`, `L`, equal to neither |
| SQ-3 | (12-25 IMP 3) `body.setAttribute('onresize', H)`; `removeAttribute`; add `L`; `window.onresize = F`; dispatch | `L`, `F` | `L`, `F` | `L`, `F` | both (H-13) |
| SQ-4 | (12-25 IMP 3) `body.setAttribute('onerror', …)`; read `window.onerror.length` | `window.onerror` is null | 5 | 5 | spec (D-T14). Without D-T14: 1, equal to neither |
| SQ-5 | `body.setAttribute('onhashchange', H)`; `window.onhashchange = F`; move the body; dispatch | `H` (re-raw) | `F` | `F` | spec |
| SQ-6 | body in A with `onresize=H` set; move it into a DOMParser document; `removeAttribute('onresize')`; dispatch `resize` | nothing runs at the Window (the entry was the element's) | `H` (null target at the removal: no deactivation) | `H` | spec |
| SQ-7 | DOMParser `<body onscroll=H>`; insert it into A; read `window.onscroll`, the body's `onscroll` | null; a function | null; null | null; null | spec |
| SQ-8 | `b = createElement('body')`; `b.setAttribute('onfocus', H)`; `window.onfocus = F`; `c = b.cloneNode()`; read `window.onfocus`; insert `c`; read again | `F`; `F` | `H`'s function; the same | as T3 | spec |
| SQ-9 | a host with a `body` in its clonable shadow tree and a `body` as light child, each with `onfocus`; `window.onfocus = F`; deep clone; call `window.onfocus` | `F` | the shadow body's | the shadow body's | spec (D-T10 *Order*) |
| SQ-10 | `window.onfocus = F`; `documentElement.innerHTML = '<frameset onfocus=A><frameset onfocus=B>'`; call `window.onfocus` | `F` | `B` | `B` | spec (§4.5 *Visit order*) |
| SQ-11 | DOMParser `<p onclick=A onfocus=B>`; `p.onclick = F`; insert into A; click | `A` (the first insertion re-raws over `F`) | `F` | `F` | spec (D-T13) |
| SQ-12 | `el.innerHTML = '<template><p onclick=A onfocus=B></p></template>'`; take `p` from the contents; `p.onclick = F`; insert into A; click | `A` | `F` | `F` | spec |
| SQ-13 | `s.innerHTML = '<p onclick=A>'` on a shadow root `s`; click `p` | `A` runs (H-15) | `A` runs | `A` runs | both |
| SQ-14 | `d = createElement('div')`; `d.setAttribute('onclick', A)`; `d.setAttribute('onfocus', B)`; `c = d.cloneNode()`; `c.onclick = F`; insert `c`; click | `A` (unmarked clone, two attributes: the write does not process, the insertion re-raws) | `F` | `F` | spec |
| SQ-15 | `b = createElement('body')`; `b.setAttribute('onhashchange', H)`; `dp.body.append(b)`; `b.onhashchange = F`; `el.append(b)`; read `window.onhashchange` | `H`'s function (the setter wrote `F` on the page Window, the insertion re-raws) | `H`'s function (the setter returned in P; no write at either insertion) | as T3 | both, by different routes |
| SQ-16 | (FN) `el.innerHTML = '<svg><frameset onfocus=H></frameset></svg>'`; dispatch `focus` at the `frameset`; move it; dispatch again | `H`, `H` | `H`, `H` | `H`, `H` | both |
| SQ-17 | (FN) the same with `onhashchange`; read `window.onhashchange`; dispatch at the element | null; `H` | null; `H` | null; `H` (SVG2 §15.8) | both |
| SQ-18 | (FN) `<svg><frameset onfocus=H>` in the initial document; dispatch; move; dispatch | `H`, `H` | `H`, `H` | `H`, `H` | both |
| SQ-19 | (FN) clone SQ-18's element; dispatch at the clone before any insertion | nothing | `H` | `H` | spec |
| SQ-20 | (FN) DOMParser `<svg><frameset onfocus=H>`; dispatch in P; insert into A; dispatch | nothing; `H` | nothing; `H` | nothing; `H` | both |
| SQ-21 | (FN) SQ-18's element: `removeAttribute('onfocus')`; add `L` to it; `setAttribute('onfocus', H)`; dispatch | `L`, `H` | `L`, `H` | `L`, `H` | both |
| SQ-22 | `f = createElement('frameset')`; `f.setAttribute('onhashchange', H)`; `f.onhashchange = F`; dispatch at the Window | nothing | `H` | `F` | **neither: E-1** |
| SQ-23 | `c` = a clone of an SVG `<rect onclick=H>` (or of a MathML `<mi onclick=H>`); `c.onclick = F`; click `c` before any insertion | `F` (the write processes the clone's only handler attribute first, then `F` replaces it) | `F` (raw `H` at creation, then `F`) | `F` | both (T-40) |
| SQ-24 | (FN) SQ-16's `frameset` `f` (from `innerHTML` or the initial document); `f.onfocus = F`; move `f`; dispatch `focus` at `f` | `H` (re-raw over `F`) | `F` | `F` | spec (T-39) |
| SQ-25 | `el.innerHTML = '<svg onhashchange=H></svg>'`; `c = el.firstChild.cloneNode()`; `c.onhashchange = F`; dispatch `hashchange` at `c`. **All three with the DOM lane's `SVGSVGElement` PR landed** | `F`, by SQ-23's route (`native_event_handler_set` on the element; the pair is ordinary, the namespace is SVG) | `F` | `F` (step 1 returns the element) | both, **under the edge only** (T-41). Without that PR the write makes an ordinary property: main nothing, T3 `H`, equal to neither |
| SQ-26 | (FN) initial document `<template><svg><frameset onfocus=H onclick=G></frameset></svg></template>`; take the `frameset` `f` from the contents; `f.onclick = F`; insert `f` into A; click | `F` (`onfocus` does not count for D-8, so the write processes `onclick` and marks) | `F` (marked at the bind) | `F` | both (T-42). With the bind pass of main: `G`, equal to neither |
| SQ-27 | initial document `<template><b onfocus=H onclick=G></b></template>`; take `b` out; `b.onclick = F`; insert `b`; click | `G` (two names: the write does not process, the insertion re-raws) | `F` | `F` | spec (T-43, T-44) |
| SQ-28 | initial document `<template><b onclick=H></b></template>`; take `b` out; add `L` to it; insert `b`; click | `L`, `H` | `H`, `L` | `H`, `L` | spec (T-46) |

**Result: of 28 sequences, 27 equal main or the spec (SQ-25 under the edge), and 1 equals neither: SQ-22 (E-1,
accepted).** Three more would be worse without D-T7's and D-T14's rev 7 changes (SQ-2, SQ-4) and D-T15 (SQ-26).

**The accessors, counted from the installers.** An exception of E-1's kind needs a name that is an element's event
handler content attribute, has an accessor in the spec, and has none in elidex. The names of `EVENT_HANDLER_ATTRS` are
installed by scope through `install_event_handler_attrs` (`elidex-js/vm/host/event_handler_attrs.rs:77`) and
`install_body_weh_delegation` (`:218`), and by nothing else; below, paths are under `elidex-js/vm/host/`, and *G* =
the `Global` and `DocumentElement` rows, *W* = the 18 `Window` rows.

| Object | Installed in elidex, by | Specification | Content attribute without its accessor |
|---|---|---|---|
| every HTML element | *G*: `install_element_mixins` (`html_element_proto.rs:110`, `:168`) | `HTMLElement includes GlobalEventHandlers` | none |
| HTML `body` | and *W*: `register_html_passive_brand_only_prototypes` → `install_body_weh_delegation` (`html_passive_protos.rs`) | `HTMLBodyElement includes WindowEventHandlers` | none |
| HTML `frameset` | *G* only (no prototype of its own) | `HTMLFrameSetElement includes WindowEventHandlers` | *W*: **E-1** |
| every SVG element | *G*: `register_foreign_element_prototypes` (`foreign_elements.rs:16`) | `SVGElement includes GlobalEventHandlers` | none (*W* and `DocumentOnly` names are content attributes there, SVG2 §15.8, with no accessor in the spec either) |
| SVG `svg` | *G* only at `e01e9536a` | `SVGSVGElement includes WindowEventHandlers` | *W*: **closed by the edge** (PM decision 3778) |
| every MathML element | *G*: the same function (`foreign_elements.rs:19`) | `MathMLElement includes GlobalEventHandlers` | none (*W* names are not content attributes there) |
| Window; Document | *G* without `DocumentElement`, and *W* (`window.rs:682`); *G* and `DocumentOnly` (`document.rs:342`) | both mixins; `GlobalEventHandlers` and Document's own | no content attributes |
| worker and service worker globals; `Worker`; VM objects | fixed lists (`event_handler_attrs.rs:99`, `:132`; `:115`; `:192`) | — | no content attributes |

So the gaps are two, `frameset` × *W* and `svg` × *W*; with the edge, **one named exception, E-1**.

**Named exception to K-0: E-1 — `frameset` × the 18 WindowEventHandlers names (SQ-22).** Cause: there is no
`HTMLFrameSetElement` interface (HTML §16.3.2; `#11-htmlframesetelement-interface`, compat, owner VM P4, taken up after
the installer's PR 3 lands, Re-eval 2027-03-31), so `f.on<T> = F` makes an ordinary property. T3 does not own it. Main
and T3 both differ from the spec; at T3 only the content attribute's side comes closer to it, so `H` runs where main
ran nothing. No handler that a UA-dispatched event ran on main stops running (a script that dispatches `hashchange` at
the `frameset` itself ran `H` on main and runs nothing at T3, as the spec: P3 of §5.2). Accepted by the PM (PM decision
3739 (1)) as a reading of PM decision 129, reported to the user afterwards, reversible until T3 lands (§9 item 2).

**What the proof does not cover, stated plainly.**
- **R-pipeline (a page-level difference T3 exposes; not a sequence of the table above).** The proof is over
  sequences of operations **as elidex executes them**. For one markup the spec can execute a different sequence:
  a parser-blocking script in `<head>` runs **before** `<body>` is created, while elidex (main and T3 alike) parses
  the whole document, binds, and then runs the scripts (H-10). Take `<head><script>addEventListener('load',
  L)</script></head><body onload=H>`. Spec: `L`, `H`. Main: `L` only (`H` is on the body element and never runs).
  T3: `H`, `L`. Read on markup, T3's order is equal to neither. It is the order main already
  has today for `<body onhashchange=H>` (XW) against a head script's listener; T3 extends it to the 30 EW pairs,
  for which main ran nothing. It is caused by when scripts run relative to the parse, which T3 does not own and
  cannot fix. The same reading applies to a head script that assigns `window.onload = F`: the spec's later
  attribute wins (`H`), main and T3 run `F`, equal to each other. **PM decision 3730: on this page `H` runs after
  T3, in the order `H`, `L`. Decided by the PM, reported to the user afterwards; the decision can still be
  reversed after that report, until T3 lands** (checked at §9 item 2). The cause is recorded on
  `#11-parser-blocking-script-execution` (§8.1 item 7).
- **Elements with no creation event that carry attributes.** No production path makes one after T3 (H-21: the
  creating operations are all covered). A future creation path that bypasses the cloner entry or the fragment
  return point would leave its WD pairs undelivered, where main delivers them at the insertion (R6).
- The traces are by reading. The cells of §6 are what run.

### §1.3 Edge density, and the splits that were weighed

**Edge-dense**: eight own axes meet in one algorithm with three spec callers and two creation causes, bounded by seven
outside couplings (§2). CLAUDE.md "Edge-dense work" applies; plan-review is mandatory. T3 is a per-PR slice under the
approved umbrella (the rule's base case). Breadth: `.claude/tools/webref coverage-map html 2.1.4 html 8.1.8.1 html
8.1.8.2 html 7.3.2 html 8.1.3.3.4 html 13.2.6.1 html 13.4 html 13.2.6.4.4 html 13.2.6.4.7 html 13.2.6.4.16 html
13.2.6.5 html 8.5.1 html 16.3.2 html 4.12.3 dom 4.4 dom 4.9 SVG2 15.8` → 3 specs, 17 entries, "ok → single PR scope" (2026-12-26).
Preflight counts §3's 22 rows and recommends a split; the answer is the next paragraph.

**Not split (PM 3561).** A part that changes a target or a time cannot land before the creation paths: without the
fragment path a fragment-parsed `<body onfocus>` is delivered nowhere and its getter reads null (SQ-1); without the
clone path a cloned EW attribute is delivered nowhere; D-T7's Insertion cell and the creation paths are one change
(SQ-2). Steps 3–4 alone, for the pairs main already delegates, would pass in one direction; PM decision 756 keeps
them in T3 so that no intermediate state of D-T1 lands. The content-attribute callers and the IDL callers cannot be
split in either order: `body.setAttribute('onfocus', X)` would write the Window while `body.onfocus` reads the element,
or the reverse. Carved: T3-a, T3-b (PM decisions 741 (3), 767) and T3-pre (PM decision 722). D-T14 alone could land
earlier; it stays because nothing on main can observe or test it before T3 (PM decision 3730). (Rev 6.5.1's §1.3
tabled these seams as S1 to S7.)

## §2. Coupled invariants

- **A1×A2** — steps 1–2 are one conjunction; a `frameset` passes A1 for every A2 name.
- **A1×A12** — the lookup's `(Html, Window)` arm asks `is_body_or_frameset` inside the HTML namespace, so D-T5's
  clause changes none of its answers. A foreign `body` is neither step 1's class nor an `HTMLBodyElement`.
- **A2×A5** — the normal IDL pair asks A2 too: `body.onfocus` (the `HTMLElement` accessor) → the Window (T-5).
- **A3×A5** — null at each caller: content attribute → no set and no deactivation; getter → null; setter → return.
- **A3×A6** — a WD pair's target is read at the writer's time only; a later move changes no entry (SQ-6, SQ-7).
- **A3×A7** — a clone's node document is its source's, a fragment-parsed element's is the parse target's (D-T12), a
  DOMParser element's is the DOMParser document, template contents' is I: step 3 at Creation follows from that alone
  and does not ask whether the element is connected (T-23, T-24).
- **A3×A9** — one reader: step 3 and N1's compile gate cannot disagree on a node's document; a raw value set at
  creation in P or I reads null until the node document is the bound one (T-26, T-28).
- **A3×A10, A3×A11** — the node document follows the last insertion or `adoptNode` (C0); template contents and
  their clones are in I (C1).
- **A4×A5** — `ActiveDocument` has one constructor and two readers of it (the consumer at bind, the accessors per
  call). Where there is none (a worker), only step 1's and 2's answers are left (D-T3).
- **A5×A8** — the compile form depends on the entry's target (the Window) and name, not on the caller: a raw
  `onerror` reaches the Window only through D-T1, and is compiled the same at a getter and at a dispatch.
- **A6×A7** — at creation every class is delivered; afterwards an insertion delivers no WD pair and finds OR
  marked. A clone-internal `Insert` before the creation event writes OR with values Creation writes again and
  writes no WD pair (D-T10). On the fragment path no `Insert` reaches a consumer before Creation, and Creation's
  walk contains every element the placement's `Insert` visits.
- **A6×A13** — Creation precedes the placement when no window encloses the parse and follows it inside DOMParser's
  window, whose `Insert`s reach no consumer (the T3-pre memo §2 Q3×Q4); in both, Creation is the first write any
  consumer makes to the created elements, and no script runs in between.
- **A7×A12** — a created element's attributes pass the applicability test: Creation runs through the processing
  function, whose snapshot the lookup filters (U-T7 (iv)).
- **A7×A14** — the fragment walk's set and order are the walker's on main (H-17). A change to either by a unit
  that lands after T3 is that unit's to keep T3's cells green (§8.2).
- **A7×A15** — the clone walk's set and order are RC-2a's `for_each_clone_created`, followed by each first-level
  template's contents through the walker of A14 (T-16b pins the order).
- **A1×A5** — a `frameset` has step 1's class, but only the reflecting six of its names have an accessor: E-1.
- **A2×A8, A7×A8** — `onerror` is not a WindowEventHandlers name; it reaches the Window only through the reflecting
  set, by a write, a clone or a fragment parse alike, and compiles there with five parameters.
- **A8×A9** — the compile gate comes before the form: a raw Window `onerror` under a firing gate stays raw.
- **A2×A9** — N1's cell C8h (`dd.body.setAttribute('onfocus', …)`) keeps its values by another route: no entry is
  written, where main's gate suppressed one.
- **A5×A9** — the getter determines the target before N1's reconcile reads the value (getter step 1 before step 3).
- **A5×A7** — the creation arm is a caller of D-T1, not a second target rule.
- **A5×A12** — the applicability test is on the content-attribute callers only; an accessor exists only where the
  interface has the name.
- **Pairs not listed** restate one above or do not meet; A4 is read only with A3.

### §2.1 Enumeration: class × time × document kind

Document kinds: **A**, **P**, **I** (§1.2), **U** (no resolvable node document; test-built). The table is the
per-operation record; §1.2 is the proof. "spec" = T3 equals the spec and differs from main; "both" = all three
equal. Every WD row is "spec" or "both" (§1.2's rule) but for the IDL accessors of `frameset` × the 18, which are
absent on main and at T3 (E-1). FN and OR rows are per operation.

| Row | Class | Operation | Kind | Main | T3 | Spec | T3 is | Cells |
|---|---|---|---|---|---|---|---|---|
| WD-1 | XW | bind | A | Window | Window | Window | both | E4 (shell) |
| WD-2 | EW | bind | A | element | Window | Window | spec | T-E1, U-T2 |
| WD-3 | XW | attribute change, set, get | A | Window | Window | Window | both | T-8a, C20 (i) |
| WD-4 | EW (for `frameset` × the 18 the attribute change only: E-1) | attribute change, set, get | A | element | Window | Window | spec | T-4 to T-7, T-8b, T-23, T-24 |
| WD-5 | XW | attribute change, set, get | P, I | page Window | nothing / return / null | the same | spec | T-1, T-2, T-36, C17, C18 |
| WD-6 | EW (as WD-4) | attribute change, set, get | P, I | element | nothing / return / null | the same | spec | T-6b, T-17, U-T3 |
| WD-7 | XW | insertion into A | any | re-raw onto the Window | nothing | nothing | spec | C8, T-30, U2 |
| WD-8 | XW | insertion into P | any | re-raw onto the page Window | nothing | nothing | spec | T-3, T-22c |
| WD-9 | EW | insertion | any | re-raw onto the element | nothing | nothing | spec | T-14, T-15, C19b, C19c |
| WD-10 | WD | clone | A | nothing at creation | Window at creation | the same | spec | T-16, T-16b, T-20b, P3 |
| WD-11 | WD | clone | P, I | nothing at creation | nothing (null) | nothing | both | U-T7 |
| WD-12 | WD | fragment parse | A | at the placement: XW Window, EW element | Window at creation | the same | spec | T-22, T-22b, T-22d, T-29 |
| WD-13 | WD | fragment parse; DOMParser's build | P, I | nothing at creation (XW re-raw'd at a placement in P) | nothing | nothing | spec | T-15b, T-22c |
| WD-14 | WD | attribute change, set | U | XW Window; EW element | Window | no such state: VM-defined (D-T4) | VM-defined | U-T1 |
| WD-15 | WD | removal of the attribute, IDL null | A | the entry removed on main's target | removed on the Window | the same | spec for EW | T-31 |
| WD-16 | `body` × `onerror` | compile | A | not reachable | five parameters | five | spec | T-32 |
| FN-1 | SVG or MathML `body` / `frameset` × a reflecting name; SVG `frameset` × the 18 | attribute change | any | element | element | element (SVG2 §15.8 for SVG) | both | T-9b, T-39 |
| FN-2 | SVG `body` × the 18 (harness only) | attribute change | any | Window (tag-only) | element | element (SVG2 §15.8: "available on all SVG elements") | spec | T-9 |
| FN-7 | FN pairs | bind, creation, insertion | any | nothing at creation; re-raw at every insertion (tag-only classifier) | as OR-1 to OR-7 | nothing at an insertion | as OR-2 to OR-7 (main differs: §1.2 *FN*) | U-T6, U-T12, T-39, T-42 |
| OR-1 | OR | every operation on an element that neither a creation event nor the bind reached (test-built, or created while unbound) | any | element; once at the first insertion; D-8 | the same code path | at creation | main (unchanged) | slice a's cells |
| OR-2 | OR | clone | any | nothing at creation; processed at the first insertion | at creation, marked | at creation | spec | T-20, T-38, C9 |
| OR-3 | OR | fragment parse, light tree, **under a shadow root included** | any | at the placement's insertion (H-15) | at creation, marked | at creation | both (no script between creation and placement) | T-25, U-T9 |
| OR-4 | OR | DOMParser's build, then an IDL write, then insertion into A | P → A | the first insertion re-raws over the write | at creation; the write stays | the same | spec | T-26, T-26b |
| OR-5 | OR | fragment parse, declarative shadow content | A | not processed (H-16) | at creation | at creation | spec | T-27, U-T9 |
| OR-6 | OR | fragment parse or DOMParser's build, template contents | I → A | unprocessed until the first insertion into A, which re-raws over a write | at creation; the write stays | the same | spec | T-28, T-34, U-T9 |
| OR-7 | OR | bind, template contents of the pre-bind parse (nested, and shadow trees in them), then a write, then insertion into A | I → A | unprocessed until the first insertion into A, which re-raws over a write; in a shadow tree whose host is inserted: never | at the bind, marked; the write stays | at creation | spec | T-43 to T-47, U8 (ii) |
| CI-1 | OR, WD | clone-internal `Insert` (every clone element but the root, H-18) | the copy's | OR: element, marked. XW: the page Window. EW: the element | OR: the same values, written again at Creation. WD: nothing | no step | both for OR; spec for WD | T-16c, T-16d |

Rows not listed follow a listed one: a later bind processes nothing (the bind mark); the bind pass walks only the
bound document and its template contents, where the parser makes no HTML `body` or `frameset` (D-T15), so WD in P or I at
bind does not occur.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.1.8.1 Event handlers | *determine the target of an event handler* steps 1–4 | 1 not an HTML body/frameset → the target; 2 not a WindowEventHandlers member and not reflecting → the target; 3 node document not active → null; 4 → the active document's Window | `determine_event_handler_target` (NEW) in `crates/script/elidex-script-session/src/event_handler_processing/mod.rs`, replacing `resolve_handler_target` (`:317`) | ✓ | yes |
| WHATWG HTML §2.1.4 DOM trees | *attribute change steps for the HTML Standard* steps 1, 12 | 1 a non-null attribute namespace → return (not modelled, `#11-attribute-namespace-model`); 12 localName is the name of an event handler content attribute on the element → *synchronize event handlers* | step 12's test: `event_handler_content_attribute_row` (NEW), at the three readers | ✗ | yes |
| WHATWG HTML §8.1.8.1 Event handlers | IDL getter steps 1–3 | 1–2 null target → null; 3 the current value | `crates/script/elidex-js/src/vm/host/event_handler_attrs.rs` `native_event_handler_get` `:334`, `native_body_weh_get` `:451` | ✓ | yes |
| WHATWG HTML §8.1.8.1 Event handlers | IDL setter steps 1–4 | null target → return; null value → deactivate; else set and activate | `native_event_handler_set` `:351`, `native_body_weh_set` `:469` | ✓ | yes |
| WHATWG HTML §8.1.8.1 Event handlers | *synchronize event handlers* steps 1–3, 8, 9 | 1–2 null target → return, with no set and no deactivation; 3 null value → deactivate; 8 set the raw value; 9 activate (step 4, CSP, not modelled) | `crates/script/elidex-script-session/src/event_handler_consumer.rs:431` (`handle_attribute_change`); `event_handler_processing/mod.rs:89` (`process_handler_content_attributes`, D-T7) | ✗ | yes |
| WHATWG HTML §8.1.8.1 Event handlers | *activate an event handler* step 3; *deactivate an event handler* steps 3–6 | an active handler keeps its listener; a deactivation removes it (**relied on**, landed by #1362) | `EventListeners::deactivate_handler` (`crates/script/elidex-script-session/src/event_listener.rs:237`), unchanged; cell T-31 | ✓ | yes |
| WHATWG HTML §8.1.8.1 Event handlers | *get the current value of the event handler* steps 3.2, 3.9 | 3.2 null while the document has no browsing context (N1's gate, unchanged); 3.9 `onerror` on a Window → five parameters, else one | 3.9's branch: `reconcile_event_handler` (`crates/script/elidex-script-session/src/event_handler_reconcile.rs:80`); its text: `handler_script` (`event_handler_attrs.rs:737`), D-T14 | ✓ | yes |
| WHATWG HTML §8.1.8.2 Event handlers on elements, Document objects, and Window objects | the WindowEventHandlers table; the Window-reflecting body element event handler set | on body and frameset they act on the Window | `is_window_delegating_pair` `mod.rs:284`; `WINDOW_REFLECTING_BODY_ELEMENT_EVENT_HANDLER_SET` `mod.rs:53` (unchanged) | ✓ | yes |
| WHATWG HTML §7.3.2 Browsing contexts | *active document* | the bound document, in the single-browsing-context model | `ActiveDocument` (on main), read at `crates/script/elidex-js/src/vm/vm_api.rs` (bind) and by the accessors | ✗ | no |
| WHATWG HTML §8.1.3.3.4 Relevant | *relevant global object* | the active document's Window | `ActiveDocument::window` | ✗ | no |
| WHATWG DOM §4.4 Interface Node | *clone a single node* step 2.6; *clone a node* steps 5, 6.7 | a clone's attributes are appended at its creation; light children are created before shadow children | `process_created_subtree` (NEW) over `EcsDom::for_each_clone_created` | ✗ | yes |
| WHATWG DOM §4.9 Interface Element | *append an attribute* step 4; *handle attribute changes* step 3 | the attribute change steps run for each appended attribute | `ProcessingTiming::Creation` (NEW) in `event_handler_processing/mod.rs:61` | ✗ | yes |
| WHATWG HTML §13.2.6.1 Creating and inserting nodes | *create an element for a token* steps 6, 25 | document = the target parent's node document; each attribute appended at creation | `process_created_subtree` (NEW), cause `FragmentParse`; the event is T3-pre's | ✗ | yes |
| WHATWG HTML §13.4 Parsing HTML fragments | *HTML fragment parsing algorithm* step 2 | the parsed elements are created in the node document of the parse's target, not in the parser's own Document | C0b's redirection (landed); read through D-T4 | ✗ | yes |
| WHATWG HTML §4.12.3 The template element | *template contents*; *appropriate template contents owner document* | the contents' node document is an inert Document, so a raw value there does not compile | `process_bound_document` `mod.rs:183` (`TemplateContentsWalk::Include`, D-T15); C1 (landed) | ✗ | yes |
| WHATWG HTML §13.2.6.4.4 The "in head" insertion mode | start tag "template" with `shadowrootmode` | a declarative shadow root's children are created inside the parse | the `FragmentParse` walk (`TemplateContentsWalk::Include`) | ✗ | yes |
| WHATWG HTML §13.2.6.4.7 The "in body" insertion mode | start tags "body", "frameset" (**relied on, not touched**) | no HTML `body` or `frameset` is created inside a `template` or a declarative shadow root; a second `body` token merges its missing attributes into the existing element; "frameset" step 3 creates one in place of the `body` | no site; §4.5 *Visit order* rests on it; witness T-29 | ✗ | yes |
| WHATWG HTML §13.2.6.4.16 The "in template" insertion mode | "Any other start tag" (**relied on, not touched**) | inside a `template`, `body` and `frameset` start tags reach §13.2.6.4.7's rules | no site | ✗ | yes |
| WHATWG HTML §13.2.6.5 The rules for parsing tokens in foreign content | the start tags that leave foreign content (**relied on, not touched**) | `body` is one, `frameset` is not: a foreign `frameset` is created | no site; FN rows; T-39, U-T12 | ✗ | yes |
| WHATWG HTML §8.5.1 The DOMParser interface | `parseFromString` steps 3–4 | a new Document without a browsing context; its elements are created in it | Creation at the close of DOMParser's window (D-T13); the rustdoc of `crates/dom/elidex-form/src/inert_document.rs` | ✗ | yes |
| WHATWG HTML §16.3.2 Frames | `frameset`; `HTMLFrameSetElement includes WindowEventHandlers` | step 1's class; its interface is absent (compat, D-T9; E-1) | `is_body_or_frameset` `mod.rs:296` (namespaced, D-T5) | ✗ | yes |
| SVG2 §15.8 Event attributes | the event attributes | available on all SVG elements, for every supported event type | the lookup's SVG arm (T3-a, landed); FN-1, FN-2 | ✗ | yes |

Numbers and titles, all by `webref heading` on 2026-12-26: html 2.1.4 (DOM trees), 8.1.8.1 (Event handlers), 8.1.8.2
(Event handlers on elements, Document objects, and Window objects), 7.3.2 (Browsing contexts), 8.1.3.3.4 (Relevant),
13.2.6.1 (Creating and inserting nodes), 13.4 (Parsing HTML fragments), 13.2.6.4.4 (The "in head" insertion mode),
13.2.6.4.6 (The "after head" insertion mode), 13.2.6.4.7 (The "in body" insertion mode), 13.2.6.4.16 (The "in
template" insertion mode), 13.2.6.4.18 (The "in frameset" insertion mode), 13.2.6.5 (The rules for parsing tokens in
foreign content), 8.5.1 (The DOMParser interface), 8.5.2 (HTML parsing and insertion methods), 16.3.2 (Frames), 4.12.3
(The template element), 13.2.4.1 (The insertion mode); dom 4.4 (Interface Node), 4.9 (Interface Element), 4.8
(Interface ShadowRoot), 4.2.3 (Mutation algorithms); SVG2 15.8 (Event attributes, `EventAttributes`). Step texts by
`webref body`: html `html-element-attribute-change-steps` (steps 1, 12), `event-handler-attributes` (determine the
target, the getter, the setter, *synchronize event handlers* steps 1–9), `activate-an-event-handler`,
`deactivate-an-event-handler`, `getting-the-current-value-of-the-event-handler` (steps 3.1, 3.2, 3.9),
`create-an-element-for-the-token` (steps 6, 19, 25), `dom-domparser-parsefromstring` (steps 3–4); dom
`concept-node-clone` (steps 5, 6.7; *clone a single node* step 2.6), `concept-element-attributes-append` (step 4),
`handle-attribute-changes` (step 3). **Spec numbering moved since rev 6.5.1:** the attribute change steps that main
cites as one algorithm of §8.1.8.1 are now two: the namespace and name tests are §2.1.4's steps 1 and 12, the rest is
§8.1.8.1 *synchronize event handlers*; *create an element for a token*'s attribute step is 25 (was 21); *clone a
single node*'s is 2.6 (was 2.5). The docstrings on main that cite the old numbers and that T3 rewrites anyway are
corrected in T3 (§4.4); the others are the citation sweep's (§8.1 item 8).

### §3.1 User-input touch audit

Author-controlled inputs reaching the changed code: handler content attributes on any element (parser-baked and
`setAttribute`); IDL handler writes; DOMParser documents; moves between documents; template contents; `cloneNode`
with clonable shadow roots and templates; fragment-parsing setters; the order of `window.on<T>` writes, listeners,
clones and insertions. Every change narrows where a handler lands (null instead of the page Window for a
non-active document), moves it to the spec's target in the same realm (the active document's own Window), or
processes attributes at the creation the spec names. No case delivers a handler to a Window other than the bound
document's (H-9). The handler source reaches the compiler as before; D-T14 changes only the parameter names bound
around it. CSP is not changed.

## §4. Mechanism

### §4.1 Home / kind

| Fact | Home / kind | Status |
|---|---|---|
| target determination | `determine_event_handler_target` (NEW), free fn, `session/event_handler_processing/mod.rs` | D-T1 |
| active-document context | `Option<ActiveDocument>` (the type is on main), held by `EventHandlerAttributeConsumer` (its `new_pair` and `with_policy` gain the argument), read per call by the VM accessors | D-T3 |
| node document | `EcsDom::node_document`, read only | D-T4 |
| step-1 class | `is_body_or_frameset` (gains the HTML namespace) | D-T5 |
| steps 1–2 | `is_window_delegating_pair` (kept) | D-T2 |
| the row of an element's event handler content attribute | `event_handler_content_attribute_row` (NEW); signature and steps: the umbrella's §4.1 | PM decision 782 |
| creation processing | `process_created_subtree` (NEW), `pub(crate)`, same module; `ProcessingTiming::Creation` (NEW); the element mark (existing) | D-T10, D-T12, D-T13 |
| the bind pass's set | `process_bound_document` (existing), its walker argument → `TemplateContentsWalk::Include` | D-T15 |
| the creation event and its queue | T3-pre's; T3 consumes | the T3-pre memo §4 |
| the compile form | `HandlerParameters` (NEW), a field of `HandlerReconcile::Compile`, decided by `reconcile_event_handler` (`session/event_handler_reconcile.rs`); the host turns it into text | D-T14 |
| deleted | `resolve_handler_target`, `is_body_element`, `EcsDom::window_entity`, `is_event_handler_content_attribute_of`, `event_handler_attr_lookup` | D-T1, D-T3, PM decision 782 |

No component, store, trait, event variant or crate edge is added.

### §4.2 Shape

```rust
// session/event_handler_processing/mod.rs
pub fn determine_event_handler_target(          // (NEW)
    dom: &EcsDom, target: Entity, name: &str, active: Option<ActiveDocument>,
) -> Option<Entity> {
    if !is_window_delegating_pair(dom, target, name) {   // steps 1–2
        return Some(target);
    }
    let active = active?;                                                    // no active document (D-T3): null
    let node_document = dom.node_document(target).unwrap_or(active.document); // D-T4
    (node_document == active.document).then_some(active.window)               // steps 3–4
}

pub(crate) fn process_created_subtree(          // (NEW); called by the consumer's SubtreeCreated arm (§4.5)
    dom: &mut EcsDom, root: Entity, cause: CreationCause, policy: SpecLevelPolicy,
    active: Option<ActiveDocument>,
) { /* Clone(scope): for_each_clone_created, then each first-level template's contents;
       FragmentParse: for_each_uncapped_shadow_inclusive(root, TemplateContentsWalk::Include);
       each element: process at Creation */ }

// in process_bound_document (D-T15): TemplateContentsWalk::Exclude → TemplateContentsWalk::Include

// in process_handler_content_attributes (D-T7):
if marked && matches!(timing, ProcessingTiming::Insertion | ProcessingTiming::HandlerWrite) { return; }
// per snapshot entry:
let deliver = match (is_window_delegating_pair(dom, element, &name), timing) {
    (_, ProcessingTiming::Creation) => true,                                   // every class (NEW)
    (true, ProcessingTiming::Bind) => true,
    (true, ProcessingTiming::Insertion | ProcessingTiming::HandlerWrite) => false,   // rev 7: no X-W
    (false, _) => !marked,
};
// then: determine_event_handler_target(...); None → skip
```

The shape of the two functions T3-a also edited and of the lookup is the umbrella's §4.1; rev 7 changes two of its
T3-tagged lines (the marked shortcut, which no longer needs the `body` / `frameset` exception because an insertion
delivers no WD pair; and the `(true, Insertion)` arm) and removes `is_x_w_pair`, and `handle_attribute_change`'s
first parameter is the consumer on main (H-7). Those edits are in the umbrella with this revision (§8.4).

Call sites after T3, each checked by DoD item 4. `determine_event_handler_target(`: the definition and five calls
(`process_handler_content_attributes`; `handle_attribute_change`; `native_event_handler_get`;
`native_event_handler_set`; the body pair's shared core). `event_handler_content_attribute_row(`: the definition
and four calls (the three readers and `is_window_delegating_pair`). `process_created_subtree(`: the definition and
one call. `process_before_handler_write`, `process_bound_document` and the harness gain `active`. **T3 adds no
direct `EcsDom` method call in `vm/host/`**: the accessors pass the dom to the session function, as they already
pass it to `process_before_handler_write` (`event_handler_attrs.rs:646`).

### §4.3 ECS-native and Layering checks

The algorithm is a free function over the ECS DOM (tag and namespace components, the stored node document),
returning the entity whose `EventListeners` component the caller writes. Creation processing is one more system
run over freshly created entities, triggered by an event on the existing mutation-event queue, writing the same
component and the existing mark; no hook and no registry. Idiom map: "override the accessor on the subclass
prototype" (OO engines [contrast]) → one query on the receiver entity, the prototype install remaining only as the
WebIDL surface; "the parser, or the cloner, runs the attribute change steps as it appends each attribute" (a
per-element callback [contrast]) → one event per created subtree, consumed by one arm. `ActiveDocument` is a
per-call value, not a store (PM decision 132). Layering: steps 1–4, D-T7's timing and both creation walks live in
`elidex-script-session`; the parser and the cloner fire T3-pre's policy-free `elidex-ecs` event; `vm/host/` checks
the receiver, marshals `HostData` and the policy, and executes the results: it writes the listener store and builds
the function text from the form `reconcile_event_handler` returns (D-T14).

### §4.4 Docstring citation table (Axis 4)

| Item | Cites |
|---|---|
| `determine_event_handler_target` (NEW) | HTML §8.1.8.1 *determine the target of an event handler* steps 1–4; step 3 in the single-browsing-context model; the node document is `EcsDom::node_document` |
| `is_body_or_frameset`, `is_window_delegating_pair` | step 1 (HTML namespace), step 2; the scope is read from `event_handler_content_attribute_row`; the clause "as `is_body_element` compares it" goes with that function |
| `event_handler_content_attribute_row` (NEW) | HTML §2.1.4 *attribute change steps for the HTML Standard* step 12 ("the name of an event handler content attribute on element"), in place of the predicate's "step 1, local-name half"; the rest of T3-a's docstring carried over with its `match` (`mod.rs:208-254`); it is the only function that returns a row, and returns none without the element |
| `process_handler_content_attributes`, `handle_attribute_change` | HTML §8.1.8.1 *synchronize event handlers* steps 1–3, 8, 9 (replacing "attribute change steps 1–5.6"); DOM §4.9 *append an attribute* step 4. Of the "Not realised" paragraph (`mod.rs:76-81`) the step-3 clause goes; step 4 (CSP) stays, and "step 1's namespace half" becomes HTML §2.1.4 step 1. `handle_attribute_change`'s inner comment "step 1, local-name half" becomes §2.1.4 step 12. The X-W paragraph (`:83-88`) is rewritten for D-T7 |
| `ProcessingTiming` (`mod.rs:57-68`) and the module docs (`mod.rs:1-9`, `event_handler_consumer.rs:1-31`) | four timings, with `Creation` (the spec's own point: DOM §4.4 *clone a single node* step 2.6; HTML §13.2.6.1 *create an element for a token* step 25); the bind pass's "step 17.2" (`mod.rs:45`, `event_handler_consumer.rs:395`) → step 25; a Window-delegating pair is delivered at bind and creation, never at insertion or at the first write |
| `process_bound_document` (`mod.rs:180-182`) | "uncapped, template contents excluded" → "uncapped, template contents included (HTML §4.12.3): their node document is the inert template document, so a raw value written there reads null and does not run while its node document is not the bound document (C1 INV-C; *get the current value of the event handler* step 3.2); an insertion, or `adoptNode` of the element or of the contents fragment, ends that". The same set in `initialize_from_tree`'s doc (`event_handler_consumer.rs:393`) |
| `PreBindHandlerAttrsProcessed` (`mod.rs:41-49`) | "The bound Document's pre-bind tree" → "… shadow-including tree, and the template contents in it, nested ones included"; its step number as in the `ProcessingTiming` row |
| `process_created_subtree` (NEW) and the consumer's arm | the two creation steps above; DOM §4.4 *clone a node* steps 5 and 6.7 (the clone walk's order); the fragment walk = every element reachable from the returned root, in the parser's creation order wherever order is observable (T3 memo §4.5); D-T13: *get the current value of the event handler* step 3.2 |
| the accessors (`native_event_handler_get` / `_set`, the body pair) | HTML §8.1.8.1 getter steps 1–3, setter steps 1–4 |
| `event_handler_attrs.rs`'s module doc (`:26-35`) | "the body-delegation pair … redirects the target to the Window" is no longer true: the target comes from `determine_event_handler_target` for both pairs, and the body pair differs in its receiver check only |
| `native_vm_event_handler_get` / `_set` | step 1 by type: their receivers are never `body` / `frameset` elements |
| `reconcile_event_handler`, `HandlerParameters` (NEW), `lazy_compile_handler`, `handler_script` | *get the current value of the event handler* step 3.9, both branches: the first two decide it, the last two write its sourceText; the paragraph "The 5-argument `onerror` signature is deferred … It cannot arise from a content attribute today" (`event_handler_attrs.rs:707-710`) is removed |
| `parse_into_inert_document`'s rustdoc (`inert_document.rs:80-86`) | *synchronize event handlers* (no scripting test) and *get the current value of the event handler* step 3.2; HTML §8.5.1 `parseFromString` step 4's note; replaces "HTML §8.1.3.4 does NOT process event-handler attrs when scripting is disabled … Leaving both off is the CORRECT inert behavior" for the event-handler consumer. Also T3-pre's added sentence "No consumer acts on it yet … so the build still runs no reaction" (the T3-pre memo §4.6), false from T3's landing: the event-handler consumer processes the build's elements when the window closes. Only these sentences change |
| `document_has_browsing_context`'s rustdoc (`document_accessors.rs:45`) | "The one place …" → "one of the readers listed on `#11-browsing-context-state-ecs-components`" (PM 776) |

### §4.5 The event-handler consumer on `SubtreeCreated`

The event (its variant, causes, fire points, the queue in a dispatcher-take window and every other consumer's
migration) is T3-pre's. **What T3 relies on from T3-pre** (a change to any of these is a change to a promise between
the two plans): (p1) the event is `SubtreeCreated { root, cause }` with causes `Clone(CloneScope)` and
`FragmentParse`; (p2) the `Clone` cause is fired where RC-2a fires today, once per clone call, after the whole copy
exists (a clone made while a dispatcher window is open is not promised: the T3-pre memo's I-RC3 debug-asserts against
it, and no production path does it); (p3) the `FragmentParse` cause is fired once per returned root for **every**
production fragment parse, DOMParser's included, after the parser's own window has closed; (p4) with no enclosing
window it is dispatched before the caller's placement; inside DOMParser's window it is queued and dispatched at that
window's close, after the dispatcher is restored, in fire order, dead roots skipped; (p5) no script runs between a
fire and its dispatch, and nothing but the placement changes the tree in between. T3 adds:

- **The arm** (`EventHandlerAttributeConsumer::handle`): `SubtreeCreated { root, cause }` →
  `process_created_subtree(dom, root, cause, policy, active)`.
- **`Clone(scope)`**: `for_each_clone_created(root, scope, …)`, then, for each `template` in that set, its contents
  through `for_each_uncapped_shadow_inclusive(fragment, TemplateContentsWalk::Include, …)` (first level only; the
  walker reaches nested contents itself).
- **`FragmentParse`**: `for_each_uncapped_shadow_inclusive(root, TemplateContentsWalk::Include, …)`: the light
  tree, declarative shadow trees and template contents at any depth, uncapped. The set is what is reachable from
  the returned root (PM 711 (3)); it is not "every node the parser allocated". `handle_insert` keeps its own set
  (H-16).
- **These are T3's two new calls of the walker;** the bind pass's call is on main and T3 changes its argument (D-T15). io
  rewrites all three, with every other caller, to its `WalkScope` and
  its visitor's argument list (PM 3661; §8.2).
- **Visit order.** The walker's order is a node, its template contents, its shadow tree, its light children
  (H-17). T3 claims only this: **wherever two created elements write one handler, the walk visits them in the
  parser's creation order.** Two created elements write one handler only when both are WD elements with an active
  node document. Such elements are HTML `body` and `frameset` elements in the light tree: template contents are in
  I, and no insertion mode creates one inside a `template` or a declarative shadow root (§13.2.6.4.16 sends both
  start tags to HTML §13.2.6.4.7, which ignores "body" when a `template` is on the stack, and "frameset" when the
  frameset-ok flag is "not ok", which the `template` start tag sets, §13.2.6.4.4). A `frameset` is created by
  §13.2.6.4.6, by §13.2.6.4.7 "frameset" step 3 (which first removes the `body` element from its parent, so that
  element is not in the walked tree) and nested by §13.2.6.4.18, each as the last child of the current node, so
  creation order is tree preorder, the walker's order over light children. (A second `body` token creates nothing:
  it adds the missing attributes to the existing `body`, which the walk reads with the rest.)
  Cell T-29. Not claimed: that the walk equals creation order for every element (foster parenting; a declarative
  shadow root's content against its host's light children); each such element's pairs are written to that element
  alone.
- No other consumer reads what the arm writes, so the consumers' field order
  (`elidex-js/vm/consumer_dispatcher.rs:161-164`) is unobservable.

## §5. Populations, touched files, named risks

### §5.1 Behavioural population

WD = 48 pairs: the `HandlerScope::Window` rows of `EVENT_HANDLER_ATTRS` (18; slice a's ratchet test equates them
with `webref idl html WindowEventHandlers`) and the six of `WINDOW_REFLECTING_BODY_ELEMENT_EVENT_HANDLER_SET`, on
`body` and `frameset`. U-T1 and U-T6 derive their tables from those two lists. The clone path's production entry
is one (`cloneNode`, H-18); the fragment path's is one function with six callers (verified 2026-12-26 by H-19's
command: `html_fragment.rs` lines 100/182/217/227/245/256).

### §5.2 Existing tests whose expectation changes (rewritten in the same commit as the fix)

**Derived by a search, then by reading** (at `e01e9536a`). The search reads every `#[test]` of `elidex-js`,
`elidex-script-session`, `elidex-form` and `elidex-shell` together with the helpers and constants it names (three
levels), and keeps those that hold an event handler content attribute (a name of `EVENT_HANDLER_ATTRS`, or the table
itself) and an insertion, a clone, a parse or a bind (`python3 eh_cells.py` in the repository root; the script is in
`handoff/layout/t3-plan-review-dispositions.md`). Result: 10,462 tests → 152 with such an attribute → **106 with
such an operation, all read; the expected values of 12 change**: eight VM cells (C8, C17, C18, C19b, C19c, P3, C9,
C8g) and four session cells (U2, P1 (i), U-T8, U8 (ii)). `elidex-form` has none. Each is confirmed by its red run.

*Re-run for D-T15:* every `#[test]` of all crates that names a template and builds or parses a tree before a bind, with
the same helper expansion: 17,944 tests → 192 with a template → 77 of those with such a tree → **6 that also hold a
handler attribute, all read**: `t23_route_i_parsed_strict`, `t23_route_i_parsed_tolerant`, `t23_control`, U8 (i) / (ii),
U8 (iii), E7. **Only U8 (ii) changes.** C1's T23 route (i) reads the two `ownerDocument` legs only: `true,true` stays; its
handler leg, which the C1 plan left to slice b, is T-45. U8 (iii) and E7 read a shadow tree outside template contents.

*Limit of the search.* It is not a proof that no other test changes. It keeps a test only if it has an operation word,
so one that only calls `setAttribute` or writes an IDL attribute on a `body` / `frameset` in A (WD-4) is outside it, and
its pattern does not see an attribute without a value, `x.on<T> = …`, upper case, a name built by `format!`, a helper or
constant in another file, a file that is not `.rs`, or a crate other than the four. The re-check looked for such cells
(`body` / `frameset` × the reflecting six in all crates; the 46 tests with an attribute and no operation word) and
found none that changes. The full test run of §9 item 5 is what decides.

| Test (`elidex-js/vm/tests/tests_event_handler_attrs_window_delegating.rs`) | Main | T3 | Why |
|---|---|---|---|
| C8 `c8_moved_body_reraws_window_handler` (`:16`) | `true,true` | `true,false` | no re-raw at the move (WD-7); renamed |
| C17 `c17_domparser_body_weh_idl_write_then_append` (`:39`) | `true,true,true,true,true,true` | `true,false,false,true,false,true` | the setter returns in P (WD-5); nothing at the insertion (WD-7) |
| C18 `c18_template_contents_body_weh_then_append` (`:64`) | `true,true,true,true,true` | `false,false,true,false,true` | in I the attribute change and the setter are null (WD-5); nothing at the move out |
| C19 `c19_marked_body_weh_pair_reraw_at_insertion` (`:87`) | `true,true,true` | `true,true,true` | the same values by another route: the attribute change in A wrote the Window; the setter returned in P; nothing at the insertion. Renamed |
| C19b, C19c (`:122`, `:132`) | `true,true,true,true` | `true,true,false,true` | EW on the Window; the getter reads the Window's function; a non-bubbling `focus` at the element runs no Window handler (H-12) |
| P3 `p3_frameset_clone_classified_by_tag_and_name` (`:172`) | `true,true` | `true,false` | `onhashchange` on a `frameset` is the Window's; `hashchange` at the element runs nothing |
| C20 (i), (ii) (`:142`, `:158`) | `true` | `true` | kept |

- C9 `c9_clone_is_unprocessed_origin` (`tests_event_handler_attrs_once.rs:216`): the clone is processed and marked at
  its creation; renamed.
- **C8g** `c8g_window_pin_multi_attribute_callback_lost_at_first_insertion`
  (`tests_event_handler_scripting_gates.rs:343`): `true,true,true` → `false,true,false`, and the `click` entry has no
  source. DOMParser's build marks the element (D-T13), so its insertion no longer writes over `fn`. The cell and its
  comment name slice b's S-5 as the one that inverts it; **it inverts at T3**.
- U2 `u2_window_delegating_pair_reraw_at_move` (`session/…/tests_insertion_and_write.rs:59`): no write at the move.
- P1 (i) `p1_i_window_delegating_only_element_unmarked` (`:238`): after the insertion the Window's `hashchange` entry
  is absent (WD-7); the element stays unmarked.
- **U8 (ii)** in `u8_i_ii_bind_skips_other_document_and_template_contents` (`session/…/tests_bind.rs:74`): the `<div>` in
  the template contents has raw `window.hit = 2` and is marked. (i), the second document's element, keeps no entry and no
  mark. Split into two tests and renamed, with the file's header (`:8-9`).
- U3 (ii) `u3_ii_excluded_window_delegating_pair_not_wired` (`:113`) would pass at an insertion under any policy, so it
  is **rewritten on the two deliveries that are left**: under `BrowserCore`, `<body onstorage=…>` at Bind and at
  Creation writes no `storage` entry on the Window (control: the compat policy writes it in both).
- The same value for another reason, comments corrected: C16, C5 (iii), C12, T-A4, C14, T22, C20 (ii), E8.
- `test_support`'s `install` / `init_fresh` / `with_policy` take the active document, and the cells that read
  `dom.window_entity()` take the harness's Window.

T3-a's cells in `tests_applicability.rs`: U-T8's value block (`:112`) asserts the lookup's row for every table row × element kind, and adds the Document entity and a text
node → `None`; its three legs (`:122`, `:136`, `:149`) read the target from `determine_event_handler_target`, and
the first-insertion leg expects **no entry for any WD pair**; U-A1 to U-A3 gain the `active` argument;
`onstorage_content_attribute_gated_by_policy` (`session/event_handler_consumer.rs:553-595`) is built over a
document and a Window and reads the Window's `storage` entry. P2 `p2_classifier_derivation_and_fixed_ratchet`
(`:285`) is kept green as written. The reconcile cells (`event_handler_reconcile.rs:228`, `:235`, `:264`) gain the
`parameters` field. Kept green: the shell cells E1 to E8
(`crates/shell/elidex-shell/src/content_eh_attrs_bind_tests.rs`), `c8e_iv_…` and
`deactivate_between_ua_dispatches_retires_the_old_handler` there, T3-b's `tests_body_interface.rs`, N1's cells other
than C8g.

### §5.3 Touched files (sizes at `e01e9536a`, by `wc -l`)

- `crates/script/elidex-script-session/src/event_handler_processing/mod.rs` (496): D-T1, D-T2, D-T5, D-T7, the
  lookup, `process_created_subtree`, deletions, docstrings, the harness. If it nears 1000 at the base, the creation
  walks are the seam to split out first, as a standalone prerequisite.
- `crates/script/elidex-script-session/src/event_handler_consumer.rs` (595): the constructors, both arms, the new
  arm, reader (c), the module doc, the rewritten inline test.
- `crates/script/elidex-script-session/src/event_handler_reconcile.rs` (278): D-T14's `HandlerParameters`, its cells.
- `crates/script/elidex-script-session/src/lib.rs`: exports.
- `crates/core/elidex-ecs/src/dom/global_root.rs` (110): delete `EcsDom::window_entity`;
  `crates/core/elidex-ecs/src/dom/world_binding.rs`: one test line.
- `crates/script/elidex-js/src/vm/host/event_handler_attrs.rs` (764): the accessors; D-T14.
- `crates/script/elidex-js/src/vm/vm_api.rs`, `crates/script/elidex-js/src/vm/consumer_dispatcher.rs` (166): pass
  `active_document()` at bind; the field doc.
- `crates/script/elidex-js/src/vm/host/document_accessors.rs` (645): one rustdoc sentence.
- `crates/dom/elidex-form/src/inert_document.rs` (389): the rustdoc sentences of §4.4, nothing else; re-read at
  the base, because T3-pre and the form slot's fix edit the same rustdoc.
- Tests: `session/event_handler_processing/tests_target.rs` (NEW), `tests_bind.rs`, `tests_insertion_and_write.rs`,
  `tests_applicability.rs`; `elidex-js/vm/tests/tests_event_handler_target.rs` (NEW),
  `tests_event_handler_attrs_window_delegating.rs`, `tests_event_handler_attrs_once.rs`,
  `tests_event_handler_scripting_gates.rs`, `tests_worker.rs`; `parsed_page_cell`, private on main in both
  `tests_template_owner_document.rs` and `tests_insertion_adoption.rs`, moves to `elidex-js/vm/test_helpers.rs` (372) and the
  three files use the one copy;
  `crates/shell/elidex-shell/src/content_eh_attrs_bind_tests.rs` (434; cell T-E1).
- Docs: the umbrella (§8.4); `docs/plans/2026-10-ibp-sandbox-handler-gates.md`, whose lines say that C8g inverts at
  slice b's S-5 (NR8 (a), the C8g row and the lines that cite them; `git grep -n -w C8g`): it inverts at T3 (§5.2), and
  T3's own PR corrects them (PM decision 3772).

Not touched: `session/mutation/html_fragment.rs`; `session/scripting.rs`; the parsers;
`crates/dom/elidex-dom-api/src/node_methods/clone.rs`; `ecs/dom/tree/walkers.rs`; `ecs/dom/mod.rs`;
`elidex-js/vm/host_data/engine_feature/bind.rs` (the constructor is on main); `elidex-js/vm/host/elements.rs`.

### §5.4 Named risks

- **R5 — clone-path and fragment-path cost.** One more walk of the created subtree and one attribute scan per
  element; at a placement each OR element then returns at the mark. The bind pass's added cost is D-T15's.
- **R6 — a future creation path that bypasses the cloner entry or the fragment return point**
  (`Range.createContextualFragment` is the known one, `#11-range-full-impl`): it fires no creation event, so its OR
  pairs are processed at the first insertion (slice a's fallback) and **its WD pairs never** (D-T7), where main
  delivers them at the insertion. Latent: no such path exists (H-21); recorded on that slot (§8.3 item 14). The T3-pre
  memo records the rule that such a path must go through the return point.
- **R7 — T3 rests on one unlanded unit, T3-pre, and is followed by L3's units.** *Stop condition* (checked at
  T3's base, §9 item 1): T3 stops for the PM if T3-pre landed without any of (p1) to (p5) of §4.5, or if T3's
  implementation would have to move or reorder one of T3-a's three reader sites (umbrella §4.1). *Turned round
  (PM 3661):* io and the tree-model program are not in T3's base and T3 states nothing about them as premises;
  §8.2 lists what they keep.
- **R8 — the R-pipeline difference** (§1.2): after T3 a `<body onload>` runs before a listener that a head script
  registered, where the spec runs it after. Accepted by PM decision 3730; recorded, not fixed (§8.1 item 7).
- **R9 — the `SVGSVGElement` edge.** T3 merged without that PR would carry SQ-25's outcome, equal to neither. §9 item 2
  stops it.

## §6. Test plan

Red-first where the cell compiles on T3's base; §9 item 3 says which. VM cells use `with_page` / `run`
(`elidex-js/vm/test_helpers.rs`): `dp` is a DOMParser document with an empty body, `el` a connected element, `fn`
counts its calls in `fnRan`, `page(HTML)` = the cell runs through `parsed_page_cell` on a conforming document with that
body, once per parser tier (strict and tolerant), with `tpl` its `#p` template and `fn` defined, `svgBody` is the harness-built SVG `body` (`test_helpers.rs:184-203`; its note that no
script can create a foreign `body` stays right, and does not extend to `frameset`: T-39). *Main* values
are derived by reading and are confirmed by the red run.

### §6.1 VM integration (`tests_event_handler_target.rs`, NEW)

| Cell | Kind | Script | Main | T3 (= spec) |
|---|---|---|---|---|
| T-1 | red (WD-5, IDL) | `dd = new DOMParser().parseFromString('<body></body>','text/html'); dd.body.onhashchange = fn; r.push(window.onhashchange === null, dd.body.onhashchange === null)` | `false,false` | `true,true` |
| T-2 | red (WD-5, attribute) | `dd.body.setAttribute('onhashchange','window.hit = 1'); window.dispatchEvent(new Event('hashchange')); r.push(window.onhashchange === null, window.hit === undefined)` | `false,false` | `true,true` |
| T-3 | red (WD-8) | `b = document.createElement('body'); b.setAttribute('onhashchange','window.hit = 1'); window.onhashchange = fn; dp.body.append(b); r.push(window.onhashchange === fn)` | `false` | `true` |
| T-4 | red (WD-4, attribute) | `document.body.setAttribute('onload','window.hit = 1'); r.push(typeof window.onload === 'function', document.body.onload === window.onload); window.dispatchEvent(new Event('load')); r.push(window.hit === 1)` | `false,false,false` | `true,true,true` |
| T-5 | red (WD-4, IDL through `HTMLElement.prototype`) | `document.body.onfocus = fn; r.push(window.onfocus === fn, document.body.onfocus === fn); window.dispatchEvent(new Event('focus')); r.push(fnRan === 1)` | `false,true,false` | `true,true,true` |
| T-6 | red (facet 3) | `f = document.createElement('frameset'); f.setAttribute('onhashchange','window.hit = 1'); window.dispatchEvent(new Event('hashchange')); r.push(window.hit === 1)` | `false` | `true` |
| T-6b | guard (facet 3, P) | `dd = parseFromString('<frameset></frameset>','text/html'); dd.body.setAttribute('onhashchange','window.hit = 1'); r.push(window.onhashchange === null, dd.body.tagName === 'FRAMESET')` | `true,true` | `true,true` |
| T-7 | red (facets 3 + 4, IDL) | `f = document.createElement('frameset'); f.onload = fn; r.push(window.onload === fn, f.onload === fn)` | `false,true` | `true,true` |
| T-8a | guard (step 3's note) | `b = document.createElement('body'); b.onhashchange = fn; r.push(window.onhashchange === fn)` | `true` | `true` |
| T-8b | red (step 3's note, reflecting) | `b = document.createElement('body'); b.setAttribute('onresize','window.hit = 1'); r.push(typeof window.onresize === 'function')` | `false` | `true` |
| T-9 | red (FN-2) | `svgBody.setAttribute('onhashchange','window.hit = 1'); r.push(window.onhashchange === null); svgBody.dispatchEvent(new Event('hashchange')); r.push(window.hit === 1)` | `false,false` | `true,true` |
| T-9b | guard (FN-1; kills a tag-only class test) | `svgBody.setAttribute('onfocus','window.hit = 1'); r.push(window.onfocus === null)` | `true` | `true` |
| T-14 | red (WD-4, WD-9) | `document.body.setAttribute('onresize','window.hit = 1'); r.push(typeof window.onresize === 'function'); window.onresize = fn; document.documentElement.append(document.body); r.push(window.onresize === fn)` | `false,true` | `true,true` |
| T-15 | red (WD-6, WD-9) | `dd = parseFromString('<body></body>','text/html'); b = dd.body; b.setAttribute('onscroll','window.hit = 1'); r.push(window.onscroll === null); document.documentElement.append(b); r.push(window.onscroll === null, b.onscroll === null)` | `true,true,false` | `true,true,true` |
| T-15b | red (WD-13; kills α) | `dd = parseFromString('<body onscroll="window.hit = 1"></body>','text/html'); b = dd.body; document.documentElement.append(b); r.push(window.onscroll === null, b.onscroll === null)` | `true,false` | `true,true` |
| T-16 | red (WD-10; SQ-8) | `b = document.createElement('body'); b.setAttribute('onfocus','window.hit = 1'); window.onfocus = fn; c = b.cloneNode(); r.push(window.onfocus === fn, c.onfocus === window.onfocus); el.append(c); r.push(window.onfocus === fn)` | `true,false,true` | `false,true,false` |
| T-16b | red (the clone walk's order; SQ-9) | `h = document.createElement('div'); h.attachShadow({mode: 'open', clonable: true}).append(document.createElement('body')); h.append(document.createElement('body')); h.shadowRoot.firstChild.setAttribute('onfocus','window.w = "shadow"'); h.firstChild.setAttribute('onfocus','window.w = "light"'); window.onfocus = fn; h.cloneNode(true); window.onfocus(); r.push(window.w)` | `undefined` | `"shadow"` (shadow before light: `"light"`) |
| T-16c | red (CI-1: both writers run) | `p = document.createElement('div'); b = document.createElement('body'); b.setAttribute('onfocus','window.hit = 1'); s = document.createElement('span'); s.setAttribute('onclick','window.n = (window.n \|\| 0) + 1'); p.append(b, s); window.onfocus = fn; c = p.cloneNode(true); r.push(window.onfocus !== fn && typeof window.onfocus === 'function'); c.firstChild.dispatchEvent(new Event('focus')); r.push(window.hit === undefined); c.lastChild.dispatchEvent(new Event('click')); r.push(window.n === 1)` | `false,false,true` | `true,true,true` (Creation appending a second entry instead of reusing: `false,true,false`) |
| T-16d | guard (WD-10 for a clone element that is not the root) | `p = document.createElement('div'); q = document.createElement('div'); b = document.createElement('body'); b.setAttribute('onhashchange','window.n = (window.n \|\| 0) + 1'); q.append(b); p.append(q); window.onhashchange = fn; c = p.cloneNode(true); r.push(window.onhashchange !== fn && typeof window.onhashchange === 'function'); window.dispatchEvent(new Event('hashchange')); r.push(window.n === 1)` | `true,true` (the internal `Insert` writes the Window) | `true,true` (Creation writes it; a root-only Creation walk: `false,false`) |
| T-17 | red (WD-6, I) | `b = document.createElement('body'); tpl = document.createElement('template'); tpl.content.append(b); b.setAttribute('onfocus','window.hit = 1'); r.push(window.onfocus === null); document.body.append(b); r.push(b.onfocus === null, window.onfocus === null)` | `true,false,true` | `true,true,true` |
| T-18 | guard (C0's adoption) | `p = document.createElement('div'); dd = parseFromString('<body></body>','text/html'); b = dd.body; p.append(b); b.setAttribute('onhashchange','window.hit = 1'); r.push(typeof window.onhashchange === 'function')` | `true` | `true` |
| T-20 | red (OR-2) | `t = document.createElement('div'); t.setAttribute('onclick','globalThis.a = 1'); c = t.cloneNode(); r.push(typeof c.onclick === 'function'); c.dispatchEvent(new Event('click')); r.push(globalThis.a === 1)` | `false,false` | `true,true` |
| T-20b | red (WD-10, XW) | `b = document.createElement('body'); b.setAttribute('onhashchange','window.hit = 1'); window.onhashchange = fn; c = b.cloneNode(); r.push(window.onhashchange === fn)` | `true` | `false` |
| T-22 | **red (WD-12)** | `window.onfocus = fn; window.onhashchange = fn; document.documentElement.innerHTML = '<body onfocus="window.a = 1" onhashchange="window.b = 1">'; r.push(typeof window.onfocus === 'function' && window.onfocus !== fn, typeof window.onhashchange === 'function' && window.onhashchange !== fn, document.body.onfocus === window.onfocus)` | `false,true,false` | `true,true,true` |
| T-22b | **red (WD-12, `frameset`)** | `window.onfocus = fn; document.documentElement.innerHTML = '<frameset onfocus="window.a = 1" onhashchange="window.b = 1"></frameset>'; r.push(typeof window.onfocus === 'function' && window.onfocus !== fn, typeof window.onhashchange === 'function')` | `false,false` | `true,true` |
| T-22c | red (WD-13, WD-8) | `window.onfocus = fn; dd = new DOMParser().parseFromString('<body onfocus="window.a = 1" onhashchange="window.b = 1"></body>','text/html'); r.push(window.onfocus === fn, window.onhashchange === null); dd.documentElement.innerHTML = '<body onfocus="window.a = 1" onhashchange="window.b = 1">'; r.push(window.onfocus === fn, window.onhashchange === null)` | `true,true,true,false` | `true,true,true,true` (Creation targeting the bound Window for every fragment: `false,false,false,false`) |
| T-22d | red (SQ-1: an unconnected context; the getter) | `h = document.createElement('html'); h.innerHTML = '<body onfocus="void 0">'; b = h.lastChild; r.push(typeof b.onfocus === 'function', b.onfocus === window.onfocus)` | `true,false` | `true,true` |
| T-23 | red (step 3's note: never connected) | `b = document.createElement('body'); b.setAttribute('onfocus','1'); b.setAttribute('onhashchange','1'); f = document.createElement('frameset'); f.setAttribute('onresize','1'); f.setAttribute('onpopstate','1'); r.push(typeof window.onfocus === 'function', typeof window.onhashchange === 'function', typeof window.onresize === 'function', typeof window.onpopstate === 'function')` | `false,true,false,false` | `true,true,true,true` |
| T-24 | red (step 3's note: disconnected) | `b = document.body; b.remove(); b.setAttribute('onfocus','window.a = 1'); b.setAttribute('onhashchange','window.b = 1'); r.push(typeof window.onfocus === 'function', typeof window.onhashchange === 'function', b.onfocus === window.onfocus)` | `false,true,false` | `true,true,true` |
| T-25 | **guard** (OR-3 under a shadow root; rev 7: green on main, H-15; it does not detect a missed creation) | `h = document.createElement('div'); el.append(h); s = h.attachShadow({mode: 'open'}); s.innerHTML = '<p onclick="window.c = 1"></p>'; s.firstChild.dispatchEvent(new Event('click')); r.push(window.c === 1)` | `true` | `true` |
| T-26 | **red (OR-4; DOMParser's build)** | `dd = new DOMParser().parseFromString('<p onclick="window.c = 1" onfocus="window.d = 1"></p>','text/html'); p = dd.querySelector('p'); r.push(p.onclick === null); p.dispatchEvent(new Event('click')); r.push(window.c === undefined); p.onclick = fn; document.body.append(p); p.dispatchEvent(new Event('click')); r.push(fnRan === 1, window.c === undefined)` | `true,true,false,false` | `true,true,true,true` |
| T-26b | guard (D-T13's raw write) | `dd = new DOMParser().parseFromString('<p onclick="window.c = 1" onfocus="window.d = 1"></p>','text/html'); p = dd.querySelector('p'); document.body.append(p); p.dispatchEvent(new Event('click')); r.push(window.c === 1)` | `true` | `true` (marking without writing the raw value: `false`) |
| T-27 | **red (OR-5; `setHTMLUnsafe`'s declarative shadow content)** | `h = document.createElement('div'); el.append(h); h.setHTMLUnsafe('<div><template shadowrootmode="open"><p onclick="window.c = 1"></p></template></div>'); h.firstChild.shadowRoot.firstChild.dispatchEvent(new Event('click')); r.push(window.c === 1)` | `false` | `true` |
| T-28 | **red (OR-6; `innerHTML`'s template contents)** | `el.innerHTML = '<template><p onclick="window.c = 1" onfocus="window.d = 1"></p></template>'; p = el.firstChild.content.firstChild; r.push(p.onclick === null); p.onclick = fn; document.body.append(p); p.dispatchEvent(new Event('click')); r.push(fnRan === 1, window.c === undefined)` | `true,false,false` | `true,true,true` |
| T-29 | red (§4.5 *Visit order*; SQ-10) | `window.onfocus = fn; document.documentElement.innerHTML = '<frameset onfocus="window.w = 1"><frameset onfocus="window.w = 2"></frameset></frameset>'; r.push(typeof window.onfocus === 'function' && window.onfocus !== fn); window.onfocus(); r.push(window.w)` | `false,undefined` | `true,2` (children before their parent: `true,1`) |
| T-30 | **red (SQ-2; D-T7's rev 7 change)** | `dd = new DOMParser().parseFromString('<body onafterprint="window.o += \'H\'"></body>','text/html'); b = dd.body; document.adoptNode(b); c = b.cloneNode(); window.o = ''; window.addEventListener('afterprint', () => { window.o += 'L' }); window.onafterprint = () => { window.o += 'F' }; el.append(c); window.dispatchEvent(new Event('afterprint')); r.push(window.o)` | `"LH"` | `"FL"` (X-W kept for XW: `"HL"`) |
| T-31 | guard (SQ-3; #1362 on the new target) | `document.body.setAttribute('onresize','window.o += "H"'); document.body.removeAttribute('onresize'); window.o = ''; window.addEventListener('resize', () => { window.o += 'L' }); window.onresize = () => { window.o += 'F' }; window.dispatchEvent(new Event('resize')); r.push(window.o)` | `"LF"` | `"LF"` (a removal that keeps the slot: `"FL"`) |
| T-32 | **red (SQ-4; D-T14)** | `document.body.setAttribute('onerror','window.got = [event, source, lineno, colno, error].join()'); h = window.onerror; r.push(h ? h.length : -1); if (h) { r.push(h.toString() === 'function onerror(event, source, lineno, colno, error) {\nwindow.got = [event, source, lineno, colno, error].join()\n}'); h.call(window, 1, 2, 3, 4, 5); r.push(window.got === '1,2,3,4,5'); } el.setAttribute('onerror','1'); r.push(el.onerror.length, el.onerror.toString() === 'function onerror(event) {\n1\n}')` | `-1,1,true` | `5,true,true,1,true` (one parameter everywhere: `1,…`; another order: the second and third values) |
| T-34 | **red (OR-6; DOMParser's template contents)** | `dd = new DOMParser().parseFromString('<template><p onclick="window.c = 1" onfocus="window.d = 1"></p></template>','text/html'); p = dd.querySelector('template').content.firstChild; p.onclick = fn; document.body.append(p); p.dispatchEvent(new Event('click')); r.push(fnRan === 1, window.c === undefined)` | `false,false` | `true,true` |
| T-36 | **red (WD-5; SQ-6's rule on a removal and on null)** | `dd = parseFromString('<body onhashchange="1"></body>','text/html'); window.onhashchange = fn; dd.body.removeAttribute('onhashchange'); r.push(window.onhashchange === fn); window.onhashchange = fn; dd.body.onhashchange = null; r.push(window.onhashchange === fn)` | `false,false` | `true,true` |
| T-37 | guard (D-T3; a service worker's global; in `tests_worker.rs`, on the pattern of `service_worker_handler_attributes_are_own` (`:218`): `Vm::new_service_worker` + `bind_worker_vm`, no thread) | `self.onfetch = f; self.onfetch === f` | `true` | `true` |
| T-38 | **red (OR-2; SQ-14)** | `d = document.createElement('div'); d.setAttribute('onclick','window.hit = 1'); d.setAttribute('onfocus','1'); c = d.cloneNode(); c.onclick = fn; el.append(c); c.dispatchEvent(new Event('click')); r.push(fnRan === 1, window.hit === undefined)` | `false,false` | `true,true` |
| T-39 | **red (FN-1, FN-7; a foreign `frameset` made by the parser; SQ-16, SQ-17, SQ-19, SQ-24)** | `el.innerHTML = '<svg><frameset onfocus="window.n = (window.n \|\| 0) + 1" onhashchange="window.m = 1"></frameset></svg>'; f = el.firstChild.firstChild; r.push(window.onfocus === null, window.onhashchange === null); f.dispatchEvent(new Event('focus')); document.body.append(f); f.dispatchEvent(new Event('focus')); f.dispatchEvent(new Event('hashchange')); r.push(window.n === 2, window.m === 1); f.cloneNode().dispatchEvent(new Event('focus')); r.push(window.n === 3); f.onfocus = fn; el.append(f); f.dispatchEvent(new Event('focus')); r.push(fnRan === 1)` | `true,true,true,true,false,false` | `true,true,true,true,true,true` (a tag-only class test: `false,false,…`) |
| T-40 | guard (SQ-23; the foreign accessors after a creation) | `el.innerHTML = '<svg><rect onclick="window.hit = 1"></rect></svg><math><mi onclick="window.hit = 1"></mi></math>'; for (const e of [el.firstChild.firstChild, el.lastChild.firstChild]) { const c = e.cloneNode(); c.onclick = fn; c.dispatchEvent(new Event('click')); } r.push(fnRan === 2, window.hit === undefined)` | `true,true` | `true,true` (no accessor on the two prototypes: `false,false`) |
| T-41 | guard **once the DOM lane's `SVGSVGElement` PR has landed** (SQ-25) | `el.innerHTML = '<svg onhashchange="window.hit = 1"></svg>'; c = el.firstChild.cloneNode(); c.onhashchange = fn; c.dispatchEvent(new Event('hashchange')); r.push(fnRan === 1, window.hit === undefined)` | with that PR: `true,true`; without: `false,true` | with that PR: `true,true`; without: `false,false` |
| T-42 | guard (SQ-26; D-T15) | `page('<template id=p><svg><frameset onfocus="1" onclick="window.hit = 1"></frameset></svg></template>')`; `f = tpl.content.firstChild.firstChild; f.onclick = fn; document.body.append(f); f.dispatchEvent(new Event('click')); r.push(fnRan === 1, window.hit === undefined)` | `true,true` | `true,true` (`Exclude`: `false,false`) |
| T-43 | **red (SQ-27; OR-7)** | `page('<template id=p><b onfocus="1" onclick="window.hit = 1"></b></template>')`; `b = tpl.content.firstChild; b.onclick = fn; document.body.append(b); b.dispatchEvent(new Event('click')); r.push(fnRan === 1, window.hit === undefined)` | `false,false` | `true,true` (`Exclude`: `false,false`) |
| T-44 | **red (OR-7; a nested template, and a declarative shadow tree in the contents)** | `page('<template id=p><div><template><b onfocus="1" onclick="window.hit = 1"></b></template></div><div><template shadowrootmode="open"><b onfocus="1" onclick="window.hit = 1"></b><i onclick="window.n = 1"></i></template></div></template>')`; `a = tpl.content.firstChild.firstChild.content.firstChild; h = tpl.content.lastChild; s = h.shadowRoot.firstChild; i = h.shadowRoot.lastChild; i.dispatchEvent(new Event('click')); r.push(a.onclick === null, i.onclick === null, window.n === undefined); a.onclick = fn; s.onclick = fn; document.body.append(a, s, h); for (const e of [a, s, i]) e.dispatchEvent(new Event('click')); r.push(fnRan === 2, window.hit === undefined, window.n === 1)` | `true,true,true,false,false,false` | all `true` (`Exclude`: as main; a walk that misses either the nested contents or the shadow tree: false from the fourth value on in at least the fourth and fifth; a node there without the inert document: false in the first three) |
| T-45 | guard (OR-7; null and silent in the contents, runs after the move, unwritten) | `page('<template id=p><b onclick="window.n = (window.n \|\| 0) + 1"></b></template>')`; `b = tpl.content.firstChild; r.push(b.onclick === null); b.dispatchEvent(new Event('click')); r.push(window.n === undefined); document.body.append(b); b.dispatchEvent(new Event('click')); r.push(window.n === 1)` | `true,true,true` | `true,true,true` (`Exclude`: the same, by main's route; the bind marking without writing the raw value: `true,true,false`; a compile gate that lets the inert document pass: `false,false,false`) |
| T-46 | **red (SQ-28; the position)** | `page('<template id=p><b onclick="window.o += \'H\'"></b></template>')`; `window.o = ''; b = tpl.content.firstChild; b.addEventListener('click', () => { window.o += 'L' }); document.body.append(b); b.dispatchEvent(new Event('click')); r.push(window.o)` | `"LH"` | `"HL"` (`Exclude`: `"LH"`) |
| T-47 | **red (OR-7; adopted, not inserted)** | `page('<template id=p><b onclick="window.n = (window.n \|\| 0) + 1"></b><i onclick="window.m = 1"></i></template>')`; `b = tpl.content.firstChild; i = tpl.content.lastChild; document.adoptNode(i); r.push(typeof i.onclick === 'function'); document.adoptNode(tpl.content); r.push(typeof b.onclick === 'function'); for (const e of [i, b]) e.dispatchEvent(new Event('click')); r.push(window.m === 1, window.n === 1)` | `false,false,false,false` | all `true` (`Exclude`: as main) |

**A dedicated worker's global (D-T3) needs no new cell** (T-35 is withdrawn): two cells of `tests_worker.rs` that run on
main are the guards. `onmessage_handler_receives_data_and_empty_origin` (`:327`) sets `self.onmessage` and delivers
through `dispatch_worker_message`; `deactivate_worker_handler_preserves_object_then_appends_new_listener` (`:919`) also
reads `self.onmessage === obj` back.

The production paths of the creation set (PM 3661's condition): `innerHTML` (T-22, T-28), `setHTMLUnsafe` (T-27),
DOMParser (T-26, T-34) and clone (T-16, T-16b, T-20). In the clone path a walk that misses a shadow tree is seen
through a WD pair (T-16b); one that misses template contents is not observable with a dispatcher, because the
clone-internal `Insert` already processed those elements (CI-1): U-T7 is its cell.

### §6.2 Unit (session, `tests_target.rs`, NEW)

| Cell | Kind | Shape | Oracle |
|---|---|---|---|
| U-T1 | red (full enumeration) | every `EVENT_HANDLER_ATTRS` name and every reflecting name × {HTML `body`, HTML `frameset`, `div`, SVG `body`} × node-document class {active (connected; detached), a non-active Document, I, unresolvable}: `determine_event_handler_target` | the spec table, written out in the test: not WD → `Some(target)`; WD and active (or unresolvable) → `Some(window)`; else `None` |
| U-T2 | red (bind, facet 4) | a pre-bind page with `<body onload=A>`; `init_fresh` | the Window's `load` entry is raw `A`; the body has none |
| U-T3 | red (P) | a non-active document's `body`, `setAttribute('onfocus', 'A')` through the consumer | no `focus` entry on the body and none on the Window |
| U-T4 | guard (keying) | the bound document is a `create_document_node()` document, not `document_root()`; a `body` in it with `onhashchange=A` | delivered to the Window; a `document_root()`-keyed step 3 returns `None` |
| U-T6 | red (D-T7's matrix) | class ∈ {XW, EW, OR, FN} × timing ∈ {Bind, Creation, first Insertion of an unmarked element, later Insertion of a marked one, HandlerWrite, Creation of an element an Insertion marked}: **an element carrying one such attribute and one ordinary attribute; after the first delivery the target's entry is taken (`take_uncompiled`)** | WD: delivered at Bind and Creation only. OR and FN: at Creation, or once. Creation on a marked element delivers again: the entry is raw again. A later Insertion does not: the entry stays taken |
| U-T7 | red (the clone walk's set) | built without a dispatcher: `process_created_subtree` with `Clone(CloneScope::Subtree)` over a clone root holding (i) a parent wider than `MAX_ANCESTOR_DEPTH`, (ii) a clonable shadow root with `<button onclick=A>`, (iii) a `template` whose contents hold `<div onclick=A>` and `<body onfocus=B>`, (iv) a light-tree `<div onhashchange=A>`; each owner (active, non-active, I); then with `SelfOnly` | every element named in (i) to (iii) is marked with its raw entry on itself, each asserted by its own path; (iv) is neither marked nor given an entry; the contents' `body` and a non-active owner's `body` deliver nothing; under `SelfOnly` the shadow tree is marked and the light child is not |
| U-T9 | red (the fragment walk's set; independent expected values, PM 3661) | built without a dispatcher, **once on markup the strict parser accepts and once on markup that falls back to the tolerant one**: `parse_fragment_progressive_checked` returning roots that hold (i) a parent wider than `MAX_ANCESTOR_DEPTH`, each child with `onclick`, (ii) a `template` whose contents hold `<div onclick=A>` and a nested `template` whose contents hold `<span onclick=A>`, (iii) with `allow_declarative_shadow`, a host whose declarative shadow tree holds `<button onclick=A>` and a `template` with `<i onclick=A>` in its contents, (iv) elements with no handler attribute; then `process_created_subtree` with `FragmentParse` on each root; (v) `<body onfocus=B onhashchange=C>` parsed with an `html` context owned by the active document, a non-active Document and I | **Step 1, the parser's attachment, asserted before any walk:** each `template` has a contents fragment with the expected child count, and the host has a shadow root with the expected child count (read by `template_contents_fragment`, `get_shadow_root` and child lists). **Step 2, the set:** each expected element is reached by an explicit path of single steps from a returned root (child index, contents, shadow root), never by a walker, and is marked with raw `A` on itself; the number of marked entities in the World (a component query) equals the hand-counted number; (iv)'s elements are unmarked. (v): `focus` and `hashchange` raw on the Window for the active owner, nothing anywhere for the other two |
| U-T9w | guard (the walker's edges, apart from the parser) | a test-built tree (no parser): a `template` with contents attached by `attach_template_contents`, nested once; a host with a shadow root; `for_each_uncapped_shadow_inclusive(root, TemplateContentsWalk::Include, …)` | the visited list equals a hand-written list of the built entities, in the order of H-17 |
| U-T12 | red (SQ-18; FN at the bind) | the initial-document shape: `<svg><frameset onfocus=A>` made by the parser under the bound document before the dispatcher exists; `init_fresh`; `take_uncompiled`; move the element | the entry is on the `frameset`, raw `A`, the element is marked and the Window has none; after the move the entry stays taken (main: raw again) |

**If template contents are missing in U-T9**, the two steps separate the cause; it is not sent wholesale to
`#11-template-contents-host-link`. Step 1 red: the parser did not attach (the strict site or the tolerant one of
H-20, told apart by which markup run fails), a parser defect, raised to the PM for the parser's owner. Step 1
green and U-T9w red: the walker's forward edge (`elidex-ecs`, L3). Both green and step 2 red: T3's own walk.
`#11-template-contents-host-link` (closed, PM 1881) was the reverse edge (contents → host), which T3's walks do not
read.

### §6.3 End to end (shell)

| Cell | Kind | Markup | Main | T3 |
|---|---|---|---|---|
| T-E1 | red (H-11, WD-2; the ledger's condition, §0.3) | `build_main_document("<body onload=\"window.n = (window.n \|\| 0) + 1; document.body.dataset.l = [window.n, event.target === document, this === window].join()\">…")`, then the E4 probe pattern (`content_eh_attrs_bind_tests.rs:165`) on `data-l` | `None` | `Some("1,true,true")` (run twice: `2,…`) |

### §6.4 Mutation guards

| Mutant | Killed by |
|---|---|
| step 3 dropped; keyed on `document_root()`; ignoring I or C0's adoption | T-1, T-2, T-15, T-17, U-T1, U-T3; U-T4; T-17, T-18 |
| the reflecting set dropped from step 2; `frameset` dropped from step 1 | T-4, T-5, T-8b, U-T2; T-6, T-7, P3 |
| class test without the namespace | T-9, T-9b, T-39, U-T1, U-T12 |
| an IDL accessor bypassing D-T1 | T-1 (body pair), T-5, T-7 (normal pair) |
| step 3 asked for a set but not for a removal or an IDL null | T-36 (each half) |
| no active document treated as a null target for every pair | the two worker guards of §6.1, T-37 |
| the policy filter skipped for a WD pair at Bind or Creation | U3 (ii) as §5.2 rewrites it |
| step 3 asking whether the element is connected | T-8a, T-8b, T-23, T-24 |
| a WD pair delivered at an insertion (X-W kept, for XW or for EW) | T-30, C8, U2, T-3; T-14, T-15, U-T6 |
| WD under the ordinary once rule (α) | T-15b, U-T6 |
| the marked shortcut applying at Creation, or not applying at a later Insertion | U-T6 (the taken entry); T-38 |
| Creation appending a second entry instead of reusing | T-16c (its OR half) |
| clone path absent, skipping a class, root only, or not marking | T-16, T-20, T-20b, U-T6; T-16d, U-T7; C9, C5 (iii) |
| clone walk shadow before light; light tree only | T-16b; T-16b, U-T7 |
| clone walk without template contents, or ignoring the scope | U-T7 only (equivalent with a dispatcher: CI-1) |
| fragment path without Creation, or Creation not asking step 3 | T-22, T-22b, T-22d; T-22c |
| fragment walk = the insertion-time set (no shadow trees, no template contents, capped) | U-T9, T-27, T-28, T-34 |
| fragment walk in another order than preorder | T-29 |
| Creation in a document without a browsing context marking without writing | T-26b |
| the bind pass with `TemplateContentsWalk::Exclude` | U8 (ii), T-42, T-43, T-44, T-46, T-47 (not T-45) |
| the bind marking an element in template contents without writing its raw value | T-45, U8 (ii) |
| DOMParser's creation event dropped | T-26, T-34 (and T3-pre's cells) |
| a removal that keeps the listener slot | T-31 |
| one parameter for the Window's `onerror`; five for an element's; five in another order or under other names | T-32 |
| the lookup's own mutants (a row for a name that is not the element's; `None` for one that is; a non-element answered) | U-T8 as §5.2 rewrites it, U-A1 to U-A3, P2 |

## §7. Out of scope and slots

| Item | Why not T3 | Home |
|---|---|---|
| the D-8 restriction; the removal of processing at insertion for OR | slice b's S-5; its S-1 (umbrella §1.4) | slice b; `#11-eh-attrs-creation-time-call-sites` |
| the custom-element consumer's `FragmentParse` arm | T3 does not change custom-element behaviour (PM decision 711, its O-12 line) | `#11-custom-element-upgrade-at-fragment-creation` (L3; registered, PM 719) |
| the `HTMLFrameSetElement` interface (E-1) | compat (PM decision 130) | `#11-htmlframesetelement-interface` (registered, PM 783) |
| the WindowEventHandlers accessors of the SVG `svg` element | an interface surface, not handler processing | the DOM lane's `SVGSVGElement` PR, before T3 (PM decision 3778; §8.2). That PR owns what it changes on `#11-svg-interfaces-incomplete`; T3 appends nothing there |
| the tag name's ASCII-case-insensitive compare in `is_body_or_frameset` (an HTML-namespace element named `BODY` would pass) | unreachable: every producer of HTML elements lowercases, and the VM has no `createElementNS` (H-21) | recorded on `#11-vm-create-element-ns-missing`, whose wiring makes it reachable |
| Range element clones (`cloneContents`, `extractContents`) | not implemented; through the canonical cloner (L3's RC-2b) they fire `SubtreeCreated` with the `Clone` cause and need nothing of T3 | `#11-range-full-impl` |
| the attribute's namespace test (HTML §2.1.4 step 1) | no attribute namespace is modelled | `#11-attribute-namespace-model` (L3; PM decision 770) |
| `document.body`'s tag-only class test | PM decision 133 | a site of `#11-html-element-type-tests-without-namespace` (PM 780) |
| CSP (*synchronize event handlers* step 4) | not modelled | `#11-csp-inline-handler-enforcement` |
| the handler's scope chain (`with (document) …`) | facet 1 of the edge-cases slot; not made more reachable by T3 | `#11-event-handler-attribute-edge-cases` |
| multi-realm step 4 | B1 | §8.2 |
| the `pub` table `EVENT_HANDLER_ATTRS` and the name-only `event_handler_attr_event_type` stay reachable without an element | PM decision 825: not T3's | `#11-event-handler-attrs-table-reader-visibility` (registered, PM 842; §8.1 item 6) |
| when the initial document's scripts run relative to its parse (R-pipeline) | script execution, not handler processing | `#11-parser-blocking-script-execution` (L3; the facet of §8.1 item 7) |

Own deferrals: **1** (the table's reader visibility, PM decision 825). Residuals: **2**, stated in §1.2:
R-pipeline (PM decision 3730) and E-1 (PM decision 3739).

## §8. Edges, hand-offs, records

### §8.1 Slot texts for the PM (the PM assigns ids)

Item numbers 1 to 6 are rev 6.5.1's, kept because other memos cite them. Items 1, 2, 4 and 5 were moved or
registered before rev 7 (1 → §8.3 item 9; 2 and 4 → the T3-a and T3-b memos; 5 →
`#11-custom-element-upgrade-at-fragment-creation`, registered by PM 719).

3. **`document.body`'s class test** — a site record, not a registration (PM decision 133, PM 780):
   `first_body_or_frameset_child` in `crates/dom/elidex-dom-api/src/char_data/document_props.rs` compares the tag
   only, so since T3 the event-handler class test is namespaced and this one is not. Its class is on
   `#11-html-element-type-tests-without-namespace`.
6. **The event handler table's reader visibility** — a record on an existing row, not a registration:
   `#11-event-handler-attrs-table-reader-visibility` (registered by PM 842 from rev 6.5.1's text; PM decision 3739:
   Re-eval 2027-01-31). New coordinates at `e01e9536a`, in
   `crates/script/elidex-script-session/src/event_handler_consumer.rs`: `EVENT_HANDLER_ATTRS` `:81`,
   `event_handler_attr_event_type` `:228`, `event_handler_attr_spec_level` `:326`; the row's census command gives 23
   lines there too. Why it is not done in T3: splitting the table into an install view and a reader view is a second
   change to the same readers in an already edge-dense PR (PM decision 825).
7. **Inline `<head>` scripts too run after the whole document is parsed** — a facet to append to the existing slot
   `#11-parser-blocking-script-execution` (owner L3, Re-eval 2027-02-28), not a new slot (PM decision 3730). "Not only
   external scripts: an inline script in `<head>` too runs after the whole document is parsed and bound
   (`crates/shell/elidex-shell/src/pipeline.rs:335`), where the spec runs it when the parser reaches it, before
   `<body>` exists. Observation: on `<head><script>addEventListener('load', L)</script></head><body onload=H>` the
   spec calls `L` then `H`; elidex calls `H` then `L` from T3 on (before T3 `H` did not run). `<body onhashchange=H>`
   has the same order already before T3. ⚠ No remedy reviewed."
8. **Code comments that cite superseded step numbers** — a hand-over through the PM to the citation-sweep lane (CS),
   into its existing list, after T3 lands; no new slot (PM decision 3772). T3 corrects the comments in the files it
   edits (§4.4). The others, looked up one by one, are in
   `handoff/pending-at-landing/eh-attrs-t3-step-numbers.md` (file, symbol, number now, correct number).

### §8.2 Hand-offs

- **T3-pre** (umbrella x14). T3 relies on (p1) to (p5) of §4.5. T3's landing gives the `FragmentParse` cause its
  first acting consumer unless the custom-element or form slot's fix did so first; that window and its upper limit
  are the T3-pre memo DoD item 7's. L3's final plan (`6a1ac75c9`) gives (p1) to (p5) in its §8.2; T3 edits none of it.
- **The DOM lane's `SVGSVGElement` PR → T3's implementation PR** (a precondition; PM decision 3778). It adds the
  interface (inheriting `SVGGraphicsElement`), installs the `HandlerScope::Window` accessors on its prototype, acting on
  the element itself, and gives `node_wrapper_prototype`'s SVG branch (`elidex-js/vm/host/elements.rs:180`) an `svg` arm.
  Delegation to the Window stays with HTML `body` and `frameset`. T3 needs only the outcome of SQ-25; cell T-41 is
  green only with it. Check: §9 item 2.
- **LegacySemantics PR-3** (VM lane, `docs/plans/2026-12-vm-legacy-semantics.md` §2 A4×A7): a merge contact, no edge. It
  changes the options `lazy_compile_handler` compiles with; D-T14 changes the parameter text the same function is
  given. Either may land first; the second keeps both.
- **L3's tree-model slices `ta`, `tc`, `ts`, the DOM-walker program's slice 1, and io — after T3, keeping T3's
  cells green (PM 3661).** T3's code reads no stored parent and no raw child link: the target function reads the
  tag, the namespace and the stored node document; the creation walks go through `for_each_clone_created` and
  `for_each_uncapped_shadow_inclusive`. Each of those units keeps green, and says so in its own plan: **the sets**
  U-T9, U-T9w, T-27, T-28, T-34, U8 (ii), T-44; **the clone path** U-T7, T-16b; **the fragment order** T-29. `ts` tests directly
  that attaching a shadow root notifies nothing and that a direct placement under it notifies (H-15); T-25 and
  CI-1 rest on the second. **If a set or an observable order would change, the unit stops and goes to the PM.**
  **io rewrites T3's two walker calls, the bind pass's and their tests** with every other caller: the type name
  (`TemplateContentsWalk::Include` → its `WalkScope`) and the visitor's argument list; nothing else of T3's
  changes with it.
- **Slice b.** What is left of S-5 is the removal of the D-8 restriction (ordinary pairs only); **X-W is T3's whole**
  (PM decision 3730). **No creation path is left to S-1:** the clone, the fragment parse and DOMParser's build are T3's; of
  the pre-bind parse, declarative shadow trees have been the bind pass's since slice a (umbrella K-6; E7, U8 (iii)) and
  template contents are from T3 (D-T15). What S-1 keeps is the removal of processing at insertion (umbrella §1.4), with
  the detection and the census that must come with it (S-4, S-7).
- **B1** (`docs/plans/2026-06-agent-scoped-ecsdom-world.md`): `ActiveDocument` is the single-browsing-context form
  of steps 3–4; B1 replaces its constructor and the target function's body, and no caller changes.
- **`#11-capped-walker-deep-element-processing`** (L3): if its one bounding rule lands before T3, T3's three walker
  calls (§8.3 item 11) take that rule, and U-T7 (i) and U-T9 (i) state its bound; if after, its census has them.
- **C0, C1, RC-2a, T3-a, T3-b, N1** (landed): relied on as §0.2 states; if the base differs, §9 item 1 re-derives.

### §8.3 Records for existing slots (for the PM; at T3's landing, item 15 when this plan lands)

Item numbers are rev 6.5.1's, kept because other memos cite them; 3, 5 and 7 were withdrawn and 8 moved to the
T3-a memo before rev 7. Item 6 (umbrella K-0's E-G1 (i): an initial `<body onload>` runs) is covered by item 1.

1. `#11-event-handler-target-determination` — **close**: "Closed by T3 (#<PR>, `<squash>`): facets (1)–(4)
   realised by `determine_event_handler_target`, called by *synchronize event handlers* at every processing time
   (bind; the creation of a clone, of a fragment parse's elements and of a DOMParser build's elements; attribute
   changes) and by the IDL getter and setter; facet (2) in the single-browsing-context model. No Window-delegating
   pair is written at an insertion." The row's stale first paragraph (owner, "three ways", the `fd6955e8`
   coordinate) is corrected in the same edit, as rev 6.5.1's P-T1 and P-T2 recorded.
2. `#11-eh-attrs-creation-time-call-sites` — what T3 changes in this slot's seven defects and in slice a's windows
   (umbrella §1.5 points here by letter). The changes are fixed here; the PR description (§9 item 6) gives them as old
   → new text against the ledger row **as it stands on the landing day**. Slice a's windows, by letter: *K-2 / K-3
   residual* (a); *G5 / K3* (b); *K2* (c); *G2 rest* (d); *W-K5* (e); *Post-bind width cap* (f); *X-W* (g). By letter:
   (a) defect (1): not for an element a clone, a fragment parse or a DOMParser build created (processed and marked at
   creation) nor for the pre-bind parse's template contents (D-T15); what remains is elements created while unbound
   (`#11-unbound-attribute-writes-bypass-consumers`). So the pin C8g the row says S-5 closes is inverted by T3 (§5.2). (b) defect (2), a never-inserted clone
   reads null: **closed**. (c) defect (3), the Window's handler overwritten at each insertion of a cloned `body`:
   **closed** (rev 7; rev 6.5.1 narrowed it to the WindowEventHandlers names). (d) defect (4): not for an element a
   fragment parse or a clone created, shadow content included; and since #1082 not for a placement directly under a
   shadow root. (e) defect (5): **closed**: a DOMParser build's elements and the template contents a fragment parse or a
   clone creates are processed at creation, the pre-bind parse's template contents at the bind (D-T15); its second clause
   was closed by N1 and C1. (f) defect (6): both creation walks are
   uncapped. (g) defect (7), Window-delegating pairs re-raw'd at every insertion and delivered to the page Window from
   a non-active document: **closed** (rev 7; rev 6.5.1 kept the `body` × WindowEventHandlers part). (h) the
   classification sentence's subset counts are recounted on the landing day. (i) **Closes** stays slice b's landing,
   without its X-W clause ("removes the restriction, X-W and processing at insertion": X-W goes at T3). (j) T3-pre's
   *Window condition* on this row (the T3-pre memo §8.3 item 3) is **cleared**: T3's landing ends it. **Re-eval**
   2027-01-31 (PM decision 3739, already made). **Closing path:** … → C1 → T3-pre → T3 → slice b. **Trigger:** N1, C0,
   C1, T3-pre and T3 landed.
4. `#11-event-handler-attribute-edge-cases` — facet (2): its signature half (the five-parameter `onerror`:
   `length` 5, `toString()` the spec's sourceText) is **closed by T3** (D-T14, PM decision 3730). Its other half,
   "ErrorEvent is not UA-fired", goes to `#11-html-report-an-exception` (VM P4). Facet (1) stays (VM P4, Re-eval
   2027-02-28, PM 3678).
9. `#11-htmlframesetelement-interface` — append: "Since T3 a `frameset`'s handler content attributes and the six
   Window-reflecting IDL attributes it inherits act on the Window; its interface is still absent, so
   `f.setAttribute('onhashchange', H); f.onhashchange = F` runs `H` at the Window where the spec runs `F`
   (WindowEventHandlers, HTML §16.3.2; PM decision 3739)."
10. `#11-unbound-attribute-writes-bypass-consumers` — append: "Since T3-pre and T3 an element cloned or
    fragment-parsed while no dispatcher is installed gets no creation processing; at a later insertion its
    ordinary pairs are processed and its Window-delegating pairs are not."
11. `#11-capped-walker-deep-element-processing` — append to the caller census: T3's three uncapped walker calls in
    `process_created_subtree` (`for_each_clone_created`; `for_each_uncapped_shadow_inclusive` per first-level
    template of a clone; `for_each_uncapped_shadow_inclusive` per fragment root).
12. `#11-browsing-context-state-ecs-components` — append (PM 776: the list lives on this row, and a rustdoc points at
    it, §4.4): "The VM's readers of the browsing-context ↔ Document association, which B1 replaces (under
    `crates/script/elidex-js/src/`, at `e01e9536a`). **The bound document**, by `HostData::document_entity_opt()`:
    `vm/gc/keepalive.rs:261`; `vm/host/`: `custom_elements/define.rs:395`, `custom_elements/html_element.rs:228`,
    `document_accessors.rs:56` (`document_has_browsing_context`), `media_query.rs:309`, `:413`, `navigation.rs:361`,
    `:377`, `:410`; by `HostData::document()`: `vm/host/`: `cssom_sheet/grouping.rs:245`,
    `dom_selection_mutation.rs:95`, `:142`, `dom_selection_proto.rs:368`, `:687`, `event_handler_attrs.rs:549`,
    `html_element_proto.rs:315`, `location.rs:141`, `:170`, `range_proto.rs:289`, `wasm/exported_func.rs:298`. **The
    Window**, by `HostData::window_entity()`: `engine.rs:816`, `vm/vm_api.rs:279`; `vm/host/`: `events_extras.rs:133`,
    `history_events.rs:76`, `:149`, `location.rs:168`, `pending_tasks.rs:265`, `window_dialogs.rs:229`. **Both**, by
    `HostData::active_document()`: `engine.rs:819`, `vm/host/event_target_dispatch.rs:104`, and from T3 the handler
    consumer's construction in `vm/vm_api.rs` and the handler accessors." Re-taken at T3's head: `git grep -n -P
    '(document_entity_opt|\.document\(\)|window_entity|active_document\(\))' -- crates/script/elidex-js/src
    ':!*/tests/*' ':!*tests*'`, comments and definitions dropped. (T3 removes the two `window_entity()` reads at
    `event_handler_attrs.rs:460`, `:479`.)
13. `#11-event-handler-attr-lookup-element-blind` — **close**: "Closed by T3 (#<PR>, `<squash>`): one function
    returns a row, `event_handler_content_attribute_row`, and only for an element's own event handler content
    attribute; its callers are the three readers and `is_window_delegating_pair`;
    `is_event_handler_content_attribute_of` and `event_handler_attr_lookup` are deleted. What it leaves open is
    `#11-event-handler-attrs-table-reader-visibility`."
14. `#11-range-full-impl` — append: "`Range.createContextualFragment` must return through
    `parse_fragment_progressive_checked`. Since T3 a Window-delegating pair is delivered at a creation and never at an
    insertion, so a `<body onload>` made by a path that fires no `SubtreeCreated` would never be delivered (T3 memo
    R6)."
15. **Owner, when this plan lands (not at T3's landing; PM decision 3739):** facet (4) of
    `#11-event-handler-target-determination` and facet (2) of `#11-event-handler-attribute-edge-cases` are Layout's
    (T3). This replaces PM 3479 (4) and PM 3484, which gave both to the DOM lane; its branch was shelved by PM 3561.

### §8.4 Umbrella edits

Carried by this revision, in place: edge **x12 removed** and the Order line, T3's row, x14 and §8.2's Confidence
sentence brought to "ig → T3-pre → T3" (PM 3661); the lines that say nothing fires under a shadow root (H2 and the
places that cite it; from `handoff/layout/t3-next-edit.md`, each checked against today's text); §4.1's T3-tagged
lines (the marked shortcut, the Insertion arm, `is_x_w_pair`, `handle_attribute_change`'s first parameter).
With PM decision 3730: every place that said X-W remains for `body` × the WindowEventHandlers names until slice b's
S-5; the window's upper limit; the last four places that said nothing fires under a shadow root. The umbrella's
changelog entry lists them. With rev 7.1: §4.1's `Option<ActiveDocument>`, §3's step numbers, U9, the owners and dates
of §8.1 and §8.2, x13, x14, x16. With rev 7.2: §7 G3 names the one exception and the DOM lane's edge. With rev 7.3 (PM decision 3780): D-11, K-5, K-6 and
every line that gave the pre-bind parse's template contents to slice b; the changelog entry lists them.

## §9. Definition of done

1. T3's branch is cut from main after **T3-pre** lands (x14). Every coordinate of §0.2 is re-measured there by its
   command, and (p1) to (p5) of §4.5 are read on T3-pre's landed code; T3 stops for the PM on R7's stop condition.
   The base of item 4's zero-hit checks is taken first: `git grep -n -w event_handler_attr_lookup -- crates | wc
   -l` and the same for `is_event_handler_content_attribute_of` and `resolve_handler_target` → 6, 11 and 10 at
   `e01e9536a`. Nothing of L3's tree-model program or io is a condition of this item.
2. `/elidex-plan-review` passes on this memo (mandatory, §1.3). **Before T3 merges:** (i) the PM's
   readings of PM decision 129, R-pipeline (PM 3730 (3), Q-R3), E-1 (PM 3739 (1)) and D-T15 (PM 3780), were reported to
   the user and not reversed; the PR description cites the three. (ii) The DOM lane's
   `SVGSVGElement` PR has landed and is in T3's base or merged into its branch (T-41 green); if it has not landed when
   T3 is ready to merge, T3 goes to the PM before the merge (PM decision 3778).
3. Tests. **Committed failing, before the fix** (the VM and shell cells, and the rewritten session cells, that compile
   on T3's base): T-1 to T-7, T-8b, T-9, T-14, T-15, T-15b, T-16, T-16b, T-16c, T-17, T-20, T-20b, T-22, T-22b,
   T-22c, T-22d, T-23, T-24, T-26, T-27, T-28, T-29, T-30, T-32, T-34, T-36, T-38, T-39, T-43, T-44, T-46, T-47, U-T2, U-T3, U-T12, T-E1
   and §5.2's VM cells, U2, P1 (i) and U8 (ii). **Committed with the code** (they call a function or a signature T3 adds, so before
   it the whole test target would not compile and would hide the other cells' red): U-T1, U-T4, U-T6, U-T7, U-T9,
   U-T8's and U3 (ii)'s rewrites; each is shown to fail by its mutant of §6.4. **Green before and after:** T-6b, T-8a,
   T-9b, T-16d, T-18, T-25, T-26b, T-31, T-37, T-40, T-42, T-45, U-T9w. **T-41** is green before and after only on a base that has the
   DOM lane's `SVGSVGElement` PR; it is committed once that PR is in the branch, not before. **Six red-first cells
   cannot stay as first written:** U-T2, U-T3, U-T12, U2, P1 (i) and U8 (ii) call `init_fresh` / `install` or read
   `dom.window_entity()`; T3 changes those signatures and deletes that function, so the code commit edits their calls a
   second time, their expected values unchanged.
4. Structural checks at T3's head. Zero hits, each with its control from item 1: `git grep -n -w
   resolve_handler_target -- crates`, `git grep -n -w is_body_element -- crates/script/elidex-script-session`, `git
   grep -n -w event_handler_attr_lookup -- crates`, `git grep -n -w is_event_handler_content_attribute_of -- crates`,
   `git grep -n 'fn window_entity' -- crates/core/elidex-ecs`, `git grep -n -w is_x_w_pair -- crates` (control for the
   last: the same in `docs/plans` hits). Exact counts: `determine_event_handler_target(` → the definition and five
   calls; `event_handler_content_attribute_row(` outside tests → the definition and four calls; `git grep -n -w
   EVENT_HANDLER_ATTRS -- crates/script/elidex-script-session/src ':!*tests*'` without comment lines → 7, as on main
   (the lookup's scan replaces the name-only lookup's); `process_created_subtree(` → the definition and one call; `git
   grep -n 'TemplateContentsWalk::Exclude' -- crates/script/elidex-script-session` → 0 (1 on main, `mod.rs:193`); `git
   grep -n 'fn active_document' -- crates` → three, as on main (T3 adds none); `git grep -n -E 'ActiveDocument \{' --
   crates ':!*/tests/*' ':!*tests*.rs' ':!*test_*.rs'` → the definition and one construction, as on main; `git grep -n
   -P '^\s*impl\b[^{;]*\bActiveDocument\b' -- crates` → 0, as on main. Step 3.9's branch: `git grep -n WindowError --
   crates/script/elidex-js/src` → the one `match` that builds the text. The lookup's `match` has no `_` arm (read at
   the diff). Direct `EcsDom` calls in `vm/host/`: for `event_handler_attrs.rs` and `elements.rs`, `/usr/bin/grep -c
   -E 'dom_shared\(\)\.|\.dom\(\)\.'` → 1 and 4, as on main (`event_handler_attrs.rs:560` is the listener read of
   `ensure_event_handler_current`); and the aliased forms, a dom bound to a name (`-E
   '=[[:space:]]*[^;=]*\.(dom|dom_shared)\(\)[[:space:]]*;'`; control: `html_table_proto.rs` → 1) and a call on a name
   `dom` (`-E '(^|[^_[:alnum:].])dom\.[a-z_]+\('`; control: `custom_elements/lookup.rs` → 2) → 0 in both files, as on
   main. T3 adds none.
5. `cargo test -p elidex-script-session -p elidex-js -p elidex-ecs -p elidex-shell -p elidex-form --all-features`
   green; the repository's pre-push checks (CLAUDE.md "Push 前") green.
6. §8.1's and §8.3's texts handed to the PM in the PR description.
7. `python3 .claude/skills/elidex-plan-review/preflight.py docs/plans/2026-10-eh-attrs-t3-target-determination.md`
   exits 0 (run; a stored verdict is not trusted).

## §10. Open questions

None open.

- **Q-R5** — answered by PM decision 3780: (a), T3's bind pass also visits template contents (D-T15). Rejected: (b), to
  accept until slice b's S-1 that a foreign `frameset` there loses an IDL write main keeps (SQ-26). Read by the PM as
  inside PM decision 129's "takes part of slice b's design early", reported to the user afterwards (§9 item 2).

Q-R4 (rev 7.1) is withdrawn: its premise was false (PM decision 3772).

Rev 7's three are answered by PM decision 3730:
- **Q-R1** — X-W ends in T3 for every Window-delegating pair, `body` × the 18 names included (D-T7).
- **Q-R2** — D-T14 is in T3.
- **Q-R3** — on the page of §1.2's *R-pipeline*, `H` runs after T3, in the order `H`, `L`. Decided by the PM, reported
  to the user afterwards, reversible until T3 lands (§9 item 2). No new slot: a facet of
  `#11-parser-blocking-script-execution` (§8.1 item 7).

**Decided earlier, by number** (texts in rev 6.5.1's §10): O-1 → 129; O-2 → 130; O-3 → 131; O-4 → 132; O-5 → 133; O-6
→ 153; O-7 → 168, revised by 741 (3), 767, 770; O-8 → 359; O-9 → 367; O-10 → 699; O-11 → 705, 711, 713, 722; O-12 →
711 (its O-12 line), 719; Q-T1, Q-T2 → 756; Q-T3 → 825; the erratum → 782, 786, 823; the order → 714 as revised by
3661; no split → 3561.

**Not verified in rev 7 to 7.3.** Nothing was built or run: every *Main* value of §5.2 and §6 and every trace of §1.2 is
by reading. Not re-read at `e01e9536a`: `EcsDom::node_document` and the adoption sites (H-8), the pipeline (H-10,
taken from the 12-25 ruling's reading), the control flow around the two `attach_template_contents` calls (H-20),
`with_page`'s helpers, whether `ErrorEvent` can be constructed from script (T-32 does not need it), and the shell
cells E1 to E8 beyond their names. The DOM lane's unlanded branches were not read; the `SVGSVGElement` columns of SQ-25
and T-41 are derived from PM decision 3778's description of that PR and the setter on main.

No browser measurement is needed: every outcome in §6 is spec-defined.
