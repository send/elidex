# T3-pre `EH-attrs-at-creation-T3-pre` — one creation event `SubtreeCreated`, fired by the cloner and the fragment parse, queued in a dispatcher-take window (per-PR plan-memo)

T3-pre is a nested PR of the program `EH-attrs-at-creation` (umbrella
`docs/plans/2026-10-event-handler-attrs-at-creation.md`, "the umbrella") and the prerequisite of **T3**
(`docs/plans/2026-10-eh-attrs-t3-target-determination.md`, "the T3 memo"). T3-pre carries the creation event and its
queue. T3 carries the event-handler consumer of that event. Every reference here to the T3 memo, and the names (p1) to
(p5), mean its **revision 7**. An older text of it says something else about the pairs that are handed to the Window.

**Order.** ig → **T3-pre** → T3. "ig" is the dispatcher-take guard
(`docs/plans/2026-11-ecs-entity-lifetime-pr-ig-dispatcher-take-guard.md`, "the ig plan"), which is on main (#1395).
The edges are x11, x13 and x14 (§8.1). The tree-model program and the PR (io) of the ecs-entity-lifetime program run
in parallel with both T3-pre and T3; neither is a predecessor of either.

**Base.** main at `104ce34e6`. Code is cited by file and symbol. Every count and command result was measured there on
2026-12-26 and is measured again when the implementation branch is cut (§9 item 1).

**Scope.**
- `MutationEvent::CloneCreated { root, scope }` is replaced, with no coexistence, by `MutationEvent::SubtreeCreated
  { root, cause }` (NEW), with `CreationCause` (NEW) = `Clone(CloneScope)` | `FragmentParse`. The event is fired by
  `EcsDom::fire_subtree_created` (NEW), which replaces `EcsDom::fire_clone_created` (D-P1, §4.2).
- The `FragmentParse` fire, where `elidex_html_parser::parse_fragment_progressive_checked` returns roots (D-P2, §4.3).
- The queue of a take window: `DispatcherSlot::Taken { pending }`, the push, the flush in
  `DispatcherTake::close_in_place`, the discard in `Drop` with its assertion (D-P3, §4.4).
- Every consumer of `CloneCreated` migrates (D-P4, §4.6).
- The backend fragment entries, which fire nothing, are closed to callers outside the two parser crates (§4.3).
- One sentence of the rustdoc of `parse_into_inert_document`, which T3-pre would otherwise make false (§4.6), and one
  clause of `docs/architecture/dom.md`.
- Cells U-T10 to U-T13 (§6).

**Not in scope.** What the event-handler consumer does with the event (T3); the custom-element upgrade at a
fragment-parsed element's creation (`#11-custom-element-upgrade-at-fragment-creation`); `FormControlState` for a
control in template contents (`#11-form-control-state-template-contents-fragment-parse`); RC-2b's use of the event
(§8.2).

## §0. Premises and decisions

### §0.1 Sources

Paths are shortened after first use: `ecs/…` = `crates/core/elidex-ecs/src/…`. Spec text is `.claude/tools/webref`
output of 2026-12-26 (§3). "The RC-2a plan" is `docs/plans/2026-11-range-rc2a-clone-created.md`. It, the Range program
and the C0 and C1 memos say `CloneCreated`; that is the event's name at their time.

### §0.2 Premises measured

Every command in the table is run from the repository root.

| ID | Premise | Command | Result |
|---|---|---|---|
| H-P1 | The slot and every writer of it. A writer is any code that changes the value of the private field `dispatcher` of an `EcsDom`: (i) a direct write, which can only be inside `ecs/dom`; (ii) a call of a function that writes it; (iii) a replacement of a whole `EcsDom` in place | (i) `git grep -n DispatcherSlot -- crates ':!*tests*'`; (ii) `git grep -n -e 'set_mutation_dispatcher(' -e 'clear_mutation_dispatcher(' -e 'DispatcherTake::open(' -e 'TeardownWindow::open(' -- crates ':!*tests*'`; (iii) `git grep -n -e 'mem::replace(dom' -e 'mem::take(dom' -e 'mem::swap(dom' -e '\*dom = ' -- crates` | `enum DispatcherSlot { Absent, Installed(Box<…>), Taken }` (`crates/core/elidex-ecs/src/dom/mod.rs`, private). Writers, all in `ecs/dom/mod.rs` and `ecs/dom/dispatcher_take.rs`: `DispatcherTake::open` (the only writer of `Taken`), `DispatcherTake::restore`, `set_mutation_dispatcher`, `clear_mutation_dispatcher`, `dispatch_event`, `RestoreDispatcher::drop`. Readers only: `EcsDom::destroy_entity` (`ecs/dom/tree/teardown.rs`), `link_child_batch` (`ecs/dom/tree/mutation.rs`), `fire_clone_created`. Production install: `Vm::bind` (`crates/script/elidex-js/src/vm/vm_api.rs`); production clear: unbind (`crates/script/elidex-js/src/vm/lifecycle.rs`); every other call of these two is in test code (inline or `cfg(test)` modules). (iii) → 2 lines, both in `tests_world_binding.rs`, and both replace the `World`, not the `EcsDom` |
| H-P2 | The clone fire: one production site, once per clone call | `git grep -n 'fire_clone_created(' -- crates ':!*tests*'` | 2 lines: the definition and one call, in `clone_node_with_shadow_honor` (`crates/dom/elidex-dom-api/src/node_methods/clone.rs`), after the worklist is drained (the whole copy, template contents and clonable shadow trees exist) and before the function returns |
| H-P3 | The `CloneCreated` population | `git grep -n -e CloneCreated -e fire_clone_created -- crates \| wc -l`; the same with `-l`; `git grep -n CloneCreated -- crates \| wc -l`; the same with `-l` | **73 lines in 20 files**; the variant's name alone **51 lines in 19 files** (the 20th, `ecs/dom/tests/dispatch_guard.rs`, names only the fire function) (verified 2026-12-26). Match arms: `CustomElementReactionConsumer::handle`, `FormControlReconciler::handle`, `LiveRangeBridge::handle` (its list of ignored variants), the test probe `CloneCreatedProbe` (`crates/dom/elidex-dom-api/src/test_util.rs`), the test hook `MockHook` (`ecs/dom/tests/mutation_hook.rs`), and `EntryCounter` (`crates/shell/elidex-shell/src/render_constructs_effects/mod.rs`, a `cfg(test)` module; an exhaustive match). The event-handler, node-iterator, base-URL and canvas consumers have a catch-all arm |
| H-P4 | One function returns every production fragment parse, and four windows exist | `git grep -n 'parse_fragment_progressive_checked(' -- crates`; `git grep -n -e 'DispatcherTake::open(' -e 'TeardownWindow::open(' -e 'begin_detached_fragment(' -- crates ':!*tests*'` | 7 lines: the wrapper `parse_fragment_progressive`, which only tests call, and 6 calls in `crates/script/elidex-script-session/src/mutation/html_fragment.rs` (`apply_set_inner_html` 1, `apply_set_outer_html` 1, `apply_insert_adjacent_html` 4), each of which places the roots after the call returns. Windows: `despawn_subtree` (`TeardownWindow`), the tolerant parse and the strict parse (`begin_detached_fragment` returns `(DispatcherTake<'_>, Entity, Entity)`), and `parse_into_inert_document` (`crates/dom/elidex-form/src/inert_document.rs`), which encloses `apply_set_inner_html` |
| H-P5 | The guard as landed | `git grep -n -e 'fn restore' -e 'self.restore()' -e 'close_in_place()' -- crates/core/elidex-ecs/src/dom ':!*tests*'`; `git grep -n 'set_mutation_dispatcher(' -- crates/core/elidex-ecs/src/dom/dispatcher_take.rs` | 6 lines (one of them `TeardownWindow::restore_flags`): `restore` and its two calls (`close_in_place`, `Drop`), and the two calls of `close_in_place` (`DispatcherTake::close`, `TeardownWindow::close`); 0 lines for the second. The guarantees (a) to (g) of §4.4 hold |
| H-P6 | No other production path creates a subtree whose elements carry attributes | `git grep -n -i -e parseHTMLUnsafe -e document_write -e 'fn write(' -- crates/dom crates/script/elidex-js/src/vm/host \| wc -l`, with the control `git grep -n -i -e setHTMLUnsafe` over the same paths; `git grep -n 'fn create_contextual_fragment' -- crates` | 0 lines (control: 9). `create_contextual_fragment` (`crates/dom/elidex-dom-api/src/range/mutation.rs`) is a stub that parses nothing (HTML §8.5.8; `#11-range-full-impl`). The rest is §4.3 *Creators that fire nothing* |
| H-P7 | What RC-2b relies on | `/usr/bin/grep -n -e '^\| M × C' -e '^\| L × C' -e '^\| RC-2b' docs/plans/2026-11-range-contents-program.md` | 3 rows: every clone goes through the canonical entry, so each clone root fires the event, between the mutations, in step order; the live-range bridge ignores the event |

### §0.3 The backend entries

| Function | Crate | Production callers | Test callers |
|---|---|---|---|
| `parse_html_fragment_checked` | `elidex-html-parser` | 1: `parse_fragment_progressive_checked` | through the wrapper below |
| `parse_html_fragment` | `elidex-html-parser` | 0 | the crate's own test modules |
| `parse_fragment_strict_checked` | `elidex-html-parser-strict` | 1: `parse_fragment_progressive_checked` | through the wrapper below |
| `parse_fragment_strict` | `elidex-html-parser-strict`, re-exported by `elidex-html-parser` | 0 | test modules of the two crates |

Commands: `git grep -n -e 'parse_html_fragment_checked(' -e 'parse_fragment_strict_checked(' -- crates ':!*tests*'
':!*test_helpers*'` → 4 lines (the two wrappers' bodies and the two calls in `parse_fragment_progressive_checked`);
`git grep -l -e parse_html_fragment -e parse_fragment_strict -- . ':!docs/plans'` → files of the two parser crates
only; `git grep -n 'elidex-html-parser-strict' -- '*Cargo.toml'` → the workspace's two lines, the crate's own name,
and one dependent, `crates/dom/elidex-html-parser/Cargo.toml`.

### §0.4 Decisions

- **D-P1 — one creation event.** `MutationEvent::CloneCreated` becomes `MutationEvent::SubtreeCreated { root, cause }`
  (NEW). There is no second variant beside it (one issue, one way). §4.2.
- **D-P2 — two fire points.** `Clone(scope)` stays at the cloner's site. `FragmentParse` is fired once per returned
  root where `parse_fragment_progressive_checked` returns `Some(roots)`, after the backend's window has closed. §4.3.
- **D-P3 — the window's queue lives in the slot; the guard's one restore function returns it; one flush point,
  `close_in_place`.** §4.4 is the one statement of the queue and of the flush.
- **D-P4 — every consumer migrates.** A `FragmentParse` arm that does nothing names the slot that fills it and points
  to the window in which no consumer acts on the cause. §4.6; DoD item 7.
- **D-P5 — the `Clone` cause keeps RC-2a's contract.** I-RC1 to I-RC3 (§2), which RC-2b relies on.

## §1. Shape and verdict

| Axis | Own invariant |
|---|---|
| Q1 event shape | one variant, two causes (D-P1) |
| Q2 fire sites | the cloner (unchanged) and `parse_fragment_progressive_checked` (D-P2) |
| Q3 window lifecycle | `Taken { pending }` is the window's only state; `restore` returns `pending`; the flush is in `close_in_place` (D-P3) |
| Q4 placement order | no enclosing window: the event precedes the caller's placement; inside DOMParser's window: it follows the placement and the build's later steps (D-P2) |
| Q5 unwind | `Drop` restores and discards; no consumer code runs during an unwind (D-P3) |
| Q6 nesting | only the guard that took restores and flushes; a nested `open` puts the whole previous state back (D-P3) |
| Q7 unbind clear | `clear_mutation_dispatcher` discards `pending` with the window state (D-P3) |
| Q8 root liveness | checked per root, at its dispatch, after the restore (D-P3) |
| Q9 slot writers | every writer is defined per state (H-P1, §4.4) |
| Q10 consumers | every consumer migrated; no arm acts on `FragmentParse` at T3-pre's head (D-P4; DoD item 7) |

### §1.1 Outcome at T3-pre's landing

Behaviour-neutral. The `Clone` cause is RC-2a's event renamed: same site, same scope, same consumer bodies (I-RC1 to
I-RC3). The `FragmentParse` cause reaches every consumer and none acts on it: the event-handler consumer has a
catch-all arm (its arm is T3's), and the custom-element and form arms are no-ops (§4.6). No script-visible outcome
changes and no `Insert` moves. Only a probe dispatcher sees something new: the event arrives (U-T10, U-T12, U-T13).

**A cause with no acting consumer is allowed under three conditions, and all three hold.** (1) Each no-op arm carries
at its position the pointer to the slot that fills it. (2) The time without an acting consumer ends and has an upper
limit: DoD item 7. (3) Probe cells show that the event arrives.

### §1.2 Is T3-pre no worse than its base?

Yes; no observable outcome changes (§1.1). In a release build the asserted paths behave as follows. A `Clone` fire
while `Taken` is dropped, as on the base. `set_mutation_dispatcher` while `Taken` installs, as on the base, and the
replaced window state takes its queue with it; no production code does this. A guard dropped without `close` on a
returning path discards the queue; no window does this (§4.5).

### §1.3 Edge density

**Edge-dense.** Five axes of the window intersect (Q3 to Q7, with Q8 inside them), and the subsystem has no canonical
algorithm: the spec has no dispatcher window, and runs the attribute change steps at each append (§3). So
`/elidex-plan-review` is mandatory (CLAUDE.md "Edge-dense work"). **Split: none.** T3-pre is already the narrow slice
under the umbrella. The event without the queue would land a fire that DOMParser's window drops; the queue without
the event has nothing to queue; without the consumer migration two variants would coexist. Breadth: `webref
coverage-map dom 4.4 dom 4.9 html 13.2.6.1 html 13.4 html 8.5.1` → 2 specs, 5 entries, "ok → single PR scope".

## §2. Coupled invariants

- **Q3×Q5 (× unwind)** — `close_in_place` restores, then flushes. `Drop` without a close restores and discards; that is
  the `Drop` of the guard that took. A panic that unwinds only a nested guard, and is caught inside the outer window,
  discards nothing: the nested guard holds nothing, and the queue stays in the slot for the outer close (U-T11 (b)). A
  panic in a consumer during the flush unwinds with the slot `Installed` (`RestoreDispatcher::drop` puts it back), and
  the guard's `Drop` then holds nothing: no second restore, no second flush; the later roots stay undispatched
  (U-T11 (h)).
- **Q3×Q6 (× nested guard)** — a nested `open` finds `Taken { pending }`, puts that same value back whole, and holds
  nothing. So the outer queue survives a nested window; a push made inside the nested window goes to the same queue,
  because the slot is its one home; and the nested close and `Drop` neither restore nor flush (U-T11 (a)).
- **Q3×Q7 (× unbind clear)** — `clear_mutation_dispatcher` inside a window writes `Absent`, and `pending` goes with
  the state that held it. The close then writes `Installed(box)` back, as on the base, and has an empty list (U-T11
  (c)). The pair is defined for the `pub` API; production does not reach it, since the one production clear is unbind
  and a window's body runs no script and returns to no event loop before its close (§4.5).
- **Q3×Q8 (× root liveness)** — the flush asks `EcsDom::contains(root)` immediately before each dispatch, so a root
  that was despawned inside the window is skipped (U-T11 (a)). A consumer of an earlier queued event may not despawn a
  later root: the re-entry contract of `MutationDispatcher::dispatch` forbids it. If one did so with
  `despawn_subtree`, no assertion would fire (a teardown with an empty slot dispatches nothing), and the per-root
  check would still skip the dead root.
- **Q3×Q4 (× placement order)** — with no enclosing window (every entry point but DOMParser's) the event is dispatched
  at the fire, before the caller's placement, so it precedes every `Insert` of the placement (U-T12). Inside
  DOMParser's window it is queued and dispatched at the close, after the placement under the synthesized `html`
  element (whose `Insert`s reach no consumer, as on the base), the script preparation and the two reconcilers (form
  controls, base URL) (U-T13). No script runs inside the window, so in both cases the event is dispatched before
  script can observe the subtree.
- **Q3×Q9 (× slot writers)** — `pending` exists only in `Taken`. §4.4's table defines each writer's effect on it.
- **Q1×Q3** — only `FragmentParse` is ever queued (`Clone` asserts instead, I-RC3), so the queue holds roots, not
  events, and the flush rebuilds each event with that one cause.
- **Q2×Q3** — the fragment fire comes after the backend's own window has closed (P1, §4.5), so it is either a dispatch
  or a push onto an enclosing window's queue. The clone fire never meets `Taken` in production.
- **Q1×Q10** — no consumer reads what another writes on this event (`Clone`: the RC-2a plan §2 C × D; `FragmentParse`:
  no arm acts), so the consumers' field order is unobservable at T3-pre's head. Each arm that acts later states this
  pair in the plan that adds it.

**The pairs not listed.** Q4 to Q9 are facets of the window, each defined against Q3 above. Two of them together
either restate a listed pair (Q5×Q6: an unwind through nested guards restores once, at the guard that took; Q6×Q7 and
Q7×Q9: a clear is a row of §4.4's table whichever guard is innermost; Q4×Q6: the parse's own window closes before the
fire; Q4×Q8, Q6×Q8: one loop) or cannot occur (Q5 with Q4 or Q8: an unwind dispatches nothing; Q5 with Q7 or Q9: the
restore row). Q1 and Q2 meet the window only through Q1×Q3 and Q2×Q3; one cause per fire site is D-P2 (Q1×Q2); Q2×Q4
is Q3×Q4. Q10 against Q2 to Q9 is empty here, because no arm acts on the queued cause; from T3 these are the T3
memo's.

**What RC-2b relies on**, kept for the `Clone` cause:
- **I-RC1** — the fire stays inside `clone_node_with_shadow_honor`, once per clone root, after the whole copy exists
  and before the entry returns. A caller that clones several roots between mutations gets one event per root in its
  own step order. Held by the renamed RC-2a cells and by DoD item 4's `fire_subtree_created(` count.
- **I-RC2** — `LiveRangeBridge` ignores `SubtreeCreated`, both causes. Held by DoD item 4.
- **I-RC3** — for the `Clone` cause, the `debug_assert!` that the slot is not `Taken` (the RC-2a plan §4.7) is kept.
  Held by U-T11 (d).

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.4 Interface Node | *clone a node* steps 2, 5, 6.7 (the copy, its children, its shadow children); *clone a single node* step 2.6 (each attribute is appended to the copy) | the `Clone` cause: one event per clone root, after the whole copy exists | `clone_node_with_shadow_honor` calls `EcsDom::fire_subtree_created` (NEW) with `CreationCause::Clone(scope)` (NEW) | ✓ | yes |
| WHATWG DOM §4.9 Interface Element | *append an attribute* step 4 → *handle attribute changes* step 3 | the attribute change steps run for each attribute appended at creation: the ground of both causes | `MutationEvent::SubtreeCreated` (NEW) in `crates/core/elidex-ecs/src/dom/mutation_event.rs` | ✗ | yes |
| WHATWG HTML §13.2.6.1 Creating and inserting nodes | *create an element for a token* step 25 (append each attribute) | a parser-created element gets its attributes at creation | the `FragmentParse` cause (NEW), fired by `parse_fragment_progressive_checked` once per returned root | ✗ | yes |
| WHATWG HTML §13.4 Parsing HTML fragments | *HTML fragment parsing algorithm* steps 5 to 7 (the parser runs; the fragment is adopted; "Return fragment.") | every production fragment parse returns its nodes through one function, which fires as it returns them | `parse_fragment_progressive_checked`, after both backends' windows have closed (H-P4) | ✓ | yes |
| WHATWG HTML §8.5.1 The DOMParser interface | `parseFromString` step 3 (a new Document) and step 4, `text/html` (*parse HTML from a string*; its note: scripting is disabled, since the document has no browsing context) | the spec parses a document here, not a fragment. elidex builds it by a fragment parse into a synthesized `html` element (`#11-domparser-full-document-parse-fidelity`), so these elements arrive by the `FragmentParse` cause, queued in the build's window | `parse_into_inert_document`; `DispatcherSlot::Taken { pending }` (NEW payload) and `DispatcherTake::close_in_place` (§4.4) | ✗ | yes |

Other anchors used in this plan (`webref heading`, `dfn` and `body`, 2026-12-26): DOM §4.4 *cloning steps*
(`#concept-node-clone-ext`), run by *clone a node* step 3; DOM §4.5 Interface Document (a document's custom element
registry is null unless stated otherwise); DOM §4.8 *shadow-including inclusive descendant*; DOM §4.9 *create an
element* steps 4.4 and 5.2.2 (enqueue a custom element upgrade reaction, when *synchronousCustomElements* is false);
HTML §4.10.2 *resettable elements*; HTML §4.10.5 and §4.10.11 (the cloning steps of `input` and `textarea`); HTML
§4.10.23 *reset algorithm*; HTML §4.12.3 *template contents*; HTML §4.13.4 *look up a custom element registry*; HTML
§4.13.7 *enqueue a custom element upgrade reaction*; HTML §13.2.6.1 *create an element for a token* steps 5 (the
registry), 18 (the definition; null when the registry is null), 19 (*willExecuteScript* is false when the fragment
context element is non-null), 22 (create the element) and 28 (reset a resettable element that is not a
form-associated custom element).

### §3.1 User-input touch audit

Author-controlled inputs that reach the changed code: `cloneNode`; every fragment-parsing entry point (`innerHTML`,
`outerHTML`, `insertAdjacentHTML`, `setHTMLUnsafe`, the queued `Mutation::SetInnerHtml`); and
`DOMParser.parseFromString`. T3-pre changes which event they fire and when it is dispatched. A queue entry is an
`Entity`, checked alive before its dispatch. The queue is bounded by the number of roots the parses inside one window
return, and is discarded on unbind and on unwind. No security boundary changes.

## §4. Mechanism

### §4.1 Home / kind

| Fact | Home / kind | Status |
|---|---|---|
| the creation event | `MutationEvent::SubtreeCreated { root, cause }`, `CreationCause` (NEW, `ecs/dom/mutation_event.rs`, re-exported as `CloneScope` is) | D-P1 |
| its fire function | `EcsDom::fire_subtree_created(root, cause)` (NEW, `ecs/dom/dispatcher_take.rs`) | D-P1, D-P3 |
| the window's pending creation events | `DispatcherSlot::Taken { pending: Vec<Entity> }`: World-level state, one per window, so not a component | D-P3 |
| the restore | `DispatcherTake::restore`, which gains a `Vec<Entity>` return value | D-P3 |
| the flush | `DispatcherTake::close_in_place`, after the restore | D-P3 |

No component, store, trait or crate edge is added.

### §4.2 The event

```rust
// crates/core/elidex-ecs/src/dom/mutation_event.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreationCause {
    Clone(CloneScope),   // DOM §4.4 "clone a node"
    FragmentParse,       // one elidex fragment parse: HTML §13.4, and DOMParser's build (HTML §8.5.1
                         // parseFromString step 4), which elidex runs as a fragment parse
}
// in enum MutationEvent<'a>, replacing CloneCreated { root, scope }:
SubtreeCreated { root: Entity, cause: CreationCause },
```

**The created set.** The event carries only the root. Script has observed no node of the set it stands for.
- `Clone(scope)`: every node that this clone call created: the nodes that `EcsDom::for_each_clone_created(root, scope,
  …)` visits, and the cloned template contents (HTML §4.12.3, the *cloning steps* of `template`) of every `template`
  among them, recursively. That function is the **base walk** of the set, not the set: it does not enter template
  contents. `apply_clone_form_state` walks the contents in addition; `handle_clone_created` of the custom-element
  consumer uses the base walk alone. `CloneScope`, the function and both consumers stay as they are.
- `FragmentParse`: the shadow-including inclusive descendants of `root` (DOM §4.8; a declarative shadow tree
  included), with the template contents (HTML §4.12.3) of every `template` among them, recursively: every node the
  parse created that hangs from that root.

A consumer picks the subset it acts on and the walk that reaches it. T3-pre fixes the set, not a walk.

**When the set is evaluated.** The `FragmentParse` set is defined **at the fire**: the nodes that hang from `root`
when `parse_fragment_progressive_checked` returns it. A consumer walks it at the dispatch. The two agree by this
invariant: *between the push of a root and the flush that dispatches it, nothing changes the nodes that hang from that
root; the only tree change inside the window is the placement of the returned roots, which gives each root a parent.*
With no enclosing window there is no interval. Inside DOMParser's window the interval holds these steps, in order:

1. the rest of `apply_set_inner_html`: the placement under the synthesized `html` element, which had no children;
2. the script preparation loop: `elidex_script_element::prepare` reads the tree through `&EcsDom` and writes only the
   element's own `ScriptState`; it runs no script here;
3. the form-control loop (`create_form_control_state`): components only;
4. the base-URL step (`initialize_base_url_for_document`): components only;
5. the restore.

A definition at the dispatch would give the same set today, but would silently take in nodes that a later step inside
a grown window attaches under a root, which no parse created. With this definition such a step breaks a stated
invariant, and the check of the window's body at the base finds it (§9 item 1).

**Spec ground, both causes.** Each is element creation whose attributes are appended at creation: DOM §4.4 *clone a
single node* step 2.6 and HTML §13.2.6.1 *create an element for a token* step 25, each running DOM §4.9 *append an
attribute* step 4 → *handle attribute changes* step 3. elidex batches these per-attribute runs into one event per
created subtree, dispatched before script can observe the subtree.

### §4.3 Fire points

- **`Clone(scope)`** — `clone_node_with_shadow_honor`, unchanged in place and step (I-RC1). The call becomes
  `dom.fire_subtree_created(cloned, CreationCause::Clone(scope))`.
- **`FragmentParse`** — `parse_fragment_progressive_checked` (`crates/dom/elidex-html-parser/src/lib.rs`), where it
  returns `Some(roots)`: once per root, in the returned order (a Text root too). Both arms meet there: the strict arm
  after `derive_element_components` has run over every root, and the tolerant arm with the result of
  `parse_html_fragment_checked`. Each backend's window has closed by then (P1, §4.5). When the function returns `None`
  (a damaged throwaway tree) nothing is fired. A strict parse that is rejected has despawned its partial subtree and
  fires nothing. `parse_fragment_progressive` calls the checked function, so it fires too, once. *Not chosen:* a fire
  in the wrapper (no production parse goes through it), or inside each backend (two fire sites, and on the strict path
  before the derived components exist).
- **The backend entries fire nothing, and nobody outside calls one.** A caller of a backend entry would create
  elements with no creation event, silently. So the set of callers is closed by structure:
  - `parse_html_fragment_checked` loses its `pub`. The compiler then keeps every other crate out.
  - `parse_html_fragment` has only test callers, so it moves to the crate's `cfg(test)` module `test_helpers`.
  - `elidex-html-parser` stops re-exporting `parse_fragment_strict`. Its tests import it from
    `elidex_html_parser_strict`.
  - `parse_fragment_strict` and `parse_fragment_strict_checked` stay `pub`: the second is called across the crate
    boundary, and visibility cannot name one crate. `elidex-html-parser` is the only crate that depends on
    `elidex-html-parser-strict`, so a new caller needs a new line in a `Cargo.toml`, which is a reviewed change and
    which DoD item 4 checks. The rustdoc of both says: "Fires no creation event. Production code parses fragments
    through `elidex_html_parser::parse_fragment_progressive_checked`, which fires `MutationEvent::SubtreeCreated` for
    each returned root (T3-pre memo §4.3)."

  Two texts in `lib.rs` follow: the comment above the re-exports, which names `parse_fragment_strict`, and the
  intra-doc link to `parse_html_fragment` in the rustdoc of `parse_fragment_progressive`, which becomes plain code
  text (a link to a private item is an error in the `doc` task).
- **Creators that fire nothing, and why each is right.** (1) The document parse runs before the bind; its
  creation-equivalent point is the first bind (umbrella K-6). (2) Every other production creator makes an element with
  `Attributes::default()`: `createElement`, a custom-element constructor's element, the elements that the `innerText`,
  `select`, `table` and `document.title` algorithms make, the throwaway `html` roots, and the table wrapper of layout.
  Such an element has no attribute whose change steps could be owed. Command: `git grep -n -E
  'create_element(_with_owner|_ns)\(' -- crates ':!*test*'`; outside test code, the calls that pass parsed attributes
  are in the two parser crates only. (3) `Range.createContextualFragment` is a stub (H-P6).
- **Record: a future path.** A production path that creates nodes by parsing a fragment must go through
  `parse_fragment_progressive_checked`, or it fires no `FragmentParse` event and its elements get no creation
  processing. From T3 on, an ordinary handler attribute of such an element is then processed at the element's first
  insertion, and **no handler attribute that is handed to the Window is ever processed**, because after T3 no
  insertion reaches one: neither the `body` names of `WindowEventHandlers` (18) nor the six window-reflecting names.
  The known future path is `Range.createContextualFragment`; §8.3 item 1 is the record for its slot.

### §4.4 The window's queue, the restore and the flush (the one statement)

```rust
// crates/core/elidex-ecs/src/dom/mod.rs
enum DispatcherSlot {
    Absent,
    Installed(Box<dyn MutationDispatcher + Send + Sync>),
    /// A take window is open. `pending`: the roots of the `FragmentParse` creation events fired inside it, in fire
    /// order. The close of the guard that took the dispatcher dispatches them (T3-pre memo §4.4).
    Taken { pending: Vec<Entity> },
}
```

**Every writer of the slot, per state** (at T3-pre's head).

| Writer | `Absent` | `Installed(d)` | `Taken { pending }` |
|---|---|---|---|
| `fire_subtree_created(root, cause)` (NEW) | through `dispatch_event`: nothing outside a dispatch; inside one, the re-entry assertion | through `dispatch_event`: dispatched at once | `FragmentParse`: `pending.push(root)`. `Clone(_)`: `debug_assert!` (I-RC3); release: dropped, as on the base |
| `dispatch_event` (every event) | left as it is | `Absent` for the dispatch, then `Installed` again by `RestoreDispatcher::drop` | left as it is: the event is dropped, `pending` untouched |
| `DispatcherTake::open` | put back; the guard holds nothing | → `Taken { pending: Vec::new() }`; the guard holds `d` | put back whole, `pending` included; the guard holds nothing |
| `DispatcherTake::restore`, the guard holds a box | (the slot was cleared inside the window) → `Installed(box)`; returns an empty list | (cleared and then installed again inside the window; in a release build also a plain install) → `Installed(box)`, the displaced dispatcher dropped, as on the base; returns an empty list | → `Installed(box)`; returns `pending` |
| `DispatcherTake::restore`, the guard holds nothing | no write; returns an empty list | the same | the same: `pending` stays for the guard that took |
| `set_mutation_dispatcher` | → `Installed` | → `Installed`, returns the previous | `debug_assert!`; release: → `Installed`, the window state dropped with its `pending` |
| `clear_mutation_dispatcher` (unbind) | → `Absent` | → `Absent` | → `Absent`, `pending` dropped |
| `RestoreDispatcher::drop` | → `Installed(d)` | asserts, except while panicking | → `Installed(d)`; cannot happen: a window opened inside a dispatch finds `Absent` |

**What T3-pre relies on from the guard**, all of it on main (H-P5): (a) in a nest of windows the restore point is the
close of the guard that took, distinct from the unwind `Drop`; (b) whether a take is open has one home, the slot; no
second flag or counter exists; (c) one private `restore`, run by exactly one of the close and `Drop`, and the close
runs it while it still holds the dom; (d) `close_in_place` asserts after the restore that a guard which took did not
leave the slot `Taken`; (e) `restore` writes the slot directly, with one `mem::replace`; (f)
`set_mutation_dispatcher` debug-asserts when it meets `Taken`; (g) `TeardownWindow::close` writes its flags back and
pays its deferred work (the focus reset, the slot teardown and version bumps) before it closes its take.

**What T3-pre changes.**
1. `Taken` gains the payload. `open` writes `Taken { pending: Vec::new() }`, and its arm for a slot that is `Absent`
   or `Taken` writes the previous value back whole, as today. That arm must not build a new `Taken`: for a moment the
   slot holds the empty one, and the outer queue is in `previous`. Every pattern on the variant becomes `Taken { .. }`.
2. `fire_subtree_created` (NEW) goes to `dispatcher_take.rs`, in an `impl EcsDom` block, and `fire_clone_created`
   leaves `ecs/dom/mod.rs`. A child module of `dom` can call the private `dispatch_event`.
3. `fn restore(&mut self)` → `fn restore(&mut self) -> Vec<Entity>`: from the same single replacement it returns the
   replaced state's `pending`, or an empty list.
4. **The flush is in `close_in_place`**, because both `DispatcherTake::close` and `TeardownWindow::close` go through
   it. Its order is: restore; the postcondition assertion; then, for each root of the returned list in fire order, if
   `self.dom.contains(root)`, dispatch `SubtreeCreated { root, cause: FragmentParse }` through `dispatch_event`.
5. **`Drop` restores, discards, and says when that is a bug.** `Drop` calls the same `restore` and never dispatches:
   the guard's principle is that no consumer code runs during an unwind (the ig plan §4.1), and `Drop` cannot know
   that the tree is in a state a consumer may see. After the restore it runs `debug_assert!(pending.is_empty() ||
   std::thread::panicking(), "a take window holding queued creation events was dropped without close on a returning
   path")`. So on a panic the queue is discarded silently, and an early return that forgets the close is found in a
   debug build. The assertion is off while the thread is panicking, so it cannot turn an unwind into an abort, and the
   slot is already consistent when it runs (the precedent is `RestoreDispatcher::drop`). U-T11 (e).

**The assertion of `close_in_place` against the flush.** It stays between the restore and the flush, and is the
flush's precondition: a dispatch into a `Taken` slot would lose the event. What the consumers do cannot make it false
afterwards:
- During a dispatch the slot is `Absent`; `RestoreDispatcher::drop` writes `Installed` back after each root, also when
  the consumer panics. So the slot is `Installed` before each root of the loop and after the last one.
- A consumer that opens a window finds `Absent`. Its guard holds nothing, and its close writes and flushes nothing.
- A consumer that changes the tree or parses a fragment breaks the re-entry contract. The mutation's own event, or the
  parse's `fire_subtree_created`, meets the depth assertion of `dispatch_event`; in a release build the event is
  dropped. The slot is as before. The one silent case, a teardown, is Q3×Q8.

**The teardown window.** `TeardownWindow::close` closes its take last, so its flush would run with both flags back and
the deferred work paid; the order is (g), and U-T11 (g) pins it. In production its list is empty: nothing fires
`FragmentParse` inside a teardown, and a teardown inside a parse or build window holds nothing. On unwind the flags
come back first, then the field's `Drop` restores and discards.

### §4.5 The windows

| Window | Opened | Closed | Can its queue be non-empty? |
|---|---|---|---|
| the subtree teardown | `TeardownWindow::open` in `despawn_subtree` | `TeardownWindow::close` | no |
| the tolerant parse | `begin_detached_fragment` in `parse_html_fragment_checked` | `close`, before the function returns | no: the fire comes after it |
| the strict parse | `begin_detached_fragment` in `TreeBuilder::build_fragment` | `close`, after the teardown of either result | no: the fire comes after it |
| DOMParser's build | `DispatcherTake::open` in `parse_into_inert_document` | `close`, its last step | yes: it encloses a fragment parse |

No window returns without its close. Three properties make the fragment fire, with a dispatcher installed, either a
dispatch or one push, which is flushed exactly once if its root is alive at the close: **P1** when the backend call inside `parse_fragment_progressive_checked` returns, the parse's own window
is closed; **P2** a window that encloses the parse is still open at the fire, so the slot is `Taken`,
if the window's guard took the dispatcher (on a dom without one, `open` leaves `Absent` and the event goes nowhere, as
every event there), nothing cleared or replaced the slot inside the window (§4.4's table has those rows), and the
window ends by its close; **P3** a take
inside an open window takes nothing and its close restores nothing.

### §4.6 Consumer migration

Each no-op arm carries a pointer to the slot that fills it, with its spec anchor, and this **common part**: "The
window in which no consumer acts on this cause, and what ends it: T3-pre memo DoD item 7." The comment names no other
unit's landing, so it stays true whichever unit lands first. Whoever fills an arm replaces that arm and its comment.

- **`CustomElementReactionConsumer`**: `Clone(scope)` → `handle_clone_created`, unchanged. `FragmentParse` → no-op,
  with the common part and: "In an HTML fragment parse (HTML §13.4), when the look-up of HTML §13.2.6.1 *create an
  element for a token* step 18 gives a definition (it gives none for an element with a `customelementregistry`
  attribute, steps 15 to 17), the creation enqueues an upgrade reaction (HTML §13.2.6.1 *create an element for a token* steps 18, 19 and
  22 → DOM §4.9 *create an element* steps 4.4 and 5.2.2 → HTML §4.13.7 *enqueue a custom element upgrade reaction*):
  `#11-custom-element-upgrade-at-fragment-creation`. DOMParser's build enqueues none: its document's registry is null
  (DOM §4.5; HTML §8.5.1 `parseFromString` step 3 sets none)."
- **`FormControlReconciler`**: `Clone(scope)` → `apply_clone_form_state`, unchanged. `FragmentParse` → no-op, and the
  place where the fix of `#11-form-control-state-template-contents-fragment-parse` goes. The comment: "A
  parser-created resettable element that is not a form-associated custom element is reset at its creation (HTML §13.2.6.1 *create an element for a token* step 28),
  which elidex does by attaching `FormControlState`. A fragment parse after the bind gets it from the `Insert` arm,
  whose walk does not enter template contents (HTML §4.12.3):
  `#11-form-control-state-template-contents-fragment-parse`, whose fix goes in this arm (T3-pre memo §8.3 item 2). The
  form *cloning steps* (HTML §4.10.5, §4.10.11; DOM §4.4 *clone a node* step 3) are the `Clone` arm's", and the common
  part. The comment names the place of the fix, not its mechanism.
- **`LiveRangeBridge`**: the name in its list of ignored variants changes; still ignored (I-RC2).
- **The event-handler, node-iterator, base-URL and canvas consumers**: catch-all arms, unchanged. T3 adds the
  event-handler consumer's arm.
- **`EntryCounter`** (`elidex-shell`, test code): its exhaustive match counts events per variant; the arm becomes
  `SubtreeCreated { .. }` with the same index.
- **Test probes**: `CloneCreatedProbe` becomes `SubtreeCreatedProbe` (NEW) and records the cause; `MockHook` follows.
- **Docs and tests** that name the old variant or fire function are renamed in place (§5.3 lists the files).
- **The rustdoc of `parse_into_inert_document`.** It says that the suppression "silences ALL seven mutation
  consumers". From T3-pre on, one event is not silenced but deferred. T3-pre adds one sentence after it and changes
  nothing else there: "One event is not silenced but deferred: the build's `MutationEvent::SubtreeCreated` with the
  cause `FragmentParse` is queued in the window and dispatched at its close (T3-pre memo §4.4). No consumer acts on it
  yet (the window, and what ends it: T3-pre memo DoD item 7), so the build still runs no reaction." T3 corrects only
  the sentences there that are wrong about the event-handler consumer, this one included; it does not rewrite the
  rustdoc. The form slot's fix, if it lands first, corrects this sentence (§8.3 item 2). The custom-element slot's fix
  leaves "the build still runs no reaction" true.

### §4.7 ECS-native and layering

The creation is an event on the existing mutation-event queue, consumed by systems (the consumer arms) over the
created entities. There is no hook and no registry. The pending list is World-level state in the slot that already
says whether a window is open. OO → ECS idiom: "the parser calls back into each element as it appends its attributes"
(a per-element callback in OO engines [contrast]) → one event per created subtree, after the build. The parser and the
cloner fire a policy-free `elidex-ecs` event; no policy and no document reaches `elidex-ecs` or `elidex-html-parser`.

### §4.8 Docstring citation table

| Item | Cites |
|---|---|
| `MutationEvent::SubtreeCreated`, `CreationCause` (NEW) | DOM §4.9 *append an attribute* step 4 → *handle attribute changes* step 3. `Clone`: DOM §4.4 *clone a node* steps 2, 5, 6.7, *clone a single node* step 2.6. `FragmentParse`: HTML §13.2.6.1 *create an element for a token* step 25; HTML §13.4 *HTML fragment parsing algorithm* steps 5 to 7; HTML §8.5.1 `parseFromString` step 4 for DOMParser's build. The created set: DOM §4.8 *shadow-including inclusive descendant*, HTML §4.12.3 *template contents*; T3-pre memo §4.2 |
| `EcsDom::fire_subtree_created` (NEW) | "see `MutationEvent::SubtreeCreated`"; T3-pre memo §4.4 (the `Taken` arms) |
| `parse_fragment_progressive_checked`'s fire | HTML §13.4 *HTML fragment parsing algorithm* step 7; T3-pre memo §4.3: once per returned root, after both backends' windows; the rule for future paths |
| `parse_fragment_strict`, `parse_fragment_strict_checked`, `parse_html_fragment_checked` | T3-pre memo §4.3: fires no creation event |
| `DispatcherSlot::Taken { pending }`, `restore`'s return value, the flush in `close_in_place`, `Drop`'s assertion | T3-pre memo §4.4 |
| the no-op arm of `CustomElementReactionConsumer` | §4.6's text; HTML §4.13.4 *look up a custom element registry* (step 5 of *create an element for a token* uses it) |
| the no-op arm of `FormControlReconciler` | §4.6's text; HTML §4.10.2 *resettable elements*, §4.10.23 *reset algorithm* |
| the added sentence of `parse_into_inert_document`'s rustdoc | HTML §8.5.1 `parseFromString` step 4 (note); T3-pre memo §4.4, DoD item 7 |

## §5. Populations, touched files, named risks

### §5.1 Populations

The event: H-P3 (73 lines in 20 files, verified 2026-12-26) → 0 at T3-pre's head. Fire sites: one per cause (H-P2;
`parse_fragment_progressive_checked`, with 6 production callers, H-P4). Slot writers: H-P1, each a row of §4.4. The
backend entries: §0.3. The windows: §4.5; only DOMParser's can have a queue that is not empty.

### §5.2 Existing tests whose expectation changes

None changes its outcome. The probes and cells that name the variant are renamed in place.
`fire_clone_created_asserts_while_dispatcher_is_taken` (`ecs/dom/tests/dispatch_guard.rs`) becomes U-T11 (d). The new
event reaches the dispatchers that tests install; each of them that sees a fragment parse through the fire point
filters by variant, except `EntryCounter`, whose counted passes render and do not parse. `cargo test -p
elidex-shell` confirms that (DoD item 5).

### §5.3 Touched files

Sizes are `wc -l`. No file passes 1000. Four are close, and the placements follow from that.

- `ecs/dom/mod.rs` (**969**): the payload of `Taken`, the pattern in `set_mutation_dispatcher`; `fire_clone_created`
  leaves, so the file shrinks. The enum stays here.
- `ecs/dom/dispatcher_take.rs` (78): `open`, `restore`, `close_in_place`, `Drop`, and `fire_subtree_created` (NEW).
- `ecs/dom/mutation_event.rs` (450): the variant, `CreationCause`. `crates/core/elidex-ecs/src/lib.rs` (68): the
  re-export. Docs: `ecs/dom/tree_clone.rs` (371).
- `crates/dom/elidex-html-parser/src/lib.rs` (362): the fire, the visibility, the re-export, two doc texts;
  `test_helpers.rs` (31): `parse_html_fragment`. `crates/dom/elidex-html-parser-strict/src/lib.rs` (249): rustdoc.
- `crates/dom/elidex-dom-api/src/`: `node_methods/clone.rs` (479; the call, docs), `range/live.rs` (488),
  `test_util.rs` (78).
- `crates/dom/elidex-custom-elements/src/`: `consumer.rs` (464), `upgrade.rs` (527; docs).
- `crates/dom/elidex-form/src/`: `reconciler.rs` (365), `clone.rs` (399; docs), `inert_document.rs` (389; one rustdoc
  sentence, and U-T13 in its test module).
- `crates/script/elidex-js/src/vm/`: docs in `host/node_methods_extras.rs` (242) and `consumer_dispatcher.rs` (166).
- `crates/shell/elidex-shell/src/render_constructs_effects/mod.rs` (288): the arm of `EntryCounter`.
- `docs/architecture/dom.md`: the line on `parse_fragment_progressive_checked` says that it fires the event.
- Tests: `ecs/dom/tests/dispatch_guard.rs` (220; U-T11 (a) to (e), (h)), `ecs/dom/tests/teardown_window.rs` (194; U-T11
  (g)), `ecs/dom/tests/mutation_hook.rs` (**963**; rename only), `ecs/dom/tests/mutation_hook_fire_helpers.rs` (112);
  `crates/dom/elidex-html-parser/src/tests_dispatcher_window.rs` (84; U-T10), and the imports of the crate's other
  test modules (`tests.rs` is **970** and gets only import lines);
  `crates/dom/elidex-custom-elements/src/tests.rs` (820);
  `crates/dom/elidex-dom-api/src/node_methods/tests/clone_shadow.rs` (440); `elidex-js` `tests_clone_created.rs`
  (186) and `tests_clone_form_state.rs` (177); U-T12 in a new test module `tests_creation_event.rs` (NEW) beside
  `crates/script/elidex-script-session/src/mutation/html_fragment/tests_context.rs`, because `html_fragment.rs` is at
  **950** and gets only the module line.

Not touched: `crates/script/elidex-script-session/src/event_handler_consumer.rs` and `event_handler_processing/`
(T3's); the code of `inert_document.rs` and the rest of its rustdoc; `ecs/dom/tree/walkers.rs`;
`ecs/dom/tree/teardown.rs`.

### §5.4 Named risks

- **R-P1 — the asserted paths in release.** §1.2: release keeps the base's outcome on each.
- **R-P2 — a consumer panic during the flush** leaves the later queued roots undispatched (Q3×Q5; U-T11 (h)). A consumer panic
  already unwinds the whole mutation at any dispatch.
- **R-P3 — the guard's guarantees.** (a) to (g) of §4.4 hold on main (H-P5). DoD item 1 checks them again at the
  base. If one is gone there, T3-pre stops and this plan is revised first; T3-pre does not rebuild it.
- **R-P4 — the time in which no consumer acts on `FragmentParse`.** Its ends and its upper limit are DoD item 7's.
  The record that outlives T3-pre's landing is §8.3 item 3.

## §6. Test plan

Red-first: each **red** cell is committed failing on the base before the fix commit.

### §6.1 Unit

| Cell | Kind | Shape | Oracle |
|---|---|---|---|
| U-T10 | red (§4.3; `elidex-html-parser`) | a probe dispatcher that records every event; `parse_fragment_progressive_checked` with two top-level elements, the first of them `<x-a></x-a>`, on input that the strict backend accepts and on input that it rejects; then the same inside an outer `DispatcherTake` window, closed after the call | exactly two `SubtreeCreated { cause: FragmentParse }`, roots in the returned order, no other event, none naming a despawned entity; when the first arrives, the probe finds its `CustomElementState` (the derived component is there). Inside the outer window none reaches the probe during the call, and the same two, in the same order, reach it at the outer close. Base: no event |
| U-T11 | red + guard (§4.4; `elidex-ecs`) | a probe dispatcher; an outer `DispatcherTake`. (a) `fire_subtree_created` with `FragmentParse` for `r1`, `r2`, `r3`; `despawn_subtree(r2)`; a nested `DispatcherTake` in which `r4` is fired, then its close; then the outer close. (b) as (a) up to the nested close, then a panic inside the outer window, caught outside it. (c) one push, then `clear_mutation_dispatcher`, then the close. (d) `fire_subtree_created(root, Clone(CloneScope::Subtree))` while `Taken`. (e) one push, then the outer guard dropped without `close` on a returning path. (g) an outer `TeardownWindow` in which `r` is fired with `FragmentParse`, then its close. (h) `r1` and `r2` are fired in the window; the probe panics once, after it has recorded its first event; the close, caught outside; then one ordinary mutation | (a) nothing reaches the probe before the outer close; at it exactly `r1`, `r3`, `r4`, in that order. (b) the slot holds the dispatcher and the probe received nothing; the same with a nested guard whose panic is caught inside the outer window: the outer close then dispatches `r1`, `r3`, `r4`. (c) nothing is received. (d) debug-asserts. (e) debug-asserts in `Drop`, and after it the slot holds the dispatcher. (g) nothing before the close; at it `r` arrives once, and at that dispatch the probe reads both suppression flags as off. (h) the log is `r1` alone; the slot holds the dispatcher and the dispatch depth is 0; the mutation's event arrives once, and `r2` never does. Base: (a) to (c), (g) and (h) receive no creation event; (e) does not assert. (The letter (f) is not used: its cell is `installing_inside_a_take_window_asserts`, on main) |
| U-T12 | red (Q3×Q4, no enclosing window; through the session) | a probe that records every event; `apply_set_inner_html` on an empty connected element with `<p></p><i></i>` | the log is `SubtreeCreated` for `p`, then for `i`, both with `FragmentParse`, then the `Insert`s of the placement. Base: the `Insert`s only |
| U-T13 | red (Q3×Q4, nested; through DOMParser's window) | a probe that records every event; `parse_into_inert_document` with `<body><p></p></body>` | exactly two events, `SubtreeCreated` with `FragmentParse` for the `head` element and then for the `body` element (the two roots that the build's parse returns), and no `Insert`. When each arrives, its root's parent is the `html` element, so the placement came first. Base: nothing |

Kept green, renamed in place: the RC-2a cells (`tests_clone_created.rs`, `tests_clone_form_state.rs`, the
custom-element and dom-api clone tests): every `Clone` outcome is unchanged (I-RC1).

### §6.2 Mutation guards

| Mutant | Killed by |
|---|---|
| the strict arm's fire before `derive_element_components`, or inside the strict backend | U-T10 (the probe finds no derived component at the dispatch) |
| the fire in the wrapper `parse_fragment_progressive` only | U-T10, U-T12, U-T13 |
| the fire in one arm only (strict or tolerant) | U-T10 |
| the event for the first returned root only | U-T10, U-T12, U-T13 |
| the `FragmentParse` cause asserting, or dropped, while `Taken` | U-T10, U-T11 (a), U-T13 |
| the `Clone` cause queued instead of asserted | U-T11 (d) |
| `open` putting a new empty `Taken` back instead of `previous` | U-T11 (a): `r1` and `r3` are lost |
| `restore` returning an empty list | U-T10 (its outer-window half), U-T11 (a), U-T13 |
| the flush before the restore, or at a nested close | U-T11 (a), U-T13 |
| the flush in `DispatcherTake::close` instead of `close_in_place` | U-T11 (g) |
| `TeardownWindow::close` closing its take before it writes the flags back | U-T11 (g) |
| `close_in_place` not running `restore` (left to `Drop`) | U-T10, U-T11 (a), U-T13, in any build |
| the queue flushed on unwind | U-T11 (b) |
| the rest of the queue kept, or flushed by `Drop`, when a consumer panics in the flush | U-T11 (h) |
| a nested guard's `Drop` discarding the queue | U-T11 (b), its nested half |
| the queue kept across `clear_mutation_dispatcher` | U-T11 (c) |
| a dead queued root dispatched (no `contains` check) | U-T11 (a) |
| `Drop` discarding silently on a returning path | U-T11 (e) |
| the fire after the caller's placement when no window encloses the parse | U-T12 |
| `LiveRangeBridge` acting on `SubtreeCreated` | none by outcome (no live range refers to a fresh subtree); held by DoD item 4 (I-RC2) |

**Not claimed.** (1) The mutant "liveness checked once, before the loop" is equivalent under the re-entry contract:
only a consumer that despawns a later queued root tells it apart, and the contract forbids that (Q3×Q8). (2) A fire
inside the tolerant backend, just before its window closes, has the same outcome: that close flushes it, or leaves it
in the outer queue. DoD item 4's count of fire sites holds the one site.

## §7. Out of scope and slots

| Item | Why not T3-pre | Home |
|---|---|---|
| the event-handler consumer's `SubtreeCreated` arm and its walks | the consumer's own decision | T3 (T3 memo §4.5) |
| the custom-element upgrade at a fragment-parsed element's creation | a consumer's behaviour; T3-pre is behaviour-neutral | `#11-custom-element-upgrade-at-fragment-creation` (registered) |
| `FormControlState` at creation for a control in template contents that a fragment parse after the bind creates | a defect that T3-pre neither causes nor changes | `#11-form-control-state-template-contents-fragment-parse` (registered; Re-eval 2026-12-31) |
| RC-2b's clones on the event | another slice | the Range program, RC-2b (§8.2) |
| `Range.createContextualFragment` | not implemented (H-P6) | `#11-range-full-impl` (§8.3 item 1) |

Own deferrals: **0**.

## §8. Edges, hand-offs, records

### §8.1 Edges (umbrella §1.3)

- **x13** ig → T3-pre: code predecessor, landed (#1395). T3-pre changes `open`, `restore`, `close_in_place` and `Drop`
  of `DispatcherTake`.
- **x11** RC-2a → T3-pre: semantic precondition, landed (#596). The event and its `Clone` cause are RC-2a's.
- **x14** T3-pre → T3: code predecessor and semantic precondition. T3's arm matches `SubtreeCreated`, and DOMParser's
  build reaches it only through the queue.
- **No edge** with PR (io), the tree-model program or the DOM-walker program. T3-pre reads no parent link in
  production code and walks nothing, and §4.2 states the created set in the DOM's terms. The contacts are merges in
  files that both edit; whoever lands second re-reads the other's code. One contact is semantic: U-T13 reads a
  returned root's parent. The tree-model slice `ta` replaces `get_parent`; the assertion means the tree parent (an
  element's child, never a shadow root), so whichever accessor names that relation at the base is the right one.

### §8.2 Hand-offs

- **T3** (after T3-pre) relies on five promises, (p1) to (p5) of the T3 memo §4.5. T3-pre gives them here: (p1) the
  variant and its two causes: §4.2; (p2) the `Clone` fire, once per clone call, after the whole copy exists: §4.3,
  I-RC1; (p3) the `FragmentParse` fire, once per returned root for every production fragment parse, DOMParser's
  included, after the parser's own window has closed: §4.3, P1; (p4) dispatched before the caller's placement when no
  window encloses the parse, else at DOMParser's close, after the restore, in fire order, dead roots skipped: Q3×Q4,
  Q3×Q8, §4.4; (p5) no script between a fire and its dispatch, and no tree change but the placement: §4.2 *When the
  set is evaluated*. A change to any of them is a change to T3's plan.
- **RC-2b** (`docs/plans/2026-11-range-contents-program.md`, unlanded) was written against `CloneCreated` and
  `fire_clone_created`. It lands on `SubtreeCreated` with the cause `Clone(scope)` and relies on I-RC1 to I-RC3.
- **`#11-custom-element-upgrade-at-fragment-creation`**: its trigger is T3-pre's landing, since the event it needs
  exists from then on (§8.3 item 4).

### §8.3 Records for existing slots (exact texts, applied at T3-pre's landing)

1. `#11-range-full-impl` — append: "Since T3-pre (#<PR>, `<squash>`), every production fragment parse fires
   `MutationEvent::SubtreeCreated { cause: FragmentParse }` from
   `elidex_html_parser::parse_fragment_progressive_checked`, the one function through which both parser backends
   return. The implementation of `Range.createContextualFragment` must parse through it (or through the session's
   `apply_*` functions, which call it), or its elements get no creation processing (T3-pre memo §4.3)."
2. `#11-form-control-state-template-contents-fragment-parse` — the row's text, after its registration header:
   "**Defect.** A form control that elidex gives `FormControlState` (among the *resettable elements* of HTML §4.10.2),
   inside the template contents (HTML §4.12.3) of a `template` that a fragment parse after the bind creates, does not
   receive `FormControlState`, so its value and checkedness are not initialised from its attributes:
   `FormControlReconciler`'s `handle_insert` walks `for_each_shadow_inclusive_descendant`, which does not enter
   template contents. The same element built by `DOMParser.parseFromString` receives it, from a separate loop over
   `collect_template_inclusive_descendants` in `parse_into_inert_document`: two paths, two answers. **Spec.** HTML
   §13.2.6.1 *create an element for a token* step 28: a resettable element that is not a form-associated custom element
   has its reset algorithm (HTML §4.10.23) invoked at creation, in template contents too. For clones the form *cloning
   steps* (HTML §4.10.5, §4.10.11, run from DOM §4.4 *clone a node* step 3) already apply through the `Clone` arm.
   **Where the fix goes.** The `FragmentParse` arm of `FormControlReconciler` (a no-op since T3-pre, #<PR>
   `<squash>`), with DOMParser's separate loop collapsed into it (one issue, one way). It comes after T3-pre and does
   not need T3. **Related root.** `docs/plans/2026-07-form-derived-state-reconciliation.md`: while `FormControlState`
   caches effective disabledness, a write at creation could freeze state that depends on the element's ancestors; that
   plan's pull of the fact removes the question. A fact the fix's plan must consider: DOMParser's build reaches the arm
   only through the window's queue (T3-pre memo §4.4), which is dispatched only when a dispatcher was installed as the
   window opened. **Closes when** these cells pass on the bound VM: (a) `d.innerHTML = '<template><input
   value=x></template>'; d.firstChild.content.firstChild.value === "x"`; (b) with `f` a connected `<fieldset
   disabled>`, `f.innerHTML = '<input>'; f.firstChild.matches(':disabled')` stays `true`; (c) `new
   DOMParser().parseFromString('<input value=x>', 'text/html').body.firstChild.value === "x"`; (d) `new
   DOMParser().parseFromString('<template id=t><input value=x></template>',
   'text/html').getElementById('t').content.firstChild.value === "x"` ((c) and (d) are regression guards). The
   mechanism, and its order against the reconciliation's slices, is chosen in this slot's own plan. **T3-pre sentences
   that the fix makes false** (corrected in the fix's PR): the form arm's comment; the sentence that T3-pre adds to the
   rustdoc of `parse_into_inert_document` ("No consumer acts on it yet …"). If the window of T3-pre memo DoD item 7 is
   still open, the fix ends it, and the window condition on `#11-eh-attrs-creation-time-call-sites` is cleared."
3. `#11-eh-attrs-creation-time-call-sites` — append: "**Window condition (T3-pre memo DoD item 7).** From T3-pre's
   landing (#<PR>, `<squash>`) the `FragmentParse` creation event reaches no acting consumer until the first of T3's
   landing, the fix of `#11-custom-element-upgrade-at-fragment-creation` and the fix of
   `#11-form-control-state-template-contents-fragment-parse`. T3 is the next unit after T3-pre and ends it in the
   planned order. **Upper limit: 2027-01-31.** If the window is still open then, or if T3 is re-ordered so that it
   cannot land by then, the owner of this slot raises it for a decision before that date: land T3 first, or accept a
   new date. Cleared when the window ends."
4. `#11-custom-element-upgrade-at-fragment-creation` — append: "Since T3-pre (#<PR>, `<squash>`), the arm that this fix
   fills is the `SubtreeCreated { cause: FragmentParse }` arm of `CustomElementReactionConsumer`, a no-op (T3-pre memo
   §4.6). **T3-pre sentence that the fix makes false** (corrected in the fix's PR): the arm's comment. If the window of
   T3-pre memo DoD item 7 is still open, the fix ends it, and the window condition on
   `#11-eh-attrs-creation-time-call-sites` is cleared. DOMParser's build enqueues no upgrade (its document's registry
   is null)."

## §9. Definition of done

1. When the implementation branch is cut, the commands of §0.2 and §0.3 are run again; (a) to (g) of §4.4 are checked
   in `dispatcher_take.rs`, `teardown.rs` and `set_mutation_dispatcher` (R-P3); the body of DOMParser's window is read
   against the invariant of §4.2, step by step; the windows of §4.5 are read for a return without a close; the sizes
   of §5.3 are measured, and a file that would pass 1000 gets its standalone split first (CLAUDE.md "1000-line debt").
2. `/elidex-plan-review` passes on this memo (§1.3).
3. Red-first: U-T10, U-T11 (a), the nested half of (b), (e), (g), (h), U-T12 and U-T13 are committed failing, and the fix makes them green. U-T11
   (c), (d), the first half of (b) and the renamed RC-2a cells are green at the head.
4. Structural greps at the head:
   - the event: `git grep -n -e CloneCreated -e fire_clone_created -- crates` → 0 (control: `git grep -n
     SubtreeCreated -- crates` is not 0); `git grep -n 'fire_subtree_created(' -- crates ':!*tests*'` → the
     definition and two calls, in the cloner and in `parse_fragment_progressive_checked` (I-RC1);
   - the payload: `git grep -n 'DispatcherSlot::Taken' -- crates ':!*tests*'` → exactly one construction, `Taken {
     pending: Vec::new() }` in `open`;
   - the flush: `git grep -n -e 'fn restore' -e 'self.restore()' -e 'close_in_place()' --
     crates/core/elidex-ecs/src/dom ':!*tests*'` → H-P5's 6 lines; `restore` returns `Vec<Entity>`; its two calls are
     in `close_in_place` (flushed) and in `Drop` (asserted empty unless panicking);
   - the backend entries: `git grep -n -e 'parse_html_fragment_checked(' -e 'parse_fragment_strict_checked(' -- crates
     ':!*tests*' ':!*test_helpers*'` → 3 lines (the two calls in `parse_fragment_progressive_checked` and the body of
     `parse_fragment_strict`); `git grep -n 'pub fn parse_html_fragment' -- crates ':!*test_helpers*'` → 0 (control:
     2 on the base); `git grep -n 'elidex-html-parser-strict' -- '*Cargo.toml'` → §0.3's 4 lines;
   - the consumers: `git grep -n SubtreeCreated -- crates/dom/elidex-dom-api/src/range/live.rs` → its doc line and its
     list of ignored variants (I-RC2); the same over
     `crates/script/elidex-script-session/src/event_handler_consumer.rs` and `event_handler_processing/` → 0 (T3's).
5. `cargo test -p elidex-ecs -p elidex-html-parser -p elidex-html-parser-strict -p elidex-dom-api -p
   elidex-custom-elements -p elidex-form -p elidex-script-session -p elidex-js -p elidex-shell --all-features` green;
   `mise run ci` before the push.
6. The records of §8.3 (items 1 to 4) are in the PR description.
7. **The window in which no consumer acts on `FragmentParse` (the one statement of it).** From T3-pre's landing the
   cause reaches no acting consumer until the **first** of: (w1) T3's landing (the event-handler consumer's arm);
   (w2) the fix of `#11-custom-element-upgrade-at-fragment-creation`; (w3) the fix of
   `#11-form-control-state-template-contents-fragment-parse`. (w2) and (w3) are not ordered against T3, so they can
   only shorten the window. **Sequence:** ig → T3-pre → T3; nothing else stands between T3-pre and T3. **Why it is
   allowed:** T3-pre has live consumers from its own landing (the event with every consumer migrated, and the `Clone`
   cause that RC-2b uses), and the window changes no behaviour (§1.1). **Upper limit: 2027-01-31.** If the window is
   still open then, that is raised for a decision; the record that carries this after T3-pre's landing is §8.3 item 3.
   **Checked at T3-pre's head:** (a) §8.3 item 3's text is in the PR description; (b) the shipped comments name no
   end of the window: `/usr/bin/grep -c -e 'until T3' -e 'T3 lands'` over
   `crates/dom/elidex-custom-elements/src/consumer.rs`, `crates/dom/elidex-form/src/reconciler.rs` and
   `crates/dom/elidex-form/src/inert_document.rs` → 0 each (control: the same over this memo → at least 1); (c) the
   pointer is shipped: `/usr/bin/grep -c -F 'T3-pre memo DoD item 7'` over the same three files → at least 1 each (the
   pointer is written on one source line).
8. `python3 .claude/skills/elidex-plan-review/preflight.py
   docs/plans/2026-11-eh-attrs-t3-pre-subtree-created-event.md` exits 0.

## §10. Open questions

None. No browser measurement is needed: no outcome changes (§1.1).
