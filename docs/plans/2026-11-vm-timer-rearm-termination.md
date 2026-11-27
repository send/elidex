# Timer re-arm termination — PR-1 (per-PR plan, cadence umbrella §5)

**Status**: Rev 1, for `/elidex-plan-review` as a slice under the umbrella. Not ratified. Lane: VM P4. Slot:
`#11-vm-timer-interval-cadence-restart` (owner VM P4). This PR lands first (umbrella §5).

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 2.1). It holds the defect (§0), the
edge-matrix (§2), decision D-2 (§4), the order (§5), the shared helper and determinism rule (§5.1), the landing
obligations (§6) and the dates (§7). This memo carries D-2's mechanism and does not restate those.

**Invariants touched** (umbrella §2): (a) rooting, (b) cancellation, (c) termination, (e) test expectations; pairs
a×b, a×c, a×e (the #681 cell is kept), b×c, b×e, c×d, c×e. Not (d): the re-arm time stays `entry.deadline + repeat`
in this PR; PR-2 changes it.

**Base**: `origin/main` at **`01426656`**. Every `file:line` below is at `01426656`. Paths are under
`crates/script/elidex-js/src/` unless absolute. The implementation re-reads them at its own base.

## §1. Scope

**In**:

1. **Field** `VmInner::timer_rearm_pending: Vec<TimerEntry>` (NEW) in `vm/mod.rs`, after `current_timer` (`:2630`),
   ungated like it; initialised `Vec::new()` in the `VmInner` literal in `vm/init.rs`, after `current_timer: None`
   (`:835`) (R1 A2-3).
2. **Root** `GcRoots::timer_rearm_pending` (NEW) in `vm/gc/roots.rs`, after `current_timer` (`:83-85`), an
   `&'a [TimerEntry]`; marked by the existing `mark_timer_entry` closure in block (h) (`:421-436`) with one more loop;
   one line in the `GcRoots` literal in `vm/gc/collect.rs`, after `current_timer` (`:1104`).
3. **`drain_timers`** (`vm/natives_timer.rs:331-466`):
   - at entry, `debug_assert!(self.timer_rearm_pending.is_empty(), …)`, worded like the two `current_timer` asserts'
     non-re-entrancy statement (`:379-383`, `:416-419`);
   - at the decision (`:444-455`): cancelled → drop + remove from `active_timer_ids` (as now); else push
     `TimerEntry { deadline: entry.deadline + repeat, .. }` to `timer_rearm_pending` instead of `timer_queue`;
   - after the loop: `let rearmed = std::mem::take(&mut self.timer_rearm_pending); self.timer_queue.extend(rearmed);`
     — no JS and no allocation of the VM heap between the take and the extend.
4. **Doc / comment rewrites** (each site's cite string in §2):
   - `MIN_INTERVAL_REPEAT_MS` (`:63-69`): the step-6 approximation, pointer to `#11-vm-timer-nesting-level-clamp`
     (replacing the unregistered "phase 4 primitive-wrapper polish" deferral); not a termination mechanism.
   - `schedule_timer`'s interval comment (`:144-149`): drop "cannot wedge `drain_timers`"; the floor is the step-6
     approximation, termination is the pending list.
   - `cancel_timer`'s authoritative-set comment (`:217-220`): the live set also covers `timer_rearm_pending`.
   - `drain_timers`' doc (`:311-312`): an interval fired by a drain is re-armed into the pending list and moved into
     the heap after the loop, so a drain fires each interval at most once.
   - the re-arm comment (`:430-443`): the termination statement; its last sentence ("We keep the monotonic `deadline +
     repeat` cadence so callbacks don't drift") becomes a statement of the deviation that names this slot and PR-2 as
     the receiver (CLAUDE.md "TODO 先送り禁止": the receiving side is named where the deferral is written).
   - the `active_timer_ids` field doc (`vm/mod.rs:2633-2640`): intervals stay in the set while pending.
   - the `tests_timer_checkpoint_gc.rs` module doc (`:23-24`): the reason the first drain does not re-fire becomes
     D-2's structural statement ("an entry re-armed by a drain is not fired by that drain").
5. **Cells**: the helper, the three re-derived catch-up cells, two new pending-list cells (§4).

**Out** (here): the re-arm time and its doc — `TimerEntry`'s `repeat` field doc (`:27-28`) and the cadence part of the
re-arm comment — are PR-2's. Everything the umbrella's §1 lists as Out.

## §2. Cite strings per new or rewritten site (R1 A4-3)

| Site | Cite it carries |
|---|---|
| `VmInner::timer_rearm_pending` doc (NEW) | "HTML §8.7 timer initialization steps, step 9.11" for what is pending; the wait to the next drain as "run steps after a timeout, step 4.3 (an implementation-defined further wait)"; the one-fire-per-drain rule as VM-defined |
| `GcRoots::timer_rearm_pending` doc (NEW) | no spec cite (rooting is VM-defined); points to `VmInner::drain_timers` for the lifetime, as `current_timer`'s doc does (`roots.rs:83-84`) |
| the re-arm decision comment (`:430-443`) | keeps "HTML §8.7 timer initialization steps, 9.9–9.12" and the 9.2/9.3 folding; adds "run steps after a timeout, step 4.3" for the deferred fire; names the remaining deviation (time anchored on the previous deadline; HTML run steps after a timeout, step 2) with this slot and PR-2 |
| `MIN_INTERVAL_REPEAT_MS` doc (`:63-69`) | "HTML §8.7 timer initialization steps, step 6" approximation (nestingLevel not tracked); pointer `#11-vm-timer-nesting-level-clamp`; states it is not a termination mechanism |
| `schedule_timer` interval comment (`:144-149`) | "step 6" approximation, as the constant's doc; no termination claim |
| `drain_timers` doc (`:311-312`), `cancel_timer` comment, `active_timer_ids` doc | no new spec cite; the one-fire-per-drain rule as VM-defined |

Every step number above was read with `webref body html timer-initialisation-steps` /
`webref body html run-steps-after-a-timeout`. The other `§8.7 step N` cites of the file are the CS lane's (umbrella
§0.2).

## §3. Spec coverage map

The umbrella's §3 rows this PR touches (labels and anchors as there).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.9–9.10 | id cleared during the handler | folded re-check at the decision (`:445`), unchanged; the not-cancelled branch now pushes to `timer_rearm_pending` | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.2–9.3 (next task) | id cleared by a later fire of the same drain after the re-arm | the entry is in `timer_rearm_pending`; moved to the heap after the loop, skipped at the next drain's pop (`:348-361`) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | push to `timer_rearm_pending` (NEW); id kept in `active_timer_ids`; time `entry.deadline + repeat` unchanged (PR-2) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 5–6 | nestingLevel > 5 and timeout < 4 → 4 | `MIN_INTERVAL_REPEAT_MS` doc only (value and use unchanged) | ✗ (out, umbrella §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | ordering among same-orderingIdentifier invocations | the deviation the pending list introduces; reachability as the umbrella's §3 row | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.3 | optional further implementation-defined wait | a due re-arm waits for the next drain | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | unchanged; the entry stays in `current_timer` through it (#681), the pending list roots earlier re-arms through later checkpoints | ✓ | yes |

**Breadth**: K=1 spec, M=7 rows. **Split decision**: single PR (a slice under the umbrella).

### §3.1 User-input touch audit

Umbrella §3.1. This PR removes the catch-up burst (one fire per drain); it adds no exposure.

## §4. Test plan

Files: `vm/tests/tests_timer.rs` (287 lines), `vm/tests/tests_timer_checkpoint_gc.rs` (78).

Commit order: (1) the helper, the re-derived cells and the new cells against the base drain (red where marked),
(2) the fix, (3) the doc rewrite. Record each red cell's failing assertion at commit (1) in the PR body.

### §4.1 Helper

`timer_deadline(vm, id) -> Option<Instant>` (NEW), as umbrella §5.1 defines it.

### §4.2 Re-derived cells (one fire per drain per interval; umbrella §2 c×e, b×e)

- `set_interval_re_arms_after_each_fire`: `setInterval(f, 10)`; three times: `drain_timers(timer_deadline(id) + 35 ms)`
  → count 1, 2, 3; the entry is back in `timer_queue` after each. Red at base (4 fires in the first drain: the
  deadline and `+10`, `+20`, `+30`).
- `set_interval_zero_delay_drains_finitely` (renamed from `..._does_not_infinite_loop`): `setInterval(f, 0)`; three
  drains at `timer_deadline(id) + 1 s` → each returns one result, count 1, 2, 3. Termination cell: no reliance on the
  4 ms floor (M7). Red at base (about 250 fires in the first drain).
- `clear_interval_stops_repetition`: callback clears itself at `count >= 2`; drains at `timer_deadline(id) + 100 ms`
  → count 1, then 2; after the second, `timer_deadline(id)` is `None`, the id is in neither `active_timer_ids` nor
  `cancelled_timers`; a third drain at `Instant::now() + 1 s` leaves count 2. Red at base (2 fires in one drain).

Each reads the deadline from the queue after the previous drain, so none depends on the re-arm time; PR-2 leaves them
unchanged.

### §4.3 GC and cancellation of a pending re-arm (green at base; guard the new list)

- `rearmed_interval_survives_gc_in_a_later_fire_of_the_same_drain` (NEW, `tests_timer_checkpoint_gc.rs`; umbrella §2
  a×c): intervals A then B (10 ms; each callback and its `{ tag }` arg created inline, so only the timer holds them;
  each callback pushes `a.tag` to `seen`). Drain at `max(timer_deadline(A), timer_deadline(B))`: A fires (re-armed →
  pending), then B. B's callback queues `mfn` and, as its last statement and only on its first fire, calls
  `__armGc()` (as the #681 cell), so the collection lands inside B's checkpoint while A's entry is only in the
  pending list. Assert the flag was consumed. Then drain at `timer_deadline(A)` and assert only on A's fire:
  `seen.slice(0, 3).join(',') === 'A,B,A'`. Not `seen === 'A,B,A'`: A's and B's re-armed deadlines can be equal
  (`deadline + repeat` keeps the original deadlines' order, and two `Instant::now()` readings can be equal; under
  PR-2 two re-arm readings can be), and a tie at `timer_deadline(A)` also fires B (`deadline(B) >= deadline(A)`, ties
  by ascending id), giving `A,B,A,B` (umbrella §2 (e); R1 A2-1). Killed by M6.
- `clear_interval_of_a_pending_re_arm_is_honoured` (NEW, `tests_timer.rs`; umbrella §2 b×c): A and B due in the same
  drain; B's callback calls `clearInterval(A)`. After the drain: A is not in `active_timer_ids`, A's id is in
  `cancelled_timers`, and `timer_deadline(A)` is `Some` (the lazily cancelled entry was moved into the heap). A
  drain at that deadline does not fire A and leaves no A entry and no A in `cancelled_timers`. Green at base (the
  base re-arm goes straight to the heap and is lazily cancelled the same way). M1 survives it by design: under M1 the
  lazy-cancel path does the same at the next pop, so this cell does not pin the list's existence. It pins the move:
  M9 (the list taken and discarded instead of moved) leaves `timer_deadline(A)` `None` and A's id stranded in
  `cancelled_timers` (R1 A5-6).

### §4.4 #681's cell (umbrella §2 a×e)

`interval_callback_and_args_survive_per_fire_checkpoint_gc` keeps both drains and their assertions: under PR-1 the
re-armed deadline is still `first + 10 ms`, so the second drain at `first + 10 ms` is exactly due, and the first drain
at `first` cannot re-fire it (pending list). Only the module doc's reason changes (§1 item 4). The decision site
changes in this PR, so #681's mutant is re-run (M8). PR-2 re-derives the second drain.

## §5. Mutation checks (umbrella §5.1 rule)

| # | Mutant | Expected kill |
|---|---|---|
| M1 | push the re-arm straight into `timer_queue` (no pending list) | §4.2 all three cells (more than one fire per drain) |
| M6 | drop `timer_rearm_pending` from `GcRoots` (field and literal kept, the mark loop removed) | §4.3 GC cell (A's callback collected; the prefix is `A,B` then no A) |
| M7 | `MIN_INTERVAL_REPEAT_MS = 0` | must **survive**: §4.2 zero-delay cell still green (termination without the floor) |
| M8 | #681's mutant (take the entry from `current_timer` before the checkpoint) | §4.4 cell |
| M9 | after the loop, `std::mem::take` the list and drop it instead of extending the heap | §4.2 first cell (count stays 1), §4.3 cancellation cell (`timer_deadline(A)` is `None`) |

A survivor other than M7 means the cell proves something else: fix the cell and re-run; do not accept it.

## §6. Other suites

`cargo test -p elidex-js --all-features`. No other test schedules an interval: `git grep -n -c setInterval -- crates`
at `01426656` lists, among test files, only `vm/tests/tests_timer.rs` (6) and `vm/tests/tests_timer_checkpoint_gc.rs`
(3). Before push: `cargo fmt --all`, `mise run ci`, `/pre-push`.

## §7. 1000-line verdicts (`wc -l` at `01426656`; after = estimate)

| File | Now | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | 496 | ~520 | under 1000 |
| `vm/tests/tests_timer.rs` | 287 | ~370 | under 1000 |
| `vm/tests/tests_timer_checkpoint_gc.rs` | 78 | ~125 | under 1000 |
| `vm/gc/roots.rs` | 577 | ~582 | under 1000 |
| `vm/init.rs` | 868 | +1 | under 1000 |
| `vm/gc/collect.rs` | 2061 | +1 | one field in the flat `GcRoots` literal: no seam for this touch. The file's split is owned by VM-P4 umbrella 7b (`docs/plans/2026-07-vm-p4-touch-time-split-record.md`, watch list `#11-d17b-dispatch-expr-file-growth`) |
| `vm/mod.rs` | 2774 | ~+6 | VM P4's verdict for this touch: about six lines (doc + field) in the flat `VmInner` field block, beside `current_timer`; a flat declaration list has no seam at this range, so no prereq split for this touch. The file's decomposition is the registered slot `#11-vm-inner-substruct-decomposition` (PM 517, owner VM P4, Re-eval-date 2026-12-15), a design program rather than a touch-time split (R1 A3-2 / A5-3) |

## §8. Acceptance

- `timer_rearm_pending` is pushed only at the decision site, emptied only after the loop, and marked in `GcRoots`:
  `git grep -n timer_rearm_pending -- crates/script/elidex-js/src` lists exactly the field (`vm/mod.rs`), its init
  (`vm/init.rs`), the `GcRoots` field, literal line and mark loop, the push, the take, and the entry `debug_assert!`
  (R1 A2-3).
- `/usr/bin/grep -n -i 'infinite\|wedge\|cannot drift\|monotonic .deadline' crates/script/elidex-js/src/vm/natives_timer.rs`
  → 0 hits (control at `01426656`: `:66`, `:145`, `:442`).
- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 1 hit, the pending-list push (PR-2 removes
  it).
- §4 cells green; red-at-base records and the §5 table in the PR body; the `// Readers:` comment and the
  `#[cfg(any(test, feature = "engine"))] impl VmInner` gate unchanged.
- At landing: umbrella §6's PR-1 items for the PM.
