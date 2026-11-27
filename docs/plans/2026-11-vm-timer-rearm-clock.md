# Timer re-arm clock — PR-2 (per-PR plan, cadence umbrella §5)

**Status**: Rev 1, for `/elidex-plan-review` as a slice under the umbrella. Not ratified. Lane: VM P4. Slot:
`#11-vm-timer-interval-cadence-restart` (owner VM P4); this PR closes it (umbrella §6). It lands after PR-1
(`docs/plans/2026-11-vm-timer-rearm-termination.md`; umbrella §5).

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 2.1). It holds the defect (§0), the
edge-matrix (§2), decision D-1 and its rejected options (§4), the order (§5), the shared helper and determinism rule
(§5.1), the landing obligations (§6) and the dates (§7). This memo carries D-1's mechanism and does not restate those.

**Invariants touched** (umbrella §2): (a) rooting (the read happens while the entry is in `current_timer`), (b)
cancellation (the read precedes the re-check), (d) clock, (e) test expectations; pairs a×d, a×e (the #681 cell's
second drain), b×d, d×e. c×d is not changed: termination stays structural (PR-1), whatever the time.

**Base**: written at `01426656`; the PR's base is `origin/main` after PR-1 landed. `natives_timer.rs` lines below are
at `01426656`; PR-1's sites are named by what they are (the pending-list push, the module doc). The implementation
re-reads every anchor at its own base.

## §1. Scope

**In** (all in `vm/natives_timer.rs` unless named):

1. **Clock read**: `let rearm_start = Instant::now();` immediately after `let fire_result = self.fire_current_timer();`
   (`:421`), before the `eprintln!` / `results.push` and before `drain_timer_fire_checkpoint` (`:428`), on both
   outcomes of the call. The entry stays in `current_timer` (#681, PM 981); only the clock is read early.
2. **Deadline**: the pending-list push (PR-1) uses `rearm_start + repeat` instead of `entry.deadline + repeat`.
3. **Doc / comment rewrites** (cite strings in §2): `TimerEntry`'s `repeat` field doc (`:27-28`, "re-queued with
   `deadline + d`"); the time phrase of `drain_timers`' doc; PR-1's deviation sentence in the re-arm comment, replaced
   by the spec statement.
4. **Cells**: the cadence cell (new), the #681 cell's second drain (§4).

**Out** (here): termination and its cells (PR-1); everything the umbrella's §1 lists as Out.

## §2. Cite strings per new or rewritten site (R1 A4-3)

| Site | Cite it carries |
|---|---|
| the `rearm_start` read (NEW) | "HTML §8.7 timer initialization steps, step 9.11 re-runs the steps; run steps after a timeout, step 2 takes startTime as the current high resolution time" — read after step 9.7's handler call and before the post-task microtask checkpoint ("HTML §8.1.7.3 processing model, step 2.8"), not at the decision site after it. The clock is the VM's one monotonic `Instant` (umbrella §2 (d)); the entry stays in `current_timer` until the decision (PM 981) |
| `TimerEntry`'s `repeat` field doc (`:27-28`) | the next deadline is the time the callback returned plus `d` (run steps after a timeout, step 2); no cadence claim of its own |
| the re-arm comment (`:430-443`, as PR-1 left it) | drops PR-1's deviation sentence; keeps PR-1's cites (9.9–9.12, step 4.3) and points to the `rearm_start` read for the time |
| `drain_timers` doc (`:311-312`, as PR-1 left it) | the time phrase only: "re-armed at the callback's return time plus the interval"; no new cite |

Step numbers read with `webref body html timer-initialisation-steps`, `webref body html run-steps-after-a-timeout`
and `webref body html event-loop-processing-model`.

## §3. Spec coverage map

The umbrella's §3 rows this PR touches (labels and anchors as there).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.7 | handler is a Function; returns or throws ("report") | `fire_current_timer` (unchanged); `rearm_start` read after it on both outcomes | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | the pending-list push (PR-1) with deadline `rearm_start + repeat` | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 2 | startTime = current high resolution time | `rearm_start = Instant::now()` | ✓ | yes (callback duration) |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | ordering among same-orderingIdentifier invocations | the umbrella's §3 row; the new time does not change its reachability (it rests on the pending wait and the floor, not on the time) | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | `drain_timer_fire_checkpoint` (unchanged) runs after the read and before the decision | ✓ | yes |

**Breadth**: K=1 spec, M=5 rows. **Split decision**: single PR (a slice under the umbrella).

### §3.1 User-input touch audit

Umbrella §3.1. The callback's duration now delays its next fire (spec); no new exposure.

## §4. Test plan

Files: `vm/tests/tests_timer.rs`, `vm/tests/tests_timer_checkpoint_gc.rs` (sizes at PR-2's base, after PR-1; §7).
The umbrella's §5.1 helper and rule apply.

Commit order: (1) the cadence cell and the #681 cell's re-derived drain against PR-2's base (red where marked),
(2) the fix, (3) the doc rewrite. Record the red assertion at commit (1) in the PR body.

### §4.1 Red cell — cadence restarts after the callback (`interval_re_arm_deadline_is_taken_after_the_callback`, NEW, `tests_timer.rs`; umbrella §2 d×e)

```js
globalThis.iv = setInterval(function () {
  queueMicrotask(() => {
    globalThis.mt = setTimeout(() => {}, 10800000);        // 3 h, first statement of the checkpoint's microtask
    for (let i = 0; i < 1000; i++) ({});                   // padding after the recorded call
  });
  for (let i = 0; i < 1000; i++) ({});                     // padding before the recorded call
  globalThis.cb = setTimeout(() => {}, 10800000);          // 3 h, last statement of the callback
}, 3600000);                                               // 1 h interval
```

Drain once at the interval's own deadline (`timer_deadline(iv)`). Let `R = 1 h`, `D = 3 h`, `d = timer_deadline(iv)`
after the drain, `c = timer_deadline(cb)`, `m = timer_deadline(mt)` (neither is due: both are `>= d_old + 2 h`).
Assert:

1. `d + D >= c + R` — `rearm_start` is not before the callback's `setTimeout` call (lower bracket).
2. `d + D <= m + R` — `rearm_start` is not after the checkpoint's `setTimeout` call (upper bracket).
3. exactly one result returned; the interval is still in `active_timer_ids`.

Both brackets follow from `Instant` monotonicity under D-1 (non-strict, so equal readings pass). **Red at PR-2's base**
on (2): the base (PR-1) gives `d = d_old + R`, so (2) holds only if the base drain ran 1 h after scheduling; it fails
whenever the test takes less than 1 h. That 1 h figure is a property of the base run, not of an assertion under the
fix. The padding sits on the mutants' side of each bracket (before the callback's recorded call, after the
microtask's), so it separates M4 / M5 from the fix without entering any assertion (§5).

### §4.2 #681's cell (umbrella §2 a×e)

`interval_callback_and_args_survive_per_fire_checkpoint_gc` keeps its first drain (`first`, the entry's own
deadline) and its assertions. Its second drain becomes `drain_timers(timer_deadline(id))`, read after the first drain:
under D-1 the re-armed deadline is `rearm_start + 10 ms`, and `first + 10 ms` reaches it only if the first fire's
callback returned within 10 ms of scheduling — a wall-clock dependency. It must stay red on #681's mutant (take the
entry before the checkpoint): re-run M8.

### §4.3 Cells whose expectation the new time could change

The PR-1 cells read each deadline from the queue after the previous drain (PR-1 §4.2, §4.3), so their counts and
prefixes do not depend on the re-arm time; they run unchanged. The GC cell's prefix assertion already covers equal
re-arm readings of A and B (PR-1 §4.3; umbrella §2 (e)). Only the #681 cell's second drain hard-codes a re-armed
deadline (§4.2): `git grep -n 'Duration::from_millis' -- crates/script/elidex-js/src/vm/tests/tests_timer_checkpoint_gc.rs`
at `01426656` → `:72` only.

## §5. Mutation checks (umbrella §5.1 rule)

| # | Mutant | Expected kill |
|---|---|---|
| M2 | deadline `entry.deadline + repeat` (PR-2's base) | §4.1 (2) |
| M3 | deadline `now + repeat` (the drain argument) | §4.1 (2) (`now = d_old`, after the checkpoint's recorded call by about 1 h) |
| M4 | read `rearm_start` before `fire_current_timer` | §4.1 (1) |
| M5 | read `rearm_start` after the checkpoint (umbrella D-1 (A′)) | §4.1 (2) |
| M8 | #681's mutant (take the entry from `current_timer` before the checkpoint) | §4.2 cell |

M4 and M5 are killed only by a strict `Instant` difference across the padding; the fix passes either way, because the
brackets are non-strict. **Survivor rule** (R1 A3-4): a surviving M4 or M5 means the cell does not separate the
placements it claims to — fix the cell (enlarge the padding on that mutant's side), re-run, and record both runs; a
survivor is never accepted as a property of the clock. The same holds for any other survivor in the table.

## §6. Other suites

`cargo test -p elidex-js --all-features` (no other test schedules an interval; PR-1 §6). Before push:
`cargo fmt --all`, `mise run ci`, `/pre-push`.

## §7. 1000-line verdicts (after PR-1 = PR-1 §7's estimates; after = estimate)

| File | Before (after PR-1) | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | ~520 (496 at `01426656`) | ~525 | under 1000 |
| `vm/tests/tests_timer.rs` | ~370 (287 at `01426656`) | ~420 | under 1000 |
| `vm/tests/tests_timer_checkpoint_gc.rs` | ~125 (78 at `01426656`) | ~127 | under 1000 |

The implementation re-measures at its base.

## §8. Acceptance

- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 0 hits (umbrella §8; 1 hit at PR-2's base).
- `git grep -n rearm_start -- crates/script/elidex-js/src` lists the one read (between `fire_current_timer` and
  `drain_timer_fire_checkpoint` in `drain_timers`) and the pending-list push.
- §4 cells green; the red record and the §5 table in the PR body.
- At landing: umbrella §6's PR-2 item (close the slot).
