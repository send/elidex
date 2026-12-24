# The target of the Window's `load` (PR T of umbrella W)

- Umbrella: `docs/plans/2026-12-window-load-waits.md` (§3, row §13.2.7 step 11.5; §6, row T; cell W30). What it decides is not repeated here.
- Base for code cites: `4a0050eba`. Everything here was read, not run.
- Closes `#11-window-load-legacy-target-override`.
- Needs F: nothing. F (`frame-load-turns`) changes no file of `event_dispatch/`, of the VM or of `pipeline/`. T can land before it.

## §0. What this PR decides

HTML fires `load` at the Window "with legacy target override flag set" (§13.2.7 step 11.5). With the flag, DOM §2.9 *dispatch* step 2 makes `event.target` the Window's associated Document. The listener list and `event.currentTarget` stay the Window's. Today `event.target` is the Window.

1. **The flag is a field of `DispatchEvent`**: `legacy_target_override: Option<Entity>` (NEW). It holds the Document, not a bool, because the firing site has the Document and dispatch then looks nothing up. All three constructors set `None`.
2. **Only the shell's firing sites set it.** DOM §2.9 step 2 says that only HTML uses the flag, and only when the target is a Window. No native reads or writes the field.
3. **It belongs to one dispatch, not to the event.** In DOM §2.9 the flag is an argument of *dispatch*. `ObjectKind::Event` gets no slot for it. `dispatchEvent` (DOM §2.7 step 3) passes no flag, and `dispatch_script_event` builds its own record with `new_untrusted`. So a kept `load` Event that a script dispatches at the Window has the Window as its target.
4. **`unload` gets it too, in this PR.** It is the only other event with the flag that elidex fires (table below). It is the same defect with the same one-line change in the same file (CLAUDE.md, "One issue, one way").
5. **`original_target` is deleted.** See §1.

Every use of the flag in HTML. All 60 pages of the multipage edition were searched through the fetcher of `webref` on 2026-12-25: 3 uses. As a control, the same search finds "fire an event named" 169 times.

| Event | HTML | Fired today | In this PR |
|---|---|---|---|
| `load` at the Window | §13.2.7 step 11.5 | yes, `dispatch_lifecycle_events` | yes |
| `unload` | §7.5.9, *unload* a Document, step 12 | yes, `dispatch_unload_events` | yes |
| `pageshow`, `pagehide` | §7.2.7.6, *fire a page transition event* | no | no: `#11-pageshow-never-fired`, whose firing sites set the same field |

`beforeunload` has no flag (§7.4.2.4, *steps to fire beforeunload*, step 4), so its target stays the Window. The same holds for the other events that elidex fires at the Window: `resize`, `storage`, `popstate`, `hashchange`, `message`.

## §1. Where things live

| File | Symbol | Change |
|---|---|---|
| `crates/script/elidex-script-session/src/event_dispatch/mod.rs` | `DispatchEvent` | the new field, `None` in `new` and `new_untrusted` (`new_composed` calls `new`); `original_target` goes; the doc of `target` says that it is the routing entity outside a dispatch and the adjusted target during one |
| same | `build_propagation_path` | the first item's `target` is `legacy_target_override`, or else `event.target`; `invocation` and `at_target` do not change |
| same | `apply` of `EventPathItem` | no `original` parameter |
| same | `get_the_parent` | its assertion becomes `event.current_target.is_none()`: the same rule, "called before the walk" |
| same | `script_dispatch_event_core` | the lines for `original_target` go; `event.target` is still restored to the routing entity |
| `crates/script/elidex-script-session/src/event_dispatch/phases.rs` | `ShellDriver` | the field `saved_target` goes |
| `crates/script/elidex-js/src/vm/host/event_target_dispatch.rs` | `NodeState` | the field `saved` goes; `written` stays |
| `crates/shell/elidex-shell/src/pipeline/lifecycle.rs` | `dispatch_lifecycle_events`, `dispatch_unload_events` | the field is set to `Some(document)` on `load` and on `unload`; the comment that cites "§7.1.8" (no such heading) cites §7.4.2.4 and §7.5.9 |
| `crates/script/elidex-js/benches/event_dispatch.rs` | group `event_dispatch/walk` (NEW) | the speed row (§6) |

**The first item.** The spec appends (Window, target `targetOverride`) in step 6.3. The early exit of step 6 compares relatedTarget with the *target*, not with the override, so the override is read after that test. An item without a target of its own takes the one of the item before it (*invoke* steps 1 to 3), and the loop's local variable already does that.

**Why `original_target` goes.** `apply` sets it when an item's target differs from the event's. With an override that would report a shadow retargeting that did not happen. Nothing reads it: `/usr/bin/grep -rn 'original_target' crates` finds the declaration, two initializers, two writes, one `debug_assert!` and one unrelated test name. A field that only an assertion reads is dead code (CLAUDE.md), and the assertion has a better source in `current_target`.

**Assertion.** `build_propagation_path` checks in debug builds that an override is either `event.target` itself or the `document` of an `ActiveDocument` whose `window` is `event.target`. That is the condition of step 2, "target's associated Document", and it uses the `active` argument that the function already has.

**ECS check.** The value is an input of one dispatch, not a fact of an entity, so it is a field of the dispatch record and not a component.

### Who reads the target

| Reader | With the override |
|---|---|
| `target` of a UA event | right without a change: `call_listener` takes `event.target` after `apply` |
| `target` in a script dispatch | no override there; `dispatch_script_event` seeds the slot with the receiver, and `written` agrees with the first item |
| `srcElement` | returns `target` in the spec (DOM §2.2). elidex does not have it |
| `currentTarget`, `this`, the listener list | from `invocation`: the Window |
| `composedPath()` | from the invocation targets: `[window]` |
| `eventPhase` | from `at_target`, which is "the item has a target of its own" and not "target equals invocation": AT_TARGET in both passes |
| `onload` as a property or a `<body>` attribute | `ensure_event_handler_current` takes the current target; the handler sees the same event as a listener |
| `window.event` | elidex does not have it |
| Targets after dispatch | step 11 clears them only if the target's root is a shadow root. A Document's is not, so a kept event still has the Document |
| Activation behaviour | step 6.4: only a MouseEvent `click` |
| Shell code after the dispatch | `event.target` is the Window again, as today; neither lifecycle function reads it |

## §2. Invariants and where they cross

- **T-1**: the listeners come from the target (the Window); only what `event.target` answers changes.
- **T-2**: the flag lives as long as one dispatch.
- **T-3**: the Document is the one associated with that Window.
- **T-4**: the routing entity of the record is the same before and after a dispatch.

| Pair | Where they meet |
|---|---|
| T-1 × T-4 | `apply` writes the Document into `event.target`, and the core restores the Window. The Event object that a script kept is not touched by the restore |
| T-1 × T-2 | A kept event dispatched again has the Window as target, also in its path: the VM's record starts without an override |
| T-2 × T-3 | The firing site passes the Document it also binds, in the same call; the assertion compares it with the bound pair |
| T-3 × no Window | `runtime.window_entity()` is `None` only before the first bind. `run_initial_scripts` binds before it calls `dispatch_lifecycle_events`, so `load` never sees it. `unload` could, for a pipeline whose scripts never ran. Then target and override are both the Document, the path is the one of today, and no branch is needed |

**Who reaches the firing site.** `dispatch_lifecycle_events` is called from one place, `run_initial_scripts` (`git grep -n dispatch_lifecycle_events -- crates`). Top-level documents, app mode, builds with no event loop, in-process frames (`register_iframe_entry`) and frame threads (`load.rs`, `thread.rs` in `content/iframe/`) all go through it. `dispatch_unload_events` serves the content thread and in-process frames; a frame thread does not call it. A worker has no `load` or `unload` of its own. The `load` at an `<iframe>` element (`dispatch_iframe_load_event`, HTML §7.5.8 step 4) has no flag, and its target stays the element.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §2.9 Dispatching events | dispatch 2 | flag given; not given | `DispatchEvent`, `build_propagation_path` | ✓ | no |
| WHATWG DOM §2.9 Dispatching events | dispatch 6.3 | the first item's shadow-adjusted target | `build_propagation_path` | ✓ | no |
| WHATWG DOM §2.9 Dispatching events | invoke 3, 7 | target from the item; currentTarget from the invocation target | `apply` of `EventPathItem` | ✓ | no |
| WHATWG DOM §2.9 Dispatching events | dispatch 11 | clearTargets false for a Document | none; pinned by T5 | ✗ (true: `#11-event-dispatch-post-dispatch-target`) | no |
| WHATWG DOM §2.7 Interface EventTarget | dispatchEvent 3 | no flag | none; pinned by T5, T6 | ✗ (1, 2 are not touched) | yes |
| WHATWG HTML §13.2.7 The end | 11.5 | `load` at the Window | `dispatch_lifecycle_events` | ✓ | no |
| WHATWG HTML §7.5.9 Unloading documents | unload a Document 12 | `unload` at the Window | `dispatch_unload_events` | ✗ (salvageable: §4) | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | steps to fire beforeunload 4 | no flag | none; pinned by T3 | ✗ (6 is not touched) | no |

**Breadth**: K=2, M=8. One PR.

### §3.1 User-input touch audit

- A page's listeners now get the Document they already have as `document`. No new object reaches a page.
- `dispatchEvent` takes an Event that a page made or kept. It has no way to ask for the override, and the record it dispatches is built from the event's own slots, which do not hold one.
- Next to the change: `get_the_parent` stops a `load` at its Document by the event's type. The override does not change the type or the path.

## §4. Known differences

1. `pageshow` and `pagehide` are not fired (`#11-pageshow-never-fired`).
2. A UA dispatch makes one Event object for each listener and does not clear its `currentTarget`, `eventPhase` and path afterwards (`#11-ua-dispatch-event-object-per-listener`). The cells here compare no Event with another and read only `target` afterwards.
3. `unload` is fired without a look at *salvageable state*: elidex keeps no unloaded document, so the state is always false.
4. `beforeunload` is a plain `Event` (`#11-beforeunload-event-object-and-prompt`).

## §5. The parallel change to dispatch

Branch `dom-event-after` (not committed when read on 2026-12-25, base `7e3365c5c`) makes one Event for a whole UA dispatch and computes the final targets.

| Function | `dom-event-after` | T |
|---|---|---|
| `script_dispatch_event_core` | wraps `run_phases`, rewrites the cleanup | deletes `original_target` and the driver's `saved_target` |
| `dispatch_script_event` | path and final targets together, new cleanup | deletes `saved` in the `NodeState` literal |
| `enter` of `VmDriver` | the relatedTarget call | the `apply` call, one line above |
| `DispatchEvent` | the doc of `composed_path` | the fields around it |
| `apply` of `EventPathItem`, `build_propagation_path` | adds `final_targets` between the two | changes both |

The two agree in meaning. `final_targets` reads the target from the path item, so it gives the Document for `load` and `unload` with no extra code. Its test for a shadow root is false for a Window.
**Order**: T first. It is small, and the other branch then inherits T5 as a test of its final target. If the other PR is open first, T rebases and loses nothing: no line of T depends on the order.

## §6. Cells

Shell cells go to `crates/shell/elidex-shell/src/content_event_path_window_tests.rs` (150 lines), session cells to `crates/script/elidex-script-session/src/event_dispatch/tests_get_the_parent.rs` (155), T6 to `crates/script/elidex-js/src/vm/tests/tests_event_path_window.rs` (464). No file that T touches is over 1000 lines (`wc -l`; the largest is `event_target_dispatch.rs`, 759), so no split is needed. "new": the input cannot be written on main.

| Cell | Input | Expected | Main | Kills |
|---|---|---|---|---|
| T1 (W30) | a page with a capture and a bubble `load` listener at the Window | in both: `target === document`, `currentTarget === window`, `this === window`, `eventPhase` 2, `composedPath()` is `[window]`; capture runs first | red (`target`) | the field not set for `load`; `apply` or the path ignores it; the Document used as invocation target; `at_target` computed as "target is the invocation target" |
| T2 | `<body onload>` in the markup; `window.onload` in a second page | `event.target === document`, `this === window` | red | a handler path with a target of its own |
| T3 | listeners for `beforeunload` and `unload`, then `dispatch_unload_events` | `beforeunload`: `target === window`. `unload`: `target === document`. `currentTarget === window` in both | guard; red | the field set on both, or on neither |
| T4 | T1's `target` test in an in-process `srcdoc` frame; the parent has a listener too | each Window's event has its own Document | red | a Document taken from the wrong pipeline |
| T5 | a `load` listener keeps the event; a later script reads `kept.target`, then calls `window.dispatchEvent(kept)` with a new listener | first `document`; then `target === window` and `composedPath()[0] === window` in the listener, and `kept.target === window` afterwards | red; guard | the routing entity written into the kept event; the flag stored on the Event |
| T6 | `window.dispatchEvent(new Event('load'))` | `target === window` | guard | an override derived from the type `load` |
| T7 | `build_propagation_path` for a Window target with an override | one item: invocation the Window, `at_target`, target the Document, no relatedTarget | new | the override in `invocation` |
| T8 | `script_dispatch_event_core` with `RecordingEngine`, a capture and a bubble listener | two calls: current target the Window, `AtTarget`, target the Document, path `[window]`. Afterwards `event.target` is the Window | new | no restore, or a restore to the override |
| T9 | target and override are both the Document (no Window) | one item, target the Document, no panic | new | an assertion that asks for a Window in every case |
| T10 | an override on an element; the Document of another Window (debug builds) | the assertion fails | new | no assertion |

A frame thread has no cell of its own: it runs the same `run_initial_scripts`, and what differs is only the thread.
If F lands first, T4 calls F's `settle_frame_loads` after the rescan, as F does for `child_click_only_reaches_the_child_window`. If T lands first, F adds that line. Either way it is one line of a test.

The existing retargeting tests (`event_dispatch/tests.rs`, `tests_event_path_window.rs`) are the guard for the deletion of `original_target`.

**Speed.** The bench has no row for a dispatch: its groups measure `create_event_object`. `event_dispatch/walk` (NEW) dispatches `click` at an element 32 levels deep: by the shell's path with no listener, by the shell's path with one listener at the target, and by `dispatchEvent` with one listener. Commit 1 holds only the bench, so it is main for this purpose. Head against commit 1, medians, runs alternated on one machine: at most 1.05 in each of the three.

## §7. Commits

1. `bench(js)`: the group `event_dispatch/walk`. No product code.
2. `refactor(session)`: delete `original_target`, `saved_target` and `saved`; the assertion of `get_the_parent`. No change of behaviour; all tests stay as they are.
3. `fix(dispatch)`: the field, the first item, the assertion, `load` and `unload`; T1 to T10. In the umbrella, row T of §6 also names `unload`.

## §8. Checks

- `cargo test -p elidex-script-session --all-features`, the same for `elidex-js` and `elidex-shell`; `mise run check-default`, `mise run lint`, `mise run trip-wires`, `mise run doc`.
- After commit 2, `/usr/bin/grep -rn 'original_target' crates` finds only the test name `closed_worker_dispatch_keeps_original_target_and_receiver`.
- After commit 3, `git grep -n 'legacy_target_override = ' -- crates ':!*test*'` finds two lines, both in `lifecycle.rs`.
- Each mutant of §6 is applied once on the final head, and the cell it names fails.
- The speed row, on the final head.
