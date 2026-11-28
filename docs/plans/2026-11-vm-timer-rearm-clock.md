# Timer re-arm clock — PR-2 (per-PR plan, cadence umbrella §5)

**Status**: Rev 1.3 (plan-review R2 folded, PM 1199; umbrella §0.3; Rev 1.2: the re-arm `seq` is taken at the `rearm_start` read, §1 item 4, cell §4.6, M12, PM 1206; Rev 1.3: R2's focused re-checks folded, PM 1207), for `/elidex-plan-review` as a slice under the
umbrella. Not ratified. Lane: VM P4. Slot:
`#11-vm-timer-interval-cadence-restart` (owner VM P4); this PR closes it (umbrella §6). It lands after PR-1
(`docs/plans/2026-11-vm-timer-rearm-termination.md`; umbrella §5).

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 2.3). It holds the defect (§0), the
edge-matrix (§2), decision D-1 and its rejected options (§4), the order (§5), the shared helper and determinism rule
(§5.1), the landing obligations (§6) and the dates (§7). This memo carries D-1's mechanism and does not restate those.

**Invariants touched** (umbrella §2): (a) rooting (the read happens while the entry is in `current_timer`), (b)
cancellation (the read precedes the re-check), (d) clock, (e) test expectations, (f) fire order; pairs a×d, a×e
(the #681 cell's second drain), b×d, b×f (a cancelled re-arm leaves its `seq` unused), d×e, d×f (this PR closes step
4.2's in-callback branch), e×f (PR-1's cells under `seq`, the tie cell, and the checkpoint placement cell, which holds
branch (iii)). c×d is not changed: termination stays structural (PR-1), whatever the time; c×f (the
pending wait) is not changed either.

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
   by the spec statement; the tie-break comment above `Ord` (`:35-37`, "`id` is the tiebreaker for FIFO behaviour").
4. **Start order** (umbrella §2 (f), d×f; PM 1199):
   - **Field** `TimerEntry::seq: u64` (NEW), after `id` (`:24`), with no gate of its own, like `id` and `deadline`.
   - **Counter** `VmInner::next_timer_seq: u64` (NEW) in `vm/mod.rs`, after `next_timer_id` (`:2632`), with no gate of
     its own, like it; initialised `0` in the `VmInner` literal in `vm/init.rs`, after `next_timer_id: 1` (`:836`).
     Gating (PM 1207): `seq` and `next_timer_seq` follow the timer surface — ungated today, like `next_timer_id`, and
     under PR-1b's surface gate whenever the heap is (umbrella §1.1). Not gated like `repeat`, because the surface is
     gated as one: `Ord` is compiled wherever the heap is (`VmInner::timer_queue`'s `BinaryHeap`, which
     `schedule_timer` pushes to), so a `seq` gated apart from the heap would need a second, `cfg`-split `Ord` that
     breaks ties by `id` where `seq` is compiled out — two tie-breaks for one heap (One issue one way). In `default`
     nothing pops today, so the order is unobservable there, and compiling `seq` with the heap keeps one `Ord`. The
     three sites (the field, the counter, its init) join L3 PR-1b's timer-surface population (umbrella §1.1). If
     PR-1b is on this PR's base, these three sites go under PR-1b's surface gate (PM 616 (3) / 617, PM 1199 / 1207;
     checked at landing, umbrella §6). Width: one increment per schedule and per re-arm; 2^64 is unreachable (at one per
     nanosecond, about 584 years), so the counter is a plain `+= 1` with no wrap handling (`next_timer_id`'s u32
     `wrapping_add` is not copied: a wrapped `seq` would invert the order).
   - **Assigned** (take the counter, then increment) at every `TimerEntry` construction. The complete list,
     `git grep -n 'TimerEntry {' -- crates` at `01426656` (control: it also hits the struct at `:23` and the trait
     impls `:38`, `:47`, `:52`, `:57`): `schedule_timer` (`:159`, beside the id at `:156-157`); the re-arm (`:448`, PR-1's
     pending-list push: every re-arm takes a new `seq`, the entry's old one is not kept; the value is **taken at the
     `rearm_start` read** of item 1, the step-9.11 point where the re-run starts, and carried to the push — see
     "Placement of the re-arm `seq`" below); `AbortSignal.timeout`
     (`vm/host/abort_statics.rs:81`, beside its id at `:75-76`). The last is this program's one `vm/host/` touch, a
     marshalling-free construction of a core type (umbrella §1, for the Layering mandate). PR-1's move of the pending
     list into the heap after the loop carries each entry's `seq` unchanged.
   - **`Ord`** (`:38-45`): deadline (reversed, as now), then `other.seq.cmp(&self.seq)` in place of the `id`
     comparison. **`PartialEq`** (`:52-56`): `deadline` and `seq`, so `Eq` agrees with `Ord` (`seq` is unique among
     live entries: each construction takes a fresh value and nothing else writes it).
   - Derivation (umbrella §2 d×f): `t_U ≤ rearm_start` ∧ U.ms ≤ R.ms ⇒ `deadline_U ≤ deadline_R`, and a tie gives
     `seq_U < seq_R`, so step 4.2's in-callback order holds by construction.
5. **Cells**: the cadence cell (new), the #681 cell's second drain, the in-callback order cell (new), the tie cell (new),
   the checkpoint tie cell (new, §4.6) (§4).

**Placement of the re-arm `seq` (driver decision 2026-11-28, accepted by PM 1206; inside PM 1199's "at every re-arm"; umbrella §2 (f) branch (iii)).**
R's re-arm `seq` is taken at the `rearm_start` read (item 1), together with the clock, and carried to the
pending-list push; the push does not take a second value. Reason (spec first): step 9.11 starts R's re-run inside
the task, before the post-task checkpoint (umbrella §0.1 P2), so a timer V created in that checkpoint starts after R.
Taking the `seq` at the push (after the checkpoint) would give `seq_V < seq_R`, and on a tie (equal readings, equal
ms) V would pop first although step 4.2 orders R first — a defect against step 4.2. At the read, the clock and the
start order are taken at the one point where the spec's re-run starts (One issue one way), so both the in-callback
derivation and the checkpoint case hold by construction. The value lives in a local beside `rearm_start` (the entry
is still in `current_timer`, PM 981); if the decision drops the entry (cancelled), the taken value is simply unused (a
gap in `seq` is harmless: only order matters; umbrella §2 b×f). §4.5's cell and M11 hold; §4.6's cell and M12 below
pin the placement.

**Out** (here): termination and its cells (PR-1); branch (i) of step 4.2, the pending wait (PR-1 names it; the nesting
slot re-checks it); everything the umbrella's §1 lists as Out.

## §2. Cite strings per new or rewritten site (R1 A4-3)

| Site | Cite it carries |
|---|---|
| the `rearm_start` read (NEW) | "HTML §8.7 timer initialization steps, step 9.11 re-runs the steps; run steps after a timeout, step 2 takes startTime as the current high resolution time" — read after step 9.7's handler call and before the post-task microtask checkpoint ("HTML §8.1.7.3 processing model, step 2.8"), not at the decision site after it. The clock is the VM's one monotonic `Instant` (umbrella §2 (d)); the entry stays in `current_timer` until the decision (PM 981) |
| `TimerEntry`'s `repeat` field doc (`:27-28`) | the next deadline is the time the callback returned plus `d` (run steps after a timeout, step 2); no cadence claim of its own |
| the re-arm comment (`:430-443`, as PR-1 left it) | drops PR-1's deviation sentence; keeps PR-1's cites (9.9–9.12, step 4.3) and points to the `rearm_start` read for the time |
| `drain_timers` doc (`:311-312`, as PR-1 left it) | the time phrase only: "re-armed at the callback's return time plus the interval"; no new cite |
| the tie-break comment above `Ord` (`:35-37`) | "HTML §8.7 run steps after a timeout, step 4.2": an invocation waits for same-orderingIdentifier invocations that started before it with milliseconds ≤ its own (the spec's milliseconds; the comment states the condition and its relation to the recorded deadlines as umbrella §2 (f) does, not a variant of it) — hence ties break by `seq` (start order), not `id` (a re-armed interval keeps its old id). `AbortSignal.timeout` passes its own orderingIdentifier ("AbortSignal-timeout", DOM `timeout(milliseconds)` method steps, step 3), so the spec leaves its order against `setTimeout` / `setInterval` entries free; one tie-break for every entry is conforming |
| `TimerEntry::seq` doc (NEW) | the start order of the run-steps-after-a-timeout invocation the entry stands for: taken where the invocation starts — at construction for `schedule_timer` / `AbortSignal.timeout`, at the `rearm_start` read for a re-arm; no claim that anything pops the heap (the field compiles in `default`, where nothing drains) |
| `VmInner::next_timer_seq` doc (NEW) | no spec cite: the next `TimerEntry::seq`, never reused; true in every configuration it compiles in (the PR-1 §2 rule for an ungated timer field) |

Step numbers read with `webref body html timer-initialisation-steps`, `webref body html run-steps-after-a-timeout`,
`webref body html event-loop-processing-model` and `webref body dom dom-abortsignal-timeout`.

## §3. Spec coverage map

The umbrella's §3 rows this PR touches (labels and anchors as there).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.7 | handler is a Function; returns or throws ("report") | `fire_current_timer` (unchanged); `rearm_start` read after it on both outcomes | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | the pending-list push (PR-1) with deadline `rearm_start + repeat` | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 2 | startTime = current high resolution time | `rearm_start = Instant::now()` | ✓ | yes (callback duration) |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | ordering among same-orderingIdentifier invocations (condition: umbrella §2 (f)) | the umbrella's §3 row. Branch (ii), in-callback: closed here — the re-arm clock gives `deadline_U ≤ deadline_R` for a timer U created in R's callback and meeting the condition against R, and `Ord` (`:38-45`) breaks the tie by `seq` (§1 item 4; umbrella §2 d×f). Branch (iii), checkpoint: held here by the re-arm `seq` taken at the `rearm_start` read, before the checkpoint (§1 item 4 "Placement"; §4.6, M12; umbrella §2 (f) (iii), which also names the floor's residue as defect (b)'s). Branch (i), the pending wait: unchanged (it rests on the pending wait and the floor, not on the time) | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | `drain_timer_fire_checkpoint` (unchanged) runs after the read and before the decision | ✓ | yes |

**Breadth**: K=1 spec, M=5 rows. **Split decision**: single PR (a slice under the umbrella).

### §3.1 User-input touch audit

Umbrella §3.1. The callback's duration now delays its next fire (spec); no new exposure.

## §4. Test plan

Files: `vm/tests/tests_timer.rs`, `vm/tests/tests_timer_checkpoint_gc.rs` (sizes at PR-2's base, after PR-1; §7).
The umbrella's §5.1 helper and rule apply.

Commit order: (1) the cadence cell, the #681 cell's re-derived drain, the in-callback cell, the tie cell and the
checkpoint placement cell (§4.6) against PR-2's base (red where marked; §4.6 green), (2) the fix, (3) the doc rewrite.
Record each red assertion at commit (1) in the PR body, and §4.6's base run as green at commit (1).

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
re-arm readings of A and B (PR-1 §4.3; umbrella §2 (e)). Re-derived under `seq` (umbrella §2 e×f): A's callback
returns before B's runs, so A's re-arm reading and its `seq` both come first; `deadline(A) ≤ deadline(B)` and a tie
pops A first, as under `id`. The cancellation cell's single drain is in creation order, where `seq` and `id` agree.
Only the #681 cell's second drain hard-codes a re-armed
deadline (§4.2): `git grep -n 'Duration::from_millis' -- crates/script/elidex-js/src/vm/tests/tests_timer_checkpoint_gc.rs`
at `01426656` → `:72` only.

### §4.4 Red cell — a timeout created in an interval's callback fires before the re-run (`timeout_created_in_an_interval_callback_fires_before_its_re_run`, NEW, `tests_timer.rs`; umbrella §2 d×f)

```js
globalThis.seen = [];
globalThis.r = setInterval(function () {
  seen.push('R');
  if (seen.length === 1) globalThis.u = setTimeout(() => { seen.push('U'); }, 10);
}, 10);
```

Before the first drain, spin until `Instant::now() > timer_deadline(r)` (an `Instant` ordering, umbrella §5.1; at most
10 ms), so U's start `t_U` is strictly after R's old deadline `d_old`. Drain at `timer_deadline(r)`: R fires and
creates U. Drain at `max(timer_deadline(u), timer_deadline(r))`, both read after the first drain. Assert
`seen.join(',') === 'R,U,R'` (both due; R's re-run goes to the pending list, so R fires once in that drain). Under the
fix `deadline_U ≤ deadline_R` and a tie pops U by `seq`, so the order is deterministic. **Red at PR-2's base**: there
`deadline_R = d_old + 10 ms < t_U + 10 ms = deadline_U` (strict, by the spin), so R pops first: `R,R,U`.

### §4.5 Red cell — equal deadlines pop in start order (`equal_timer_deadlines_pop_in_start_order`, NEW, `tests_timer.rs`; umbrella §2 e×f)

Exact equality of two deadlines cannot be forced through the JS path (each is an `Instant::now()` reading plus a
delay), so the cell forces it on the heap and keeps everything else real. The script and the first drain are
§4.4's (without the spin). Then, in Rust, take the heap (`std::mem::take(&mut vm.inner.timer_queue)`), assert it holds
exactly the two entries `u` and `r` (by id), let `tie` be the later of their deadlines, and push each back as
`TimerEntry { deadline: tie, ..entry }`, so id, `seq` (when present), callback, `repeat` and args are the real ones.
No JS runs and nothing allocates between the take and the pushes (umbrella §2 a×b's reasoning). Drain at `tie`;
assert `seen.join(',') === 'R,U,R'`. Deterministic on both sides: the deadlines are equal by construction, so only the
tie-break decides. **Red at PR-2's base**: `id` breaks the tie, R's id is the older, `R,R,U`. Under the fix U's `seq`
(taken at its `schedule_timer`, inside R's first callback) is below R's (taken at the `rearm_start` read, after the callback returned; §1 item 4 "Placement of the re-arm `seq`"). The
struct-update form compiles at the base (no `seq` field) and after the fix.

### §4.6 Placement cell (green at base, kills M12) — a timeout created in the post-task checkpoint pops after the re-run on a tie (`timeout_created_in_the_checkpoint_pops_after_the_re_run_on_a_tie`, NEW, `tests_timer.rs`; umbrella §2 (f) (iii), e×f)

Pins the re-arm `seq`'s placement (§1 item 4). Script: `setInterval(R, 10)` whose callback pushes `'R'` to `seen` and,
on its first fire only, queues a microtask that calls `setTimeout(V, 10)` (V pushes `'V'`); so V is created in the
post-task checkpoint, after R's re-run started (step 9.11 precedes HTML §8.1.7.3 step 2.8). Drain once at R's own
deadline; then force the tie on the heap exactly as §4.5 does (take, assert the two ids, `tie` = the later deadline,
push back with struct update, no JS or allocation between) and drain at `tie`. Assert `seen.join(',') === 'R,R,V'`
(step 4.2: R's re-run started first and R.ms ≤ V.ms). Deterministic by construction (only the tie-break decides).
Green at PR-2's base (`id`: R's is the older); it is the mutant M12 that it kills, so it is a placement cell, not a
red cell, and its base run is recorded as green at commit (1) in the PR body. Both delays are 10 ms, so the spec's
milliseconds and the recorded values agree and the floor's residue (umbrella §2 (f) (iii)) is not in play.

## §5. Mutation checks (umbrella §5.1 rule)

| # | Mutant | Expected kill |
|---|---|---|
| M2 | deadline `entry.deadline + repeat` (PR-2's base) | §4.1 (2); §4.4 (`R,R,U`) |
| M3 | deadline `now + repeat` (the drain argument) | §4.1 (2) (`now = d_old`, after the checkpoint's recorded call by about 1 h); §4.4 (`now = d_old < t_U`) |
| M4 | read `rearm_start` before `fire_current_timer` | §4.1 (1) |
| M5 | read `rearm_start` after the checkpoint (umbrella D-1 (A′)) | §4.1 (2) |
| M8 | #681's mutant (take the entry from `current_timer` before the checkpoint) | §4.2 cell |
| M10 | tie-break by `id` (`Ord`'s `then_with` back to `other.id.cmp(&self.id)`) | §4.5 (`R,R,U`). §4.4 is not counted: it is red under M10 only on a reading tie |
| M11 | the re-arm push keeps the entry's old `seq` instead of taking a new one | §4.5 (R's original `seq`, from its `schedule_timer`, is below U's: `R,R,U`) |
| M12 | R's re-arm `seq` taken at the pending-list push (after the checkpoint) instead of at the `rearm_start` read | §4.6 (V's `seq`, taken in the checkpoint, is below R's: `R,V,R`) |

M4 and M5 are killed only by a strict `Instant` difference across the padding; the fix passes either way, because the
brackets are non-strict. A survivor falls under the umbrella §5.1 survivor rule; for M4 / M5 the cell's fix is to
enlarge the padding on that mutant's side, and a survivor is never accepted as a property of the clock.

## §6. Other suites

`cargo test -p elidex-js --all-features` (no other test schedules an interval; PR-1 §6). The tie-break change does
not reorder entries that are never re-armed: `schedule_timer` and `AbortSignal.timeout` take the id and the `seq`
together, so their orders agree (until `next_timer_id` wraps, which no test reaches); only a re-armed interval, which
keeps its id and takes a new `seq`, can move. Before push:
`cargo fmt --all`, `mise run ci`, `/pre-push`.

## §7. 1000-line verdicts (after PR-1 = PR-1 §7's estimates; after = estimate)

| File | Before (after PR-1) | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | ~520 (496 at `01426656`) | ~525 | under 1000 |
| `vm/tests/tests_timer.rs` | ~370 (287 at `01426656`) | ~490 | under 1000 |
| `vm/tests/tests_timer_checkpoint_gc.rs` | ~125 (78 at `01426656`) | ~127 | under 1000 |
| `vm/host/abort_statics.rs` | 155 | ~158 | under 1000 |
| `vm/init.rs` | ~869 (868 at `01426656`) | +1 | under 1000 |
| `vm/mod.rs` | ~2780 (2774 at `01426656`) | ~+2 | the verdict of PR-1 §7's `vm/mod.rs` row: one field and its doc in the flat `VmInner` field block, beside `next_timer_id`; no seam at this range, no prereq split |

The implementation re-measures at its base.

## §8. Acceptance

- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 0 hits (umbrella §8; 1 hit at PR-2's base).
- `git grep -n rearm_start -- crates/script/elidex-js/src` lists the one read (between `fire_current_timer` and
  `drain_timer_fire_checkpoint` in `drain_timers`) and the pending-list push.
- `git grep -n -w next_timer_seq -- crates/script/elidex-js/src`, code lines only (PR-1 §8's filter), lists the field
  (`vm/mod.rs`), its init (`vm/init.rs`), and a take and increment at each of three places: `schedule_timer`,
  `AbortSignal.timeout` (`vm/host/abort_statics.rs`) and, for a re-arm, the `rearm_start` read in `drain_timers` —
  not the pending-list push, which carries the local taken at the read (§1 item 4 "Placement").
- The three constructions, each with a `seq` field. The grep is restricted to non-test, non-`impl` code:
  `git grep -n 'TimerEntry {' -- crates/script/elidex-js/src ':!crates/script/elidex-js/src/vm/tests' | /usr/bin/grep -v -E '^[^:]+:[0-9]+:[[:space:]]*(pub\(crate\) struct|impl)'`
  lists exactly `schedule_timer`'s push, the pending-list push and `vm/host/abort_statics.rs`'s push (the §4.5 /
  §4.6 struct updates are in `vm/tests/`, excluded by the pathspec). Control at `01426656`: the same pipeline lists
  `vm/natives_timer.rs:159`, `:448` and `vm/host/abort_statics.rs:81`, and without the `grep -v` stage it also lists
  the struct (`:23`) and the four trait impls (`:38`, `:47`, `:52`, `:57`), so the filter drops exactly those.
- `Ord for TimerEntry` compares `deadline`, then `seq`, and no `id`; `PartialEq` compares `deadline` and `seq`.
- §4 cells green; the red records (§4.1, §4.4, §4.5), §4.6's green base record and the §5 table in the PR body.
- At landing: umbrella §6's PR-2 item (close the slot).
