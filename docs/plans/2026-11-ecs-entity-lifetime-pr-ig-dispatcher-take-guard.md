# ECS entity lifetime, PR (ig): one dispatcher-take guard for every take window — per-PR plan

Status: **plan (pre-implementation)**; `/elidex-plan-review` before code. A per-PR slice of the umbrella
[2026-11-ecs-entity-lifetime-umbrella.md](2026-11-ecs-entity-lifetime-umbrella.md) (its §5 row **ig**), so it is the
base case of CLAUDE.md's *Edge-dense* rule. Owner: L3. Base: `main`. Every code anchor (path, symbol, line, count)
is at **`5859c86b2`**.

**History.** An earlier draft of this plan was written against `cee74989`. Since then PR (is) landed (#820: the
strict tree builder borrows the caller's dom, and the append-panic fixture exists), `despawn_subtree` was rebuilt
on an admitted set (#872), and tests outside elidex-ecs began to take the dispatcher. This text replaces that draft.

**Rulings.** PM 686 (a Drop guard); PM 698 (one guard form for all four take windows); PM 708 (the restore point
of a nest is the outermost guard's close; events of a nested window are not silently dropped); PM 713 and PM 722
(the queue in the `Taken` state and its flush belong to Layout's T3-pre); PM 714 (the slice ids); PM 718
(`TeardownWindow::close`); PM 720 (one private restore function, run by exactly one of `close` and `Drop`);
PM 740 (2) and PM 741 (2) (the restore writes the slot directly, and `set_mutation_dispatcher` asserts on `Taken`;
both in this PR); PM 3661 (T3 does not wait for PR (io)).

**Order.** is (landed, #820) → **ig** → T3-pre → T3 (Layout). The tree-model program → io → ii runs in parallel
(umbrella §5).

## §0. Charter

PR (ig) makes a panic inside a dispatcher-take window harmless to the `EcsDom`, and closes
`#11-dispatcher-take-window-unwind-guard`.

1. **`DispatcherTake` (NEW)** is a `pub` Drop guard and the only way to take the mutation dispatcher out of an
   `EcsDom`. `EcsDom::take_mutation_dispatcher` is deleted; its body becomes `DispatcherTake::open`.
2. **The four take windows hold it**: `despawn_subtree` (through `TeardownWindow`), the tolerant and the strict
   fragment parse (both through `begin_detached_fragment`), and `parse_into_inert_document`.
3. **`TeardownWindow` (NEW)** is a `DispatcherTake` plus the two teardown suppression flags. Its `close` is the
   epilogue `despawn_subtree` runs today, in today's order.
4. **Test code stops taking the dispatcher.** Each test caller gets a new form (§4.4).

**Behaviour.** One change: after a panic inside a take window, the slot holds the dispatcher again, and after one
inside the teardown window both flags are back too. Today the slot stays `Taken` and the flags stay `true`. On
every returning path each window restores where it restores today. Nothing about what is reclaimed changes.

**Not in this PR.** What else an unwind leaves (§4.3); the owned-entities query and the walker's argument (io);
deferred reclamation (ii); the queue and the flush (T3-pre).

## §1. Scope

No touched file is over 1000 lines (the longest are `tests_dom_parser.rs`, 989, where one comment changes, and
`dom/mod.rs`, 981, which shrinks), so the touch-time split does not apply.

**In.**
- `crates/core/elidex-ecs/src/dom/dispatcher_take.rs` (NEW): `DispatcherTake` (NEW), `DispatcherTake::open` (NEW),
  `DispatcherTake::dom` (NEW), `DispatcherTake::close` (NEW), `DispatcherTake::close_in_place` (NEW,
  `pub(in crate::dom)`), the private `DispatcherTake::restore` (NEW), its `Drop`. Re-exported from `crate::dom` and from `crates/core/elidex-ecs/src/lib.rs` (68).
- `crates/core/elidex-ecs/src/dom/mod.rs` (981): `EcsDom::take_mutation_dispatcher` is deleted;
  `EcsDom::set_mutation_dispatcher` gains the `Taken` assertion (§4.1); the docs of `DispatcherSlot`,
  `EcsDom::fire_clone_created` and the two flag fields name the guards.
- `crates/core/elidex-ecs/src/dom/tree/teardown.rs` (427): `TeardownWindow` (NEW) with `TeardownWindow::open`
  (NEW), `TeardownWindow::dom` (NEW), `TeardownWindow::reclaim` (NEW), `TeardownWindow::close` (NEW), the private
  `TeardownWindow::restore_flags` (NEW) and its `Drop`; the bodies of `EcsDom::despawn_subtree` and
  `EcsDom::begin_detached_fragment`.
- `crates/core/elidex-ecs/src/dom/tree/mod.rs`: `#[cfg(test)] pub(super) use teardown::TeardownWindow;`, so that the
  cells can name it (`mod teardown` is private; the form of `SIBLING_VISITS` there).
- The parse windows: `crates/dom/elidex-html-parser/src/lib.rs` (359; `parse_html_fragment_checked`),
  `crates/dom/elidex-html-parser-strict/src/tree_builder/mod.rs` (474; `TreeBuilder::build_fragment`),
  `crates/dom/elidex-form/src/inert_document.rs` (347; `parse_into_inert_document`).
- New cells: `crates/core/elidex-ecs/src/dom/tests/teardown_window.rs` (NEW), registered in
  `crates/core/elidex-ecs/src/dom/tests/mod.rs` (52); `crates/dom/elidex-html-parser/src/tests_dispatcher_window.rs`
  (NEW), registered in that crate's `lib.rs`; one cell in
  `crates/dom/elidex-html-parser-strict/src/tree_builder/tests_fragment.rs` (829) and one in the inline test module
  of `inert_document.rs`.
- Test callers migrated (§4.4; the asserts on a take's return value read the slot instead, every other expectation is
  unchanged): in elidex-ecs `dom/tests/adopt_on_insert.rs` (685),
  `dom/tests/destroy.rs` (634), `dom/tests/slot_lifetime.rs` (752), `dom/tests/template_owner.rs` (366),
  `dom/tests/dispatch_guard.rs` (194), `dom/tests/mutation_hook.rs` (965); in elidex-shell
  `crates/shell/elidex-shell/src/screen/check.rs` (242),
  `crates/shell/elidex-shell/src/render_constructs_effects/mod.rs` (275) and
  `crates/shell/elidex-shell/src/render_constructs_effects/hypotheses.rs` (228); in elidex-js
  `crates/script/elidex-js/src/vm/tests/tests_world_binding.rs` (225) and one comment in
  `crates/script/elidex-js/src/vm/tests/tests_dom_parser.rs` (989).

**Used, not introduced.** `EcsDom::arm_append_panic_fixture` (PR (is)) and `EcsDom::observe_next_unlink_fixture`.
Both are gated on `fixtures`, which every crate with a new cell enables in `[dev-dependencies]`.

**Out.**
- `EcsDom::destroy_entity`, `EcsDom::verified_subtree`, `EcsDom::finish_detached_fragment`, `tree/walkers.rs`:
  called, not changed.
- `dispatch_event`'s own borrow of the dispatcher (`RestoreDispatcher`, `dom/mod.rs`): not a take window. It
  leaves the slot `Absent` for one dispatch, never `Taken`, and is already a Drop guard (pinned by
  `dispatch_event_restores_dispatcher_and_depth_after_panic`).
- The clean-up of what an unwind leaves beyond the slot and the flags: §4.3.

## §2. Coupled invariants

Elements: **SLOT** (the dispatcher slot, `DispatcherSlot`), **FLAGS** (`version_propagation_suppressed`,
`focus_clear_suppressed`), **TAKE** (`DispatcherTake`), **TW** (`TeardownWindow`), **UNW** (unwinding), **NEST** (a
window opened inside a window), **PAY** (the work the teardown window defers: one focus reset, and the version
bumps held as `DeferredTeardownVersion` markers), **ADM** (admission: `verified_subtree` for the set,
`verified_single_target` for a single destroy), **HOOK** (consumer code with a shared borrow: the
`set_before_despawn` hook and its `DespawnCapture`), **FIX** (the two panic fixtures).

| Pair | Intersection | Pinned by |
|---|---|---|
| TAKE × UNW (teardown) | on return `TeardownWindow::close` writes the flags back, pays, then closes its `DispatcherTake`. On unwind `TeardownWindow`'s `Drop` writes the flags back and its field's `Drop` restores the slot. Nothing is paid on unwind (§4.3) | U-1, U-11 (return); U-3 (unwind); M-6, M-7, M-11, M-12 |
| TAKE × UNW (strict parse) | the guard is opened on the caller's dom and the tree builder borrows the dom through it; a panic drops the builder (a borrow), then the guard | U-5; M-7 |
| TAKE × UNW (tolerant parse) | the guard lives in `parse_html_fragment_checked`'s frame across the conversion and the teardown | U-6; M-7 |
| TAKE × UNW (inert document) | the guard lives in `parse_into_inert_document`'s frame across the build, the nested fragment parse and both reconcilers | U-8; M-7 |
| CLOSE × DROP | for a guard that took the box, exactly one of `close` and `Drop` runs `restore`. `close` runs it while it still holds the dom; T3-pre adds its flush there | U-10 (close, then `Drop` writes nothing); U-3, U-5, U-6, U-8 (`Drop` restores); M-2, M-3, M-7, M-10 |
| SLOT × NEST | an inner guard finds the slot `Taken`, holds nothing, and its close or drop writes nothing. The restore point of a nest is the outermost guard's close. Nests on `main`: `despawn_subtree` inside the strict window (the rollback), and both fragment windows inside `parse_into_inert_document`'s | U-9; `u5_strict_rollback_with_a_template_leaves_the_dom_as_it_was`; `dom_parser_inert_document_no_custom_element_upgrade`; M-2 |
| FLAGS × NEST | `restore_flags` writes the saved values, so an inner `TeardownWindow` leaves an outer one's flags on. No path nests two teardown windows at this PR's head (the hook and the capture get `&EcsDom`); PR (ii) will | U-2; M-1 |
| FLAGS × ADM | `destroy_entity` skips `verified_single_target` while `version_propagation_suppressed` is on, because the set was admitted by `verified_subtree`. So the flag must be on only around `TeardownWindow::reclaim`, and never after an unwind | structural (the flags' two writers, §8 census C-4); U-3 |
| PAY × FLAGS | the markers are paid by `finish_slot_teardown`, which bumps through `rev_version`; with the flag still on, the bump would be deferred again. So `close` writes the flags back first, then pays | `despawn_subtree_bumps_only_the_external_parent_version`; `retiring_an_inert_document_releases_its_owner`; M-11, M-13 |
| PAY × SLOT | the pay step runs before the dispatcher is back, as today. Neither `clear_focus_if_disconnected` nor `finish_slot_teardown` reads the slot or dispatches (§4.2), so the order is unobservable today; it is kept so that T3-pre's flush, which runs consumer code, sees a settled World | that both happen: U-11; M-13, M-14. The order has no cell at this PR's head, because nothing can observe it; it is item (g) of what T3-pre relies on (§8) |
| ADM × TW | the refusal path (`verified_subtree` returns `None`, or the root is a template's contents) runs before the window opens: it calls `invalidate_world_projections` with the dispatcher installed and the flags off, as today | `direct_contents_reclamation_and_foreign_ownership_are_rejected`; `inert_document_redirect_cannot_reclaim_another_live_document` |
| HOOK × TW | the despawn hook and its capture run inside the teardown window. They get `&EcsDom`, so they cannot write the slot, the flags or the tree. They can panic; that is the unwind U-3 models | U-3 |
| SLOT × install | `set_mutation_dispatcher` on a `Taken` slot would replace the window's state. It asserts in a debug build; the guard's restore does not go through it | U-12; M-15, M-16 |
| SLOT × clear | `clear_mutation_dispatcher` inside a window leaves `Absent`; the guard's restore then installs the box again, as today's straight-line restores do | U-13 |
| TAKE × teardown | the guard owns only the restore. Each fragment caller runs its own teardown (`finish_detached_fragment`, or the strict rollback) through `window.dom()` and closes the guard after it | `set_inner_html_fires_insert_at_caller_placement`; `fragment_build_restores_dispatcher_on_return`; M-8, M-9 |
| FIX × TAKE | `arm_append_panic_fixture` panics at the top of `append_child`, below the dispatcher, so it serves the three parse windows. `observe_next_unlink_fixture` runs inside `detach`, so it panics from inside `despawn_subtree`'s own loop | U-3, U-5, U-6, U-8 |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §13.4 Parsing HTML fragments | *HTML fragment parsing algorithm* steps 1 to 7 | the strict and the tolerant backend; elidex returns the root's children detached where the spec returns the fragment; step 2's node document is carried by `FragmentParseRoot` | the take window around the build: `begin_detached_fragment`'s guard, held by `TreeBuilder::build_fragment` and `parse_html_fragment_checked`; the restore point after the caller's teardown, unchanged | ✓ | yes (`innerHTML`, `outerHTML`, `setHTMLUnsafe`, `insertAdjacentHTML`) |
| WHATWG HTML §8.5.1 The DOMParser interface | *parseFromString(string, type)* steps 3, 4, 5 | `"text/html"` | `parse_into_inert_document`'s take window, with the fragment windows nested in it | ✓ | yes (`DOMParser.parseFromString`) |
| WHATWG HTML §13.2.2 Parse errors | the first parse error | strict aborts; the rollback is elidex's, not a spec step | the teardown window (`despawn_subtree`) nested in the strict window | ✓ | yes |

**Breadth**: K=1 spec (HTML), M=3 entries (`.claude/tools/webref coverage-map html 13.4 html 8.5.1 html 13.2.2`:
"ok → single PR scope"). The PR implements no spec step. The rows are the steps whose outcome a take window spans
and must preserve. The dispatcher suppression is elidex's, not the spec's, so the guard adds no step.

### §3.1 User-input touch audit

All four windows are reached from script with script-supplied input.
- **Fragment windows.** `apply_set_inner_html`, `apply_set_outer_html` and `apply_insert_adjacent_html`
  (`crates/script/elidex-script-session/src/mutation/html_fragment.rs`) call
  `parse_fragment_progressive_checked` (`crates/dom/elidex-html-parser/src/lib.rs`). It runs the strict window
  first (`parse_fragment_strict_checked` → `TreeBuilder::build_fragment`) and, on
  `FragmentBuildError::Markup`, the tolerant window (`parse_html_fragment_checked`). The VM entries are
  `native_element_set_inner_html`, `native_element_set_html_unsafe`, `native_element_set_outer_html`,
  `native_shadow_root_set_inner_html` and `native_shadow_root_set_html_unsafe`
  (`crates/script/elidex-js/src/vm/host/dom_inner_html.rs`), and the `insertAdjacentHTML` handler
  (`crates/dom/elidex-dom-api/src/element/markup.rs`).
- **Inert-document window.** `crates/script/elidex-js/src/vm/host/dom_parser.rs` calls
  `parse_into_inert_document`, whose window nests the fragment windows (through `apply_set_inner_html`).
- **Teardown window.** `despawn_subtree` has two production callers. The strict rollback
  (`TreeBuilder::build_fragment`) runs it inside the strict window. `destroy_temp_fragment`
  (`crates/dom/elidex-dom-api/src/child_node/mutations.rs`) runs it on a private fragment of fresh nodes, from
  `crates/dom/elidex-dom-api/src/element/rendered_text.rs` and `crates/dom/elidex-dom-api/src/element/select.rs`;
  there it is the outermost window, with the page's dispatcher installed.
- `Range.createContextualFragment` parses nothing (`create_contextual_fragment`,
  `crates/dom/elidex-dom-api/src/range/mutation.rs`, is a stub).

What script can observe of the change: nothing on a path that returns. A panic still propagates; no window
catches it.

## §4. Design

### §4.1 `DispatcherTake` (NEW)

```rust
// crates/core/elidex-ecs/src/dom/dispatcher_take.rs (NEW)

/// A dispatcher-take window: the only way to take the mutation dispatcher out of an `EcsDom`.
/// The guard owns the `&mut EcsDom` borrow, as `RestoreDispatcher` does.
#[must_use = "close the window on every returning path"]
pub struct DispatcherTake<'a> {
    dom: &'a mut EcsDom,
    taken: Option<Box<dyn MutationDispatcher + Send + Sync>>,
}

impl<'a> DispatcherTake<'a> {
    /// `Installed` → `Taken`, holding the box. An `Absent` or already-`Taken` slot is left as it is and
    /// nothing is held. This is the only write of `Taken`.
    pub fn open(dom: &'a mut EcsDom) -> Self {
        let taken = match std::mem::replace(&mut dom.dispatcher, DispatcherSlot::Taken) {
            DispatcherSlot::Installed(d) => Some(d),
            previous @ (DispatcherSlot::Absent | DispatcherSlot::Taken) => {
                dom.dispatcher = previous;
                None
            }
        };
        Self { dom, taken }
    }

    /// Lends the dom to the window's body. Every use of the dom inside the window goes through here.
    pub fn dom(&mut self) -> &mut EcsDom {
        self.dom
    }

    /// Closes the window on a returning path: the restore point. Then the guard drops holding nothing, so
    /// its `Drop` writes nothing.
    pub fn close(mut self) {
        self.close_in_place();
    }

    /// The body of `close`, for a window that holds this guard as a field. It runs `restore` while the guard
    /// still holds the dom.
    pub(in crate::dom) fn close_in_place(&mut self) {
        let took = self.taken.is_some();
        self.restore();
        debug_assert!(!took || !matches!(self.dom.dispatcher, DispatcherSlot::Taken));
    }

    /// The one restore code. `taken.take()` empties the guard, so exactly one of `close` and `Drop` restores.
    /// One direct write of the slot; it does not call `set_mutation_dispatcher`.
    fn restore(&mut self) {
        if let Some(dispatcher) = self.taken.take() {
            let _displaced =
                std::mem::replace(&mut self.dom.dispatcher, DispatcherSlot::Installed(dispatcher));
        }
    }
}

impl Drop for DispatcherTake<'_> {
    /// Restores only when `close` was not reached (an unwind, or an early return). It dispatches nothing.
    fn drop(&mut self) {
        self.restore();
    }
}
```

**The restore point (the one statement; every other site refers here).** *In a nest of windows the dispatcher is
restored at the outermost guard's `close`, and nowhere else on a returning path.* An inner guard holds nothing, so
its close restores nothing, and code after it still runs with the slot `Taken`. Nothing asks whether a guard is
the outermost: the guard that holds a box is the one whose restore writes it. Whether a take is open has one
home, the slot's `Taken`; no window keeps a flag or a depth counter of its own.

**Invariant (stated once, in `DispatcherTake`'s doc).** *When a `DispatcherTake` that took the box is closed or
dropped, on return or on unwind, the slot holds that box.* A guard that took nothing writes nothing.

**`set_mutation_dispatcher` asserts on `Taken`.** It gains
`debug_assert!(!matches!(self.dispatcher, DispatcherSlot::Taken), …)` before its write. Today its callers on a
`Taken` slot are the four window restores and the test restores; this PR moves all of them into `restore` or onto
the forms of §4.4, so no caller meets `Taken`. A future install inside a window is then visible in a debug build
instead of silently replacing the window's state. In a release build it replaces the slot, and the guard's
restore then displaces it, as today. `clear_mutation_dispatcher` keeps its contract (unbind is legitimate at any
time); the guard's restore after a clear installs the box again, as today's restores do.

**Why one restore function, and the rejected forms.** T3-pre restores the box and then dispatches its queue with
the dom the guard still holds, so the restore cannot be `Drop`'s alone. Basis: *One issue, one way* (one restore
code, one record of an open take, one flush point) and *Concurrency by ownership and phases* (no consumer code
runs during an unwind). Rejected: (α) `close` restores with its own code beside `Drop`'s (two copies); (β) `Drop`
dispatches the queue (consumer code in `Drop`; a second panic during an unwind aborts the process); (γ) each
caller dispatches after `close` (as many flush points as windows).

**Why it is unwind-safe.**
1. The guard holds `&'a mut EcsDom`, the borrow of the place it was opened on. While it lives, the borrow checker
   lets the body reach that place only through `dom()`. So the place outlives the guard, and the guard's `Drop`
   reaches it on every exit. The workspace profiles set no `panic = "abort"`.
2. `Drop` runs one `mem::replace` (and, for `TeardownWindow`, two `bool` writes). It walks nothing and calls no
   consumer. The one value it can drop is a dispatcher installed inside the window, which the assertion above
   rejects in a debug build.
3. An inner guard holds nothing, so unwinding through a nest restores once, at the guard that took.
4. The strict window: the tree builder borrows the caller's dom (PR (is)), so the guard is opened on the caller's
   dom and the builder borrows through `window.dom()`. On unwind the builder is dropped first, then the guard.

### §4.2 The four windows

```rust
// teardown.rs — begin_detached_fragment: the guard is opened first and returned with the two entities.
pub fn begin_detached_fragment(&mut self, context: Entity) -> (DispatcherTake<'_>, Entity, Entity) {
    let mut window = DispatcherTake::open(self);
    let dom = window.dom();
    // the body as today, on `dom`: the throwaway Document, the `<html>` root, the append, `FragmentParseRoot`
    (window, document, root)
}

// elidex-html-parser/src/lib.rs — parse_html_fragment_checked
let (mut window, document, root) = dom.begin_detached_fragment(context);
let dom = window.dom();
// the conversion and the script report as today, on `dom`
let detached = dom.finish_detached_fragment(root, document); // the caller's teardown
window.close(); // the restore point: before the caller places `detached`
detached

// elidex-html-parser-strict/src/tree_builder/mod.rs — TreeBuilder::build_fragment
let (mut window, document, root) = dom.begin_detached_fragment(context);
// the builder is built over `window.dom()`; drive; Ok → `take_fragment_children`; Err → the rollback
// (`destroy_entity` of the stack-only templates, then `despawn_subtree(document)`); the builder's borrow ends
window.close();
result

// elidex-form/src/inert_document.rs — parse_into_inert_document
let mut window = DispatcherTake::open(dom);
let dom = window.dom();
// the body as today, on `dom`
window.close();
doc
```

`begin_detached_fragment`'s rustdoc keeps "teardown is caller-owned" and replaces "Restore the dispatcher after
whichever teardown the caller runs" with: the caller closes the returned guard after its teardown, and an unwind
drops it, which restores too.

**`despawn_subtree` and `TeardownWindow` (NEW).**

```rust
// teardown.rs
pub(in crate::dom) struct TeardownWindow<'a> {
    take: DispatcherTake<'a>,
    /// The flags as they were at `open`; emptied by `restore_flags`.
    saved: Option<(bool, bool)>,
}

impl<'a> TeardownWindow<'a> {
    pub(in crate::dom) fn open(dom: &'a mut EcsDom) -> Self {
        let version = std::mem::replace(&mut dom.version_propagation_suppressed, true);
        let focus = std::mem::replace(&mut dom.focus_clear_suppressed, true);
        Self { take: DispatcherTake::open(dom), saved: Some((version, focus)) }
    }

    pub(in crate::dom) fn dom(&mut self) -> &mut EcsDom {
        self.take.dom()
    }

    /// The reclaim loop: an admitted set, deepest first. It is the only code that destroys under suppression.
    pub(in crate::dom) fn reclaim(&mut self, nodes: Vec<(Entity, Option<Entity>)>) {
        let dom = self.dom();
        for (entity, parent_tree) in nodes.into_iter().rev() {
            dom.invalidate_teardown_parent(dom.get_parent(entity), parent_tree);
            let _ = dom.destroy_entity(entity);
        }
    }

    /// Closes the window on a returning path: the flags, then the deferred work, then the dispatcher.
    pub(in crate::dom) fn close(mut self) {
        self.restore_flags();
        let dom = self.dom();
        dom.clear_focus_if_disconnected();
        dom.finish_slot_teardown();
        self.take.close_in_place();
    }

    /// The one flag-restore code: writes the saved flags back, once.
    fn restore_flags(&mut self) {
        if let Some((version, focus)) = self.saved.take() {
            let dom = self.take.dom();
            dom.version_propagation_suppressed = version;
            dom.focus_clear_suppressed = focus;
        }
    }
}

impl Drop for TeardownWindow<'_> {
    /// Runs only the flag restore; then the field `take` drops and, if it still holds the box, restores the slot.
    fn drop(&mut self) {
        self.restore_flags();
    }
}

// despawn_subtree
if !self.contains(root) { return false; }
let Some(nodes) = /* `verified_subtree(root)`, refused for a template's contents, as today */ else {
    self.invalidate_world_projections();
    return false;
};
let mut window = TeardownWindow::open(self);
window.reclaim(nodes);
window.close();
true
```

- **Decision: the order of `despawn_subtree` is kept.** Basis: reading of the code at `5859c86b2`. Today the
  order is: admit (or refuse) → take → flags on → the loop → flags off → `clear_focus_if_disconnected` →
  `finish_slot_teardown` → restore. The sketch is the same sequence. The two epilogue calls could run after the
  restore without any observable difference today: `clear_focus_if_disconnected` runs a query, `is_connected`
  and one component write; `finish_slot_teardown` removes markers and calls `rev_version`, which reaches
  `invalidate_world_projections`, `mark_projection_dirty`, `restamp_slot_projection` and `set_descendant_version`.
  None of them reads the slot (the slot's readers are listed in §8, C-5). They are kept before the restore because
  T3-pre's flush runs consumer code inside `DispatcherTake::close`, and a consumer should see the World after the
  bumps are paid (*Concurrency by ownership and phases*). Keeping them inside `TeardownWindow::close` also means
  the flags and their deferred work have one owner.
- **Decision: the refusal path stays outside the window.** Basis: reading. It runs before the take today. Kept
  there, a refusal opens no window, so no guard is dropped without `close` on a returning path.
- **Decision: the reclaim loop is a method of the window, and it takes the admitted set.** Basis: *One issue, one
  way*. The set comes from `verified_subtree`, so the method has no walker argument and no walk. It is a method because the
  loop is the one place that relies on suppression: `destroy_entity` skips `verified_single_target` while the flag
  is on (§2 FLAGS × ADM). As a method of the window it cannot run outside one. Admission and refusal stay in
  `despawn_subtree`.
- **The pay step is unconditional.** At this PR's head no teardown window nests in another. In a nest the inner
  close would pay early and harmlessly: with the outer flag still on, `rev_version` defers the bump again. PR (ii)
  nests windows and decides whether an inner close skips the pay step.
- **Decision: the window holds the guard, not an `Option` of it.** Basis: *Ideal over pragmatic*. An `Option` that
  `close` empties would give `reclaim` and `restore_flags` a silent "no dom" branch, and a `close` that forgot
  the flags would leave `Drop` with no dom to write them back to. With a plain field every method reaches the
  dom, and `Drop` can always write the flags. `DispatcherTake::close_in_place` exists for this: `close` consumes
  the guard, and a type with a `Drop` cannot give a field away. Both closes run the same body, so there is still
  one restore point and one place for T3-pre's flush.
- `TeardownWindow` stays `pub(in crate::dom)`: its users are `despawn_subtree`, the cells and PR (ii)'s reclaim.
  `DispatcherTake` is `pub` because windows in other crates hold it.

### §4.3 What an unwind leaves, and whose it is

The deciding question for each item: what is silently wrong afterwards for code that catches the panic. On `main`
no boundary continues with the same `EcsDom` after catching: the two that catch, `EcsDom::with_slot_changes` and
`VmInner::with_call_mode`, re-raise (found by `git grep catch_unwind -- crates`). So a catcher is an embedder, a
test, or a future boundary.

| State left by an unwind inside the teardown window | What is wrong afterwards | Decision, and its basis |
|---|---|---|
| the slot `Taken` | no mutation event reaches any consumer again; a later clone asserts | **`Drop` restores it** (this PR). Basis: it is World-wide and permanent, and one `mem::replace` undoes it |
| both flags `true` | until the next admitted `despawn_subtree` returns (it writes both `false` and pays the markers), every `rev_version` is deferred, and `destroy_entity` skips its admission and its focus reset. Nothing makes a next `despawn_subtree` come | **`Drop` restores them** (this PR). Same basis; two `bool` writes |
| `DeferredTeardownVersion` markers on entities that survive | their version bump is late: it is paid by the next teardown window that closes. A marker on a despawned entity is gone with it | **not `Drop`'s.** Paying walks ancestors through `rev_version` and the slot-projection code; that is not code that provably cannot panic, and a second panic aborts. Belongs to `#11-unwind-leaves-detached-build-subtree` (umbrella §8) |
| the focus reset not run | a focused member that was not despawned yet keeps its `FOCUS` bit although it is detached. The reset runs with the next removal of a connected node, or the next `destroy_entity` or `despawn_subtree` that defers it | **not `Drop`'s**: the reset is a scan of the World. `#11-unwind-leaves-detached-build-subtree` |
| the subtree half reclaimed: the deepest members are gone and the rest is linked. The entity in flight is still linked if the panic came before `detach` (the `set_before_despawn` hook), and detached but live if it came after | the caller's subtree is in a state no operation produces | **not `Drop`'s**: a teardown in `Drop` can panic. `#11-unwind-leaves-detached-build-subtree` |
| slot assignment around the entity in flight. `detach` clears the links before `slot_link_changed`, and `slot_children_changed` and `forget_manual_links` come after `detach` | a panic between them leaves a surviving slot whose assignment still names the detached entity, until the next publication for that slot or its shadow tree (`publish_one_slot`, `publish_slot_tree`). Nothing makes one come | **not `Drop`'s**: publishing walks slots. `#11-unwind-leaves-detached-build-subtree` |
| slot-projection marks (`mark_projection_dirty`) | none: they are durable requests, consumed by `prepare_slot_projections` | recovered elsewhere |
| `projection_recovery_pending` | none: it is itself a recovery request, set by `invalidate_world_projections` and cleared by `prepare_slot_projections`; no window scopes it | recovered elsewhere |
| the `DespawnCapture` of the entity in flight | none if the panic came before the capture runs: it is a local in `destroy_entity`'s frame and is dropped uncalled. If the capture itself panics, its own work is half done; the production one (`prepare_effect_destruction`) cancels the effects and then queues their events, so those events can be lost | the capture's owner, not a take window; no boundary continues after it on `main` |
| `slot_change_trace`, `dispatch_depth` | none | already restored on unwind (`with_slot_changes`; `RestoreDispatcher`) |

For the three parse windows an unwind also leaves the throwaway Document and the nodes built under it. That is the
same slot, as today.

### §4.4 Test callers of `take_mutation_dispatcher`

`take_mutation_dispatcher` has 22 lines in 11 files (§8, C-1). The production ones are the three takes of §4.2.
The rest are tests, and they use `take` for three different things.

| Caller | What it wants | New form |
|---|---|---|
| elidex-ecs `dispatch_guard.rs` (the four window cells), `mutation_hook.rs` (`take_mutation_dispatcher_round_trip`) | a window | `DispatcherTake::open`, the body through `window.dom()`, `close`. `clear_closes_a_taken_window` becomes U-13 |
| elidex-ecs `destroy.rs` (`despawn_subtree_is_event_free_even_on_a_connected_shadow_host`), `mutation_hook.rs` (`set_mutation_dispatcher_returns_previous_hook`) | "is a dispatcher installed?" | read the slot: `matches!(dom.dispatcher, DispatcherSlot::Installed(_))`, as `dispatch_guard.rs` already does |
| elidex-ecs callers of `begin_detached_fragment` (8, in `adopt_on_insert.rs`, `destroy.rs`, `slot_lifetime.rs`, `template_owner.rs`) | the fragment frame | hold the returned guard; `close` after whatever teardown the test runs. That is `finish_detached_fragment` in most; `despawn_subtree` in one `destroy.rs` test and in the rollback leg of one `adopt_on_insert.rs` test; and a refused `finish_detached_fragment` in the `slot_lifetime.rs` test |
| the asserts on a take's return value: `dispatch_guard.rs` (w2) and (w3), `mutation_hook.rs` (`take_mutation_dispatcher_round_trip`, `set_mutation_dispatcher_returns_previous_hook`), `template_owner.rs` (`u4_fragment_build_never_links_the_throwaway`) | "something / nothing was taken" | read the slot: inside the window `Taken` or `Absent`, after it `Installed` or `Absent`. The guard's box is private |
| elidex-shell `render_constructs_effects/mod.rs` (`install`, `pass`) | wrap the installed dispatcher in a counter, later unwrap | the swap below. The counter's inner box becomes an `Option`, filled with the box the swap returned |
| elidex-shell `render_constructs_effects/hypotheses.rs` (`h_bound`), elidex-js `tests_world_binding.rs` | "is a dispatcher installed?" from another crate | the swap below, with a discarding dispatcher; the answer is whether the first step returned `Some` |
| elidex-shell `screen/check.rs` (`Rerun`) | no event reaches a consumer during the re-run pass | the swap below, with a discarding dispatcher: first step in `start`, second in `difference` |

**The swap, one rule for all of these.** First step: `previous = set_mutation_dispatcher(mine)`. Second step:
`Some(box)` → `set_mutation_dispatcher(box)`; `None` → `clear_mutation_dispatcher()`. The `None` half is not a
corner case: `Vm::unbind` clears the slot, so a frame usually runs with it `Absent`, and `Rerun` meets that state
every time. A dispatcher left behind there would trip `Vm::bind`'s assertion that nothing is installed.
- `install`: if the first step returned `None`, it runs the second step and returns `None`, as today.
- `pass`: as `install` at its start; on `None` it runs the second step before it renders, because the render can bind
  the VM. Its end has two more cases, both kept from today, because the frame may clear or
  replace the dispatcher. It takes the original out of the counter and swaps it in. If that returns the counter
  (its `Arc` count says so, as today; the returned box is still held when the count is read), it is done. If it returns `None`, the frame cleared the slot: it clears it
  again. If it returns another dispatcher, that one goes back.
- With a discarding dispatcher the slot is `Installed` during the pass, where a take left it `Taken`. So
  `destroy_entity` takes its firing branch: an event nobody reads, the focus reset a little earlier, and one more
  admission check, which an admitted node passes. What the check compares does not change: the capture hook runs in
  both branches, and the pass counter is set back.

- **One mechanism for a take: the guard.** The other callers never needed a take. They need
  `set_mutation_dispatcher`'s returned previous box, the pattern its doc already names. So no `fixtures`-gated
  accessor is added.
- **Why `Rerun` does not hold the guard.** Two reasons. In `rerun_frame` the pass is `crate::style_and_layout(page)`,
  which takes the `PipelineResult` that owns the dom; a guard borrowing `page.dom` cannot live across it. And
  `Rerun` wants the pass's events discarded, not deferred: once T3-pre queues events in the `Taken` state, a guard
  would flush them at its close.
- With the swap forms the slot is never `Taken` outside a guard, and `set_mutation_dispatcher` never meets `Taken`.

### §4.5 ECS-native shape

- **The guards are World-level scope guards, not per-entity state.** The slot and the two flags are fields of the
  one `EcsDom` and hold for the whole World while a window is open. No entity carries them, so there is no
  component to make. A guard is the RAII form of a phase window (*Concurrency by ownership and phases*), the shape
  `RestoreDispatcher` already has. OO idiom → ECS: a per-call-site "save, run, restore" pair → one scope guard
  over the World's phase state.
- **The deferred version bumps stay markers.** `DeferredTeardownVersion` is a component on the entity that owes a
  bump, swept by one query at the window's close. This PR moves the sweep's call, not its form.
- **No side-store is added.** The guard holds the box it took and nothing keyed by entity.

## §5. Touch list (per function)

| Function | Change |
|---|---|
| `DispatcherTake` (NEW) + `Drop`; `DispatcherTake::open` (NEW), `DispatcherTake::dom` (NEW), `DispatcherTake::close` (NEW), `DispatcherTake::close_in_place` (NEW, `pub(in crate::dom)`), `DispatcherTake::restore` (NEW, private) | §4.1; new file `dom/dispatcher_take.rs`, re-exported |
| `EcsDom::take_mutation_dispatcher` (`dom/mod.rs:290`) | deleted; its body is `DispatcherTake::open` |
| `EcsDom::set_mutation_dispatcher` (`dom/mod.rs:265`) | the `Taken` debug assertion; doc |
| `DispatcherSlot` doc, `EcsDom::fire_clone_created` doc and message, `EcsDom::clear_mutation_dispatcher` doc | name `DispatcherTake` |
| `EcsDom` fields `version_propagation_suppressed`, `focus_clear_suppressed` | doc: "scoped on by `TeardownWindow`"; the stale sentence about a bump "applied once after the walk" names the markers |
| `TeardownWindow` (NEW) + `Drop`; `TeardownWindow::open` (NEW), `TeardownWindow::dom` (NEW), `TeardownWindow::reclaim` (NEW), `TeardownWindow::close` (NEW), `TeardownWindow::restore_flags` (NEW, private) | §4.2 |
| `EcsDom::despawn_subtree` (`teardown.rs:265`) | body = §4.2; the doc names the window |
| `EcsDom::begin_detached_fragment` (`teardown.rs:366`) | returns `(DispatcherTake<'_>, Entity, Entity)`; rustdoc (§4.2) |
| `parse_html_fragment_checked` (`elidex-html-parser/src/lib.rs`) | holds the returned guard, closes it after the teardown; the explicit restore goes |
| `TreeBuilder::build_fragment` (`tree_builder/mod.rs`) | holds the returned guard on the caller's dom, the builder borrowing through it; closes it after the teardown; the explicit restore goes; its doc no longer says the dispatcher is not put back |
| `parse_into_inert_document` (`inert_document.rs`) | holds a `DispatcherTake`, closes it at the end; the explicit restore goes; doc |
| test callers | §4.4 |

## §6. Cells

New elidex-ecs cells are in `dom/tests/teardown_window.rs` (NEW) unless noted. The dispatcher in every cell is a
counting box, so "the same box is back" is observed by a later fire that increments the same counter.
In-crate cells read the slot and the flags directly. Every cell with `catch_unwind` checks that the payload is the
one its fixture throws, as `fragment_build_unwind_keeps_the_callers_document` does, so that another panic does not
pass for it.

- **U-1** `teardown_window_suppresses_and_restores_on_return`: a parent with a child, the counting box installed.
  `observe_next_unlink_fixture` asserts, from inside `despawn_subtree(child)`, both flags `true` and the slot
  `Taken`. After the call: both `false`, the slot `Installed`, the counter 0, and an append under a connected
  parent increments it.
- **U-2** `teardown_window_nested_leaves_outer_flags_on`: open an outer `TeardownWindow`, then an inner one through
  `outer.dom()`. After the inner `close`: both flags still `true`, the slot still `Taken`, and a `rev_version` on a
  node leaves its `inclusive_descendants_version` unchanged. After the outer `close`: both `false`, `Installed`,
  and that version has advanced.
- **U-3** `despawn_subtree_restores_slot_and_flags_on_unwind`: as U-1, but the unlink observer panics.
  `catch_unwind` around `despawn_subtree(child)` returns `Err`. Afterwards: both flags `false`, the slot
  `Installed`, the counter counts. The cell asserts nothing about the subtree or the markers (§4.3).
- **U-4** `teardown_window_without_dispatcher_leaves_slot_absent`: slot `Absent`; after `despawn_subtree` it is
  `Absent` and the flags are `false`.
- **U-5** (`tests_fragment.rs`) `fragment_build_restores_dispatcher_on_unwind`: `ctx` under a Document, the counting
  box installed, `arm_append_panic_fixture(2)` (`begin_detached_fragment` appends once). `catch_unwind` around
  `parse_fragment_strict("<p></p>", ctx, &mut dom, …)` returns `Err`; the counter is 0. Afterwards an append under
  `ctx` increments the counter. That the caller's tree is intact is
  `fragment_build_unwind_keeps_the_callers_document`'s subject, not re-asserted here.
- **U-6** (`tests_dispatcher_window.rs`) `tolerant_fragment_parse_restores_dispatcher_on_unwind`: as U-5 through
  `parse_html_fragment` (arm count 2: the conversion's first append follows `begin_detached_fragment`'s).
- **U-7** (same file) `tolerant_fragment_build_suppresses_mutation_dispatch`: the tolerant twin of
  `fragment_build_suppresses_mutation_dispatch`: the build fires nothing, and afterwards an append under a
  connected parent increments the counter.
- **U-8** (`inert_document.rs` tests) `parse_into_inert_document_restores_dispatcher_on_unwind`:
  `arm_append_panic_fixture(1)` (the first append after the take is the `<html>` root's); `catch_unwind` returns
  `Err`; afterwards the counter counts.
- **U-9** `dispatcher_take_restores_only_at_the_outermost_close`: an outer `DispatcherTake`, then an inner one
  through `outer.dom()`. After `inner.close()`: the slot is `Taken`. After `outer.close()`: `Installed`.
- **U-10** `dispatcher_take_close_restores_once_and_drop_then_writes_nothing`: a guard opened and closed leaves
  `Installed`, and an append counts. With the slot `Absent`, a guard opened and closed leaves it `Absent`.
- **U-11** `teardown_window_close_pays_then_restores`: a detached element carries `ElementState::FOCUS` (written
  through `world_mut`); a `despawn_subtree` of an unrelated subtree under a parent `p` clears that bit, advances
  `p`'s `inclusive_descendants_version`, and leaves the slot `Installed`.
- **U-12** (`dispatch_guard.rs`; debug builds) `installing_inside_a_take_window_asserts`: `#[should_panic]` with the
  assertion's text as `expected`; inside
  an open `DispatcherTake`, `set_mutation_dispatcher` through `window.dom()`.
- **U-13** (`dispatch_guard.rs`) `clear_inside_a_take_window_is_undone_by_its_close`: inside a window,
  `clear_mutation_dispatcher` leaves `Absent`; a clone fired there is silent (what `clear_closes_a_taken_window` checks
  today); after `close` the slot is `Installed` with the same box.

**Unchanged and still holding.** In elidex-ecs `dom/tests/destroy.rs`: `despawn_subtree_destroys_whole_light_tree`,
`despawn_subtree_focus_reset_runs_once_and_preserves_outside_focus`,
`despawn_subtree_destroys_shadow_root_unlike_destroy_entity`, `despawn_subtree_destroys_template_content_fragment`,
`despawn_subtree_is_event_free_even_on_a_connected_shadow_host`, the two cap cells and
`despawn_subtree_bumps_only_the_external_parent_version`; `dom/tests/checked_membership.rs`:
`suppression_during_subtree_removal_retires_pre_unlink_membership`; `dom/tests/template_owner.rs`:
`retiring_an_inert_document_releases_its_owner`, `direct_contents_reclamation_and_foreign_ownership_are_rejected`,
`inert_document_redirect_cannot_reclaim_another_live_document`; the `dispatch_guard.rs` dispatch cells. Elsewhere:
`fragment_build_suppresses_mutation_dispatch`, `fragment_build_unwind_keeps_the_callers_document` and
`fragment_build_restores_dispatcher_on_return` (`tests_fragment.rs`);
`u5_strict_rollback_with_a_template_leaves_the_dom_as_it_was`
(`crates/dom/elidex-html-parser/src/tests_template_owner.rs`); `set_inner_html_fires_insert_at_caller_placement`
(`html_fragment.rs`); `dom_parser_inert_document_no_custom_element_upgrade` (`tests_dom_parser.rs`). The migrated
test callers change their calls; §4.4 names the ones that also change how they look.

## §7. Mutants (run on the final head)

| Id | Mutation | Killed by |
|---|---|---|
| M-1 | `restore_flags` writes `false` instead of the saved values | U-2 |
| M-2 | `DispatcherTake::restore` writes `Absent` when the guard holds nothing | U-9 (the inner guard), U-10 (the `Drop` after `close`) |
| M-3 | `DispatcherTake::close_in_place` skips `restore` (leaving it to the `Drop`) | its postcondition assertion, reached by every window cell in a debug build. Equivalent in a release build at this PR's head; T3-pre's flush cell (its U-T11 (a)) kills it in any build |
| M-4 | `DispatcherTake::open` leaves the slot `Installed` | U-1; `despawn_subtree_is_event_free_even_on_a_connected_shadow_host`; `fragment_build_suppresses_mutation_dispatch`; U-7 |
| M-5 | `TeardownWindow::open` sets only `version_propagation_suppressed` | U-1 |
| M-6 | `TeardownWindow`'s `Drop` skips `restore_flags` | U-3 only |
| M-7 | `DispatcherTake`'s `Drop` skips `restore` | U-3, U-5, U-6, U-8 only (one per window) |
| M-8 | a parse window closes its guard right after opening it (one run per window) | strict: `fragment_build_suppresses_mutation_dispatch`; tolerant: U-7; inert: `dom_parser_inert_document_no_custom_element_upgrade` |
| M-9 | a fragment window closes its guard between the build and the caller's teardown (one run per fragment window) | strict: `fragment_build_suppresses_mutation_dispatch`; tolerant: U-7. With the dispatcher back, `finish_detached_fragment`'s `destroy_entity(root)` fires `Remove` |
| M-10 | `DispatcherTake::close` is `std::mem::forget(self)` | U-9, U-10 |
| M-11 | `TeardownWindow::close` skips `restore_flags` (its `Drop` then runs it, too late) | `despawn_subtree_bumps_only_the_external_parent_version`, U-11: the pay step then runs suppressed and the bump is deferred again |
| M-12 | `TeardownWindow::close` ends with `std::mem::forget(self)` instead of `close_in_place` (only leaving `close_in_place` out is equivalent at this PR's head: the field's `Drop` restores) | U-1, U-11; `despawn_subtree_is_event_free_even_on_a_connected_shadow_host` |
| M-13 | `TeardownWindow::close` skips `finish_slot_teardown` | `despawn_subtree_bumps_only_the_external_parent_version`; U-11 |
| M-14 | `TeardownWindow::close` skips `clear_focus_if_disconnected` | U-11 only |
| M-15 | `set_mutation_dispatcher`'s `Taken` assertion removed | U-12 |
| M-16 | `DispatcherTake::restore` goes through `set_mutation_dispatcher` | the `Taken` assertion, reached by every window cell in a debug build. In the unwind cells it fires inside a `Drop` during a panic, so the test process aborts; run a returning cell (U-10) alone to see the assertion |

## §8. DoD and landing

**DoD.**
- U-1 to U-13 green; the §6 regression pins green; M-1 to M-16 run on the final head, each killed as §7 says
  (M-3 and M-16 in a debug test build).
- `cargo test -p <crate> --all-features` for `elidex-ecs`, `elidex-html-parser`, `elidex-html-parser-strict`,
  `elidex-form`, `elidex-script-session`, `elidex-shell`, and `-p elidex-js --all-features` filtered to
  `tests_dom_parser` and `tests_world_binding`; both clippy tasks, `mise run trip-wires`, `mise run doc`.
- **Census (structural).** Each command is run at this PR's head; the count at `5859c86b2` is its positive
  control.
  - **C-1, no take outside the guard.** `git grep -n -w take_mutation_dispatcher -- crates` → **0** lines. At
    `5859c86b2`: 22 lines in 11 files (`dom/mod.rs` 4, `tree/teardown.rs` 2, `inert_document.rs` 1; tests:
    `dispatch_guard.rs` 4, `mutation_hook.rs` 3, `destroy.rs` 1, `render_constructs_effects/mod.rs` 3,
    `hypotheses.rs` 1, `screen/check.rs` 1, `tests_world_binding.rs` 1, `tests_dom_parser.rs` 1, a comment).
    Second control at the head: `git grep -c -w DispatcherTake -- crates/core/elidex-ecs/src/dom/dispatcher_take.rs`
    is non-zero.
  - **C-2, one write of `Taken`.** `git grep -n 'DispatcherSlot::Taken' -- crates ':!crates/core/elidex-ecs/src/dom/tests'`
    → exactly one hit is a write, the `mem::replace` in `DispatcherTake::open`; every other hit is a pattern. At
    `5859c86b2`: 4 lines, all in `dom/mod.rs` (`:271`, `:293` the write, `:295`, `:413`).
  - **C-3, no window restores by hand.** `git grep -n -w set_mutation_dispatcher --` the four window files
    (`tree/teardown.rs`, `elidex-html-parser/src/lib.rs`, `tree_builder/mod.rs`, `inert_document.rs`) → **0** lines outside test
    modules (U-8's module in `inert_document.rs` installs a dispatcher).
    At `5859c86b2`: 4 lines (`teardown.rs:311`, `lib.rs:227`, `tree_builder/mod.rs:277`, `inert_document.rs:212`).
  - **C-4, the flags.** `git grep -n -w -E 'version_propagation_suppressed|focus_clear_suppressed' -- crates ':!crates/core/elidex-ecs/src/dom/tests'`
    → every hit is the field, its doc, the constructor, a read, or inside `TeardownWindow::open` /
    `TeardownWindow::restore_flags`. At `5859c86b2`: 14 lines. Writes: `teardown.rs:287`, `:293`, `:301`, `:302`.
    Reads: `destroy_entity` (`teardown.rs:62`, `:192`), `advance_descendants_version` (`dom/mod.rs:783`),
    `mark_projection_dirty` (`slot/evidence.rs:52`), `advance_slot_host_version` (`slot/mod.rs:104`).
  - **C-5, the slot's readers and writers.** `git grep -n -E 'self\.dispatcher|dom\.dispatcher' -- crates/core/elidex-ecs/src ':!crates/core/elidex-ecs/src/dom/tests'`
    → every hit is in `dom/mod.rs` (the slot's methods, `dispatch_event`, `RestoreDispatcher`, `fire_clone_created`),
    `dom/dispatcher_take.rs`, `link_child_batch` (`tree/mutation.rs`) or `destroy_entity` (`tree/teardown.rs`). At
    `5859c86b2`: 11 lines (`dom/mod.rs` 9, `tree/mutation.rs:190`, `tree/teardown.rs:97`). The field is private, so
    no other crate reads or writes it.
  - **C-6, the openers (a PR-time measurement, not a standing check).** `DispatcherTake::open` has three non-test
    callers: `TeardownWindow::open`, `begin_detached_fragment`, `parse_into_inert_document`.
    `begin_detached_fragment` has two: `parse_html_fragment_checked` and `TreeBuilder::build_fragment`. A new opener
    is a legitimate change, reviewed at its own PR.
- `DispatcherTake`'s doc states the §4.1 invariant and restore point once; `TeardownWindow`'s adds the flags and
  the pay step; the other docs refer to them.

**What T3-pre relies on** (`docs/plans/2026-11-eh-attrs-t3-pre-subtree-created-event.md` §4.4). (a) The restore
point is the outermost guard's `close`, distinct from the unwind `Drop`. (b) Whether a take is open has one home,
the slot's `Taken`. (c) One private restore function, run by exactly one of `close` and `Drop`, with `close`
running it while it holds the dom. (d) `close`'s postcondition assertion. (e) The restore writes the slot
directly. (f) `set_mutation_dispatcher` asserts on `Taken`.
(g) `TeardownWindow::close` pays before it closes its take; T3-pre's plan pins the order when its flush makes it
observable. One name differs from that plan's text: it edits `take_mutation_dispatcher`, which this PR deletes. The
edit belongs to `DispatcherTake::open`, and the flush to `DispatcherTake::close_in_place`. T3-pre then gives `Taken` a queue, returns it from
`restore`, and flushes it in `close_in_place`; on unwind the queue is discarded. This PR designs no queue and emits
nothing new. Until T3-pre lands, an event fired inside a window reaches no consumer, as today; a `CloneCreated`
fired there asserts, as today.

**Landing.**
- `#11-dispatcher-take-window-unwind-guard` **closes** at this PR's landing: all four windows hold
  `DispatcherTake`. pmo writes the ledger.
- `#11-unwind-leaves-detached-build-subtree` stays open, and its text gains the teardown window's remnant (§4.3;
  umbrella §8).
- `TreeBuilder::build_fragment`'s doc names both slots today; this PR removes the first.
- No slot is opened.

## §9. Citation table

Looked up with `.claude/tools/webref` (`coverage-map` for the sections, `body` for the steps).

| ID | Citation | Anchor | Used by |
|---|---|---|---|
| [G1] | WHATWG HTML §13.4 Parsing HTML fragments — *HTML fragment parsing algorithm* steps 1 (the Document), 2 (the fragment and its node document), 3 (initialize the parser), 4 (the input), 5 (run it), 6 (adopt), 7 (return fragment) | `html#parsing-html-fragments`, `html#html-fragment-parsing-algorithm` | §3 |
| [G2] | WHATWG HTML §8.5.1 The DOMParser interface — *parseFromString(string, type)* steps 3 (a new Document), 4 (`"text/html"`: parse HTML from a string), 5 (return it) | `html#the-domparser-interface`, `html#dom-domparser-parsefromstring` | §3 |
| [G3] | WHATWG HTML §13.2.2 Parse errors | `html#parse-errors` | §3 |
