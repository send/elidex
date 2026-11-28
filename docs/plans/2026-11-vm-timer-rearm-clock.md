# Timer re-arm clock — PR-2 (per-PR plan, cadence umbrella §5)

**Status**: Rev 2.0 (plan-review R2 folded, PM 1199; R2's focused re-checks folded, PM 1207; Rev 2.0: the step-4.2 fire order — the start-order `seq`, its cells and mutants — moved to PR-3, PM 1212; umbrella §0.3), for `/elidex-plan-review` as a slice under the
umbrella. Not ratified. Lane: VM P4. Slot:
`#11-vm-timer-interval-cadence-restart` (owner VM P4); the slot stays open after this PR (PR-3 closes it, umbrella
§6). It lands after PR-1 (`docs/plans/2026-11-vm-timer-rearm-termination.md`) and before PR-3
(`docs/plans/2026-11-vm-timer-fire-order.md`); umbrella §5.

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 3.0). It holds the defect (§0), the
edge-matrix (§2), decision D-1 and its rejected options (§4), the order (§5), the shared helper and determinism rule
(§5.1), the landing obligations (§6) and the dates (§7). This memo carries D-1's mechanism and does not restate those.

**Invariants touched** (umbrella §2): (a) rooting (the read happens while the entry is in `current_timer`), (b)
cancellation (the read precedes the re-check), (d) clock, (e) test expectations; pairs a×d, a×e (the #681 cell's
second drain), b×d, d×e. c×d is not changed: termination stays structural (PR-1), whatever the time.

**Fire order (f)** is not this PR's: it is an **open defect against HTML run steps after a timeout, step 4.2**, with
PR-3 as its receiver (PM 1212; umbrella §2 (f), which states the condition and the branches once). What this PR's
clock does to it, and what it leaves open, is §3's step-4.2 row; the re-arm comment names it (§2). The heap's
tie-break stays ascending `id` in this PR.

**Base**: written at `01426656`; the PR's base is `origin/main` after PR-1 landed. `natives_timer.rs` lines below are
at `01426656`; PR-1's sites are named by what they are (the pending-list push, the module doc). The implementation
re-reads every anchor at its own base.

## §1. Scope

**In** (all in `vm/natives_timer.rs`):

1. **Clock read**: `let rearm_start = Instant::now();` immediately after `let fire_result = self.fire_current_timer();`
   (`:421`), before the `eprintln!` / `results.push` and before `drain_timer_fire_checkpoint` (`:428`), on both
   outcomes of the call. The entry stays in `current_timer` (#681, PM 981); only the clock is read early.
2. **Deadline**: the pending-list push (PR-1) uses `rearm_start + repeat` instead of `entry.deadline + repeat`.
3. **Doc / comment rewrites** (cite strings in §2): `TimerEntry`'s `repeat` field doc (`:27-28`, "re-queued with
   `deadline + d`"); the time phrase of `drain_timers`' doc; PR-1's deviation sentence in the re-arm comment, replaced
   by the spec statement, and that comment's fire-order sentence, restated for this PR's tree.
4. **Cells**: the cadence cell (new) and the #681 cell's second drain (§4).

This PR adds no timer-surface site to L3 PR-1b's population (umbrella §1.1): `rearm_start` is a local inside the
already gated `impl VmInner` (`:267`).

**Out** (here): termination and its cells (PR-1); the fire order — the tie-break, the start-order `seq`, the order
stop and their cells (PR-3); everything the umbrella's §1 lists as Out.

## §2. Cite strings per new or rewritten site (R1 A4-3)

| Site | Cite it carries |
|---|---|
| the `rearm_start` read (NEW) | "HTML §8.7 timer initialization steps, step 9.11 re-runs the steps; run steps after a timeout, step 2 takes startTime as the current high resolution time" — read after step 9.7's handler call and before the post-task microtask checkpoint ("HTML §8.1.7.3 processing model, step 2.8"), not at the decision site after it. The clock is the VM's one monotonic `Instant` (umbrella §2 (d)); the entry stays in `current_timer` until the decision (PM 981) |
| `TimerEntry`'s `repeat` field doc (`:27-28`) | the next deadline is the time the callback returned plus `d` (run steps after a timeout, step 2); no cadence claim of its own |
| the re-arm comment (`:430-443`, as PR-1 left it) | drops PR-1's deviation sentence; keeps PR-1's cites (9.9–9.12, step 4.3) and points to the `rearm_start` read for the time. Its fire-order sentence stays a **defect against the spec** ("run steps after a timeout, step 4.2"), restated for this tree as umbrella §2 (f) states it (what the clock leaves open: equal deadlines, which `id` decides, and the pending wait) with its receiver, this slot's PR-3 (`docs/plans/2026-11-vm-timer-fire-order.md`) — CLAUDE.md "TODO 先送り禁止": the receiver is named where the deferral is written |
| `drain_timers` doc (`:311-312`, as PR-1 left it) | the time phrase only: "re-armed at the callback's return time plus the interval"; no new cite |

Step numbers read with `webref body html timer-initialisation-steps`, `webref body html run-steps-after-a-timeout` and
`webref body html event-loop-processing-model`.

## §3. Spec coverage map

The umbrella's §3 rows this PR touches (labels and anchors as there).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.7 | handler is a Function; returns or throws ("report") | `fire_current_timer` (unchanged); `rearm_start` read after it on both outcomes | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | the pending-list push (PR-1) with deadline `rearm_start + repeat` | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 2 | startTime = current high resolution time | `rearm_start = Instant::now()` | ✓ | yes (callback duration) |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | ordering among same-orderingIdentifier invocations (condition and branches: umbrella §2 (f)) | a pointer: the row is the umbrella's §3 row and its owner is PR-3. Not closed here — an open defect against the spec, receiver PR-3. This PR's effect, as umbrella §2 (f) states per tree: branch (ii) is reduced to the equal-deadline case (the clock gives `deadline_U ≤ deadline_R`; `Ord`, `:38-45`, still breaks a tie by `id`); branch (iii) gains an equal-deadline case against an older-`id` re-arm; branch (i), the pending wait, stays | ✗ (open; PR-3) | yes |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | `drain_timer_fire_checkpoint` (unchanged) runs after the read and before the decision | ✓ | yes |

**Breadth**: K=1 spec, M=5 rows. **Split decision**: single PR (a slice under the umbrella).

### §3.1 User-input touch audit

Umbrella §3.1. The callback's duration now delays its next fire (spec); no new exposure.

## §4. Test plan

Files: `vm/tests/tests_timer.rs`, `vm/tests/tests_timer_checkpoint_gc.rs` (sizes at PR-2's base, after PR-1; §7).
The umbrella's §5.1 helper and rule apply.

Commit order: (1) the cadence cell and the #681 cell's re-derived drain against PR-2's base (red where marked),
(2) the fix, (3) the doc rewrite. Record each red assertion at commit (1) in the PR body.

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

The cell does not depend on the tie-break (PM 1212's check): its three entries are never due together (the two
timeouts are three hours out), and its assertions compare recorded deadlines, not a fire order.

### §4.2 #681's cell (umbrella §2 a×e)

`interval_callback_and_args_survive_per_fire_checkpoint_gc` keeps its first drain (`first`, the entry's own
deadline) and its assertions. Its second drain becomes `drain_timers(timer_deadline(id))`, read after the first drain:
under D-1 the re-armed deadline is `rearm_start + 10 ms`, and `first + 10 ms` reaches it only if the first fire's
callback returned within 10 ms of scheduling — a wall-clock dependency. It must stay red on #681's mutant (take the
entry before the checkpoint): re-run M8. The cell schedules one interval and nothing else, so it does not depend on
the tie-break either.

### §4.3 Cells whose expectation the new time could change

The PR-1 cells read each deadline from the queue after the previous drain (PR-1 §4.2, §4.3), so their counts and
prefixes do not depend on the re-arm time; they run unchanged. The GC cell's prefix assertion already covers equal
re-arm readings of A and B (PR-1 §4.3; umbrella §2 (e)). Its order under this PR's clock and the `id` tie-break
(umbrella §2 e×f): A is created before B and fires first, so A's callback returns before B's runs and A's re-arm
reading is the earlier; `deadline(A) ≤ deadline(B)`, and a tie pops A, the older `id`. The cancellation cell's single
drain is in creation order. Only the #681 cell's second drain hard-codes a re-armed deadline (§4.2):
`git grep -n 'Duration::from_millis' -- crates/script/elidex-js/src/vm/tests/tests_timer_checkpoint_gc.rs` at
`01426656` → `:72` only.

No cell of this PR asserts the order of an interval's re-run against a timer created in its callback or checkpoint:
on this PR's tree that order depends on whether two deadlines are equal (the `id` tie-break), which umbrella §2 (e)
forbids asserting. Those cells are PR-3's (PR-3 §5.1–§5.4).

## §5. Mutation checks (umbrella §5.1 rule)

| # | Mutant | Expected kill |
|---|---|---|
| M2 | deadline `entry.deadline + repeat` (PR-2's base) | §4.1 (2) |
| M3 | deadline `now + repeat` (the drain argument) | §4.1 (2) (`now = d_old`, after the checkpoint's recorded call by about 1 h) |
| M4 | read `rearm_start` before `fire_current_timer` | §4.1 (1) |
| M5 | read `rearm_start` after the checkpoint (umbrella D-1 (A′)) | §4.1 (2) |
| M8 | #681's mutant (take the entry from `current_timer` before the checkpoint) | §4.2 cell |

M10, M11 and M12 are PR-3's (PR-3 §6), where M2 is also re-run against the in-callback cell.

M4 and M5 are killed only by a strict `Instant` difference across the padding; the fix passes either way, because the
brackets are non-strict. A survivor falls under the umbrella §5.1 survivor rule; for M4 / M5 the cell's fix is to
enlarge the padding on that mutant's side, and a survivor is never accepted as a property of the clock.

## §6. Other suites

`cargo test -p elidex-js --all-features` (no other test schedules an interval; PR-1 §6). Before push:
`cargo fmt --all`, `mise run ci`, `/pre-push`.

## §7. 1000-line verdicts (after PR-1 = PR-1 §7's estimates; after = estimate)

| File | Before (after PR-1) | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | ~520 (496 at `01426656`) | ~523 | under 1000 |
| `vm/tests/tests_timer.rs` | ~370 (287 at `01426656`) | ~405 | under 1000 |
| `vm/tests/tests_timer_checkpoint_gc.rs` | ~125 (78 at `01426656`) | ~127 | under 1000 |

The implementation re-measures at its base.

## §8. Acceptance

- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 0 hits (umbrella §8; 1 hit at PR-2's base).
- `git grep -n rearm_start -- crates/script/elidex-js/src` lists the one read (between `fire_current_timer` and
  `drain_timer_fire_checkpoint` in `drain_timers`) and the pending-list push.
- `Ord for TimerEntry` (`:38-45`) and `PartialEq` are unchanged by this PR (the tie-break is PR-3's), and the re-arm
  comment names the open step-4.2 defect with PR-3 as its receiver (§2).
- §4 cells green; the red record (§4.1) and the §5 table in the PR body.
- At landing: umbrella §6's two PR-2 items — the slot stays open (PR-3 closes it), and there is no PR-1b / L3 action
  (this PR adds no timer-surface site).
