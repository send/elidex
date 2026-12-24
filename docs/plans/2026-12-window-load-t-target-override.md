# The target of the Window's `load` (PR T of umbrella W)

- Umbrella: `docs/plans/2026-12-window-load-waits.md` (§3, row §13.2.7 step 11.5; §6, row T; cell W30). What it decides is not repeated here.
- Base for code cites: `4a0050eba`. Everything here was read, not run.
- Closes `#11-window-load-legacy-target-override`.
- Needs F: nothing. F (`frame-load-turns`) changes no file of `event_dispatch/`, of the VM or of `pipeline/`. T may land before it.

## §0. What this PR decides

HTML fires `load` at the Window "with legacy target override flag set" (§13.2.7 step 11.5). With the flag, DOM §2.9 *dispatch* step 2 makes `event.target` the Window's associated Document. The listener list and `event.currentTarget` stay the Window's. Today `event.target` is the Window.

1. **The flag is a field of `DispatchEvent`**: `legacy_target_override: bool` (NEW), false in all three constructors. `build_propagation_path` does step 2: if the flag is set and `active` is `Some(a)` with `a.window == event.target`, the first item's target is `a.document`. In every other case it is `event.target`. So the Document has one source, and a Document that does not belong to the Window cannot be passed.
2. **Only the two firing sites of the shell set it**, to true. DOM §2.9 step 2 says that only HTML uses the flag, and only when the target is a Window. No native reads or writes the field.
3. **It belongs to one dispatch, not to the event.** In DOM §2.9 the flag is an argument of *dispatch*. `ObjectKind::Event` gets no slot for it. `dispatchEvent` (DOM §2.7 step 3) passes no flag, and `dispatch_script_event` builds its own record with `new_untrusted`. So a kept `load` Event that a script dispatches at the Window has the Window as its target.
4. **`unload` gets it too, in this PR.** It is the only other event with the flag that elidex fires (table below). It is the same defect with the same one-line change in the same file (CLAUDE.md, "One issue, one way").
5. **`original_target` is deleted.** See §1.

**Against the registered shape** (the slot, and D-5 of `docs/plans/2026-11-event-path-window.md`). Kept: a field set by the firing site, read for the first item, and no Window-to-Document lookup, because the pair (Document, Window) is already an argument of the path builder. Two points differ: the field is a flag and not the Document, and the script walker seeds nothing, because no script dispatch has the flag.

**Why a field and not a parameter.** In the spec *dispatch* takes both the target and the flag as arguments, and `DispatchEvent` is the record of one dispatch that already holds the target. The flag says how to read that target, so it stands next to it. `active` is a parameter because it is state of the engine and not of the request; `related` is one because the two dispatches read it from different places. As a parameter the flag would pass through `script_dispatch_event`, `script_dispatch_event_core` and `build_propagation_path`, and every caller except two events would write `false`.

Every use of the flag in HTML. All 60 pages of the multipage edition were searched through the fetcher of `webref` on 2026-12-25: 3 uses. As a control, the same search finds "fire an event named" 169 times.

| Event | HTML | Fired today | In this PR |
|---|---|---|---|
| `load` at the Window | §13.2.7 step 11.5 | yes, `dispatch_lifecycle_events` | yes |
| `unload` | §7.5.9, *unload* a Document, step 12 | yes, `dispatch_unload_events` | yes |
| `pageshow`, `pagehide` | §7.2.7.6, *fire a page transition event* | no | no: `#11-pageshow-never-fired`, whose firing sites set the same field |

`beforeunload` has no flag (§7.4.2.4, *steps to fire beforeunload*, step 4), so its target stays the Window. The same holds for the other events that elidex fires at the Window: `resize`, `storage`, `popstate`, `hashchange`, `message`. Their guard is the grep of §8, which allows two assignments of the field.

## §1. Where things live

| File | Symbol | Change |
|---|---|---|
| `crates/script/elidex-script-session/src/event_dispatch/mod.rs` | `DispatchEvent` | the new field, false in `new` and `new_untrusted` (`new_composed` calls `new`), its doc citing DOM §2.9 *dispatch* step 2; `original_target` goes; the doc of `target` says that it is the routing entity outside a dispatch and the adjusted target during one |
| same | `build_propagation_path` | step 2, as in §0 item 1; `invocation` and `at_target` do not change; its doc, "steps 4–6.9" today, gains step 2 |
| same | `apply` of `EventPathItem` | no `original` parameter |
| same | `get_the_parent` | its assertion becomes `event.current_target.is_none()`: the same rule, "called before the walk". No cell pins it |
| same | `script_dispatch_event_core` | the lines for `original_target` go; `event.target` is still restored to the routing entity |
| `crates/script/elidex-script-session/src/event_dispatch/phases.rs` | `ShellDriver` | the field `saved_target` goes |
| `crates/script/elidex-js/src/vm/host/event_target_dispatch.rs` | `NodeState` | the field `saved` goes; `written` stays |
| `crates/shell/elidex-shell/src/pipeline/lifecycle.rs` | `dispatch_lifecycle_events`, `dispatch_unload_events` | the flag is set on `load`, citing HTML §13.2.7 step 11.5, and on `unload`, citing §7.5.9 step 12; the comment that cites "§7.1.8" (no such heading) cites §7.4.2.4 and §7.5.9 |
| `crates/script/elidex-js/benches/event_dispatch.rs` | group `event_dispatch/walk` (NEW) | the speed row (§6) |

**The first item.** The spec appends (Window, target `targetOverride`) in step 6.3. The early exit of step 6 compares relatedTarget with the *target*, so the code reads the override after that test, in the order of the spec. No cell pins the order, because no input shows it: the exit needs a relatedTarget that retargeting has changed, retargeting changes one only to a shadow host, and a host is an element, never the Window or its Document. An item without a target of its own takes the one of the item before it (*invoke* steps 1 to 3), and the loop's local variable already does that.

**Why `original_target` goes.** `apply` sets it when an item's target differs from the event's. With an override that would report a shadow retargeting that did not happen. Nothing reads it: `/usr/bin/grep -rn 'original_target' crates` finds the declaration, two initializers, two writes, one `debug_assert!` and one unrelated test name. A field that only an assertion reads is dead code (CLAUDE.md), and the assertion has a better source in `current_target`.

**ECS check.** The flag is an input of one dispatch, not a fact of an entity, so it is a field of the dispatch record and not a component.

### Who reads the target

| Reader | With the override |
|---|---|
| `target` of a UA event | right without a change: `call_listener` takes `event.target` after `apply` |
| `target` in a script dispatch | no flag there; `dispatch_script_event` seeds the slot with the receiver, and `written` agrees with the first item |
| `srcElement` | returns `target` in the spec (DOM §2.2). elidex does not have it (`#11-event-srcelement-missing`, the DOM lane) |
| `currentTarget`, `this`, the listener list | from `invocation`: the Window |
| `composedPath()` | from the invocation targets: `[window]` |
| `eventPhase` | from `at_target`, which is "the item has a target of its own" and not "target equals invocation": AT_TARGET in both passes |
| `onload` as a property or a `<body>` attribute | `ensure_event_handler_current` takes the current target; the handler sees the same event as a listener |
| `window.event` | elidex does not have it |
| Targets after dispatch | steps 6.10 and 6.11 set clearTargets only if the last adjusted target's root is a shadow root, and step 11 tests clearTargets. A Document's root is not one, so a kept event still has the Document |
| `get_the_parent`, the shadow-root arm | reads `event.target` before the walk: the routing entity, as today |
| `adjusted_target` in `build_propagation_path` | retargets the routing entity, as today; a path that starts at a Window has no second item |
| `dispatch_vm_event` | targets that are not entities; it has neither this record nor the flag |
| Activation behaviour | step 6.4: only a MouseEvent `click` |
| Shell code after the dispatch | `event.target` is the Window again, as today; neither lifecycle function reads it |

## §2. Invariants and where they cross

- **T-1**: the listeners come from the target (the Window); only what `event.target` answers changes.
- **T-2**: the flag lives as long as one dispatch.
- **T-3**: the Document is the one associated with that Window. It is read from the pair that is bound for the dispatch.
- **T-4**: the routing entity of the record is the same before and after a dispatch.

| Pair | Where they meet |
|---|---|
| T-1 × T-4 | `apply` writes the Document into `event.target`, and the core restores the Window. The Event object that a script kept is not touched by the restore |
| T-1 × T-2 | A kept event dispatched again has the Window as target, also in its path: the VM's record starts without an override |
| T-2 × T-3 | The flag names no Document. The pair comes from the bracket that the same dispatch runs in |
| T-3 × no Window | `runtime.window_entity()` is `None` only before the first bind. `run_initial_scripts` binds before it calls `dispatch_lifecycle_events`, so `load` never sees it. `dispatch_unload_events` can, for a pipeline whose scripts never ran: it chooses the Document as target, then the bracket binds and creates the Window. `active` is `Some`, but its Window is not the target, so the flag has no effect. The target is the Document. The path in the order of `build_propagation_path`, root first, is [Window, Document], as today |

**Who reaches the firing site.** `dispatch_lifecycle_events` is called from one place, `run_initial_scripts` (`git grep -n dispatch_lifecycle_events -- crates`). Top-level documents, app mode, builds with no event loop, in-process frames (`register_iframe_entry`) and frame threads (`load.rs`, `thread.rs` in `content/iframe/`) all go through it. `dispatch_unload_events` is called for in-process frames and for some ways in which the content thread's document ends (§4 item 5); a frame thread does not call it. A worker has no `load` or `unload` of its own. The `load` at an `<iframe>` element (`dispatch_iframe_load_event`; HTML §4.8.5, *iframe load event steps* step 6, reached from §7.5.8 *completely finish loading* step 4) has no flag, and its target stays the element.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §2.9 Dispatching events | dispatch 2 | flag not given; given with a Window target | the field, `build_propagation_path` | ✓ | no |
| WHATWG DOM §2.9 Dispatching events | dispatch 6.3 | the first item's shadow-adjusted target | `build_propagation_path` | ✓ | no |
| WHATWG DOM §2.9 Dispatching events | invoke 3, 7 | target from the item; currentTarget from the invocation target | `apply` of `EventPathItem` | ✓ | no |
| WHATWG DOM §2.9 Dispatching events | dispatch 6.10, 6.11, 11 | clearTargets false for a Document | none; T5 | ✗ (true: `#11-event-dispatch-post-dispatch-target`) | no |
| WHATWG DOM §2.7 Interface EventTarget | dispatchEvent 3 | no flag | none; pinned by T5, T6 | ✗ (1 is not touched; 2: `#11-dispatchevent-does-not-reset-istrusted`) | yes |
| WHATWG HTML §13.2.7 The end | 11.5 | `load` at the Window | `dispatch_lifecycle_events` | ✓ | no |
| WHATWG HTML §7.5.9 Unloading documents | unload a Document 12 | `unload` at the Window | `dispatch_unload_events` | ✗ (salvageable: §4) | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | steps to fire beforeunload 4 | no flag | none; pinned by T3 | ✗ (6 is not touched) | no |

**Breadth**: K=2, M=8. One PR.

### §3.1 User-input touch audit

- A page's listeners now get the Document they already have as `document`. No new object reaches a page.
- `dispatchEvent` takes an Event that a page made or kept. It has no way to set the flag: the record it dispatches is built from the event's own slots, which do not hold one.
- Next to the change: `get_the_parent` stops a `load` at its Document by the event's type. The flag does not change the type or the path.

## §4. Known differences

1. `pageshow` and `pagehide` are not fired (`#11-pageshow-never-fired`). When T lands, the acceptance of that slot gains "`event.target` is the Document".
2. A UA dispatch makes one Event object for each listener and does not clear its `currentTarget`, `eventPhase` and path afterwards (`#11-ua-dispatch-event-object-per-listener`). The cells here compare no Event with another and read only `target` afterwards.
3. `unload` is fired without a look at *salvageable state*: elidex keeps no unloaded document, so the state is always false.
4. `beforeunload` is a plain `Event` (`#11-beforeunload-event-object-and-prompt`). The trigger of that slot, "the next PR that changes `dispatch_unload_events`", is met by T. Its parts (a) to (c) are not done here: they concern the type of the `beforeunload` event, its `returnValue` and the conditions of the prompt, and T changes only the target of `unload`. T does the lifecycle half of part (d), the "§7.1.8" comment.
5. Most documents end without `unload` (HTML §7.5.9, *unload* a Document; `#11-unload-fired-by-callers-not-at-commit`). `dispatch_unload_events` has five production calls: `Shutdown`, `Navigate`, `Reload` and `chrome_traverse` in `content/message_dispatch.rs`, and `unload_iframe_handle`. No call is made
   - when the page navigates itself: a link (`link_nav.rs`), a form (`execute_submission` in `form_input.rs`), `location` (`handle_navigation` in `drain_host.rs`) and `history.back()` (`apply_traversal_delta`) go to `handle_navigate`, which tears the old document down;
   - when a frame thread leaves its loop on `BrowserToIframe::Shutdown` or replaces its document (`BrowserToIframe::Navigate` has no production sender now: `#11-oop-iframe-navigate-completeness`);
   - when app mode replaces its document.

   T gives the flag to the `unload` that is fired and adds no firing site.
6. A trusted Event that a script dispatches again stays trusted (`#11-dispatchevent-does-not-reset-istrusted`, the DOM lane). T5 does not read `isTrusted`.

## §5. The parallel change to dispatch

Branch `dom-event-after` (not committed when read on 2026-12-25, base `7e3365c5c`) makes one Event for a whole UA dispatch and computes the final targets.

| Function | `dom-event-after` | T |
|---|---|---|
| `script_dispatch_event_core` | wraps `run_phases`, rewrites the cleanup | deletes `original_target` and the driver's `saved_target` |
| `dispatch_script_event` | path and final targets together, new cleanup | deletes `saved` in the `NodeState` literal |
| `checkpoint` of `ShellDriver` (`phases.rs`) | reads the flags back after the microtasks | not touched; T changes the struct and `enter` in the same file |
| `enter` of `VmDriver` | the relatedTarget call | the `apply` call, one line above |
| `DispatchEvent` | the doc of `composed_path` | the fields around it |
| `apply` of `EventPathItem`, `build_propagation_path` | adds `final_targets` between the two | changes both |
| `tests_event_path_window.rs` | changes and adds tests | adds T6 |

The two agree in meaning. `final_targets` reads the target from the path item, so it gives the Document for `load` and `unload` with no extra code, and T5 then tests it. Its test for a shadow root is false for a Window.
**Order**: whoever opens the PR first goes first. The behaviour of T does not depend on the order; the text of its diff does. If the other PR is first, T is based on it, the cites of this memo are refreshed, and known difference 2 is dropped.

## §6. Cells

Shell cells go to `crates/shell/elidex-shell/src/content_event_path_window_tests.rs` (150 lines), session cells to `crates/script/elidex-script-session/src/event_dispatch/tests_get_the_parent.rs` (155), T6 to `crates/script/elidex-js/src/vm/tests/tests_event_path_window.rs` (464). No file that T touches is over 1000 lines (`wc -l`; the largest is `event_target_dispatch.rs`, 759), so no split is needed. "new": the input cannot be written on main.

| Cell | Input | Expected | Main | Kills |
|---|---|---|---|---|
| T1 (W30) | a page with a capture and a bubble `load` listener at the Window | in both: `target === document`, `currentTarget === window`, `this === window`, `eventPhase` 2, `composedPath()` is `[window]`; capture runs first | red (`target`) | the flag not set for `load`; the flag ignored; the Document used as invocation target; `at_target` computed as "target is the invocation target" |
| T2 | `window.onload` | `event.target === document`, `this === window` | red | a handler path with a target of its own |
| T3 | listeners for `beforeunload` and `unload`, then `dispatch_unload_events` | `beforeunload`: `target === window`. `unload`: `target === document`. `currentTarget === window` in both | guard; red | the flag set on `beforeunload`; the flag not set on `unload` |
| T4 | T1's `target` test in an in-process `srcdoc` frame; the parent has a listener too | in each document `target === document` | red | none: it guards the way of a frame to the firing site |
| T5 | a `load` listener keeps the event; a later script reads `kept.target`, then calls `window.dispatchEvent(kept)` with a new listener | first `document`; then `target === window` and `composedPath()[0] === window` in the listener, and `kept.target === window` afterwards | red; guard | not in the mutant run: a guard for §5, whose cleanup writes the final target into the Event |
| T6 | `window.dispatchEvent(new Event('load'))` | `target === window` | guard | the flag set in `dispatch_script_event`; an override derived from the type `load` |
| T7 | `build_propagation_path` with the flag, the target `a.window`, `active` `Some(a)` | one item: invocation the Window, `at_target`, target the Document, no relatedTarget | new | the flag ignored; the override in `invocation` |
| T8 | `script_dispatch_event_core` with `RecordingEngine`, the flag, `active` `Some(a)`, a capture and a bubble listener | two calls: current target the Window, `AtTarget`, target the Document, path `[window]`. Afterwards `event.target` is the Window | new | no restore, or a restore to the override |
| T9 | the flag on an `unload`, `active` `Some(a)`: (a) the target is `a.document`, the state of §2 before the first bind; (b) the target is an element of that document; (c) the target is `a.window` and `active` is `None` | (a) two items, the Window and the Document; every target is the Document; only the Document has `at_target`. (b) the target of every item is the element. (c) one item, its target the Window | new | (b): the flag applied when the target is not the active Window. (c): `active` unwrapped when the flag is set |

T2 has no `<body onload>` case: that handler is installed on the `body` element, not on the Window, so no `load` reaches it (`#11-event-handler-target-determination`, facet 4). The slot's cell for it reads `event.target === document`.

A frame thread has no cell of its own: it runs the same `run_initial_scripts`, and what differs is only the thread.
If F lands first, T4 calls F's `settle_frame_loads` after the rescan, as F does for `child_click_only_reaches_the_child_window`. If T lands first, F adds that line. Either way it is one line of a test.

The existing retargeting tests (`event_dispatch/tests.rs`, `tests_event_path_window.rs`) are the guard for the deletion of `original_target`.

**Speed.** The bench has no row for a dispatch: its groups measure `create_event_object`. `event_dispatch/walk` (NEW) dispatches `click` at an element 32 levels deep: by the shell's path with no listener, by the shell's path with one listener at the target, and by `dispatchEvent` with one listener. It builds its events with the constructors of `DispatchEvent`, not with `make_event` of `vm/test_helpers.rs`: that one presets `current_target`, which a dispatch expects to be `None`. Commit 1 holds only the bench, so it is main for this purpose. Head against commit 1, medians, runs alternated on one machine: at most 1.05 in each of the three.

## §7. Commits

1. `bench(js)`: the group `event_dispatch/walk`. No product code.
2. `refactor(session)`: delete `original_target`, `saved_target` and `saved`; the assertion of `get_the_parent`. No change of behaviour; all tests stay as they are.
3. `fix(dispatch)`: the flag, step 2, `load` and `unload`, the cites; T1 to T9. In the umbrella: the "Order:" line of §6 (T may land before F, approved), row T of §6 and cell W30 (`unload` too), and a row in §3 for HTML §7.5.9, *unload* a Document, step 12. Branch `frame-load-turns` edits row F, next to row T: whichever lands second resolves that conflict.

## §8. Checks

- `cargo test -p elidex-script-session --all-features`, the same for `elidex-js` and `elidex-shell`; `mise run check-default`, `mise run lint`, `mise run trip-wires`, `mise run doc`.
- After commit 2, `/usr/bin/grep -rn 'original_target' crates` finds only the test name `closed_worker_dispatch_keeps_original_target_and_receiver`.
- After commit 3, `git grep -n 'legacy_target_override = true' -- crates ':!*test*'` finds two lines, both in `lifecycle.rs`.
- Each mutant of §6 is applied once on the final head, and the cell it names fails.
- The speed row, on the final head.
