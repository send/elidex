# Timer re-arm termination — PR-1 (per-PR plan, cadence umbrella §5)

**Status**: Rev 3.0 (plan-review R2 folded, PM 1199; R2's focused re-checks folded, PM 1207; Rev 2.0: the step-4.2
fire order is PR-3's, PM 1212; Rev 3.0: D-2's mechanism is the generation stamp, PM 1222; umbrella §0.3), for
`/elidex-plan-review` as a slice under the umbrella. Not ratified. Lane: VM P4. Slot:
`#11-vm-timer-interval-cadence-restart` (owner VM P4). This PR lands first; PR-2
(`docs/plans/2026-11-vm-timer-rearm-clock.md`) and PR-3 (`docs/plans/2026-11-vm-timer-fire-order.md`) follow
(umbrella §5).

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 3.1). It holds the defect (§0), the
edge-matrix (§2), decision D-2 and its rejected options (§4), the order (§5), the shared helper, the forcing
technique and the determinism rule (§5.1), the landing obligations (§6) and the dates (§7). This memo carries D-2's
mechanism and does not restate those.

**Ratified-surface change — the slice review treats it as one** (PM 1222). D-2's mechanism was ratified as a rooted
pending list moved into the heap after the loop (PM 987's frame, PM 1134's split). PM 1222 supersedes PM 987 and
PM 1134 for the mechanism: it is now a generation stamp in the heap (§1.1). The termination guarantee is unchanged:
one drain fires each interval at most once. Two more things change with the mechanism and are in this review's scope:

- the drain now stops at the first re-arm it made, so a due entry ordered after that re-arm waits with it (§1.3).
  This closes branch (i) of the fire order here (PM 1222 supersedes PM 1220's acceptance of the order stop in PR-3);
- umbrella §1 Out's bullet on timers created during a drain is narrowed by that stop. PM 987 framed the bullet;
  PM 1220's condition stands: the review treats the narrowing as a change to a PM-987-framed bullet (§1.3
  "Consequences").

**Invariants touched** (umbrella §2): (a) rooting, (b) cancellation, (c) termination, (e) test expectations; pairs
a×b, a×c, a×e (the #681 cell is kept), b×c, b×e, c×d, c×e. Of the fire-order pairs (PR-3 §4.0): c×f (the stop closes
branch (i)), b×f (the lazy-cancel skip, as at base; a cancelled re-arm at the head) and e×f (the §4.3 / §4.4 cells'
order under the `id` tie-break). Not (d): the re-arm time stays `entry.deadline + repeat` in this PR; PR-2 changes it.

**Fire order (f)** is PR-3's: its statement, condition and branches are PR-3 §4.0 (PM 1222 Q1). On this PR's tree it
is an **open defect against HTML run steps after a timeout, step 4.2** in its branch (ii) (the in-callback order, as
at base), with PR-3 as its receiver; this PR names it in code (§2). Branch (i) is closed here (§1.3); branch (iii)
holds as at base, up to the residue.

**Base**: `origin/main` at **`01426656`**. Every `file:line` below is at `01426656`. Paths are under
`crates/script/elidex-js/src/` unless absolute. The implementation re-reads them at its own base.

## §1. Scope

**In**:

1. **Stamp** `TimerEntry::rearmed_by_drain: u64` (NEW) in `vm/natives_timer.rs`, after `repeat` (`:29-30`), and its
   value at the three `TimerEntry` constructions (§1.1): `0` in `schedule_timer` (`:159-166`) and in
   `AbortSignal.timeout` (`vm/host/abort_statics.rs:81-87`), the drain's number at the re-arm push (`:448-454`).
2. **Counter** `VmInner::timer_drain_count: u64` (NEW) in `vm/mod.rs`, after `cancelled_timers` (`:2643`);
   initialised `0` in the `VmInner` literal in `vm/init.rs`, after `cancelled_timers: HashSet::new()` (`:838`).
3. **`drain_timers`** (`vm/natives_timer.rs:331-466`): the advance at entry, the stamp at the re-arm push and the
   stop in the readiness test (`:337-343`) (§1.1). The re-arm still goes to `timer_queue`, as at base.
4. **Doc / comment rewrites** (each site's cite string in §2):
   - `MIN_INTERVAL_REPEAT_MS` (`:63-69`): the step-6 approximation, pointer to `#11-vm-timer-nesting-level-clamp`
     (replacing the unregistered "phase 4 primitive-wrapper polish" deferral); not a termination mechanism.
   - `schedule_timer`'s interval comment (`:144-149`): drop "cannot wedge `drain_timers`"; the floor is the step-6
     approximation, termination is the stamp.
   - `drain_timers`' doc (`:311-312`): a drain fires each interval at most once and ends at the first re-arm it
     made.
   - the peek comment at the loop head (`:334-336`): the stop.
   - the re-arm comment (`:430-443`): the termination statement; its last sentence ("We keep the monotonic `deadline +
     repeat` cadence so callbacks don't drift") becomes a statement of the deviation that names this slot and PR-2 as
     the receiver, and the comment gains the fire-order sentence that names step 4.2's open defect with this slot's
     PR-3 as its receiver (CLAUDE.md "TODO 先送り禁止": the receiving side is named where the deferral is written).
   - the `tests_timer_checkpoint_gc.rs` module doc (`:23-24`): the reason the first drain does not re-fire becomes
     D-2's structural statement ("an entry re-armed by a drain is not fired by that drain").
   - the string-handler comment in `schedule_timer` (`:113-117`): one sentence naming the receiver
     `#11-vm-timer-string-handler-dynamic-code` (umbrella §3 step-9.8 row), as the `:63-69` rewrite names its slot
     (One issue one way: both deferral notes of the file carry their receiver; R2 F7). Its "§8.7 step 1" cite is left
     as it is: it stays in the CS lane's population (umbrella §1.1, CS-lane row).
5. **Cells**: the helper, the three re-derived catch-up cells, the GC and cancellation guards and the stop cell (§4).

Not touched, where Rev 2.0 touched them: `vm/gc/roots.rs` and `vm/gc/collect.rs` (no new root, §1.2); the
`cancel_timer` comment (`:217-220`) and the `active_timer_ids` doc (`vm/mod.rs:2633-2640`), which already say what
holds (a re-armed entry is in the heap, and its id stays in the set).

**Out** (here): the re-arm time and its doc — `TimerEntry`'s `repeat` field doc (`:27-28`) and the cadence part of the
re-arm comment — are PR-2's. The fire order's tie-break (the start-order `seq`) is PR-3's. Everything the umbrella's
§1 lists as Out.

### §1.1 Mechanism: the generation stamp (D-2; PM 1222)

- **The drain's number.** `drain_timers` advances `timer_drain_count` by one at entry, before the loop, and holds
  the new value in a local, `this_drain`. The counter starts at `0`, so the first drain's number is 1 and no drain's
  number is 0. It is never reset and never reused: it counts drains for the life of the VM.
- **Width.** `u64`, a plain `+= 1` with no wrap handling: one increment per drain, and 2^64 is unreachable (at one
  drain per nanosecond, about 584 years). A wrapped counter could hand a drain a number a waiting entry already
  carries, so wrapping arithmetic is not used.
- **The stamp of each entry.** `rearmed_by_drain` is the number of the drain that re-armed the entry, or `0` for an
  entry no drain re-armed. `schedule_timer` and `AbortSignal.timeout` write `0`; the re-arm push writes `this_drain`.
  Since no drain's number is 0, an entry written by `schedule_timer` or `AbortSignal.timeout` never compares equal to
  a running drain's number — also when it is created by a callback of that drain.
- **The stop.** The readiness test becomes: the head exists, `head.deadline <= now`, and
  `head.rearmed_by_drain != this_drain`. If it fails, the loop ends. The test reads the peeked head only: it is O(1)
  and iterates nothing, whatever the number of timers a page holds. Which of the two conditions ends the loop is not
  observable.
- **Termination.** An interval fired by drain `n` goes back to the heap stamped `n`. Drain `n` pops only heads whose
  stamp is not `n`, so it cannot pop that entry again: one drain fires each interval at most once, whatever the clock
  or the 4 ms floor says. Only drain `n` writes the stamp `n` (the counter is advanced once per drain and
  `drain_timers` is not re-entrant, `:328-330`), so the stamp identifies exactly the re-arms the running drain made.
- **The next drain.** A re-arm stamped `n` is an ordinary heap entry for drain `n + 1` and later: its stamp no longer
  equals the running number, and it fires when it is the head and due.
- **A lazily cancelled re-arm at the head** ends the drain like a live one: the stop is part of the peek, which
  precedes the pop-time cancellation skip (`:348-361`). The entry is skipped at its pop in a later drain, the existing
  lazy-cancel path. No special case is written; what it costs the entries behind it is one drain (PR-3 §4.0 b×f).
- **`next_timer_deadline`** (`:285-291`) is unchanged and sees every re-arm directly: a re-arm is in `timer_queue`
  from its push on. After a drain that stopped at a due re-arm, the hint is already past and the host drains again.

**Gating: the stamp and the counter take the gate `repeat` has.** The rule for which PR gates a timer-surface site is
PM 1199's (whichever of PR-1b and this PR lands later; umbrella §1.1). What differs from Rev 2.0's sites is the
interim state. `rearmed_by_drain` and `timer_drain_count` are read only by the drain, inside the
`#[cfg(any(test, feature = "engine"))] impl VmInner` (`:267`). Left ungated they are never read in the `default` row
and are `dead_code` there — the diagnostic the `default` row gave for `repeat`, the other drain-only field
(`docs/plans/2026-11-elidex-js-default-row-pra1.md` §1.3, N9). So each is written with the gate `repeat` carries
(`:29`), A1-10's interim gate: the stamp field, its initialiser in `schedule_timer` (as `repeat`'s, `:163-164`), the
counter and its init (as `start_instant`'s carries its own, `vm/init.rs:839-840`). `AbortSignal.timeout`'s
initialiser needs none (`vm/host/abort_statics.rs:18`, the file is `engine`-only; it writes `repeat: None` ungated
at `:85`). Lens: 設計優先 / dead code — an ungated field nothing reads is dead code in `default`; One issue one way —
drain-only timer state already has one gate in this file; no principle picks the ungated form. The implementation
confirms it against the `default` row. When PR-1b gates the timer surface, these gates collapse into it with
A1-10's others (the `// Readers:` comment, `:258-266`).

**PR-1b population** (umbrella §1.1): this PR adds **three** timer-surface sites — the `TimerEntry::rearmed_by_drain`
field, the `VmInner::timer_drain_count` field, its init in the `VmInner` literal. Not sites of their own, by the
umbrella's rule: `schedule_timer`'s initialiser line (PR-1b's surface gate takes `schedule_timer` whole, and the
interim attribute with it), the drain's advance, push and stop (inside the gated `impl VmInner`), and
`AbortSignal.timeout`'s initialiser (a file outside `default`). If PR-1b is on this PR's base, the three sites go
under PR-1b's surface gate instead of the interim one (PM 616 (3) / 617, PM 1199; checked at landing, umbrella §6).

### §1.2 Rooting and VM unbind (PM 1222's condition)

- **GC.** The stamp and the counter are plain integers: they hold no `ObjectId`, so there is nothing to root. The
  re-armed entry itself never leaves a root: the decision takes it out of `current_timer` and pushes it to
  `timer_queue` with no JS and no allocation between (umbrella §2 a×b, as at base), and `timer_queue` is a root
  (the `timer_queue` field of `GcRoots`, `vm/gc/roots.rs:81-82`, marked at `:431-433`). Rev 2.0's `timer_rearm_pending`, its
  `GcRoots` field, its mark loop and the move after the loop do not exist.
- **Unbind.** `Vm::unbind` (`vm/lifecycle.rs:15`) clears the host pointers and the per-DOM side tables and touches no
  timer state: `/usr/bin/grep -c -i timer` gives 0 for `vm/lifecycle.rs` and for
  `vm/host_data/engine_feature/bind.rs` (whose `HostData::unbind` is at `:118`); control: the same command gives 1
  for `vm/host_data/mod.rs`. `teardown_document` (`vm/lifecycle.rs:523`) is in the same file. `timer_queue` is
  written only by the two pushes of `vm/natives_timer.rs` (`:159`, `:448`), `AbortSignal.timeout`'s
  (`vm/host/abort_statics.rs:80`) and its initialisation (`vm/init.rs:834`). So the heap, `next_timer_id` and the two
  id sets live across unbind and rebind, and a re-arm stamped before an unbind can be the head of a drain after it.
- **Hence: no reset, and none is permitted.** The counter must not be reset at unbind: entries survive it, and after
  a reset a later drain could be handed a number a surviving re-arm carries, which would end that drain at an entry
  it did not re-arm. Kept monotone for the VM's life, every surviving stamp is below every later drain's number. The
  stamp is not a per-VM identity handle and not per-entity state (CLAUDE.md's Side-store→component rule does not
  reach it: umbrella §4 D-2 "State shape"), so nothing else is bound to the unbind.

### §1.3 What the stop does to the order

A drain fires the heap in `Ord` order (`:38-45`: deadline, then ascending `id`) and ends at the first head it
re-armed itself. So a drain is a prefix of one order over all entries, cut at the first re-arm it made; nothing is
held outside that order.

**Branch (i)** (PR-3 §4.0; PM 1222). Rev 2.0's pending list kept a due re-arm R outside the heap while a timer T,
started after R's re-run and due in the same drain, fired. With the stamp R is in the heap: if `Ord` puts R before T,
the drain ends at R and T waits with it. `Ord` puts R first wherever the recorded deadlines do: T's deadline is its
start plus its recorded delay, and a tie goes to R's older `id` (T, first scheduled after R's re-run, has the newer
one until `next_timer_id` wraps). What can still fire T before R is not a wait: it is the recorded values (the
residue, `#11-vm-timer-nesting-level-clamp`) — and the tie-break itself, which is PR-3's.

**Bound** (what the stop can hold back, per tree).

- On this PR's tree the re-arm time is `entry.deadline + repeat`, so after a late drain a re-arm can be due and
  ordered before entries that were already due. Those wait for it. The order in which everything fires is the order
  the base fires in within one drain (the heap order with each re-arm re-inserted); only the drain boundaries are
  new, one after each interval fire. Every drain whose head is due fires it (a head's stamp is from an earlier drain
  or `0`), and `next_timer_deadline` reports the waiting entries as past due, so the host drains again without
  sleeping. **This is an interim state of PR-1's tree alone, accepted by PM 1229**: it changes only lateness (HTML run
  steps after a timeout, step 4.3, permits a further implementation-defined wait), never the fire order. PR-2 removes
  it (the next bullet).
- From PR-2 on the re-arm deadline is `rearm_start + repeat`, and in the shell every reading taken during a drain is
  ≥ the drain's `now` (`engine.rs:344`, `vm/worker_thread.rs:227`, `vm/sw_thread.rs:475` pass `Instant::now()` taken
  at the call). An entry that is due when the drain starts is then ordered before every re-arm the drain makes and is
  never held. Only a timer started during the drain, after a re-run, can be held, and for one drain. While the 4 ms
  floor stands the re-arm's deadline is ≥ `now + 4 ms`, so in the shell the head that ends a drain is not due anyway;
  the stamp acts under a test's `now` ahead of real time and, in the shell, once the nesting slot lifts the floor.
  Like termination, the order does not rest on the floor.

**Consequences on the umbrella's text** (made in umbrella Rev 3.1):

- Umbrella §1 Out, "Timers created during a drain still fire in the same drain when due": now "… when due and
  ordered before every re-arm the drain has made". PM 987 framed that bullet (it scopes the structural guarantee to
  re-arms); PM 1220 accepted the narrowing with the condition that the review treats it as a change to that bullet;
  PM 1222 moves the stop, and with it the narrowing, to this PR. It lands with this PR.
- Umbrella §4 D-2: the mechanism, the rejected pending list and the restated reason for rejecting a snapshot.
- Umbrella §2 (a), (b), (c), a×b, a×c, b×c, c×d, c×e and the `next_timer_deadline` paragraph.

## §2. Cite strings per new or rewritten site (R1 A4-3)

| Site | Cite it carries |
|---|---|
| `TimerEntry::rearmed_by_drain` doc (NEW) | no spec cite (VM-defined): the number of the drain that re-armed the entry, `0` if none did; read by the drain's stop. Worded so it holds in every configuration the field compiles in, with `VmInner::drain_timers` as a plain code span, not an intra-doc link, as `current_timer`'s doc does (`vm/mod.rs:2627-2629`) (the PM 662 class; R2 F2) |
| `VmInner::timer_drain_count` doc (NEW) | no spec cite (VM-defined): the number of drains started; never reset (timers live across `Vm::unbind`) and never reused. Same every-configuration wording |
| the stop (the loop's readiness test and its peek comment, `:334-343`) | VM-defined, stated as such: a drain does not fire a re-arm it made, and ends at it. "HTML §8.7 run steps after a timeout, step 4.3" for the wait of the re-arm and of the entries ordered after it (lateness only) |
| the re-arm decision comment (`:430-443`) | keeps "HTML §8.7 timer initialization steps, 9.9–9.12" and the 9.2/9.3 folding; states the stamp and that the entry is not fired by this drain; adds "run steps after a timeout, step 4.3" for the deferred fire; names the fire order as a **defect against the spec** ("run steps after a timeout, step 4.2") as PR-3 §4.0 states it for this tree — the in-callback order, branch (ii), a defect at base — with its receiver, this slot's PR-3 (`docs/plans/2026-11-vm-timer-fire-order.md`), not the nesting slot (R2 F5; PM 1212); names the remaining deviation (time anchored on the previous deadline; HTML run steps after a timeout, step 2) with this slot and PR-2 |
| the string-handler comment (`:113-117`) | the receiver `#11-vm-timer-string-handler-dynamic-code` only; no new spec cite (the step cite is the CS lane's) |
| `MIN_INTERVAL_REPEAT_MS` doc (`:63-69`) | "HTML §8.7 timer initialization steps, step 6" approximation (nestingLevel not tracked); pointer `#11-vm-timer-nesting-level-clamp`; states it is not a termination mechanism |
| `schedule_timer` interval comment (`:144-149`) | "step 6" approximation, as the constant's doc; no termination claim |
| `drain_timers` doc (`:311-312`) | no new spec cite; the one-fire-per-drain rule and the stop as VM-defined |

Every step number above was read with `webref body html timer-initialisation-steps` /
`webref body html run-steps-after-a-timeout`. The other `§8.7 step N` cites of the file are the CS lane's (umbrella
§0.2).

## §3. Spec coverage map

The umbrella's §3 rows this PR touches (labels and anchors as there).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.9–9.10 | id cleared during the handler | folded re-check at the decision (`:445`), unchanged; the not-cancelled branch pushes to `timer_queue` with the drain's stamp | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.2–9.3 (next task) | id cleared by a later fire of the same drain after the re-arm | the entry is in `timer_queue`, lazily cancelled; skipped at its pop in a later drain (`:348-361`) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | the re-arm push (`:448-454`) carries `rearmed_by_drain` (NEW) = the drain's number; id kept in `active_timer_ids`; time `entry.deadline + repeat` unchanged (PR-2) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 13 | first schedule: run steps after a timeout starts | `schedule_timer`'s construction (`:159`) and `AbortSignal.timeout`'s (`vm/host/abort_statics.rs:81`) write the stamp `0` | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 5–6 | nestingLevel > 5 and timeout < 4 → 4 | `MIN_INTERVAL_REPEAT_MS` doc only (value and use unchanged) | ✗ (out, umbrella §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | ordering among same-orderingIdentifier invocations (condition and branches: PR-3 §4.0) | a pointer: the row is PR-3 §3's and its owner is PR-3. This PR's effect, as PR-3 §4.0 states per tree: branch (i) is closed by the stop (§1.3); branch (ii) is unchanged from base — an open defect against the spec, receiver PR-3, named in the decision comment (§2); branch (iii) holds as at base, up to the residue | ✗ (open in (ii); PR-3) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.3 | optional further implementation-defined wait | a due re-arm waits for the next drain, and so do the entries ordered after it | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | unchanged; the entry stays in `current_timer` through it (#681); earlier re-arms of the drain are in `timer_queue`, a root, through later checkpoints | ✓ | yes |

**Breadth**: K=1 spec, M=8 rows. **Split decision**: single PR (a slice under the umbrella).

### §3.1 User-input touch audit

Umbrella §3.1. This PR removes the catch-up burst (one fire per drain per interval). The stop's cost does not grow
with the number of timers a page creates (§1.1, O(1)); what it can hold back is bounded in §1.3.

## §4. Test plan

Files: `vm/tests/tests_timer.rs` (287 lines), `vm/tests/tests_timer_checkpoint_gc.rs` (78).

Commit order: (1) the helper, the re-derived cells and the new cells against the base drain (red where marked),
(2) the fix, (3) the doc rewrite. Record each red cell's failing assertion at commit (1) in the PR body.

Each cell's assertions are numbered in the order the test makes them: §5 names the first one a mutant fails.

### §4.1 Helper

`timer_deadline(vm, id) -> Option<Instant>` (NEW), as umbrella §5.1 defines it.

### §4.2 Re-derived cells (one fire per drain per interval; umbrella §2 c×e, b×e)

- `set_interval_re_arms_after_each_fire`: `setInterval(f, 10)`; three times: `drain_timers(timer_deadline(id) + 35 ms)`,
  then assert (1) count 1, (2) count 2, (3) count 3, each with the entry back in `timer_queue`. Red at base on (1)
  (4 fires in the first drain: the deadline and `+10`, `+20`, `+30`).
- `set_interval_zero_delay_drains_finitely` (renamed from `..._does_not_infinite_loop`): `setInterval(f, 0)`; three
  drains at `timer_deadline(id) + 1 s` → each returns one result, count 1, 2, 3. Termination cell: no reliance on the
  4 ms floor (M7). Red at base (about 250 fires in the first drain).
- `clear_interval_stops_repetition`: callback clears itself at `count >= 2`; drains at `timer_deadline(id) + 100 ms`
  → count 1, then 2; after the second, `timer_deadline(id)` is `None`, the id is in neither `active_timer_ids` nor
  `cancelled_timers`; a third drain at `Instant::now() + 1 s` leaves count 2. Red at base (2 fires in one drain).

Each reads the deadline from the queue after the previous drain, so none depends on the re-arm time; PR-2 leaves them
unchanged.

### §4.3 GC and cancellation of a re-arm made earlier in the same drain (green at base; regression guards)

Both cells need A to fire before B in one drain, with B ordered before A's re-arm; otherwise the stop ends the drain
before B. Two `schedule_timer` readings cannot give that by monotonicity alone (it would bound the time between the
two calls by the interval), so both cells force the deadlines (umbrella §5.1 "Forcing deadlines"): read
`early = Instant::now()` before the script, schedule intervals A then B (10 ms each), then push both back with
`deadline: early`. A drain at `early` pops A first (equal deadlines, A's `id` is the older) and re-arms it strictly
after `early` on either clock (`early + 10 ms` here; `rearm_start + 10 ms` with `rearm_start ≥ early` under PR-2), so
B is the next head and fires. The 10 ms repeat is above the floor, so this does not rest on it.

- `rearmed_interval_survives_gc_in_a_later_fire_of_the_same_drain` (NEW, `tests_timer_checkpoint_gc.rs`; umbrella §2
  a×c): each callback and its `{ tag }` arg are created inline, so only the timer holds them; each callback pushes
  `a.tag` to `seen`. B's callback queues `mfn` and, as its last statement and only on its first fire, calls
  `__armGc()` (as the #681 cell), so the collection lands inside B's checkpoint, after A was re-armed. Drain at
  `early`; assert (1) the drain returned two results, (2) the flag was consumed (as the #681 cell's check, which
  alone would also pass if B never armed it). Then drain at `timer_deadline(A)` and assert (3)
  `seen.slice(0, 3).join(',') === 'A,B,A'`. Not `seen === 'A,B,A'`: whether B's re-arm also fires in the second drain
  depends on the tree (it does here, where both re-arms are at `early + 10 ms`; under PR-2 only on equal re-arm
  readings), and A's re-arm pops before it either way (`deadline(A) ≤ deadline(B)`, a tie to A; PR-3 §4.0 e×f;
  umbrella §2 (e); R1 A2-1).
  **What it still pins.** No root is added by this PR: A's re-arm is in `timer_queue`, which is already marked. The
  cell is a regression guard for a×c — a re-arm stays reachable from a root while later fires of the same drain
  collect — against the one change that would break it, taking re-arms out of the heap for the rest of the drain
  (M6, the unrooted form of Rev 2.0's list).
- `clear_interval_of_a_re_arm_made_in_the_same_drain_is_honoured` (NEW, `tests_timer.rs`; umbrella §2 b×c): B's
  callback calls `clearInterval(A)`. One drain at `early`: A fires and is re-armed, then B fires and clears it.
  (With B first, B would clear A before A fires and the base would drop A at its pop; R2 F11.) Assert (1) A is not in
  `active_timer_ids`, (2) A's id is in `cancelled_timers`, (3) `timer_deadline(A)` is `Some` (the lazily cancelled
  re-arm is in the heap). Then a drain at that deadline; assert (4) A did not fire again, (5) `timer_deadline(A)` is
  `None`, (6) A's id is not in `cancelled_timers`. Green at base (the base re-arm is lazily cancelled the same way),
  and M1 survives it by design: it does not pin the stamp. It guards the existing lazy-cancel path on the changed
  decision site and kills M14.

### §4.4 Stop cell — a timer started after a due re-arm waits with it (`timer_started_after_a_due_re_arm_fires_after_it`, NEW, `tests_timer.rs`; PR-3 §4.0 c×f, branch (i))

```js
globalThis.seen = [];
globalThis.r = setInterval(function () {
  seen.push('R');
  if (seen.length === 1) queueMicrotask(() => {
    globalThis.t = setTimeout(() => { seen.push('T'); }, 10);
  });
}, 10);
```

Before the first drain, spin until `Instant::now() > timer_deadline(r)` (an `Instant` ordering, umbrella §5.1; at
most 10 ms), so T, created in the checkpoint, starts strictly after R's old deadline `d_old`. Let
`far = timer_deadline(r) + 60 s`, read before the first drain. Drain at `far`: R fires and is re-armed at
`d_old + 10 ms`, strictly before T's deadline (T's start plus 10 ms), so R's re-arm is the head and the drain ends at
it. Assert (1) exactly one result, (2) `seen.join(',') === 'R'`, (3) `timer_deadline(r)` and `timer_deadline(t)` are
both `Some`. Then drain at `timer_deadline(r)`, read after the first drain, and assert (4)
`seen.slice(0, 2).join(',') === 'R,R'`: R's re-run fires before T. Whether T also fires in the second drain depends
on the tree, so it is not asserted.

**Red at base** on (1): the base fires R about 6000 times in the first drain (and T).

The assertions hold on every tree of the program. Under PR-2 R's re-arm is at `rearm_start + 10 ms ≤` T's deadline
(T starts after the read), and a tie goes to R (`id`: T's is the newer; `seq` under PR-3: R's is taken at the read).
If R's re-arm is not due at `far` the drain ends at it all the same, by its deadline. No assertion depends on how
long the test ran.

**The O(1) stop** is pinned in two parts: this cell and M14 pin what the stop does (it ends the drain at a head the
drain re-armed, and only there); that it reads the head and nothing else is checked by reading (§8).

**The 0 ms variant, for the nesting slot.** What the nesting slot owes when it lifts the floor, and why, is stated
once in PR-3 §4.0 c×f; this paragraph only specifies the variant it names. It is this script with
`setInterval(…, 0)` and `setTimeout(…, 0)`, added by the nesting slot when it lifts the floor. Expected then: after the first drain at `far`, one result and `seen` is `'R'` (R's
re-arm is at its start reading, T's at a later or equal one, a tie to R); under M6 it is `'R,T'`. While the floor
stands that variant is not deterministic (R records 4 ms, T 0 ms: which is first depends on elapsed time — the
residue, PR-3 §4.0 (iii)), so it is not a cell of this program. M1 is not run on it: with a 0 ms repeat and no stamp
the drain does not end before real time passes `far`.

### §4.5 #681's cell (umbrella §2 a×e)

`interval_callback_and_args_survive_per_fire_checkpoint_gc` keeps both drains and their assertions: under PR-1 the
re-armed deadline is still `first + 10 ms`, so the second drain at `first + 10 ms` is exactly due, and the first drain
at `first` cannot re-fire it (the stamp, and here also its deadline). Only the module doc's reason changes (§1
item 4). The decision site changes in this PR, so #681's mutant is re-run (M8). PR-2 re-derives the second drain.

## §5. Mutation checks (umbrella §5.1 rule)

The kill is the first assertion the mutant fails, numbered as in §4.

| # | Mutant | Expected kill (first failing assertion) |
|---|---|---|
| M1 | the re-arm push writes the stamp `0` (never stamp; removing the stop's stamp test is the same behaviour and is not run separately) | §4.2 first cell (1): 4 fires. Also the other two §4.2 cells and §4.4 (1) |
| M6 | re-arms are set aside in a drain-local `Vec` and pushed to the heap after the loop (Rev 2.0's list without its root) | §4.3 GC cell (3): A's callback was collected, no third `A`. §4.4 (1): T fires in the first drain, two results (T is due at `far` in a mutant run shorter than a minute: a property of that run, not of an assertion under the fix) |
| M7 | `MIN_INTERVAL_REPEAT_MS = 0` | must **survive**: §4.2 zero-delay cell still green (termination without the floor) |
| M8 | #681's mutant (take the entry from `current_timer` before the checkpoint) | §4.5 cell |
| M9 | the re-arm push writes `this_drain + 1` | §4.2 first cell (2): the second drain ends at the re-arm, count stays 1 |
| M13 | the stop compares `<=` instead of `==` (the loop ends at a head whose stamp is ≤ the drain's number) | §4.2 first cell (1): nothing fires, count 0 |
| M14 | the loop ends as soon as the drain has re-armed anything (not only when a re-arm is the head) | §4.3 GC cell (1): B does not fire, one result. §4.3 cancellation cell (1): A is still in `active_timer_ids` |

M6 and M9 replace Rev 2.0's mutants of those numbers (the dropped `GcRoots` mark loop, the list taken and dropped),
whose subjects no longer exist. M13 and M14 were PR-3's; their subject, the stop, is this PR's now. M7 is the one
"must survive" mutant; every other survivor falls under the umbrella §5.1 survivor rule. Removing the advance at
drain entry behaves as M13 does in these cells (every drain has the number 0, the stamp of every first schedule) and
is not run separately.

## §6. Other suites

`cargo test -p elidex-js --all-features`. No other test schedules an interval: `git grep -n -c setInterval -- crates`
at `01426656` lists, among test files, only `vm/tests/tests_timer.rs` (6) and `vm/tests/tests_timer_checkpoint_gc.rs`
(3). The stop acts only on a re-arm, so no other suite's drain changes. Before push: `cargo fmt --all`,
`mise run ci`, `/pre-push`.

## §7. 1000-line verdicts (`wc -l` at `01426656`; after = estimate)

| File | Now | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | 496 | ~520 | under 1000 |
| `vm/tests/tests_timer.rs` | 287 | ~420 | under 1000 |
| `vm/tests/tests_timer_checkpoint_gc.rs` | 78 | ~135 | under 1000 |
| `vm/host/abort_statics.rs` | 155 | 156 | under 1000 |
| `vm/init.rs` | 868 | +2 | under 1000 |
| `vm/mod.rs` | 2774 | ~+5 | VM P4's verdict for this touch: about five lines (doc, gate, field) in the flat `VmInner` field block, beside the other timer fields; a flat declaration list has no seam at this range, so no prereq split for this touch. The file's decomposition is the registered slot `#11-vm-inner-substruct-decomposition` (PM 517, owner VM P4, Re-eval-date 2026-12-15); whether it is a touch-time split or a design program is the owner's open proposal on that slot, and this verdict makes no claim either way (R1 A3-2 / A5-3; R2 F17). PR-3's `next_timer_seq` touch gets the same verdict (PR-3 §8) |

`vm/gc/roots.rs` and `vm/gc/collect.rs` are not touched (Rev 2.0 touched both).

## §8. Acceptance

- The stamp. Code lines only (the doc and comment hits PR-1 itself writes are excluded; R2 F13):
  `git grep -n -w rearmed_by_drain -- crates/script/elidex-js/src ':!crates/script/elidex-js/src/vm/tests' | /usr/bin/grep -v -E '^[^:]+:[0-9]+:[[:space:]]*//'`
  lists exactly five lines: the field, `schedule_timer`'s `0`, the re-arm push's `this_drain` and the stop's read
  (`vm/natives_timer.rs`), and `AbortSignal.timeout`'s `0` (`vm/host/abort_statics.rs`). Control for the filter: the
  same pipeline with `current_timer` over `vm/mod.rs` at `01426656` keeps the `:2630` field line and drops the doc
  line `:2627`.
- The counter: the same pipeline with `timer_drain_count` lists the field (`vm/mod.rs`), its init (`vm/init.rs`) and,
  in `drain_timers`, only the advance and the read into the local at entry. Nothing resets it.
- The stop reads the peeked head only: the readiness test compares `head.deadline` with `now` and
  `head.rearmed_by_drain` with the local, and iterates nothing (O(1); by reading).
- `git grep -n timer_rearm_pending -- crates/script/elidex-js/src` → 0 hits; `git diff --stat` of the PR lists
  neither `vm/gc/roots.rs` nor `vm/gc/collect.rs`.
- `/usr/bin/grep -n -i 'infinite\|wedge\|cannot drift\|monotonic .deadline' crates/script/elidex-js/src/vm/natives_timer.rs`
  → 0 hits (control at `01426656`: `:66`, `:145`, `:442`).
- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 1 hit, the re-arm push (PR-2 removes it).
- §4 cells green; red-at-base records and the §5 table in the PR body; the `// Readers:` comment and the
  `#[cfg(any(test, feature = "engine"))] impl VmInner` gate unchanged; the `default` row green (the gates of §1.1).
- The re-arm decision comment names step 4.2's open defect with PR-3 as its receiver (§2).
- At landing: umbrella §6's PR-1 items for the PM.
