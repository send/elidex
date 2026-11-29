# Timer re-arm clock — PR-2 (per-PR plan, cadence umbrella §5)

**Status**: Rev 2.4 (plan-review R2 folded, PM 1199; R2's focused re-checks folded, PM 1207; Rev 2.0: the step-4.2
fire order — the start-order `seq`, its cells and mutants — moved to PR-3, PM 1212; Rev 2.1: the in-callback cell
for this PR's own effect on branch (ii) added, PM 1222; Rev 2.2: re-derived on PR-1's drain-local first re-arm,
which replaces the generation stamp of Rev 2.1's base, PM 1277; Rev 2.3: the D-2 focused re-check at `c7e53641`
folded, accepted by the PM (unnumbered reply 11-29, main-0a) — PR-1's new cells §4.7 / §4.8 checked on this tree
(§4.4), and the unit "items PR-1b gates" (PM 1286; §1); the leading "Rev 2.1" of this line, left by Rev 2.2,
corrected; Rev 2.4: clerical fold of the delta re-check (`535e0d17`) and PM 1288 — §8's unit name "items PR-1b gates";
Rev 2.5: landing shape (S), user decision via PM 1291 — this line, §0's base and §8; umbrella §0.3), for
`/elidex-plan-review` as a slice
under the umbrella. Not ratified. Lane: VM P4. Slot:
`#11-vm-timer-interval-cadence-restart` (owner VM P4); the slot stays open after this PR (PR-3 closes it, umbrella
§6). It follows PR-1 (`docs/plans/2026-11-vm-timer-rearm-termination.md`) and precedes PR-3
(`docs/plans/2026-11-vm-timer-fire-order.md`); umbrella §5. **Landing shape (S) stacked** (user decision via
PM 1291; umbrella §5 "Landing shape"): this PR's PR is opened with PR-1's branch as its base and gets its own full
review; main receives PR-1 and this PR in one merge, because this PR's clock is what bounds the lateness PR-1's stop
can cause (PR-1 §1.3 "Bound").

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 3.5). It holds the defect (§0), the
edge-matrix (§2), decision D-1 and its rejected options (§4), the order (§5), the shared helper and determinism rule
(§5.1), the landing obligations (§6) and the dates (§7). This memo carries D-1's mechanism and does not restate those.

**Invariants touched** (umbrella §2): (a) rooting (the read happens while the entry is in `current_timer`), (b)
cancellation (the read precedes the re-check), (d) clock, (e) test expectations; pairs a×d, a×e (the #681 cell's
second drain), b×d, d×e. c×d is not changed: termination stays structural (PR-1's stop), whatever the time. Of the
fire-order pairs (PR-3 §4.0): d×f (this PR's clock is its first half) and e×f (this PR's cells under the `id`
tie-break).

**Fire order (f)** is not this PR's: it is an **open defect against HTML run steps after a timeout, step 4.2**, with
PR-3 as its receiver (PM 1212; PR-3 §4.0, which states the condition and the branches once, PM 1222 Q1). What this
PR's clock does to it, and what it leaves open, is §3's step-4.2 row; the re-arm comment names it (§2); §4.3 pins the
part this PR closes. The heap's tie-break stays ascending `id` in this PR.

**Base**: written at `01426656`; the PR's base is PR-1's branch (stacked, umbrella §5), so "PR-2's base" below is
PR-1's tree. `natives_timer.rs` lines below are
at `01426656`; PR-1's sites are named by what they are (the re-arm push, after which PR-1 updates its `first_rearm` local; the module doc). The implementation
re-reads every anchor at its own base.

## §1. Scope

**In** (all in `vm/natives_timer.rs`):

1. **Clock read**: `let rearm_start = Instant::now();` immediately after `let fire_result = self.fire_current_timer();`
   (`:421`), before the `eprintln!` / `results.push` and before `drain_timer_fire_checkpoint` (`:428`), on both
   outcomes of the call. The entry stays in `current_timer` (#681, PM 981); only the clock is read early.
2. **Deadline**: the re-arm push uses `rearm_start + repeat` instead of `entry.deadline + repeat`. PR-1's
   `first_rearm` update reads the key of the entry being pushed, and its stop compares keys through `Ord`, so
   neither line changes (PR-1 §1.1 "Only `Ord`").
3. **Doc / comment rewrites** (cite strings in §2): `TimerEntry`'s `repeat` field doc (`:27-28`, "re-queued with
   `deadline + d`"); the time phrase of `drain_timers`' doc; PR-1's deviation sentence in the re-arm comment, replaced
   by the spec statement, and that comment's fire-order sentence, restated for this PR's tree.
4. **Cells**: the cadence cell (new), the #681 cell's second drain and the in-callback cell (new) (§4).

This PR adds no item PR-1b gates (umbrella §1.1; PM 1286): `rearm_start` is a local inside the
already gated `impl VmInner` (`:267`).

**Out** (here): termination, the drain's stop and their cells (PR-1); the fire order's tie-break — the start-order
`seq` and its cells (PR-3); everything the umbrella's §1 lists as Out.

## §2. Cite strings per new or rewritten site (R1 A4-3)

| Site | Cite it carries |
|---|---|
| the `rearm_start` read (NEW) | "HTML §8.7 timer initialization steps, step 9.11 re-runs the steps; run steps after a timeout, step 2 takes startTime as the current high resolution time" — read after step 9.7's handler call and before the post-task microtask checkpoint ("HTML §8.1.7.3 processing model, step 2.8"), not at the decision site after it. The clock is the VM's one monotonic `Instant` (umbrella §2 (d)); the entry stays in `current_timer` until the decision (PM 981) |
| `TimerEntry`'s `repeat` field doc (`:27-28`) | the next deadline is the time the callback returned plus `d` (run steps after a timeout, step 2); no cadence claim of its own |
| the re-arm comment (`:430-443`, as PR-1 left it) | drops PR-1's deviation sentence, and with it the clause that the held re-arm is due through the previous-deadline anchor; keeps PR-1's cites (9.9–9.12) and its statement that the held re-arm is within its new invocation's step-4.1 wait (VM-defined, termination), and points to the `rearm_start` read for the time. Its fire-order sentence stays a **defect against the spec** ("run steps after a timeout, step 4.2"), restated for this tree as PR-3 §4.0 states it (what the clock leaves open: equal deadlines, which `id` decides — in branch (ii), and in branch (iii) against another interval's re-arm with an older `id`) with its receiver, this slot's PR-3 (`docs/plans/2026-11-vm-timer-fire-order.md`) — CLAUDE.md "TODO 先送り禁止": the receiver is named where the deferral is written |
| `drain_timers` doc (`:311-312`, as PR-1 left it) | the time phrase only: "re-armed at the callback's return time plus the interval"; no new cite |

Step numbers read with `webref body html timer-initialisation-steps`, `webref body html run-steps-after-a-timeout` and
`webref body html event-loop-processing-model`.

## §3. Spec coverage map

The umbrella's §3 rows this PR touches (labels and anchors as there).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.7 | handler is a Function; returns or throws ("report") | `fire_current_timer` (unchanged); `rearm_start` read after it on both outcomes | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | the re-arm push with deadline `rearm_start + repeat` | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 2 | startTime = current high resolution time | `rearm_start = Instant::now()` | ✓ | yes (callback duration) |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | ordering among same-orderingIdentifier invocations (condition and branches: PR-3 §4.0) | a pointer: the row is PR-3 §3's and its owner is PR-3. Not closed here — an open defect against the spec, receiver PR-3. This PR's effect, as PR-3 §4.0 states per tree: branch (ii) is reduced to the equal-deadline case (the clock gives `deadline_U ≤ deadline_R`, strictly where the recorded values differ, §4.3; `Ord`, `:38-45`, still breaks a tie by `id`); branch (iii) gains an equal-deadline case against another interval's re-arm with an older `id`; branch (i) stays closed (PR-1's stop) | ✗ (open on equal deadlines; PR-3) | yes |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | `drain_timer_fire_checkpoint` (unchanged) runs after the read and before the decision | ✓ | yes |

**Breadth**: K=1 spec, M=5 rows. **Split decision**: single PR (a slice under the umbrella).

### §3.1 User-input touch audit

Umbrella §3.1. The callback's duration now delays its next fire (spec); no new exposure.

## §4. Test plan

Files: `vm/tests/tests_timer.rs`, `vm/tests/tests_timer_checkpoint_gc.rs` (sizes at PR-2's base, after PR-1; §7).
The umbrella's §5.1 helper and rule apply.

Commit order: (1) the cadence cell, the in-callback cell and the #681 cell's re-derived drain against PR-2's base (red where marked),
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

### §4.3 Red cell — a shorter timeout created in an interval's callback fires before the re-run (`timeout_created_in_an_interval_callback_fires_before_its_re_run`, NEW, `tests_timer.rs`; PR-3 §4.0 d×f, branch (ii))

This PR's own effect on branch (ii): its clock puts a timer started inside the callback before the re-run. With
strictly different milliseconds no tie arises, so the cell is deterministic on this PR's tree, under the `id`
tie-break.

```js
globalThis.seen = [];
globalThis.r = setInterval(function () {
  seen.push('R');
  if (seen.length === 1) globalThis.u = setTimeout(() => { seen.push('U'); }, 5);
}, 10);
```

Before the first drain, spin until `Instant::now() > timer_deadline(r) + 5 ms` (an `Instant` ordering, umbrella §5.1;
at most 15 ms), so U's start `t_U` is more than 5 ms after R's old deadline `d_old`. Drain at `timer_deadline(r)`: R
fires and creates U. Drain at `max(timer_deadline(u), timer_deadline(r))`, both read after the first drain. Assert
`seen.join(',') === 'R,U,R'`. Under the fix `deadline_U = t_U + 5 ms < rearm_start + 10 ms = deadline_R`, strictly
(`t_U ≤ rearm_start`, and 5 < 10), so U pops first, then R, and the drain ends at R's new re-arm (PR-1's stop). U
meets step 4.2's condition against R (it started before R's re-run and 5 ≤ 10), and both recorded values equal the
spec's.

**Red at PR-2's base**: the base (PR-1) gives `deadline_R = d_old + 10 ms < t_U + 5 ms = deadline_U` (strict, by the
spin), so R pops first and `seen` begins `R,R`.

The equal-milliseconds case (U and R both 10 ms) is not asserted here: on this PR's tree it is `R,U,R` except on an
equal deadline, which `id` gives to R, and whether the deadlines are equal depends on two `Instant` readings
(umbrella §2 (e)). That case is PR-3's (PR-3 §5.1, on a forced tie).

### §4.4 Cells whose expectation the new time could change

- PR-1 §4.2's three cells read each deadline from the queue after the previous drain, so their counts do not depend
  on the re-arm time; they run unchanged.
- PR-1 §4.3's GC and cancellation cells force A and B to one deadline `early`. On this PR's clock A's re-arm is at
  `rearm_start + 10 ms` with `rearm_start ≥ early`, strictly after B's deadline, so B fires in the same drain as on
  PR-1's clock. The GC cell's second drain keeps its prefix assertion: A's re-arm reading is not after B's, so
  `deadline(A) ≤ deadline(B)`, and a tie pops A, the older `id` (PR-3 §4.0 e×f).
- PR-1 §4.6's two-interval cell (A 20 ms, B 10 ms, both forced to `early`): A's re-arm is at
  `rearm_start + 20 ms`, strictly after B's forced deadline, so B fires in the same drain; each interval fires once
  and the drain ends at whichever re-arm pops first (by the stop if it is due at `early + 35 ms`, by its deadline
  if not). Its assertions (two results, `A,B`) hold unchanged. PR-1's mutants M9 and M13 are derived on PR-1's tree
  and are not re-run here.
- PR-1 §4.7's mirror cell (A 10 ms, B 20 ms, both forced to `early`): A's re-arm is at `rearm_start_A + 10 ms`,
  strictly after B's forced deadline, so B fires; B's re-arm is at `rearm_start_B + 20 ms` with
  `rearm_start_B ≥ rearm_start_A`, strictly after A's, so A's re-arm is `first_rearm` and the drain ends at it (by
  the stop if it is due at `early + 35 ms`, by its deadline if not). Its assertions (two results, `A,B`, both in the
  queue) hold unchanged; M15 is derived on PR-1's tree and is not re-run here.
- PR-1 §4.8's self-clearing cell: nothing is re-armed, so the new time is not read; its assertions hold unchanged.
- PR-1 §4.4's stop cell: R's re-arm is at `rearm_start + 10 ms`, not after T's deadline (T starts after the read),
  and a tie goes to R's older `id`; if R's re-arm is not due at `far`, the drain ends at it by its deadline. Its
  assertions hold unchanged.
- Only the #681 cell's second drain hard-codes a re-armed deadline (§4.2):
  `git grep -n 'Duration::from_millis' -- crates/script/elidex-js/src/vm/tests/tests_timer_checkpoint_gc.rs` at
  `01426656` → `:72` only.

No cell of this PR asserts an order that depends on whether two deadlines are equal (the `id` tie-break), which
umbrella §2 (e) forbids asserting. The equal-deadline cells are PR-3's (PR-3 §5.1–§5.3).

## §5. Mutation checks (umbrella §5.1 rule)

| # | Mutant | Expected kill (first failing assertion) |
|---|---|---|
| M2 | deadline `entry.deadline + repeat` (PR-2's base) | §4.1 (2); §4.3 (`seen` begins `R,R`) |
| M3 | deadline `now + repeat` (the drain argument) | §4.1 (2) (`now = d_old`, after the checkpoint's recorded call by about 1 h); §4.3 (`now = d_old` there too: begins `R,R`) |
| M4 | read `rearm_start` before `fire_current_timer` | §4.1 (1) |
| M5 | read `rearm_start` after the checkpoint (umbrella D-1 (A′)) | §4.1 (2) |
| M8 | #681's mutant (take the entry from `current_timer` before the checkpoint) | §4.2 cell |

M10, M11 and M12 are PR-3's (PR-3 §6). §4.3 is not counted against M4 or M5: under M4 its order depends on how long
the callback ran, and M5 leaves it green.

M4 and M5 are killed only by a strict `Instant` difference across the padding; the fix passes either way, because the
brackets are non-strict. A survivor falls under the umbrella §5.1 survivor rule; for M4 / M5 the cell's fix is to
enlarge the padding on that mutant's side, and a survivor is never accepted as a property of the clock.

## §6. Other suites

`cargo test -p elidex-js --all-features` (no other test schedules an interval; PR-1 §6). Before push:
`cargo fmt --all`, `mise run ci`, `/pre-push`.

## §7. 1000-line verdicts (after PR-1 = PR-1 §7's estimates; after = estimate)

| File | Before (after PR-1) | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | ~530 (496 at `01426656`) | ~533 | under 1000 |
| `vm/tests/tests_timer.rs` | ~465 (287 at `01426656`) | ~535 | under 1000 |
| `vm/tests/tests_timer_checkpoint_gc.rs` | ~135 (78 at `01426656`) | ~137 | under 1000 |

The implementation re-measures at its base.

## §8. Acceptance

- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 0 hits (umbrella §8; 1 hit at PR-2's base).
- `git grep -n rearm_start -- crates/script/elidex-js/src` lists the one read (between `fire_current_timer` and
  `drain_timer_fire_checkpoint` in `drain_timers`) and the re-arm push.
- `Ord for TimerEntry` (`:38-45`) and `PartialEq` are unchanged by this PR (the tie-break is PR-3's), and the re-arm
  comment names the open step-4.2 defect with PR-3 as its receiver (§2).
- §4 cells green; the red records (§4.1, §4.3) and the §5 table in the PR body.
- At the stacked landing (PR-1 + this PR, umbrella §5): umbrella §6's two PR-2 items — the slot stays open (PR-3
  closes it), and there is no PR-1b / L3 action for this PR (it adds no item PR-1b gates).
