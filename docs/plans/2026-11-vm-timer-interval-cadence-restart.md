# Timer interval cadence restart — per-PR plan memo (`#11-vm-timer-interval-cadence-restart`)

**Status**: Rev 1, draft for `/elidex-plan-review` (11-24). Not ratified. Lane: VM P4. Slot owner: VM P4
(registered PM 984; design frame PM 987). Edge-dense (§2: five coupled invariants), so plan-review is mandatory; this
is a narrowly scoped single PR, not an umbrella (it changes one loop and its root, §1).

## §0. Context

**Base**: `origin/main` at **`eeef06c6`** (#681, 11-23). Every `file:line` below is at `eeef06c6`. Paths are under
`crates/script/elidex-js/src/` unless absolute.

**The defect.** `VmInner::drain_timers` (`vm/natives_timer.rs:331-466`) re-arms an interval at
`entry.deadline + repeat` (`:448-454`). HTML's timer initialization steps run the handler at step 9.7 and, if repeat
is true, re-run the steps at step 9.11 (`webref body html timer-initialisation-steps`); the re-run's step 13 calls run
steps after a timeout, whose step 2 takes "startTime" as the current high resolution time
(`webref body html run-steps-after-a-timeout`). So the next fire is due `timeout` after the callback ends. elidex
anchors on the previous deadline instead: `setInterval(f, 10)` with `f` taking 8 ms is due 2 ms after `f` ends, and
a late drain fires an interval several times back to back (catch-up). The re-arm comment (`:441-443`) calls this
cadence a design choice. It is a deviation.

### §0.1 Premises re-verified (brief claims, checked at `eeef06c6`)

| # | Claim | Result |
|---|---|---|
| P1 | re-arm at `entry.deadline + repeat` | ✓ `vm/natives_timer.rs:450` |
| P2 | spec: step 9.11 re-runs; run steps after a timeout step 2 takes startTime after the callback | ✓ (webref, both bodies). Nuance: 9.11 runs **inside** the task, so before the post-task microtask checkpoint (`webref body html event-loop-processing-model`, step 2.8). elidex re-arms after the checkpoint (PM 981). D-1 places the clock read accordingly |
| P3 | termination today = monotone `deadline + repeat` + the 4 ms floor | ✓ `MIN_INTERVAL_REPEAT_MS` doc `:63-69`, `schedule_timer` comment `:144-149` |
| P4 | three `tests_timer.rs` cells pin catch-up | ✓ `set_interval_re_arms_after_each_fire` `:178-194` (3 then 7 fires in one drain each), `set_interval_zero_delay_does_not_infinite_loop` `:196-224` (bounded count, `<= 10`), `clear_interval_stops_repetition` `:226-241` (two fires in one 100 ms drain) |
| P5 | #681 invariant: entry in `current_timer` through the checkpoint; both install sites `debug_assert!` | ✓ install `:416-420`, take `:429`; AbortSignal path assert `:379-383` |
| P6 | #681 cell drains at the entry's own deadline, then `+ 10 ms` | ✓ `vm/tests/tests_timer_checkpoint_gc.rs:55-72`. Under D-1 the second drain becomes wall-clock dependent (§5.4): re-derived |
| P7 | `schedule_timer` uses `Instant::now()` for the initial deadline | ✓ `:161`. Also `AbortSignal.timeout` (`vm/host/abort_statics.rs:84`), a third site of the same clock |
| P8 | `// Readers:` census comment | ✓ `:258-266` (unchanged by this PR, §1) |

### §0.2 Premise errors and drift found

- `MIN_INTERVAL_REPEAT_MS`'s doc (`:63`) says "WHATWG §8.7 step 11 approximation". The 4 ms clamp is step **6**
  (step 11 sets the task's nesting level). Fixed by this PR's doc rewrite (§1 In, item 5).
- The slot row of `#11-vm-timer-interval-cadence-restart` says "step 11" for the re-run; the step is **9.11** (a
  substep of step 9's task). Ledger wording only; reported to the PM (this PR does not edit the ledger).
- The nesting slot's Resolution condition (`memory/project_open-defer-slots.md`, row `#11-vm-timer-nesting-level-clamp`)
  already contains the termination clause ("re-arm した entry を同じ drain の中で発火させない") and the
  `MIN_INTERVAL_REPEAT_MS` doc pointer. PM 987 moves the termination clause to this PR, so §1.1 states the narrowed
  split for the PM to apply at landing.

### §0.3 Revisions

| Rev | Change | Decision |
|---|---|---|
| 1 | First draft at `eeef06c6`. | PM 987 frame |

## §1. Scope

**In** (all in `vm/natives_timer.rs` unless named):

1. **Re-arm cadence** (D-1). The deadline of a re-armed interval is `rearm_start + repeat`, where `rearm_start` is
   `Instant::now()` read immediately after `fire_current_timer` returns (step 9.11's position: after 9.7, before the
   post-task checkpoint). The entry stays in `current_timer` through the checkpoint (#681); only the clock is read
   early.
2. **Structural termination** (D-2). A new rooted list `VmInner::timer_rearm_pending: Vec<TimerEntry>` (NEW,
   `vm/mod.rs`) receives re-armed entries during the loop; after the loop it is moved into `timer_queue`. An entry
   re-armed by a drain is never fired by that drain.
3. **GC root for the list**: `GcRoots::timer_rearm_pending` (NEW) (`vm/gc/roots.rs`, beside `timer_queue` `:81-85`),
   marked by the existing `mark_timer_entry` closure (`:425-436`); one line in the `GcRoots` literal
   (`vm/gc/collect.rs:1106-1107`).
4. The three catch-up cells re-derived, the #681 cell's second drain re-derived, new cells (§5).
5. **Doc/comment rewrite** of every statement of the old cadence or of the clamp as termination:
   `TimerEntry`'s `repeat` field (`:27-28`), `MIN_INTERVAL_REPEAT_MS` (`:63-69`: step 6 approximation owned by
   `#11-vm-timer-nesting-level-clamp`, replacing the unregistered "phase 4 primitive-wrapper polish" deferral; not a
   termination mechanism), `schedule_timer`'s interval comment (`:144-149`), `cancel_timer`'s
   authoritative-set comment (`:217-220`, adds the pending list), `drain_timers`' doc (`:311-312`), the re-arm comment
   (`:430-443`), the `active_timer_ids` field doc (`vm/mod.rs:2639-2647`).

**Out**:

- **Nesting level** (steps 4 / 6 / 10 / 11): no `TimerEntry` nesting field, `MIN_INTERVAL_REPEAT_MS`'s value and the
  unconditional interval floor unchanged — `#11-vm-timer-nesting-level-clamp` (§1.1).
- **`#11-vm-timer-oneshot-self-clear-cancelled-leak`**: the one-shot branch (`:456-460`) is adjacent and not edited.
- **Timers created during a drain** (a callback's `setTimeout(g, 0)`) still fire in the same drain when due — they are
  new entries, not re-arms, and PM 987 scopes the structural guarantee to re-arms. Their termination rests, as today,
  on the monotonic clock passing the drain's `now` (each new deadline is `Instant::now() + delay`). Reported as an
  observation; no slot proposed here.
- **Injected clock** (D-1 rejects it). `AbortSignal.timeout`'s path (`:362-402`): unchanged. Id reuse (steps 9.3 /
  9.10's uniqueHandle): unchanged.
- **`VmInner` sub-struct** (a `TimerState` grouping): deferred in `memory/vm-inner-substruct-deferral.md` (§6).

### §1.1 Split against the related slots (the PM narrows the ledger at landing; this memo edits no ledger)

| Slot / work | Owns after this PR |
|---|---|
| this slot | cadence (step 9.11 + run steps after a timeout step 2); drain termination for re-arms (structural, D-2); the `MIN_INTERVAL_REPEAT_MS` doc pointer |
| `#11-vm-timer-nesting-level-clamp` (narrowed) | the timer nesting level as entry state and steps 4 / 6 / 10 / 11, for setTimeout and setInterval alike: (a) setTimeout's missing clamp, (b) setInterval's unconditional floor from the first re-arm. Its Resolution's termination clause and doc-pointer clause are discharged here. Its cross-reference (keep #681's invariant and `tests_timer_checkpoint_gc`) now also covers this PR's pending-list root (§2 a×c) |
| `#11-vm-timer-oneshot-self-clear-cancelled-leak` | unchanged; separate PR |
| L3 brand-check PR-1b (timer surface engine-only, PM 616) | same files (`natives_timer.rs`, `tests_timer.rs`, `tests_timer_checkpoint_gc.rs`). This PR adds **no** new `cfg` gate and **no** new reader of a gated item: the new code sits inside the already-gated `impl VmInner` block (`:267`), the new field is ungated like `current_timer` (`vm/mod.rs:2637`), and the new cells live in the two test files the `// Readers:` comment already names. So the census comment is unchanged and PR-1b's gate collapse is unaffected; whichever lands later rebases (textual only) |

## §2. Coupled invariants (edge-dense enumeration)

- **(a) Rooting** — every `TimerEntry` whose callback / args may be used later is reachable from a GC root at every
  allocation: `timer_queue`, `current_timer` (#681: from install through the checkpoint to the decision), and now
  `timer_rearm_pending`.
- **(b) Cancellation** — `active_timer_ids` is the authoritative live set over `timer_queue` ∪ `current_timer` ∪
  `timer_rearm_pending`; a cancel during the callback (spec 9.9) or its checkpoint (spec: the next task's 9.2–9.3) is
  honoured by the one folded re-check at the decision point; a cancel of an entry already re-armed is honoured at
  the next drain's pop (`:348-361`).
- **(c) Termination** — one drain fires each interval at most once: re-arms go to the pending list, the loop pops only
  `timer_queue`, the list is moved into the heap after the loop.
- **(d) Clock** — one monotonic clock (`Instant`) for initial deadlines (`schedule_timer`, `AbortSignal.timeout`),
  re-armed deadlines, and `performance.now()`'s origin (`VmInner::start_instant`, `vm/mod.rs:2651-2660`).
- **(e) Test expectations** — every timer assertion is deterministic: deadlines are read from `timer_queue`, wall time
  only appears as monotonic brackets (`Instant` ordering), never as an elapsed-time bound.

Intersections:

| Pair | Intersection |
|---|---|
| a × b | the decision takes the entry out of `current_timer` and immediately either drops it (cancelled) or pushes it to the pending list; no JS runs and nothing allocates between the take and the push |
| a × c | the pending list holds callbacks while **later** fires of the same drain run JS and may collect, so it must be a GC root (`GcRoots::timer_rearm_pending` (NEW)); a local `Vec` would be a #681-class use-after-free. Guarded by the cell in §5.3 |
| a × d | the clock read is a plain `Instant` taken while the entry is still in `current_timer`; it does not move the entry (PM 981's order is kept) |
| a × e | #681's cell keeps its first drain (entry's own deadline) and reads the second drain's deadline from `timer_queue` instead of `first + 10 ms` |
| b × c | an entry in the pending list cancelled by a later fire: `cancel_timer` finds the id in `active_timer_ids`, moves it to `cancelled_timers`; the entry is pushed to the heap after the loop and skipped at the next pop — the existing lazy-cancel path, no new branch |
| b × d | the clock is read before the re-check even if the callback cancels itself; the value is then unused (no observable effect) |
| b × e | the re-derived `clear_interval_stops_repetition` drains once per fire and asserts that after the clearing fire no entry with the id is in `timer_queue` and the id is in neither set |
| c × d | termination does not depend on the clock: a re-armed deadline `<= now` (the test's `now` ahead of real time, or `repeat = 0` if the nesting slot later lifts the floor) waits in the pending list and fires at the next drain |
| c × e | the re-derived interval cells assert exactly one fire per drain per interval, with the drain's `now` well past the re-armed deadline (red at base) |
| d × e | the cadence cell (§5.1) brackets `rearm_start` between two deadlines `schedule_timer` itself recorded, so its assertions follow from `Instant`'s monotonicity alone |

Also: **`next_timer_deadline`** (`:285-291`) reads only `timer_queue`. The pending list is empty whenever control is
outside `drain_timers` (moved at the loop's end; `debug_assert!` empty at entry, beside the `current_timer` asserts'
non-re-entrancy statement), and the host cannot call the `&self` method during the `&mut self` drain. So the host's
next-wake hint sees every re-armed entry, with no change to that function.

## §3. Spec coverage map

Generated with `.claude/tools/webref coverage-map html 8.7 html 8.1.7.3` (both verified; anchors
`#timer-initialisation-steps`, `#run-steps-after-a-timeout`, `#event-loop-processing-model`). Steps as webref prints
them.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.7 | handler is a Function; returns or throws ("report") | `fire_current_timer` (unchanged); `rearm_start` read after it on both outcomes | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.8 | handler is a string | not supported (`schedule_timer` throws, `:112-120`); unchanged | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.9–9.10 | id cleared during the handler | folded re-check at the decision (`:445`) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.2–9.3 (next task) | id cleared during the post-task checkpoint, or by a later fire of the same drain after the re-arm | the same folded re-check; for an entry in the pending list, the pop-time skip (`:348-361`) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | push to `timer_rearm_pending` (NEW) with `rearm_start + repeat`; id kept in `active_timer_ids` | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.12 | repeat false → remove the id | one-shot branch (`:456-460`), not edited | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 5–6 | timeout < 0 → 0; nestingLevel > 5 and timeout < 4 → 4 | not touched: `clamp_delay_to_duration`, `MIN_INTERVAL_REPEAT_MS` (doc only) — nesting slot | ✗ (out, §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 2 | startTime = current high resolution time | `rearm_start = Instant::now()` (D-1) | ✓ | yes (callback duration) |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.3 | optional further implementation-defined wait | a due re-arm waits for the next drain (D-2); lateness only, never earliness | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | `drain_timer_fire_checkpoint` (unchanged); runs after `rearm_start` is read and before the decision | ✓ | yes |

**Breadth**: K=1 spec, M=10 rows. **Split decision**: single PR (K<4, M<20).

### §3.1 User-input touch audit

- `setInterval(callback, delay, ...args)`: callback, its duration, `delay` and args are page-controlled. New exposure:
  none — the re-armed deadline is later than or equal to base's whenever the drain is on time, and catch-up bursts
  disappear (one fire per drain), so a page can no longer make one drain run `window / repeat` callbacks.
- Adjacent pre-existing: timers created during a drain (§1 Out) can still chain inside one drain until the clock
  passes `now`; exposure unchanged.

## §4. Design decisions

### D-1 Clock: `Instant::now()` read right after the callback

Options: (A) `Instant::now()` at the step-9.11 position (after `fire_current_timer`, before the checkpoint);
(A′) `Instant::now()` at the decision point, after the checkpoint; (B) the drain's `now` argument; (C) an injected VM
clock.

- **(A) chosen.** Spec: run steps after a timeout step 2 reads the time inside the re-run, which step 9.11 performs
  after the handler and before the event loop's step 2.8 checkpoint. One issue one way: the same `Instant::now()` as
  the initial deadline (`:161`) and `AbortSignal.timeout` (`abort_statics.rs:84`), and the same clock as
  `start_instant`. No new abstraction (設計優先). It does not re-arm before the checkpoint (PM 981): only the read
  moves; the entry stays in `current_timer` until the decision.
- **(A′)** is also conforming (the extra checkpoint time is a step 4.3 lateness), and is the reading of "current time
  at the re-arm point" if the PM meant elidex's decision site rather than step 9.11. Rejected because it adds the
  checkpoint's duration to every period, which the spec does not; flipping to A′ is one line (§5.5 M5 shows the cell
  distinguishes them).
- **(B) rejected.** The drain's `now` is taken before every callback of the drain (spec: after this one), and in
  tests it is a synthetic future instant, so re-armed deadlines would mix two clocks (`schedule_timer` real, re-arm
  synthetic) — two ways for one quantity.
- **(C) rejected.** It would replace three `Instant::now()` sites and `start_instant`'s consumers to serve tests
  that are already deterministic without it (§5). An abstraction for a need that does not exist.

Determinism (PM acceptance): no assertion reads elapsed wall time. Cells read deadlines from `timer_queue` by id and
compare them with deadlines `schedule_timer` recorded inside the callback and inside its checkpoint. Comparisons add
durations on both sides (`a + D >= b + R`), never subtract from an `Instant` (an `Instant - 3 h` can underflow on a
recently booted host).

### D-2 Termination: rooted pending list, moved after the loop

- Where: `timer_rearm_pending: Vec<TimerEntry>` (NEW) on `VmInner`, next to `current_timer`; ungated like it.
- Loop: unchanged pop condition (`timer_queue` head `<= now`). At the decision: cancelled → drop + remove from
  `active_timer_ids` (as now); else push `TimerEntry { deadline: rearm_start + repeat, .. }` to the pending list.
- After the loop: `let rearmed = std::mem::take(&mut self.timer_rearm_pending); self.timer_queue.extend(rearmed);`
  — no JS or allocation between take and extend.
- An entry whose re-armed deadline is already `<= now` stays pending; the next drain fires it if due then. In the
  shell (`now = Instant::now()` at the call, `engine.rs:344`, `worker_thread.rs:227`, `sw_thread.rs:475`) a re-armed
  deadline with `repeat > 0` is after `now` anyway; the guarantee is structural, not clock-dependent.
- Rejected: a local `Vec` (unrooted, §2 a×c); a per-entry generation stamp in the heap (the head may be a fresh
  re-arm with older ready entries behind it, so the loop would have to pop and set aside — the same list); snapshotting
  all ready entries at drain start (also changes when timers created during the drain fire — out of scope).
- **`setInterval(fn, 0)`**: one fire per drain regardless of the floor. **`MIN_INTERVAL_REPEAT_MS` stays** as the
  step-6 approximation (value and use unchanged); its doc drops the termination claim and points to
  `#11-vm-timer-nesting-level-clamp`, which owns its semantics (and may remove the unconditional floor without
  reintroducing a hang — §5.5 M7 pins that).

## §5. Test plan

Files: `vm/tests/tests_timer.rs` (287 lines), `vm/tests/tests_timer_checkpoint_gc.rs` (78). Helper
`timer_deadline(vm, id) -> Option<Instant>` (NEW, `pub(super)` in `tests_timer.rs`, used by both files): the deadline
of the `timer_queue` entry with that id. Ids come from `setInterval` / `setTimeout` return values stored in globals.

Commit order: (1) red cells + re-derived cells against the base drain (red where marked), (2) the fix, (3) doc
rewrite. Record each red cell's failing assertion at commit (1) in the PR body.

### §5.1 Red cell — cadence restarts after the callback (`interval_re_arm_deadline_is_taken_after_the_callback`, NEW)

```js
globalThis.iv = setInterval(function () {
  globalThis.cb = setTimeout(() => {}, 10800000);          // 3 h, recorded during the callback
  queueMicrotask(() => { globalThis.mt = setTimeout(() => {}, 10800000); }); // during the checkpoint
}, 3600000);                                              // 1 h interval
```

Drain once at the interval's own deadline (`timer_deadline(iv)`). Let `R = 1 h`, `D = 3 h`, `d = timer_deadline(iv)`
after the drain, `c = timer_deadline(cb)`, `m = timer_deadline(mt)` (neither is due: both are `>= d_old + 2 h`).
Assert:

1. `d + D >= c + R` — `rearm_start` is not before the callback's `setTimeout` call (lower bracket).
2. `d + D <= m + R` — `rearm_start` is not after the checkpoint's `setTimeout` call (upper bracket).
3. exactly one result returned, interval still in `active_timer_ids`.

Both brackets follow from `Instant` monotonicity under D-1. **Red at base** on (2): base gives `d = d_old + R`,
i.e. (2) needs the base drain to run 1 h after scheduling; it fails whenever the test takes < 1 h. That 1 h figure is
a property of the base run, not of an assertion under the fix.

### §5.2 Re-derived cells (one fire per drain per interval)

- `set_interval_re_arms_after_each_fire`: `setInterval(f, 10)`; three times: `drain_timers(timer_deadline(id) + 35 ms)`
  → count 1, 2, 3; the entry is back in `timer_queue` after each. Red at base (4 fires in the first drain).
- `set_interval_zero_delay_drains_finitely` (renamed from `..._does_not_infinite_loop`): `setInterval(f, 0)`; three
  drains at `timer_deadline(id) + 1 s` → each returns one result, count 1, 2, 3. Termination cell: no reliance on the
  4 ms floor (M7). Red at base (~250 fires in the first drain).
- `clear_interval_stops_repetition`: callback clears itself at `count >= 2`; drains at `timer_deadline(id) + 100 ms`
  → count 1, then 2; after the second, `timer_deadline(id)` is `None`, the id is in neither `active_timer_ids` nor
  `cancelled_timers`; a third drain at `Instant::now() + 1 s` leaves count 2. Red at base (2 fires in one drain).

### §5.3 GC and cancellation of a pending re-arm (green at base; guard the new list)

- `rearmed_interval_survives_gc_in_a_later_fire_of_the_same_drain` (NEW, `tests_timer_checkpoint_gc.rs`): intervals
  A then B (10 ms; callbacks and a `{ tag }` arg created inline, so only the timer holds them). Drain at
  `max(deadline A, deadline B)`: A fires (re-armed → pending), B's callback queues `mfn` and, as its last statement,
  calls `__armGc()` (as the #681 cell), so the collection lands inside B's checkpoint while A's entry is only in the
  pending list. Assert the flag was consumed; drain at `timer_deadline(A)`; assert `seen` is `A,B,A`. Red under M6.
- `clear_interval_of_a_pending_re_arm_is_honoured` (NEW, `tests_timer.rs`): A and B due in the same drain; B's
  callback calls `clearInterval(A)`. After the drain A is not in `active_timer_ids`; a drain at `timer_deadline(A)`
  does not fire A and leaves no A entry and no A in `cancelled_timers`.

### §5.4 #681's cell

`interval_callback_and_args_survive_per_fire_checkpoint_gc` keeps its first drain (`first`, the entry's own
deadline) and its assertions. Its second drain becomes `drain_timers(timer_deadline(id))` (read after the first
drain): under D-1 the re-armed deadline is `rearm_start + 10 ms`, and `first + 10 ms` reaches it only if the first
fire ended within 10 ms of scheduling — a wall-clock dependency (the cell forces a full collection). The module doc's
"the re-armed deadline (`+ 10 ms`) is never due in the first drain" becomes "an entry re-armed by a drain is not fired
by that drain" (D-2). It must stay red on #681's mutant (take the entry before the checkpoint): re-run that mutant.

### §5.5 Mutation checks (each run locally once, result in the PR body; ≤ 2 parallel cargo runs)

| # | Mutant | Expected kill |
|---|---|---|
| M1 | push the re-arm straight into `timer_queue` (no pending list) | §5.2 first two cells (count > 1 per drain) |
| M2 | deadline `entry.deadline + repeat` (base) | §5.1 (2), §5.2 |
| M3 | deadline `now + repeat` (drain argument) | §5.1 (2) |
| M4 | read `rearm_start` before `fire_current_timer` | §5.1 (1) |
| M5 | read `rearm_start` after the checkpoint (A′) | §5.1 (2) |
| M6 | drop `timer_rearm_pending` from `GcRoots` | §5.3 GC cell |
| M7 | `MIN_INTERVAL_REPEAT_MS = 0` | must **survive**: §5.2 zero-delay cell still green (termination without the floor) |
| M8 | #681's mutant (take before the checkpoint) | §5.4 cell |

M4 and M5 are killed by a strict `Instant` difference across a JS call and a `setTimeout`; an equal reading would let
them survive. If one survives, re-run once and report; the cell's assertions under the fix are unaffected.

Other suites: `cargo test -p elidex-js --all-features` (covers `tests_abort_statics`, `tests_abort_dependent`,
`tests_engine_s1a`, none of which schedules an interval — `git grep -n setInterval -- crates` at `eeef06c6`: only
`tests_timer.rs` and `tests_timer_checkpoint_gc.rs` among tests). Before push: `cargo fmt --all`, `mise run ci`,
`/pre-push`.

## §6. 1000-line verdicts (`wc -l` at `eeef06c6`; after = estimate)

| File | Now | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | 496 | ~515 | under 1000 |
| `vm/tests/tests_timer.rs` | 287 | ~400 | under 1000 |
| `vm/tests/tests_timer_checkpoint_gc.rs` | 78 | ~130 | under 1000 |
| `vm/gc/roots.rs` | 582 | ~588 | under 1000 |
| `vm/gc/collect.rs` | 2064 | +1 | one field in the `GcRoots` literal (a flat field list, as `2026-11-abort-signal-any-flattening.md` §"vm/gc/collect.rs" row ruled for that file's flat blocks); no seam crossed |
| `vm/mod.rs` | 2784 | ~+6 | the `VmInner` field block is a flat declaration list; the seam is the sub-struct split recorded as deferred in `memory/vm-inner-substruct-deferral.md` (same ruling as the abort-signal memo's `vm/mod.rs` row). ⚠ That record's trigger 1 (`> ~1500` lines) has long fired; reported to the PM, not this PR's to cut |

## §7. Landing obligations and dates

- Plan-review 11-24; implementation after it (same day if the review converges). One PR, cut from `origin/main`.
- **R-JS-1 (11-28)** touches `vm/gc/mod.rs` (`mark_frame`) and `CallFrame`; this PR touches `vm/gc/roots.rs` and
  `vm/gc/collect.rs` (one `GcRoots` field each), not `vm/gc/mod.rs`. It does not block R-JS-1; if both edit
  `GcRoots`, the later one rebases (textual).
- L3 brand-check PR-1b: textual rebase only (§1.1).
- PR body: §5.1–§5.3 red/green records, §5.5 mutation table, §0.2's ledger drift, §6's substruct-trigger note.
- At landing, for the PM: close this slot; narrow `#11-vm-timer-nesting-level-clamp` per §1.1 (drop the termination
  and doc-pointer clauses from its Resolution; its (b) now reads "the unconditional floor", no longer "the termination
  substitute"); fix this slot's "step 11" → "step 9.11" wording if it is kept in the close text.

## §8. Acceptance

- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 0 hits (control: 1 hit,
  `vm/natives_timer.rs:450`, at `eeef06c6`).
- `/usr/bin/grep -n -i 'infinite\|wedge\|cannot drift\|monotonic .deadline' crates/script/elidex-js/src/vm/natives_timer.rs`
  → no statement of the clamp as termination or of the old cadence (control at `eeef06c6`: hits at `:66`, `:145`, `:442`).
- `timer_rearm_pending` is pushed only at the decision site, emptied only after the loop, and marked in `GcRoots`
  (`git grep -n timer_rearm_pending -- crates/script/elidex-js/src` lists exactly the field, its init, the `GcRoots`
  field + literal + mark, the push, the take, and the entry `debug_assert!`).
- §5 cells green; red-at-base records and the mutation table in the PR body; the `// Readers:` comment unchanged.
